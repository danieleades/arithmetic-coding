//! Core traits for the [`arithmetic-coding`](https://docs.rs/arithmetic-coding) crate.
//!
//! Depend on this crate to implement a model without pulling in the coder
//! or `bitstream-io`. Applications can use the re-exports in
//! `arithmetic-coding`.
//!
//! Implement [`Model`], or one of the variants in [`fixed_length`],
//! [`max_length`] and [`one_shot`], to describe your data.

#![deny(missing_docs, missing_debug_implementations)]

mod bitstore;
pub use bitstore::BitStore;

mod model;
pub use model::{Model, fixed_length, max_length, one_shot};
