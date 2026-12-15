//! Turn bits back into symbols.
//!
//! Use [`Decoder`] to decode one sequence with one model. Use [`Stream`] to
//! decode several sequences or fields, each with its own model.

use std::{io, ops::Range};

use bitstream_io::BitRead;

use crate::{BitStore, ConfigError, Model, common};

// this algorithm is derived from this article - https://marknelson.us/posts/2014/10/19/data-compression-with-arithmetic-coding.html

/// Reads bits from a [`BitRead`] and decodes symbols with one [`Model`].
///
/// See the [round trip](crate#finishing-a-stream) for an example.
///
/// # Reading past the end
///
/// The decoder reads up to one precision's worth of bits beyond the
/// current symbol. At the end of the reader it supplies zero bits for as
/// long as it needs them. This has three consequences:
///
/// - After [`finish`](crate::Encoder::finish), data that follows the message
///   may already have been read. Record where that data starts.
/// - After
///   [`finish_with_implicit_zeros`](crate::Encoder::finish_with_implicit_zeros),
///   the reader must end exactly where the message ends. Otherwise the
///   decoder reads the following bytes in place of the omitted zeros, which
///   can silently change the result.
/// - Truncated or corrupt input can decode without error, and may never reach
///   EOF. Limit the number of symbols you accept from untrusted input.
#[derive(Debug)]
pub struct Decoder<M, R>
where
    M: Model,
    R: BitRead,
{
    model: M,
    state: Stream<M::B, R>,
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
    /// Create a decoder with the highest precision the model allows.
    ///
    /// # Errors
    /// Returns an error if the model's maximum denominator is zero or too
    /// large for [`Model::B`].
    pub fn new(model: M, reader: R) -> Result<Self, ConfigError> {
        let precision = common::default_precision(model.max_denominator())?;

        Self::with_precision(model, reader, precision)
    }

    /// Create a decoder with the given [precision](crate::default_precision).
    ///
    /// The encoder must have used the same precision.
    ///
    /// # Errors
    /// Returns an error if the precision or model does not fit [`Model::B`].
    pub fn with_precision(model: M, reader: R, precision: u32) -> Result<Self, ConfigError> {
        let stream = Stream::new(reader, precision)?;
        Self::with_stream(model, stream)
    }

    /// Create a decoder that continues an existing [`Stream`].
    ///
    /// This reverses [`Self::into_inner`]. To switch models temporarily,
    /// [`Stream::with_model`] is simpler.
    ///
    /// # Errors
    /// Returns an error if the model does not fit the stream's precision.
    pub fn with_stream(model: M, stream: Stream<M::B, R>) -> Result<Self, ConfigError> {
        stream.state.check_model(model.max_denominator())?;

        Ok(Self {
            model,
            state: stream,
        })
    }

    /// Return an iterator over the symbols up to EOF.
    ///
    /// The iterator stops after EOF or the first I/O error. Discard the
    /// decoder after an error. For untrusted input, limit the number of
    /// symbols you take: the decoder [may never reach EOF](Self#reading-past-the-end).
    pub fn decode_sequence(
        &mut self,
    ) -> impl std::iter::FusedIterator<Item = io::Result<M::Symbol>> {
        Bound {
            state: &mut self.state,
            model: &mut self.model,
        }
        .decode_sequence()
    }

    /// Decode one symbol. Returns `None` at EOF.
    ///
    /// # Errors
    ///
    /// Returns an error if a read fails. Discard the decoder after an error.
    ///
    /// # Panics
    /// Panics if the model breaks the [contract](Model#contract).
    pub fn decode(&mut self) -> io::Result<Option<M::Symbol>> {
        self.state.decode_symbol(&mut self.model)
    }

    /// Return the model and the stream. Call [`Stream::into_inner`] on the
    /// stream to recover the reader.
    ///
    /// [`Self::with_stream`] reverses this.
    pub fn into_inner(self) -> (M, Stream<M::B, R>) {
        (self.model, self.state)
    }
}

/// A model bound to a borrowed [`Stream`], created by [`Stream::with_model`].
///
/// Dropping it releases the stream. That performs no I/O and skips no
/// symbols.
#[derive(Debug)]
pub struct Bound<'a, M: Model, R: BitRead> {
    state: &'a mut Stream<M::B, R>,
    model: M,
}

impl<M: Model, R: BitRead> Bound<'_, M, R> {
    /// Decode one symbol. Returns `None` at EOF.
    ///
    /// # Errors
    /// Returns an error if a read fails. Discard the stream after an error.
    ///
    /// # Panics
    /// Panics if the model breaks the [contract](Model#contract).
    pub fn decode(&mut self) -> io::Result<Option<M::Symbol>> {
        self.state.decode_symbol(&mut self.model)
    }

    /// Return an iterator over the symbols up to EOF.
    ///
    /// The iterator stops after EOF or the first I/O error, and owns the
    /// binding. Dropping it early leaves the stream at the next symbol.
    /// Discard the stream after an error. For untrusted input, limit the
    /// number of symbols you take: the decoder
    /// [may never reach EOF](Decoder#reading-past-the-end).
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

/// A decoder that is not tied to one model.
///
/// Use [`Self::with_model`] for each sequence, or [`Self::decode_one`] for
/// each one-shot symbol, in the order they were encoded.
/// See [several models in one stream](crate#several-models-in-one-stream).
#[derive(Debug)]
pub struct Stream<B, R>
where
    B: BitStore,
    R: BitRead,
{
    state: common::State<B>,
    reader: R,
    x: B,
    uninitialised: bool,
}

impl<B, R> Stream<B, R>
where
    B: BitStore,
    R: BitRead,
{
    /// Create a stream with the given [precision](crate::default_precision).
    ///
    /// The encoder must have used the same precision, and every model must
    /// fit it.
    ///
    /// # Errors
    /// Returns an error unless the precision is at least 2 and less than
    /// `B::BITS`.
    pub fn new(reader: R, precision: u32) -> Result<Self, ConfigError> {
        let state = common::State::new(precision)?;
        let x = B::ZERO;

        Ok(Self {
            state,
            reader,
            x,
            uninitialised: true,
        })
    }

    /// Use `model` for the next symbols in the stream.
    ///
    /// The encoder must have switched models at the same symbol. A model
    /// passed by value is dropped with the [`Bound`]. Pass `&mut model`
    /// instead to keep an adaptive model's state for later sequences.
    ///
    /// # Errors
    /// Returns an error if the model does not fit the stream's precision. The
    /// stream remains usable.
    pub fn with_model<M: Model<B = B>>(
        &mut self,
        model: M,
    ) -> Result<Bound<'_, M, R>, ConfigError> {
        self.state.check_model(model.max_denominator())?;
        Ok(Bound { state: self, model })
    }

    /// Decode one symbol with a [one-shot model](crate::one_shot::Model), with
    /// no EOF. Pass `&model` to reuse the model for later fields.
    ///
    /// # Errors
    /// Returns an error if the model does not fit the stream's precision, in
    /// which case nothing is read, or if a read fails.
    ///
    /// # Panics
    /// Panics if the model breaks the [contract](Model#contract).
    pub fn decode_one<M: crate::one_shot::Model<B = B>>(
        &mut self,
        model: M,
    ) -> Result<M::Symbol, crate::Error> {
        let symbol = self
            .with_model(crate::one_shot::Wrapper::new(model))?
            .decode()?;
        Ok(symbol.expect("a fresh one-shot wrapper always returns a symbol"))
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
            .expect("probability must accept every symbol returned by symbol");

        debug_assert!(
            p.contains(&value),
            "symbol must return the symbol whose range contains the decoded value"
        );
        self.scale(p, denominator)?;
        model.update(symbol.as_ref());

        Ok(symbol)
    }

    /// Return the reader, discarding the arithmetic state without further
    /// reads.
    ///
    /// The decoder [may have read ahead](Decoder#reading-past-the-end).
    /// The reader may already be past the start of the next field.
    pub fn into_inner(self) -> R {
        self.reader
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

            if self.reader.next_bit()? == Some(true) {
                self.x += B::ONE;
            }
        }

        while self.state.low >= self.state.quarter()
            && self.state.high < (self.state.three_quarter())
        {
            self.state.low = (self.state.low - self.state.quarter()) << 1;
            self.state.high = ((self.state.high - self.state.quarter()) << 1) + B::ONE;
            self.x = (self.x - self.state.quarter()) << 1;

            if self.reader.next_bit()? == Some(true) {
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
            if self.reader.next_bit()? == Some(true) {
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
