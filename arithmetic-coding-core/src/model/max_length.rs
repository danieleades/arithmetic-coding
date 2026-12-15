//! Models for sequences with a maximum length.

use std::ops::Range;

use crate::BitStore;

/// A model for a sequence of at most [`max_length`](Model::max_length)
/// symbols.
///
/// It follows the [contract](crate::Model#contract) of [`crate::Model`],
/// including a range for EOF. Once the sequence reaches its maximum length,
/// EOF is implied and costs nothing to encode. A sequence of maximum length
/// therefore encodes smaller than with [`crate::Model`], but larger than with
/// a [`fixed_length::Model`](crate::fixed_length::Model).
///
/// Use [`Wrapper`] to pass it to an encoder or decoder.
///
/// # Example
///
/// ```
/// # use std::ops::Range;
/// #
/// # use arithmetic_coding_core::max_length;
///
/// pub enum Symbol {
///     A,
///     B,
///     C,
/// }
///
/// pub struct MyModel;
///
/// impl max_length::Model for MyModel {
///     type B = u32;
///     type Error = !;
///     type Symbol = Symbol;
///
///     fn probability(&self, symbol: Option<&Self::Symbol>) -> Result<Range<u32>, !> {
///         Ok(match symbol {
///             Some(Symbol::A) => 0..1,
///             Some(Symbol::B) => 1..2,
///             Some(Symbol::C) => 2..3,
///             None => 3..4,
///         })
///     }
///
///     fn symbol(&self, value: Self::B) -> Option<Self::Symbol> {
///         match value {
///             0..1 => Some(Symbol::A),
///             1..2 => Some(Symbol::B),
///             2..3 => Some(Symbol::C),
///             3..4 => None,
///             _ => unreachable!(),
///         }
///     }
///
///     fn max_denominator(&self) -> u32 {
///         4
///     }
///
///     fn max_length(&self) -> usize {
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

    /// See [`crate::Model::probability`].
    ///
    /// # Errors
    ///
    /// Returns [`Model::Error`] if the model cannot encode `symbol`.
    fn probability(&self, symbol: Option<&Self::Symbol>) -> Result<Range<Self::B>, Self::Error>;

    /// See [`crate::Model::denominator`].
    fn denominator(&self) -> Self::B {
        self.max_denominator()
    }

    /// See [`crate::Model::max_denominator`].
    fn max_denominator(&self) -> Self::B;

    /// See [`crate::Model::symbol`].
    fn symbol(&self, value: Self::B) -> Option<Self::Symbol>;

    /// Record that `symbol` was coded. EOF is not recorded.
    ///
    /// See [`crate::Model::update`].
    fn update(&mut self, _symbol: &Self::Symbol) {}

    /// Return the maximum number of symbols in the sequence.
    ///
    /// The value must not change while coding.
    fn max_length(&self) -> usize;
}

/// Adapts a [`max_length::Model`](Model) to [`crate::Model`].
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
        let remaining = model.max_length();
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
        if self.remaining == 0 {
            if symbol.is_some() {
                Err(Error::TooManySymbols {
                    max_length: self.model.max_length(),
                })
            } else {
                // got an EOF when we expected it, return a 100% probability
                Ok(Self::B::ZERO..self.denominator())
            }
        } else {
            self.model.probability(symbol).map_err(Error::Model)
        }
    }

    fn max_denominator(&self) -> Self::B {
        self.model.max_denominator()
    }

    fn symbol(&self, value: Self::B) -> Option<Self::Symbol> {
        if self.remaining > 0 {
            self.model.symbol(value)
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

/// An error from a [`Wrapper`] around a max-length model.
#[derive(Debug, thiserror::Error)]
pub enum Error<E>
where
    E: std::error::Error,
{
    /// A symbol arrived after the sequence reached its maximum length.
    #[error("too many symbols, expected at most {max_length}")]
    TooManySymbols {
        /// The maximum sequence length.
        max_length: usize,
    },

    /// The wrapped model rejected a symbol.
    #[error(transparent)]
    Model(E),
}
