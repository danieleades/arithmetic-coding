//! Arithmetic coding library

#![deny(
    missing_docs,
    missing_debug_implementations,
    missing_copy_implementations
)]

pub use arithmetic_coding_core::{BitStore, Model, fixed_length, max_length, one_shot};

pub mod buffer;
mod common;
pub mod decoder;
pub mod encoder;

pub use decoder::Decoder;
pub use encoder::Encoder;

/// Errors that can occur during encoding or decoding.
///
/// `E` is the model's error for an invalid symbol. It defaults to the never
/// type (`!`), so `Error` alone can represent only I/O and precision errors.
#[derive(Debug, thiserror::Error)]
pub enum Error<E = !> {
    /// Io error when reading/writing bits from a stream
    #[error(transparent)]
    Io(#[from] std::io::Error),

    /// Incompatible model or precision.
    #[error(transparent)]
    Precision(#[from] PrecisionError),

    /// Invalid symbol
    #[error(transparent)]
    ValueError(E),
}

/// A precision or model configuration that cannot be represented safely.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum PrecisionError {
    /// Precision must leave room for the quarter points and the full range.
    #[error("precision {precision} is outside 2..{bits}")]
    InvalidPrecision {
        /// Requested precision.
        precision: u32,
        /// Number of bits in the arithmetic register.
        bits: u32,
    },
    /// A distribution must have at least one count.
    #[error("maximum denominator must be positive")]
    ZeroDenominator,
    /// The model needs more bits for the interval or the scaling product.
    #[error("model does not fit precision {precision} with a {bits}-bit register")]
    IncompatibleModel {
        /// Requested precision.
        precision: u32,
        /// Number of bits in the arithmetic register.
        bits: u32,
    },
}

/// Adaptive integer models, available with the `fenwick` feature.
///
/// ```
/// use arithmetic_coding::fenwick::simple::FenwickModel;
/// let model = FenwickModel::from_counts(&[1, 3], 100)?;
/// # Ok::<(), arithmetic_coding::fenwick::InvalidCounts>(())
/// ```
#[cfg(feature = "fenwick")]
pub use fenwick_model as fenwick;
