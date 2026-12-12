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
/// An arithmetic encoder converts a stream of symbols into a stream of bits,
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
    /// needed to represent the [`Model::denominator`]. 'precision' bits is
    /// equal to [`BitStore::BITS`] - [`Model::denominator`] bits. If you need
    /// to set the precision manually, use [`Encoder::with_precision`].
    ///
    /// # Panics
    ///
    /// The calculation of the number of bits used for 'precision' is subject to
    /// the following constraints:
    ///
    /// - The total available bits is [`BitStore::BITS`]
    /// - The precision must use at least 2 more bits than that needed to
    ///   represent [`Model::denominator`]
    ///
    /// If these constraints cannot be satisfied this method will panic in debug
    /// builds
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
    ///   represent [`Model::denominator`]
    ///
    /// If these constraints cannot be satisfied this method will panic in debug
    /// builds
    pub fn with_precision(model: M, bitwriter: W, precision: u32) -> Self {
        let state = State::new(precision, bitwriter);
        Self::with_state(state, model)
    }

    /// Create an encoder from an existing [`State`].
    ///
    /// This is useful for manually chaining a shared buffer through multiple
    /// encoders.
    pub fn with_state(state: State<M::B, W>, model: M) -> Self {
        #[cfg(debug_assertions)]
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
    /// When you finish encoding symbols, you must manually encode an EOF symbol
    /// by calling [`Encoder::encode`] with `None`.
    ///
    /// Finish the last model with [`Self::flush`] or
    /// [`Self::flush_zero_padded`].
    ///
    /// # Errors
    ///
    /// This method can fail if the underlying [`BitWrite`] cannot be written
    /// to.
    pub fn encode(&mut self, symbol: Option<&M::Symbol>) -> Result<(), Error<M::ValueError>> {
        let p = self.model.probability(symbol).map_err(Error::ValueError)?;
        let denominator = self.model.denominator();
        debug_assert!(
            denominator <= self.model.max_denominator(),
            "denominator is greater than maximum!"
        );

        self.state.scale(p, denominator)?;
        self.model.update(symbol);

        Ok(())
    }

    /// Finish the arithmetic stream so that any subsequent bits are safe.
    ///
    /// Writes pending bits plus zero, one or two termination bits. This may
    /// write nothing, even for a nonempty message. The decoder can read ahead,
    /// so frame streams separately or use [`Self::chain`] to share a stream.
    ///
    /// [`Self::encode_all`] calls this after encoding EOF. When encoding
    /// manually, encode EOF first. Neither finaliser aligns the output to a
    /// byte boundary or flushes the underlying writer.
    ///
    /// # Errors
    ///
    /// Returns any error from the bit writer.
    pub fn flush(self) -> io::Result<()> {
        self.state.flush()
    }

    /// Finish an isolated stream using at most one more bit.
    ///
    /// The decoder must see only zeros after this stream. Give it a reader
    /// limited to the encoded payload, with zero padding to the next byte.
    /// [`Decoder`](crate::Decoder) supplies zeros beyond the end of that reader.
    /// Unrelated trailing data can silently change the decoded symbols.
    ///
    /// Like [`Self::flush`], this consumes the encoder without encoding EOF
    /// or aligning the output. Even a long message can have a short encoding
    /// when many pending bits are implicit.
    ///
    /// # Errors
    ///
    /// Returns any error from the bit writer.
    pub fn flush_zero_padded(self) -> io::Result<()> {
        self.state.flush_zero_padded()
    }

    /// Return the internal model and state of the encoder.
    pub fn into_inner(self) -> (M, State<M::B, W>) {
        (self.model, self.state)
    }

    /// Reuse the internal state of the Encoder with a new model.
    ///
    /// Allows for chaining multiple sequences of symbols into a single stream
    /// of bits
    pub fn chain<X>(self, model: X) -> Encoder<X, W>
    where
        X: Model<B = M::B>,
    {
        Encoder::with_state(self.state, model)
    }
}

/// A convenience struct which stores the internal state of an [`Encoder`].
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

    /// Finish the stream as described in [`Encoder::flush`].
    ///
    /// # Errors
    ///
    /// Returns any error from the bit writer.
    pub fn flush(mut self) -> io::Result<()> {
        // The normalised interval straddles half. Choose a complete binary
        // prefix inside it so any following bits give the same symbols.
        let includes_zero = self.state.low == B::ZERO;
        let includes_max = self.state.high == (B::ONE << self.state.precision) - B::ONE;
        match (includes_zero, includes_max) {
            (true, true) if self.pending == 0 => Ok(()),
            // A whole half fits. Even a full interval needs a leading bit
            // when there are deferred complements to resolve.
            (true, _) => self.emit(false),
            (false, true) => self.emit(true),
            // Otherwise normalisation guarantees that 01 or 10 fits.
            (false, false) => {
                let bit = self.state.low > self.state.quarter();
                self.emit(bit)?;
                self.output.write_bit(!bit)
            }
        }
    }

    /// Finish the stream as described in [`Encoder::flush_zero_padded`].
    ///
    /// # Errors
    ///
    /// Returns any error from the bit writer.
    pub fn flush_zero_padded(mut self) -> io::Result<()> {
        if self.pending == 0 && self.state.low == B::ZERO {
            return Ok(());
        }
        // 0.1000… is the midpoint, which every normalised interval contains.
        // Each pending middle-half rescaling fixes that point, so all the
        // deferred complements of the leading one can be implicit zeros.
        self.output.write_bit(true)
    }
}
