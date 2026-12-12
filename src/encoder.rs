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

    /// Encode the symbols and EOF, finish the stream and return the bit writer.
    ///
    /// Uses [`Self::finish`]. If you passed the writer by value, recover it
    /// here to align the last byte and retrieve the buffer. If you passed
    /// `&mut writer`, you can ignore the returned reference.
    ///
    /// ```
    /// # use arithmetic_coding::{Encoder, Error, Model};
    /// # use bitstream_io::{BigEndian, BitWrite, BitWriter};
    /// # fn compress<M: Model>(model: M, symbols: Vec<M::Symbol>) -> Result<Vec<u8>, Error<M::ValueError>> {
    /// let writer = BitWriter::endian(Vec::new(), BigEndian);
    /// let mut writer = Encoder::new(model, writer).encode_all(symbols)?;
    /// writer.byte_align()?;
    /// Ok(writer.into_writer())
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// Returns an error if the model rejects a symbol or EOF, or a write fails.
    pub fn encode_all(
        mut self,
        symbols: impl IntoIterator<Item = M::Symbol>,
    ) -> Result<W, Error<M::ValueError>> {
        for symbol in symbols {
            self.encode(Some(&symbol))?;
        }
        self.encode(None)?;
        Ok(self.finish()?)
    }

    /// Encode a symbol into the provided output.
    ///
    /// When you finish encoding symbols, you must manually encode an EOF symbol
    /// by calling [`Encoder::encode`] with `None`.
    ///
    /// Finish the last model with [`Self::finish`] or
    /// [`Self::finish_with_implicit_zeros`].
    ///
    /// # Errors
    ///
    /// Returns an error if the model rejects the symbol, a write fails,
    /// or more than `u32::MAX` bits would be pending at once. Discard
    /// the stream after an I/O error, including a counter overflow.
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

    /// Finish encoding and return the bit writer.
    ///
    /// Use this by default. For example, you can append a checksum without
    /// changing how the message decodes. Keep track of where the checksum
    /// starts, because the decoder may read past the last bit of the message.
    ///
    /// If the bits already written uniquely identify the message, this
    /// writes nothing. Otherwise it writes the bits needed to distinguish
    /// the message regardless of what follows.
    ///
    /// [`Self::encode_all`] handles EOF and calls this method for you. When
    /// encoding manually, call `encode(None)` first. Call `byte_align()` on
    /// the returned writer if the next field must start on a byte boundary.
    ///
    /// # Errors
    ///
    /// Returns any error from the bit writer.
    pub fn finish(self) -> io::Result<W> {
        self.state.finish()
    }

    /// Finish encoding with at most one extra bit and return the bit writer.
    ///
    /// This saves space by omitting zeros that the [`Decoder`](crate::Decoder)
    /// supplies when it reaches the end of its input. Use it only when you
    /// can give the decoder exactly the bytes of this message.
    ///
    /// For example, if the first three bytes of a packet hold the message
    /// and the fourth holds a checksum, pass `&packet[..3]` to the bit
    /// reader. Passing the entire packet lets the decoder use checksum bits
    /// in place of the omitted zeros. That can silently change the result.
    ///
    /// Encode EOF with `encode(None)` first. Call `byte_align()` on the
    /// returned writer to fill any unused bits in the last byte with zeros.
    /// If you cannot guarantee those zeros, use [`Self::finish`].
    ///
    /// # Errors
    ///
    /// Returns any error from the bit writer.
    pub fn finish_with_implicit_zeros(self) -> io::Result<W> {
        self.state.finish_with_implicit_zeros()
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
            self.pending = self
                .pending
                .checked_add(1)
                .ok_or_else(|| io::Error::other("too many deferred arithmetic bits"))?;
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

    /// Finish the stream as described in [`Encoder::finish`].
    ///
    /// # Errors
    ///
    /// Returns any error from the bit writer.
    pub fn finish(mut self) -> io::Result<W> {
        // The normalised interval straddles half. Choose a complete binary
        // prefix inside it so any following bits give the same symbols.
        match (
            self.state.contains_lower_half(),
            self.state.contains_upper_half(),
        ) {
            (true, true) if self.pending == 0 => {}
            // Even a full interval needs a leading bit to resolve pending bits.
            (true, _) => self.emit(false)?,
            (false, true) => self.emit(true)?,
            // Otherwise normalisation guarantees that 01 or 10 fits.
            (false, false) => {
                let bit = self.state.low > self.state.quarter();
                self.emit(bit)?;
                self.output.write_bit(!bit)?;
            }
        }
        Ok(self.output)
    }

    /// Finish the stream as described in
    /// [`Encoder::finish_with_implicit_zeros`].
    ///
    /// # Errors
    ///
    /// Returns any error from the bit writer.
    pub fn finish_with_implicit_zeros(mut self) -> io::Result<W> {
        // With no deferred bits, implicit zeros alone select zero if it
        // lies in the interval. Otherwise 0.1000… selects the midpoint.
        // Every middle-half rescaling fixes that point, so the deferred
        // complements of the leading one can all be implicit zeros.
        if self.pending != 0 || self.state.low != B::ZERO {
            self.output.write_bit(true)?;
        }
        Ok(self.output)
    }
}

#[cfg(test)]
mod tests {
    use bitstream_io::{BigEndian, BitWrite, BitWriter};

    use super::State;

    #[test]
    fn deferred_counter_cannot_wrap() {
        let mut state = State::<u32, _>::new(6, BitWriter::endian(Vec::new(), BigEndian));
        state.pending = u32::MAX - 1;
        // The middle half rescales to full width and defers exactly one bit.
        state.scale(1..3, 4).unwrap();
        assert_eq!(state.pending, u32::MAX);
        let err = state.scale(1..3, 4).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::Other);
        assert_eq!(state.pending, u32::MAX);
    }

    // Mark the end before byte alignment so we can measure even empty codes.
    fn suffix(mut writer: BitWriter<Vec<u8>, BigEndian>) -> (u32, u32) {
        writer.write_bit(true).unwrap();
        writer.byte_align().unwrap();
        let bytes = writer.into_writer();
        assert_eq!(bytes.len(), 1);
        let marked = u32::from(bytes[0]);
        let padding = marked.trailing_zeros();
        (marked >> (padding + 1), 7 - padding)
    }

    #[test]
    fn shortest_safe_suffix_for_every_normalised_six_bit_interval() {
        for low in 0..32 {
            for high in 32..64 {
                if low >= 16 && high < 48 {
                    continue; // Normalisation would rescale the middle half.
                }
                for pending in 0..=5 {
                    let state = || {
                        let mut s = State::new(6, BitWriter::endian(Vec::new(), BigEndian));
                        s.state.low = low;
                        s.state.high = high;
                        s.pending = pending;
                        s
                    };

                    // Undo each deferred middle-half rescaling. On a grid
                    // twice as fine the same interval shifts right by a
                    // quarter of the new grid. Keep the upper end exclusive.
                    let grid = 64_u32 << pending;
                    let offset = (grid - 64) / 2;
                    let valid = low + offset..high + 1 + offset;

                    let (prefix, len) = suffix(state().finish().unwrap());
                    let width = grid >> len;
                    assert!(valid.start <= prefix * width);
                    assert!((prefix + 1) * width <= valid.end);
                    // A shorter prefix would contain an aligned block of
                    // twice the width. Even the first such block starts too
                    // late to fit.
                    if len > 0 {
                        let larger = 2 * width;
                        assert!(valid.start.next_multiple_of(larger) + larger > valid.end);
                    }

                    let (prefix, len) = suffix(state().finish_with_implicit_zeros().unwrap());
                    assert!(valid.contains(&(prefix * (grid >> len))));
                    assert_eq!(len, u32::from(!valid.contains(&0)));
                }
            }
        }
    }
}
