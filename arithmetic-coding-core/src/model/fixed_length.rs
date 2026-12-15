//! Models for sequences of a known length, which need no EOF.

use std::ops::Range;

use crate::BitStore;

/// A model for a sequence of exactly [`length`](Model::length) symbols.
///
/// It follows the [contract](crate::Model#contract) of [`crate::Model`],
/// except that it has no EOF. The decoder stops after `length` symbols, so
/// all of `0..denominator()` is available to real symbols.
///
/// Use [`Wrapper`] to pass it to an encoder or decoder.
///
/// # Example
///
/// ```
/// # use std::ops::Range;
/// #
/// # use arithmetic_coding_core::fixed_length;
///
/// pub enum Symbol {
///     A,
///     B,
///     C,
/// }
///
/// pub struct MyModel;
///
/// impl fixed_length::Model for MyModel {
///     type B = u32;
///     type Error = !;
///     type Symbol = Symbol;
///
///     fn probability(&self, symbol: &Self::Symbol) -> Result<Range<u32>, !> {
///         Ok(match symbol {
///             Symbol::A => 0..1,
///             Symbol::B => 1..2,
///             Symbol::C => 2..3,
///         })
///     }
///
///     fn symbol(&self, value: Self::B) -> Self::Symbol {
///         match value {
///             0..1 => Symbol::A,
///             1..2 => Symbol::B,
///             2..3 => Symbol::C,
///             _ => unreachable!(),
///         }
///     }
///
///     fn max_denominator(&self) -> u32 {
///         3
///     }
///
///     fn length(&self) -> usize {
///         3
///     }
/// }
/// ```
pub trait Model {
    /// See [`crate::Model::Symbol`].
    type Symbol;

    /// See [`crate::Model::Error`].
    type Error: std::error::Error;

    /// See [`crate::Model::B`].
    type B: BitStore;

    /// Return the range of `symbol` within `0..denominator()`.
    ///
    /// See [`crate::Model::probability`].
    ///
    /// # Errors
    ///
    /// Returns [`Model::Error`] if the model cannot encode `symbol`.
    fn probability(&self, symbol: &Self::Symbol) -> Result<Range<Self::B>, Self::Error>;

    /// See [`crate::Model::denominator`].
    fn denominator(&self) -> Self::B {
        self.max_denominator()
    }

    /// See [`crate::Model::max_denominator`].
    fn max_denominator(&self) -> Self::B;

    /// Return the symbol whose range contains `value`.
    ///
    /// See [`crate::Model::symbol`].
    fn symbol(&self, value: Self::B) -> Self::Symbol;

    /// See [`crate::Model::update`].
    fn update(&mut self, _symbol: &Self::Symbol) {}

    /// Return the number of symbols in the sequence.
    ///
    /// The value must not change while coding.
    fn length(&self) -> usize;
}

/// Adapts a [`fixed_length::Model`](Model) to [`crate::Model`].
#[derive(Debug, Clone)]
pub struct Wrapper<M>
where
    M: Model,
{
    model: M,
    remaining: usize,
}

impl<M> Wrapper<M>
where
    M: Model,
{
    /// Wrap `model`.
    pub fn new(model: M) -> Self {
        let remaining = model.length();
        Self { model, remaining }
    }

    /// Recover the model with its learned state, discarding the remaining
    /// length. Wrap it again to start a new sequence with a fresh limit.
    pub fn into_inner(self) -> M {
        self.model
    }
}

impl<M> crate::Model for Wrapper<M>
where
    M: Model,
{
    type B = M::B;
    type Error = Error<M::Error>;
    type Symbol = M::Symbol;

    fn probability(&self, symbol: Option<&Self::Symbol>) -> Result<Range<Self::B>, Self::Error> {
        if self.remaining > 0 {
            let symbol = symbol.ok_or_else(|| Error::TooFewSymbols {
                expected: self.model.length(),
            })?;
            self.model.probability(symbol).map_err(Error::Model)
        } else if symbol.is_some() {
            // we should be finished, but got an extra symbol
            Err(Error::TooManySymbols {
                expected: self.model.length(),
            })
        } else {
            // got an EOF when we expected it, return a 100% probability
            Ok(Self::B::ZERO..self.denominator())
        }
    }

    fn max_denominator(&self) -> Self::B {
        self.model.max_denominator()
    }

    fn symbol(&self, value: Self::B) -> Option<Self::Symbol> {
        if self.remaining > 0 {
            Some(self.model.symbol(value))
        } else {
            None
        }
    }

    fn denominator(&self) -> Self::B {
        self.model.denominator()
    }

    fn update(&mut self, symbol: Option<&Self::Symbol>) {
        if let Some(s) = symbol {
            self.model.update(s);
            self.remaining -= 1;
        }
    }
}

/// An error from a [`Wrapper`] around a fixed-length model.
#[derive(Debug, thiserror::Error)]
pub enum Error<E>
where
    E: std::error::Error,
{
    /// EOF arrived before the sequence reached its length.
    #[error("too few symbols, expected exactly {expected}")]
    TooFewSymbols {
        /// The required sequence length.
        expected: usize,
    },

    /// A symbol arrived after the sequence reached its length.
    #[error("too many symbols, expected exactly {expected}")]
    TooManySymbols {
        /// The required sequence length.
        expected: usize,
    },

    /// The wrapped model rejected a symbol.
    #[error(transparent)]
    Model(E),
}
