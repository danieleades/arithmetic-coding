//! The [`Decoder`] half of the arithmetic coding library.

use std::{io, ops::Range};

use bitstream_io::BitRead;

use crate::{BitStore, Model, PrecisionError, common};

// this algorithm is derived from this article - https://marknelson.us/posts/2014/10/19/data-compression-with-arithmetic-coding.html

/// An arithmetic decoder
///
/// Converts bits into symbols using a predictive [`Model`].
///
/// The decoder reads ahead and treats the end of the reader as an infinite
/// sequence of zero bits. When using
/// [`finish_with_implicit_zeros`](crate::Encoder::finish_with_implicit_zeros), limit the
/// reader to the encoded payload. A truncated stream can also decode
/// successfully with incorrect symbols.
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
    /// Choose the highest precision that leaves room for scaling.
    ///
    /// # Errors
    /// Returns an error if the model cannot fit the register.
    pub fn new(model: M, input: R) -> Result<Self, PrecisionError> {
        let precision = common::default_precision(model.max_denominator())?;

        Self::with_precision(model, input, precision)
    }

    /// Construct a new [`Decoder`] with a custom precision
    ///
    /// # Errors
    /// Returns an error if the precision or model is incompatible.
    pub fn with_precision(model: M, input: R, precision: u32) -> Result<Self, PrecisionError> {
        let state = State::new(precision, input)?;
        Self::with_state(state, model)
    }

    /// Create a decoder from an existing [`State`] and [`Model`].
    ///
    /// This is useful for manually chaining a shared buffer through multiple
    /// decoders.
    ///
    /// # Errors
    /// Returns an error if the model is incompatible with the
    /// stream precision.
    pub fn with_state(state: State<M::B, R>, model: M) -> Result<Self, PrecisionError> {
        state.state.check_model(model.max_denominator())?;

        Ok(Self { model, state })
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
        self.state.initialise()?;

        let denominator = self.model.denominator();
        assert!(
            denominator > M::B::ZERO && denominator <= self.model.max_denominator(),
            "denominator must be positive and at most max_denominator"
        );
        let value = self.state.value(denominator);
        let symbol = self.model.symbol(value);

        let p = self
            .model
            .probability(symbol.as_ref())
            .expect("this should not be able to fail. Check the implementation of the model.");

        self.state.scale(p, denominator)?;
        self.model.update(symbol.as_ref());

        Ok(symbol)
    }

    /// Reuse the internal state of the Decoder with a new model.
    ///
    /// Allows for chaining multiple sequences of symbols from a single stream
    /// of bits
    ///
    /// # Errors
    /// Returns an error if the model is incompatible with the
    /// stream precision.
    pub fn chain<X>(self, model: X) -> Result<Decoder<X, R>, PrecisionError>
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

/// A convenience struct which stores the internal state of an [`Decoder`].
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
    /// # Errors
    /// Returns an error unless the precision is at least two and less than the
    /// register width.
    pub fn new(precision: u32, input: R) -> Result<Self, PrecisionError> {
        let state = common::State::new(precision)?;
        let x = B::ZERO;

        Ok(Self {
            state,
            input,
            x,
            uninitialised: true,
        })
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
