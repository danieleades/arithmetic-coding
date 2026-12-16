use std::{error::Error, ops::Range};

use crate::BitStore;

pub mod fixed_length;
pub mod max_length;
pub mod one_shot;

/// Predicts each symbol of a sequence, for both encoding and decoding.
///
/// A model divides the integers `0..denominator()` into one range per
/// possible symbol, plus one for the end of the sequence (EOF, written
/// `None`). Likely symbols get wide ranges. The better the model predicts the
/// next symbol, the smaller the output.
///
/// # Contract
///
/// The encoder and decoder must use equivalent models, and each model must
/// meet these conditions after every update:
///
/// - [`MAX_DENOMINATOR`](Model::MAX_DENOMINATOR) is positive and never changes.
/// - [`denominator`](Model::denominator) is positive and at most
///   `MAX_DENOMINATOR`.
/// - Each range returned by [`probability`](Model::probability) is nonempty,
///   lies within `0..denominator()` and overlaps no other symbol's range.
/// - For every `value` in `0..denominator()`, [`symbol`](Model::symbol) returns
///   the symbol whose range contains `value`.
///
/// The coder panics if the denominator is out of bounds, if a range is
/// empty or out of bounds, or if `probability` rejects a symbol returned by
/// `symbol`. Other violations can corrupt the output and may also panic.
///
/// The [`fixed_length`](crate::fixed_length),
/// [`max_length`](crate::max_length) and [`one_shot`](crate::one_shot)
/// modules provide variants of this trait for sequences of known length.
///
/// # Example
///
/// ```
/// use std::ops::Range;
/// #
/// # use arithmetic_coding_core::Model;
///
/// pub enum Symbol {
///     A,
///     B,
///     C,
/// }
///
/// pub struct MyModel;
///
/// impl Model for MyModel {
///     type B = u32;
///     type Error = !;
///     type Symbol = Symbol;
///
///     const MAX_DENOMINATOR: u64 = 4;
///
///     fn probability(&self, symbol: Option<&Self::Symbol>) -> Result<Range<u32>, !> {
///         Ok(match symbol {
///             None => 0..1,
///             Some(&Symbol::A) => 1..2,
///             Some(&Symbol::B) => 2..3,
///             Some(&Symbol::C) => 3..4,
///         })
///     }
///
///     fn symbol(&self, value: Self::B) -> Option<Self::Symbol> {
///         match value {
///             0..1 => None,
///             1..2 => Some(Symbol::A),
///             2..3 => Some(Symbol::B),
///             3..4 => Some(Symbol::C),
///             _ => unreachable!(),
///         }
///     }
/// }
/// ```
pub trait Model {
    /// The type of symbol this model predicts.
    type Symbol;

    /// The error returned for a symbol the model cannot encode.
    type Error: Error;

    /// The integer type of the coder's interval.
    type B: BitStore;

    /// Return the range of `symbol` within `0..denominator()`.
    ///
    /// `None` is EOF. For example, with a denominator of 3, heads could be
    /// `0..1`, tails `1..2` and EOF `2..3`. This is the inverse of
    /// [`Model::symbol`].
    ///
    /// # Errors
    ///
    /// Returns [`Model::Error`] if the model cannot encode `symbol`.
    fn probability(&self, symbol: Option<&Self::Symbol>) -> Result<Range<Self::B>, Self::Error>;

    /// Return the current denominator of [`Model::probability`].
    ///
    /// Defaults to [`Model::MAX_DENOMINATOR`]. Adaptive models may return a
    /// smaller value.
    fn denominator(&self) -> Self::B {
        Self::B::from_count(Self::MAX_DENOMINATOR)
    }

    /// The largest denominator the model will ever use.
    ///
    /// The coder chooses its precision from this bound. A conservative
    /// bound is fine when the alphabet size is only known at runtime.
    /// Override [`Self::denominator`] to report the actual total in that case.
    ///
    /// A `u64` can hold every supported bound. Even a `u128` register
    /// leaves at most 63 bits for the denominator.
    const MAX_DENOMINATOR: u64;

    /// Return the symbol whose range contains `value`, or `None` for EOF.
    ///
    /// This is the inverse of [`Model::probability`].
    fn symbol(&self, value: Self::B) -> Option<Self::Symbol>;

    /// Record that `symbol` was coded.
    ///
    /// Adaptive models update their predictions here. The default does
    /// nothing.
    fn update(&mut self, _symbol: Option<&Self::Symbol>) {}
}

impl<M: Model + ?Sized> Model for &mut M {
    type B = M::B;
    type Error = M::Error;
    type Symbol = M::Symbol;

    const MAX_DENOMINATOR: u64 = M::MAX_DENOMINATOR;

    fn probability(&self, symbol: Option<&M::Symbol>) -> Result<Range<M::B>, M::Error> {
        (**self).probability(symbol)
    }

    fn symbol(&self, value: M::B) -> Option<M::Symbol> {
        (**self).symbol(value)
    }

    fn denominator(&self) -> M::B {
        (**self).denominator()
    }

    fn update(&mut self, symbol: Option<&M::Symbol>) {
        (**self).update(symbol);
    }
}
