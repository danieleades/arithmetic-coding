#![doc = include_str!("../README.md")]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![deny(
    missing_docs,
    missing_debug_implementations,
    missing_copy_implementations
)]

pub use arithmetic_coding_core::{BitStore, Model, fixed_length, max_length, one_shot};
/// Bit readers and writers compatible with this version of the coder.
#[doc(no_inline)]
pub use bitstream_io;

pub mod buffer;
mod common;
pub mod decoder;
pub mod encoder;

pub use common::default_precision;
pub use decoder::Decoder;
pub use encoder::Encoder;
#[cfg(feature = "fenwick")]
#[doc(inline)]
pub use fenwick_model as fenwick;

/// An error from encoding or decoding.
///
/// `E` is the model's [`Model::Error`]. It defaults to the never type (`!`)
/// for [`decoder::Stream::decode_one`], which cannot reject a symbol.
#[derive(Debug, thiserror::Error)]
pub enum Error<E = !> {
    /// The bit writer or reader failed.
    #[error(transparent)]
    Io(#[from] std::io::Error),

    /// The precision or model does not fit the coder.
    #[error(transparent)]
    Config(#[from] ConfigError),

    /// The model rejected a symbol.
    #[error(transparent)]
    Model(E),
}

/// A [precision](default_precision) or model that the coder cannot represent.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum ConfigError {
    /// The precision must be at least 2 and less than [`BitStore::BITS`].
    #[error("precision {precision} is outside 2..{bits}")]
    InvalidPrecision {
        /// The requested precision.
        precision: u32,
        /// The number of bits in the register.
        bits: u32,
    },
    /// The model's maximum denominator is zero.
    #[error("maximum denominator must be positive")]
    ZeroDenominator,
    /// No precision can accommodate this model in the register.
    #[error(
        "a {denominator_bits}-bit maximum denominator is too large for coding with a {bits}-bit \
         register. Use a wider integer type or a smaller maximum denominator"
    )]
    ModelTooLarge {
        /// The number of bits in the register.
        bits: u32,
        /// The bit width of the model's maximum denominator.
        denominator_bits: u32,
    },
    /// The model's maximum denominator does not fit this precision.
    #[error("a {denominator_bits}-bit maximum denominator requires precision {}..={} with a {bits}-bit register, got {precision}", denominator_bits.saturating_add(2), bits.saturating_sub(*denominator_bits))]
    IncompatibleModel {
        /// The requested precision.
        precision: u32,
        /// The number of bits in the register.
        bits: u32,
        /// The bit width of the model's maximum denominator.
        denominator_bits: u32,
    },
}
