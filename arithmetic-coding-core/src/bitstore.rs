use std::ops::{Add, AddAssign, Div, Mul, Shl, ShlAssign, Sub};

/// The type that stores the coder's interval.
///
/// The crate implements it for `u32`, `u64`, `u128` and `usize`. A wider type
/// allows a higher precision and larger model denominators.
///
/// Implementations must behave like unsigned integers with [`Self::BITS`]
/// bits. Arithmetic, shifts and comparisons must agree with unsigned integer
/// operations for representable results.
pub trait BitStore:
    Shl<u32, Output = Self>
    + ShlAssign<u32>
    + Sub<Output = Self>
    + Add<Output = Self>
    + Mul<Output = Self>
    + Div<Output = Self>
    + AddAssign
    + PartialOrd
    + Copy
    + std::fmt::Debug
{
    /// The number of bits in the type.
    const BITS: u32;

    /// Zero.
    const ZERO: Self;

    /// One.
    const ONE: Self;

    /// Return the base-2 logarithm, rounded down. The coder calls this
    /// only for positive inputs.
    fn log2(self) -> u32;
}

macro_rules! impl_bitstore {
    ($t:ty) => {
        impl BitStore for $t {
            const BITS: u32 = Self::BITS;
            const ONE: Self = 1;
            const ZERO: Self = 0;

            fn log2(self) -> u32 {
                Self::ilog2(self)
            }
        }
    };
}

impl_bitstore! {u32}
impl_bitstore! {u64}
impl_bitstore! {u128}
impl_bitstore! {usize}
