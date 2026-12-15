//! Turn symbols into bits.
//!
//! Use [`Encoder`] to code one sequence with one model. Use [`Stream`] to
//! code several sequences or fields, each with its own model.

use std::{io, ops::Range};

use bitstream_io::BitWrite;

use crate::{BitStore, ConfigError, Error, Model, common};

// this algorithm is derived from this article - https://marknelson.us/posts/2014/10/19/data-compression-with-arithmetic-coding.html

/// Encodes symbols with one [`Model`] and writes the bits to a [`BitWrite`].
///
/// See the [round trip](crate#finishing-a-stream) for an example.
#[derive(Debug)]
pub struct Encoder<M, W>
where
    M: Model,
    W: BitWrite,
{
    model: M,
    state: Stream<M::B, W>,
}

impl<M, W> Encoder<M, W>
where
    M: Model,
    W: BitWrite,
{
    /// Create an encoder with the highest precision the model allows.
    ///
    /// # Errors
    /// Returns an error if the model's maximum denominator is zero or too
    /// large for [`Model::B`].
    pub fn new(model: M, writer: W) -> Result<Self, ConfigError> {
        let precision = common::default_precision(model.max_denominator())?;
        Self::with_precision(model, writer, precision)
    }

    /// Create an encoder with the given [precision](crate::default_precision).
    ///
    /// The decoder must use the same precision.
    ///
    /// # Errors
    /// Returns an error if the precision or model does not fit [`Model::B`].
    pub fn with_precision(model: M, writer: W, precision: u32) -> Result<Self, ConfigError> {
        let stream = Stream::new(writer, precision)?;
        Self::with_stream(model, stream)
    }

    /// Create an encoder that continues an existing [`Stream`].
    ///
    /// This reverses [`Self::into_inner`]. To switch models temporarily,
    /// [`Stream::with_model`] is simpler.
    ///
    /// # Errors
    /// Returns an error if the model does not fit the stream's precision.
    pub fn with_stream(model: M, stream: Stream<M::B, W>) -> Result<Self, ConfigError> {
        stream.state.check_model(model.max_denominator())?;
        Ok(Self {
            model,
            state: stream,
        })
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
    pub fn into_inner(self) -> (M, Stream<M::B, W>) {
        (self.model, self.state)
    }
}

/// A model bound to a borrowed [`Stream`], created by [`Stream::with_model`].
///
/// Dropping it releases the stream. That performs no I/O and encodes no EOF.
#[derive(Debug)]
pub struct Bound<'a, M: Model, W: BitWrite> {
    state: &'a mut Stream<M::B, W>,
    model: M,
}

impl<M: Model, W: BitWrite> Bound<'_, M, W> {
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
pub struct Stream<B, W>
where
    B: BitStore,
    W: BitWrite,
{
    state: common::State<B>,
    pending: u32,
    writer: W,
}

impl<B, W> Stream<B, W>
where
    B: BitStore,
    W: BitWrite,
{
    /// Create a stream with the given [precision](crate::default_precision).
    ///
    /// The decoder must use the same precision, and every model must fit it.
    ///
    /// # Errors
    /// Returns an error unless the precision is at least 2 and less than
    /// `B::BITS`.
    pub fn new(writer: W, precision: u32) -> Result<Self, ConfigError> {
        let state = common::State::new(precision)?;
        let pending = 0;

        Ok(Self {
            state,
            pending,
            writer,
        })
    }

    /// Use `model` for the next symbols in the stream.
    ///
    /// The decoder must switch models at the same symbol. A model passed by
    /// value is dropped with the [`Bound`]. Pass `&mut model` instead to keep
    /// an adaptive model's state for later sequences.
    ///
    /// # Errors
    /// Returns an error if the model does not fit the stream's precision. The
    /// stream remains usable.
    pub fn with_model<M: Model<B = B>>(
        &mut self,
        model: M,
    ) -> Result<Bound<'_, M, W>, ConfigError> {
        self.state.check_model(model.max_denominator())?;
        Ok(Bound { state: self, model })
    }

    /// Encode one symbol with a [one-shot model](crate::one_shot::Model), with
    /// no EOF. Pass `&model` to reuse the model for later fields.
    ///
    /// # Errors
    /// Returns an error if the model does not fit the stream's precision or
    /// rejects `symbol`, or a write fails. Nothing is written if the model
    /// does not fit or rejects `symbol`.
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
        let max = model.max_denominator();
        self.state.check_model(max)?;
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
        let denominator = model.denominator();
        assert!(
            denominator > B::ZERO && denominator <= model.max_denominator(),
            "denominator must be positive and at most max_denominator"
        );

        self.scale(p, denominator)?;
        model.update(symbol);

        Ok(())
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
                let bit = self.state.low > self.state.quarter();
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
        let mut state = Stream::<u32, _>::new(BitWriter::endian(Vec::new(), BigEndian), 6).unwrap();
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
                        let mut s =
                            Stream::new(BitWriter::endian(Vec::new(), BigEndian), 6).unwrap();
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
