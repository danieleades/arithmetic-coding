//! Turn bits back into symbols.
//!
//! Use [`Decoder`] to decode one sequence with one model. Use [`Stream`] to
//! decode several sequences or fields, each with its own model.

use std::{io, ops::Range};

use bitstream_io::BitRead;

use crate::{BitStore, Fixed, Model, Precision, common};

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
pub struct Decoder<M, R, P: Precision<Register = M::B> = M>
where
    M: Model,
    R: BitRead,
{
    model: M,
    state: Stream<P, R>,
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
    pub fn new(model: M, reader: R) -> Self {
        Self::with_stream(model, Stream::new(reader))
    }

    /// Use exactly `N` bits of precision. Both sides must choose the same
    /// value. An incompatible precision fails to compile.
    pub fn with_precision<const N: u32>(model: M, reader: R) -> Decoder<M, R, Fixed<M::B, N>> {
        Decoder::with_stream(model, Stream::new(reader))
    }
}

impl<M: Model, R: BitRead, P: Precision<Register = M::B>> Decoder<M, R, P> {
    /// Create a decoder that continues an existing [`Stream`].
    ///
    /// This reverses [`Self::into_inner`]. To switch models temporarily,
    /// [`Stream::with_model`] is simpler.
    pub const fn with_stream(model: M, stream: Stream<P, R>) -> Self {
        common::State::<P>::check_model::<M>();
        Self {
            model,
            state: stream,
        }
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
    pub fn into_inner(self) -> (M, Stream<P, R>) {
        (self.model, self.state)
    }
}

/// A model bound to a borrowed [`Stream`], created by [`Stream::with_model`].
///
/// Dropping it releases the stream. That performs no I/O and skips no
/// symbols.
#[derive(Debug)]
pub struct Bound<'a, M: Model, R: BitRead, P: Precision<Register = M::B>> {
    state: &'a mut Stream<P, R>,
    model: M,
}

impl<M: Model, R: BitRead, P: Precision<Register = M::B>> Bound<'_, M, R, P> {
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
pub struct Stream<P, R>
where
    P: Precision,
    R: BitRead,
{
    state: common::State<P>,
    reader: R,
    x: P::Register,
    uninitialised: bool,
}

impl<B, R, P: Precision<Register = B>> Stream<P, R>
where
    B: BitStore,
    R: BitRead,
{
    /// Start a stream. Use the same [precision](Precision) on both sides.
    pub fn new(reader: R) -> Self {
        Self {
            state: common::State::new(),
            reader,
            x: B::ZERO,
            uninitialised: true,
        }
    }

    /// Use `model` for the next symbols in the stream.
    ///
    /// The encoder must have switched models at the same symbol. A model
    /// passed by value is dropped with the [`Bound`]. Pass `&mut model`
    /// instead to keep an adaptive model's state for later sequences.
    /// The model must fit the stream precision at compile time.
    pub const fn with_model<M: Model<B = B>>(&mut self, model: M) -> Bound<'_, M, R, P> {
        common::State::<P>::check_model::<M>();
        Bound { state: self, model }
    }

    /// Decode one symbol with a [one-shot model](crate::one_shot::Model), with
    /// no EOF. Pass `&model` to reuse the model for later fields.
    ///
    /// # Errors
    /// Returns an error if a read fails.
    ///
    /// # Panics
    /// Panics if the model breaks the [contract](Model#contract).
    pub fn decode_one<M: crate::one_shot::Model<B = B>>(
        &mut self,
        model: M,
    ) -> io::Result<M::Symbol> {
        let symbol = self
            .with_model(crate::one_shot::Wrapper::new(model))
            .decode()?;
        Ok(symbol.expect("a fresh one-shot wrapper always returns a symbol"))
    }

    fn decode_symbol<M: Model<B = B>>(&mut self, model: &mut M) -> io::Result<Option<M::Symbol>> {
        self.initialise()?;

        let denominator = common::denominator(model);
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
        let half = common::State::<P>::half();
        let quarter = common::State::<P>::quarter();
        while self.state.high < half || self.state.low >= half {
            if self.state.high < half {
                self.state.high = (self.state.high << 1) + B::ONE;
                self.state.low <<= 1;
                self.x <<= 1;
            } else {
                // self.low >= self.half()
                self.state.low = (self.state.low - half) << 1;
                self.state.high = ((self.state.high - half) << 1) + B::ONE;
                self.x = (self.x - half) << 1;
            }

            if self.reader.next_bit()? == Some(true) {
                self.x += B::ONE;
            }
        }

        while self.state.low >= quarter && self.state.high < half + quarter {
            self.state.low = (self.state.low - quarter) << 1;
            self.state.high = ((self.state.high - quarter) << 1) + B::ONE;
            self.x = (self.x - quarter) << 1;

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
        for _ in 0..P::PRECISION {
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
