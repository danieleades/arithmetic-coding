//! The [`Encoder`] half of the arithmetic coding library.

use std::{io, ops::Range};

use bitstream_io::BitWrite;

use crate::{
    BitStore, Error, Model,
    common::{self, assert_precision_sufficient},
};

// this algorithm is derived from this article - https://marknelson.us/posts/2014/10/19/data-compression-with-arithmetic-coding.html

/// An arithmetic encoder
///
/// An arithmetic decoder converts a stream of symbols into a stream of bits,
/// using a predictive [`Model`].
#[derive(Debug)]
pub struct Encoder<M, W>
where
    M: Model,
    W: BitWrite,
{
    model: M,
    state: State<M::B, W>,
}

impl<M, W> Encoder<M, W>
where
    M: Model,
    W: BitWrite,
{
    /// Construct a new [`Encoder`].
    ///
    /// The 'precision' of the encoder is maximised, based on the number of bits
    /// needed to represent the [`Model::max_denominator`]. 'precision' bits is
    /// equal to [`BitStore::BITS`] - [`Model::max_denominator`] bits. If you
    /// need to set the precision manually, use [`Encoder::with_precision`].
    ///
    /// # Panics
    ///
    /// The calculation of the number of bits used for 'precision' is subject to
    /// the following constraints:
    ///
    /// - The total available bits is [`BitStore::BITS`]
    /// - The precision must use at least 2 more bits than that needed to
    ///   represent [`Model::max_denominator`]
    ///
    /// If these constraints cannot be satisfied this method will panic.
    pub fn new(model: M, bitwriter: W) -> Self {
        let frequency_bits = model.max_denominator().log2() + 1;
        let precision = M::B::BITS - frequency_bits;
        Self::with_precision(model, bitwriter, precision)
    }

    /// Construct a new [`Encoder`] with a custom precision.
    ///
    /// # Panics
    ///
    /// The calculation of the number of bits used for 'precision' is subject to
    /// the following constraints:
    ///
    /// - The total available bits is [`BitStore::BITS`]
    /// - The precision must use at least 2 more bits than that needed to
    ///   represent [`Model::max_denominator`]
    ///
    /// If these constraints cannot be satisfied this method will panic.
    pub fn with_precision(model: M, bitwriter: W, precision: u32) -> Self {
        let state = State::new(precision, bitwriter);
        Self::with_state(state, model)
    }

    /// Create an encoder from an existing [`State`].
    ///
    /// This is useful for manually chaining a shared buffer through multiple
    /// encoders.
    ///
    /// # Panics
    /// Panics if the model's maximum denominator is incompatible with the
    /// stream precision.
    pub fn with_state(state: State<M::B, W>, model: M) -> Self {
        assert_precision_sufficient::<M>(model.max_denominator(), state.state.precision);
        Self { model, state }
    }

    /// Encode a stream of symbols into the provided output.
    ///
    /// This method will encode all the symbols in the iterator, followed by EOF
    /// (`None`), and then call [`Encoder::flush`].
    ///
    /// # Errors
    ///
    /// This method can fail if the underlying [`BitWrite`] cannot be written
    /// to.
    pub fn encode_all(
        mut self,
        symbols: impl IntoIterator<Item = M::Symbol>,
    ) -> Result<(), Error<M::ValueError>> {
        for symbol in symbols {
            self.encode(Some(&symbol))?;
        }
        self.encode(None)?;
        self.flush()?;
        Ok(())
    }

    /// Encode a symbol into the provided output.
    ///
    /// # Panics
    /// Panics if the model returns a zero denominator or exceeds its declared
    /// maximum.
    ///
    /// When you finish encoding symbols, you must manually encode an EOF symbol
    /// by calling [`Encoder::encode`] with `None`.
    ///
    /// The internal buffer must be manually flushed using [`Encoder::flush`].
    ///
    /// # Errors
    ///
    /// This method can fail if the underlying [`BitWrite`] cannot be written
    /// to.
    pub fn encode(&mut self, symbol: Option<&M::Symbol>) -> Result<(), Error<M::ValueError>> {
        self.state.encode_symbol(&mut self.model, symbol)
    }

    /// Flush any pending bits from the buffer
    ///
    /// This method must be called when you finish writing symbols to a stream
    /// of bits. This is called automatically when you use
    /// [`Encoder::encode_all`].
    ///
    /// # Errors
    ///
    /// This method can fail if the underlying [`BitWrite`] cannot be written
    /// to.
    pub fn flush(self) -> io::Result<()> {
        self.state.flush()
    }

    /// Return the internal model and state of the encoder.
    pub fn into_inner(self) -> (M, State<M::B, W>) {
        (self.model, self.state)
    }

    /// Reuse the internal state of the Encoder with a new model.
    ///
    /// Allows for chaining multiple sequences of symbols into a single stream
    /// of bits
    ///
    /// # Panics
    /// Panics if the model's maximum denominator is incompatible with the
    /// stream precision.
    pub fn chain<X>(self, model: X) -> Encoder<X, W>
    where
        X: Model<B = M::B>,
    {
        Encoder::with_state(self.state, model)
    }
}

/// A model bound to a borrowed arithmetic stream.
///
/// Dropping the binding releases the stream. It performs no I/O and
/// does not process an end symbol. Pass `&mut model` to keep adaptive
/// state when switching to a different model and back.
#[derive(Debug)]
pub struct Bound<'a, M: Model, W: BitWrite> {
    state: &'a mut State<M::B, W>,
    model: M,
}

impl<B: BitStore, W: BitWrite> State<B, W> {
    /// Use a model for part of this stream, preserving the arithmetic interval.
    ///
    /// Both endpoints must switch models at the same symbol boundary.
    /// A model passed by value is dropped with the binding.
    ///
    /// # Panics
    /// Panics if the maximum denominator is incompatible with the stream
    /// precision.
    pub fn with_model<M: Model<B = B>>(&mut self, model: M) -> Bound<'_, M, W> {
        assert_precision_sufficient::<M>(model.max_denominator(), self.state.precision);
        Bound { state: self, model }
    }

    /// Encode a field with no end symbol.
    ///
    /// # Errors
    /// Returns an invalid field or write error.
    ///
    /// # Panics
    /// Panics if the model is incompatible with the stream precision.
    #[allow(
        clippy::needless_pass_by_value,
        reason = "match decode_one and support temporary models"
    )]
    pub fn encode_one<M: crate::one_shot::Model<B = B>>(
        &mut self,
        model: M,
        value: &M::Symbol,
    ) -> Result<(), Error<M::ValueError>> {
        let max = model.max_denominator();
        assert_precision_sufficient::<crate::one_shot::Wrapper<M>>(max, self.state.precision);
        let range = model.probability(value).map_err(Error::ValueError)?;
        self.scale(range, max)?;
        Ok(())
    }

    fn encode_symbol<M: Model<B = B>>(
        &mut self,
        model: &mut M,
        symbol: Option<&M::Symbol>,
    ) -> Result<(), Error<M::ValueError>> {
        let p = model.probability(symbol).map_err(Error::ValueError)?;
        let denominator = model.denominator();
        assert!(
            denominator > B::ZERO && denominator <= model.max_denominator(),
            "denominator must be positive and at most max_denominator"
        );

        self.scale(p, denominator)?;
        model.update(symbol);

        Ok(())
    }
}

impl<M: Model, W: BitWrite> Bound<'_, M, W> {
    /// Encode one symbol. Pass `None` for the model’s end symbol.
    ///
    /// # Errors
    /// Returns a model error for an invalid symbol or an I/O error on write
    /// failure. Discard the stream after an I/O error.
    ///
    /// # Panics
    /// Panics if the model violates its denominator or inverse lookup contract.
    pub fn encode(&mut self, symbol: Option<&M::Symbol>) -> Result<(), Error<M::ValueError>> {
        self.state.encode_symbol(&mut self.model, symbol)
    }

    /// Encode a sequence and its end symbol, leaving the stream open.
    ///
    /// Accepts owned or borrowed symbols. Use `&mut model` when binding
    /// to keep the model's final state.
    ///
    /// # Errors
    /// Returns the first model or I/O error. Earlier symbols remain encoded.
    /// Discard the stream after an I/O error.
    pub fn encode_sequence<I>(mut self, symbols: I) -> Result<(), Error<M::ValueError>>
    where
        I: IntoIterator,
        I::Item: std::borrow::Borrow<M::Symbol>,
    {
        use std::borrow::Borrow;
        for symbol in symbols {
            self.encode(Some(symbol.borrow()))?;
        }
        self.encode(None)
    }
}

/// An arithmetic encoder stream. Use [`Self::with_model`] to switch models.
#[derive(Debug)]
pub struct State<B, W>
where
    B: BitStore,
    W: BitWrite,
{
    #[allow(clippy::struct_field_names)]
    state: common::State<B>,
    pending: u32,
    output: W,
}

impl<B, W> State<B, W>
where
    B: BitStore,
    W: BitWrite,
{
    /// Manually construct a [`State`].
    ///
    /// Normally this would be done automatically using the [`Encoder::new`]
    /// method.
    ///
    /// # Panics
    /// Panics unless the precision is at least two and less than the register
    /// width.
    pub fn new(precision: u32, output: W) -> Self {
        let state = common::State::new(precision);
        let pending = 0;

        Self {
            state,
            pending,
            output,
        }
    }

    fn scale(&mut self, p: Range<B>, denominator: B) -> io::Result<()> {
        self.state.scale(p, denominator);
        self.normalise()
    }

    fn normalise(&mut self) -> io::Result<()> {
        while self.state.high < self.state.half() || self.state.low >= self.state.half() {
            if self.state.high < self.state.half() {
                self.emit(false)?;
                self.state.high = (self.state.high << 1) + B::ONE;
                self.state.low <<= 1;
            } else {
                self.emit(true)?;
                self.state.low = (self.state.low - self.state.half()) << 1;
                self.state.high = ((self.state.high - self.state.half()) << 1) + B::ONE;
            }
        }

        while self.state.low >= self.state.quarter()
            && self.state.high < (self.state.three_quarter())
        {
            self.pending += 1;
            self.state.low = (self.state.low - self.state.quarter()) << 1;
            self.state.high = ((self.state.high - self.state.quarter()) << 1) + B::ONE;
        }

        Ok(())
    }

    fn emit(&mut self, bit: bool) -> io::Result<()> {
        self.output.write_bit(bit)?;
        for _ in 0..self.pending {
            self.output.write_bit(!bit)?;
        }
        self.pending = 0;
        Ok(())
    }

    /// Flush the internal buffer and write all remaining bits to the output.
    /// This method MUST be called when you finish writing symbols to ensure
    /// they are fully written to the output.
    ///
    /// # Errors
    ///
    /// This method can fail if the output cannot be written to
    pub fn flush(mut self) -> io::Result<()> {
        self.pending += 1;
        if self.state.low <= self.state.quarter() {
            self.emit(false)?;
        } else {
            self.emit(true)?;
        }

        Ok(())
    }
}
