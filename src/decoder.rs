//! The [`Decoder`] half of the arithmetic coding library.

use std::{io, ops::Range};

use bitstream_io::BitRead;

use crate::{
    BitStore, Model,
    common::{self, assert_precision_sufficient},
};

// this algorithm is derived from this article - https://marknelson.us/posts/2014/10/19/data-compression-with-arithmetic-coding.html

/// An arithmetic decoder
///
/// An arithmetic decoder converts a stream of bytes into a stream of some
/// output symbol, using a predictive [`Model`].
#[derive(Debug)]
pub struct Decoder<M, R>
where
    M: Model,
    R: BitRead,
{
    model: M,
    state: State<M::B, R>,
}

trait BitReadExt {
    fn next_bit(&mut self) -> io::Result<Option<bool>>;
}

impl<R: BitRead> BitReadExt for R {
    fn next_bit(&mut self) -> io::Result<Option<bool>> {
        match self.read_bit() {
            Ok(bit) => Ok(Some(bit)),
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(None),
            Err(e) => Err(e),
        }
    }
}

impl<M, R> Decoder<M, R>
where
    M: Model,
    R: BitRead,
{
    /// Construct a new [`Decoder`]
    ///
    /// The 'precision' of the encoder is maximised, based on the number of bits
    /// needed to represent the [`Model::max_denominator`]. 'precision' bits is
    /// equal to [`BitStore::BITS`] - [`Model::max_denominator`] bits.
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
    pub fn new(model: M, input: R) -> Self {
        let frequency_bits = model.max_denominator().log2() + 1;
        let precision = M::B::BITS - frequency_bits;

        Self::with_precision(model, input, precision)
    }

    /// Construct a new [`Decoder`] with a custom precision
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
    pub fn with_precision(model: M, input: R, precision: u32) -> Self {
        let state = State::new(precision, input);
        Self::with_state(state, model)
    }

    /// Create a decoder from an existing [`State`] and [`Model`].
    ///
    /// This is useful for manually chaining a shared buffer through multiple
    /// decoders.
    ///
    /// # Panics
    /// Panics if the model's maximum denominator is incompatible with the
    /// stream precision.
    pub fn with_state(state: State<M::B, R>, model: M) -> Self {
        assert_precision_sufficient::<M>(model.max_denominator(), state.state.precision);

        Self { model, state }
    }

    /// Return an iterator over the decoded symbols.
    ///
    /// The iterator will continue returning symbols until EOF is reached
    pub const fn decode_all(&'_ mut self) -> DecodeIter<'_, M, R> {
        DecodeIter { decoder: self }
    }

    /// Read the next symbol from the stream of bits
    ///
    /// This method will return `Ok(None)` when EOF is reached.
    ///
    /// # Errors
    ///
    /// This method can fail if the underlying [`BitRead`] cannot be read from.
    ///
    /// # Panics
    /// Panics if the model violates its denominator or inverse lookup contract.
    pub fn decode(&mut self) -> io::Result<Option<M::Symbol>> {
        self.state.decode_symbol(&mut self.model)
    }

    /// Reuse the internal state of the Decoder with a new model.
    ///
    /// Allows for chaining multiple sequences of symbols from a single stream
    /// of bits
    ///
    /// # Panics
    /// Panics if the model's maximum denominator is incompatible with the
    /// stream precision.
    pub fn chain<X>(self, model: X) -> Decoder<X, R>
    where
        X: Model<B = M::B>,
    {
        Decoder::with_state(self.state, model)
    }

    /// Return the internal model and state of the decoder.
    pub fn into_inner(self) -> (M, State<M::B, R>) {
        (self.model, self.state)
    }
}

/// The iterator returned by the [`Decoder::decode_all`] method
#[allow(missing_debug_implementations)]
pub struct DecodeIter<'a, M, R>
where
    M: Model,
    R: BitRead,
{
    decoder: &'a mut Decoder<M, R>,
}

impl<M, R> Iterator for DecodeIter<'_, M, R>
where
    M: Model,
    R: BitRead,
{
    type Item = io::Result<M::Symbol>;

    fn next(&mut self) -> Option<Self::Item> {
        self.decoder.decode().transpose()
    }
}

/// A model bound to a borrowed arithmetic stream.
///
/// Dropping the binding releases the stream. It performs no I/O and
/// does not process an end symbol. Pass `&mut model` to keep adaptive
/// state when switching to a different model and back.
#[derive(Debug)]
pub struct Bound<'a, M: Model, R: BitRead> {
    state: &'a mut State<M::B, R>,
    model: M,
}

impl<B: BitStore, R: BitRead> State<B, R> {
    /// Use a model for part of this stream, preserving the arithmetic interval.
    ///
    /// Both endpoints must switch models at the same symbol boundary.
    /// A model passed by value is dropped with the binding.
    ///
    /// # Panics
    /// Panics if the maximum denominator is incompatible with the stream
    /// precision.
    pub fn with_model<M: Model<B = B>>(&mut self, model: M) -> Bound<'_, M, R> {
        assert_precision_sufficient::<M>(model.max_denominator(), self.state.precision);
        Bound { state: self, model }
    }

    /// Decode a field with no end symbol.
    ///
    /// # Errors
    /// Returns an input error or an unexpected end symbol.
    ///
    /// # Panics
    /// Panics if the model is incompatible with the stream precision.
    pub fn decode_one<M: crate::one_shot::Model<B = B>>(
        &mut self,
        model: M,
    ) -> io::Result<M::Symbol> {
        self.with_model(crate::one_shot::Wrapper::new(model))
            .decode()?
            .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidData))
    }

    fn decode_symbol<M: Model<B = B>>(&mut self, model: &mut M) -> io::Result<Option<M::Symbol>> {
        self.initialise()?;

        let denominator = model.denominator();
        assert!(
            denominator > B::ZERO && denominator <= model.max_denominator(),
            "denominator must be positive and at most max_denominator"
        );
        let value = self.value(denominator);
        let symbol = model.symbol(value);

        let p = model
            .probability(symbol.as_ref())
            .expect("this should not be able to fail. Check the implementation of the model.");

        self.scale(p, denominator)?;
        model.update(symbol.as_ref());

        Ok(symbol)
    }
}

impl<M: Model, R: BitRead> Bound<'_, M, R> {
    /// Decode one symbol. Returns `None` at the model’s end symbol.
    ///
    /// # Errors
    /// Returns an I/O error on read failure.
    /// Discard the stream after an I/O error.
    ///
    /// # Panics
    /// Panics if the model violates its denominator or inverse lookup contract.
    pub fn decode(&mut self) -> io::Result<Option<M::Symbol>> {
        self.state.decode_symbol(&mut self.model)
    }

    /// Yield symbols until the model's end symbol or the first I/O error.
    ///
    /// The iterator owns the binding. Dropping it early leaves the stream at
    /// the next symbol. It does not skip the rest of the sequence. Discard
    /// the stream after an I/O error. For untrusted input, enforce a symbol
    /// limit because the decoder reads zeros after the input ends.
    pub fn decode_sequence(
        mut self,
    ) -> impl std::iter::FusedIterator<Item = io::Result<M::Symbol>> {
        let mut failed = false;
        std::iter::from_fn(move || {
            if failed {
                return None;
            }
            let item = self.decode().transpose()?;
            failed = item.is_err();
            Some(item)
        })
        .fuse()
    }
}

/// An arithmetic decoder stream. Use [`Self::with_model`] to switch models.
#[derive(Debug)]
pub struct State<B, R>
where
    B: BitStore,
    R: BitRead,
{
    #[allow(clippy::struct_field_names)]
    state: common::State<B>,
    input: R,
    x: B,
    uninitialised: bool,
}

impl<B, R> State<B, R>
where
    B: BitStore,
    R: BitRead,
{
    /// Create a new [`State`] from an input stream of bits with a given
    /// precision.
    ///
    /// # Panics
    /// Panics unless the precision is at least two and less than the register
    /// width.
    pub fn new(precision: u32, input: R) -> Self {
        let state = common::State::new(precision);
        let x = B::ZERO;

        Self {
            state,
            input,
            x,
            uninitialised: true,
        }
    }

    fn normalise(&mut self) -> io::Result<()> {
        while self.state.high < self.state.half() || self.state.low >= self.state.half() {
            if self.state.high < self.state.half() {
                self.state.high = (self.state.high << 1) + B::ONE;
                self.state.low <<= 1;
                self.x <<= 1;
            } else {
                // self.low >= self.half()
                self.state.low = (self.state.low - self.state.half()) << 1;
                self.state.high = ((self.state.high - self.state.half()) << 1) + B::ONE;
                self.x = (self.x - self.state.half()) << 1;
            }

            if self.input.next_bit()? == Some(true) {
                self.x += B::ONE;
            }
        }

        while self.state.low >= self.state.quarter()
            && self.state.high < (self.state.three_quarter())
        {
            self.state.low = (self.state.low - self.state.quarter()) << 1;
            self.state.high = ((self.state.high - self.state.quarter()) << 1) + B::ONE;
            self.x = (self.x - self.state.quarter()) << 1;

            if self.input.next_bit()? == Some(true) {
                self.x += B::ONE;
            }
        }

        Ok(())
    }

    fn scale(&mut self, p: Range<B>, denominator: B) -> io::Result<()> {
        self.state.scale(p, denominator);
        self.normalise()
    }

    fn value(&self, denominator: B) -> B {
        let range = self.state.high - self.state.low + B::ONE;
        ((self.x - self.state.low + B::ONE) * denominator - B::ONE) / range
    }

    fn fill(&mut self) -> io::Result<()> {
        for _ in 0..self.state.precision {
            self.x <<= 1;
            if self.input.next_bit()? == Some(true) {
                self.x += B::ONE;
            }
        }
        Ok(())
    }

    fn initialise(&mut self) -> io::Result<()> {
        if self.uninitialised {
            self.fill()?;
            self.uninitialised = false;
        }
        Ok(())
    }
}
