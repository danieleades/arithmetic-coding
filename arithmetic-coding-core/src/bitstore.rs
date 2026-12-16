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
    + TryFrom<u64>
    + Copy
    + std::fmt::Debug
{
    /// The number of bits in the type.
    const BITS: u32;

    /// Zero.
    const ZERO: Self;

    /// One.
    const ONE: Self;

    /// Convert a count that fits in this register.
    ///
    /// # Panics
    /// Panics if the count is too large.
    #[must_use]
    fn from_count(count: u64) -> Self {
        Self::try_from(count).unwrap_or_else(|_| panic!("count exceeds register width"))
    }
}

macro_rules! impl_bitstore {
    ($t:ty) => {
        impl BitStore for $t {
            const BITS: u32 = Self::BITS;
            const ONE: Self = 1;
            const ZERO: Self = 0;
        }
    };
}

impl_bitstore! {u32}
impl_bitstore! {u64}
impl_bitstore! {u128}
impl_bitstore! {usize}
