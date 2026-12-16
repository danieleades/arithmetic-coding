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

pub use common::{Fixed, Precision};
pub use decoder::Decoder;
pub use encoder::Encoder;
#[cfg(feature = "fenwick")]
#[doc(inline)]
pub use fenwick_model as fenwick;

/// An error from encoding or decoding.
///
/// `E` is the model's [`Model::Error`].
#[derive(Debug, thiserror::Error)]
pub enum Error<E> {
    /// The bit writer or reader failed.
    #[error(transparent)]
    Io(#[from] std::io::Error),

    /// The model rejected a symbol.
    #[error(transparent)]
    Model(E),
}
