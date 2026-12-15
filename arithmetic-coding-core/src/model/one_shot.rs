//! Models for a single symbol, which need no EOF.

use std::ops::Range;

#[doc(no_inline)]
pub use crate::fixed_length::Wrapper;
use crate::{BitStore, fixed_length};

/// A model for exactly one symbol.
///
/// This is a [`fixed_length::Model`] of length one that never adapts. Every
/// `one_shot::Model` implements `fixed_length::Model`. It follows the
/// [contract](crate::Model#contract) of [`crate::Model`] without an EOF.
///
/// In `arithmetic-coding`, use `encoder::Stream::encode_one` and
/// `decoder::Stream::decode_one` for a single symbol within a stream.
/// Use [`Wrapper`] to adapt this model for `Encoder` or `Decoder`.
///
/// # Example
///
/// ```
/// # use std::ops::Range;
/// #
/// # use arithmetic_coding_core::one_shot;
///
/// pub enum Symbol {
///     A,
///     B,
///     C,
/// }
///
/// pub struct MyModel;
///
/// impl one_shot::Model for MyModel {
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
/// }
/// ```
pub trait Model {
    /// See [`crate::Model::Symbol`].
    type Symbol;

    /// See [`crate::Model::Error`].
    type Error: std::error::Error;

    /// See [`crate::Model::B`].
    type B: BitStore;

    /// Return the range of `symbol` within `0..max_denominator()`.
    ///
    /// For a fair coin, heads could be `0..1` and tails `1..2`. This is the
    /// inverse of [`Model::symbol`].
    ///
    /// # Errors
    ///
    /// Returns [`Model::Error`] if the model cannot encode `symbol`.
    fn probability(&self, symbol: &Self::Symbol) -> Result<Range<Self::B>, Self::Error>;

    /// Return the denominator of [`Model::probability`].
    ///
    /// The coder chooses its precision from this value.
    fn max_denominator(&self) -> Self::B;

    /// Return the symbol whose range contains `value`.
    fn symbol(&self, value: Self::B) -> Self::Symbol;
}

impl<M: Model + ?Sized> Model for &M {
    type B = M::B;
    type Error = M::Error;
    type Symbol = M::Symbol;

    fn probability(&self, symbol: &M::Symbol) -> Result<Range<M::B>, M::Error> {
        (**self).probability(symbol)
    }

    fn max_denominator(&self) -> M::B {
        (**self).max_denominator()
    }

    fn symbol(&self, value: M::B) -> M::Symbol {
        (**self).symbol(value)
    }
}

impl<T> fixed_length::Model for T
where
    T: Model,
{
    type B = T::B;
    type Error = T::Error;
    type Symbol = T::Symbol;

    fn probability(&self, symbol: &Self::Symbol) -> Result<Range<Self::B>, Self::Error> {
        Model::probability(self, symbol)
    }

    fn max_denominator(&self) -> Self::B {
        self.max_denominator()
    }

    fn symbol(&self, value: Self::B) -> Self::Symbol {
        Model::symbol(self, value)
    }

    fn length(&self) -> usize {
        1
    }

    fn denominator(&self) -> Self::B {
        self.max_denominator()
    }
}
