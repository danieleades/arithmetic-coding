//! Turn symbols into bits.
//!
//! Use [`Encoder`] to code one sequence with one model. Use [`Stream`] to
//! code several sequences or fields, each with its own model.

use std::{io, ops::Range};

use bitstream_io::BitWrite;

use crate::{BitStore, Error, Fixed, Model, Precision, common};

// this algorithm is derived from this article - https://marknelson.us/posts/2014/10/19/data-compression-with-arithmetic-coding.html

/// Encodes symbols with one [`Model`] and writes the bits to a [`BitWrite`].
///
/// See the [round trip](crate#finishing-a-stream) for an example.
#[derive(Debug)]
pub struct Encoder<M, W, P: Precision<Register = M::B> = M>
where
    M: Model,
    W: BitWrite,
{
    model: M,
    state: Stream<P, W>,
}

impl<M, W> Encoder<M, W>
where
    M: Model,
    W: BitWrite,
{
    /// Create an encoder with the highest precision the model allows.
    pub fn new(model: M, writer: W) -> Self {
        Self::with_stream(model, Stream::new(writer))
    }

    /// Use exactly `N` bits of precision. Both sides must choose the same
    /// value. An incompatible precision fails to compile.
    pub fn with_precision<const N: u32>(model: M, writer: W) -> Encoder<M, W, Fixed<M::B, N>> {
        Encoder::with_stream(model, Stream::new(writer))
    }
}

impl<M: Model, W: BitWrite, P: Precision<Register = M::B>> Encoder<M, W, P> {
    /// Create an encoder that continues an existing [`Stream`].
    ///
    /// This reverses [`Self::into_inner`]. To switch models temporarily,
    /// [`Stream::with_model`] is simpler.
    pub const fn with_stream(model: M, stream: Stream<P, W>) -> Self {
        common::State::<P>::check_model::<M>();
        Self {
            model,
            state: stream,
        }
    }

    /// Encode owned or borrowed symbols and EOF, leaving the stream open.
    ///
    /// Then call [`Self::finish`] or [`Self::finish_with_implicit_zeros`].
    ///
    /// # Errors
    /// Returns the first model or I/O error. Earlier symbols remain encoded.
    /// Discard the encoder after an I/O error.
    pub fn encode_sequence<I>(&mut self, symbols: I) -> Result<(), Error<M::Error>>
    where
        I: IntoIterator,
        I::Item: std::borrow::Borrow<M::Symbol>,
    {
        Bound {
            state: &mut self.state,
            model: &mut self.model,
        }
        .encode_sequence(symbols)
    }

    /// Encode one symbol. Pass `None` for EOF.
    ///
    /// After the last symbol, encode EOF and then call [`Self::finish`] or
    /// [`Self::finish_with_implicit_zeros`].
    ///
    /// # Errors
    ///
    /// Returns an error if the model rejects the symbol or a write fails.
    /// Discard the encoder after an I/O error.
    ///
    /// # Panics
    /// Panics if the model breaks the [contract](Model#contract).
    pub fn encode(&mut self, symbol: Option<&M::Symbol>) -> Result<(), Error<M::Error>> {
        self.state.encode_symbol(&mut self.model, symbol)
    }

    /// Finish encoding and return the bit writer.
    ///
    /// Use this by default. It writes the fewest bits that identify the
    /// message whatever follows, so you can append other data, such as a
    /// checksum. The decoder may
    /// [read past the message](crate::Decoder#reading-past-the-end), so
    /// record where the appended data starts.
    ///
    /// Encode EOF with [`Self::encode_sequence`] or `encode(None)` first.
    /// Call `byte_align()` on the returned writer if the next field
    /// must start on a byte boundary.
    ///
    /// # Errors
    ///
    /// Returns any error from the bit writer.
    pub fn finish(self) -> io::Result<W> {
        self.state.finish()
    }

    /// Finish encoding with at most one extra bit and return the bit writer.
    ///
    /// This omits trailing zeros, which the decoder
    /// [supplies](crate::Decoder#reading-past-the-end) at the end of its
    /// input. Use it only when you can give the decoder exactly the bytes of
    /// this message, for example because the format records their length.
    ///
    /// Encode EOF with [`Self::encode_sequence`] or `encode(None)` first.
    /// Call `byte_align()` on the returned writer to fill any unused bits in
    /// the last byte with zeros.
    /// If you cannot guarantee those zeros, use [`Self::finish`].
    ///
    /// # Errors
    ///
    /// Returns any error from the bit writer.
    pub fn finish_with_implicit_zeros(self) -> io::Result<W> {
        self.state.finish_with_implicit_zeros()
    }

    /// Return the model and the stream.
    ///
    /// [`Self::with_stream`] reverses this.
    pub fn into_inner(self) -> (M, Stream<P, W>) {
        (self.model, self.state)
    }
}

/// A model bound to a borrowed [`Stream`], created by [`Stream::with_model`].
///
/// Dropping it releases the stream. That performs no I/O and encodes no EOF.
#[derive(Debug)]
pub struct Bound<'a, M: Model, W: BitWrite, P: Precision<Register = M::B>> {
    state: &'a mut Stream<P, W>,
    model: M,
}

impl<M: Model, W: BitWrite, P: Precision<Register = M::B>> Bound<'_, M, W, P> {
    /// Encode one symbol. Pass `None` for EOF.
    ///
    /// # Errors
    /// Returns an error if the model rejects the symbol or a write fails.
    /// Discard the stream after an I/O error.
    ///
    /// # Panics
    /// Panics if the model breaks the [contract](Model#contract).
    pub fn encode(&mut self, symbol: Option<&M::Symbol>) -> Result<(), Error<M::Error>> {
        self.state.encode_symbol(&mut self.model, symbol)
    }

    /// Encode owned or borrowed symbols and EOF, leaving the stream open.
    ///
    /// # Errors
    /// Returns the first model or I/O error. Earlier symbols remain encoded.
    /// Discard the stream after an I/O error.
    pub fn encode_sequence<I>(mut self, symbols: I) -> Result<(), Error<M::Error>>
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

/// An encoder that is not tied to one model.
///
/// Use [`Self::with_model`] for each sequence, or [`Self::encode_one`] for
/// each one-shot symbol, then [`Self::finish`].
/// See [several models in one stream](crate#several-models-in-one-stream).
#[derive(Debug)]
pub struct Stream<P, W>
where
    P: Precision,
    W: BitWrite,
{
    state: common::State<P>,
    pending: u32,
    writer: W,
}

impl<B, W, P: Precision<Register = B>> Stream<P, W>
where
    B: BitStore,
    W: BitWrite,
{
    /// Start a stream. Use the same [precision](Precision) on both sides.
    pub fn new(writer: W) -> Self {
        Self {
            state: common::State::new(),
            writer,
            pending: 0,
        }
    }

    /// Use `model` for the next symbols in the stream.
    ///
    /// The decoder must switch models at the same symbol. A model passed by
    /// value is dropped with the [`Bound`]. Pass `&mut model` instead to keep
    /// an adaptive model's state for later sequences.
    /// The model must fit the stream precision at compile time.
    pub const fn with_model<M: Model<B = B>>(&mut self, model: M) -> Bound<'_, M, W, P> {
        common::State::<P>::check_model::<M>();
        Bound { state: self, model }
    }

    /// Encode one symbol with a [one-shot model](crate::one_shot::Model), with
    /// no EOF. Pass `&model` to reuse the model for later fields.
    ///
    /// A binary field requires at least four bits of precision.
    ///
    /// ```compile_fail,E0080
    /// use arithmetic_coding::{Fixed, encoder, one_shot};
    /// use arithmetic_coding::bitstream_io::{BigEndian, BitWriter};
    /// # struct Bit;
    /// # impl one_shot::Model for Bit {
    /// #     type B = u32;
    /// #     type Error = std::io::Error;
    /// #     type Symbol = bool;
    /// #     const MAX_DENOMINATOR: u64 = 2;
    /// #     fn probability(&self, bit: &bool) -> std::io::Result<std::ops::Range<u32>> {
    /// #         Ok(if *bit { 1..2 } else { 0..1 })
    /// #     }
    /// #     fn symbol(&self, value: u32) -> bool { value == 1 }
    /// # }
    /// let writer = BitWriter::endian(Vec::new(), BigEndian);
    /// let mut stream = encoder::Stream::<Fixed<u32, 3>, _>::new(writer);
    /// stream.encode_one(Bit, &true).unwrap();
    /// ```
    ///
    /// # Errors
    /// Returns an error if the model rejects `symbol` or a write fails.
    ///
    /// # Panics
    /// Panics if the model breaks the [contract](Model#contract).
    #[allow(
        clippy::needless_pass_by_value,
        reason = "match decode_one and support temporary models"
    )]
    pub fn encode_one<M: crate::one_shot::Model<B = B>>(
        &mut self,
        model: M,
        symbol: &M::Symbol,
    ) -> Result<(), Error<M::Error>> {
        common::State::<P>::check_model::<crate::one_shot::Wrapper<M>>();
        let max = B::from_count(M::MAX_DENOMINATOR);
        let range = model.probability(symbol).map_err(Error::Model)?;
        self.scale(range, max)?;
        Ok(())
    }

    fn encode_symbol<M: Model<B = B>>(
        &mut self,
        model: &mut M,
        symbol: Option<&M::Symbol>,
    ) -> Result<(), Error<M::Error>> {
        let p = model.probability(symbol).map_err(Error::Model)?;
        let denominator = common::denominator(model);

        self.scale(p, denominator)?;
        model.update(symbol);

        Ok(())
    }

    fn scale(&mut self, p: Range<B>, denominator: B) -> io::Result<()> {
        self.state.scale(p, denominator);
        self.normalise()
    }

    fn normalise(&mut self) -> io::Result<()> {
        let half = common::State::<P>::half();
        let quarter = common::State::<P>::quarter();
        while self.state.high < half || self.state.low >= half {
            if self.state.high < half {
                self.emit(false)?;
                self.state.high = (self.state.high << 1) + B::ONE;
                self.state.low <<= 1;
            } else {
                self.emit(true)?;
                self.state.low = (self.state.low - half) << 1;
                self.state.high = ((self.state.high - half) << 1) + B::ONE;
            }
        }

        while self.state.low >= quarter && self.state.high < half + quarter {
            self.pending = self
                .pending
                .checked_add(1)
                .ok_or_else(|| io::Error::other("too many deferred arithmetic bits"))?;
            self.state.low = (self.state.low - quarter) << 1;
            self.state.high = ((self.state.high - quarter) << 1) + B::ONE;
        }

        Ok(())
    }

    fn emit(&mut self, bit: bool) -> io::Result<()> {
        self.writer.write_bit(bit)?;
        for _ in 0..self.pending {
            self.writer.write_bit(!bit)?;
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
                let bit = self.state.low > common::State::<P>::quarter();
                self.emit(bit)?;
                self.writer.write_bit(!bit)?;
            }
        }
        Ok(self.writer)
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
            self.writer.write_bit(true)?;
        }
        Ok(self.writer)
    }
}

#[cfg(test)]
mod tests {
    use bitstream_io::{BigEndian, BitWrite, BitWriter};

    use super::Stream;

    #[test]
    fn deferred_counter_cannot_wrap() {
        let mut state =
            Stream::<crate::Fixed<u32, 6>, _>::new(BitWriter::endian(Vec::new(), BigEndian));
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
                        let mut s = Stream::<crate::Fixed<u32, 6>, _>::new(BitWriter::endian(
                            Vec::new(),
                            BigEndian,
                        ));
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
