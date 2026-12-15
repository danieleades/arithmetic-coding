//! Encode a whole message to bytes, and decode it again.
//!
//! The payload is byte-aligned, most significant bit first, and as short as
//! possible. The decoder needs exactly the payload's bytes, so store the
//! length separately if other data follows. Both sides must start with
//! equivalent models. For other bit orders, or to share a stream between
//! fields, use [`Encoder`] and [`Decoder`] with your own bit writer or
//! reader.

use std::{borrow::Borrow, io};

use bitstream_io::{BigEndian, BitReader, BitWrite, BitWriter};

use crate::{ConfigError, Decoder, Encoder, Error, Model};

/// Encode the symbols and EOF into a new payload.
///
/// Uses [`Encoder::finish_with_implicit_zeros`] and aligns the last byte.
/// The result can be empty, for example when the model predicts the message
/// with certainty.
///
/// # Errors
/// Returns a configuration, symbol or write error.
pub fn encode_to_vec<M, I>(model: M, symbols: I) -> Result<Vec<u8>, Error<M::Error>>
where
    M: Model,
    I: IntoIterator,
    I::Item: Borrow<M::Symbol>,
{
    let mut encoder = Encoder::new(model, BitWriter::endian(Vec::new(), BigEndian))?;
    encoder.encode_sequence(symbols)?;
    let mut writer = encoder.finish_with_implicit_zeros()?;
    writer.byte_align()?;
    Ok(writer.into_writer())
}

/// An error decoding a complete payload with [`decode_from_slice`].
#[derive(Debug, thiserror::Error)]
pub enum DecodeError {
    /// The model does not fit the coder.
    #[error(transparent)]
    Config(#[from] ConfigError),
    /// The bit reader failed.
    #[error(transparent)]
    Io(#[from] io::Error),
    /// The next symbol would exceed the caller's output limit.
    #[error("decoded more than {max_symbols} symbols before EOF")]
    SymbolLimit {
        /// The maximum number of symbols requested.
        max_symbols: usize,
    },
}

/// Decode a payload, returning at most `max_symbols` symbols.
///
/// Corrupt input [may never reach EOF](crate::Decoder#reading-past-the-end),
/// so choose a limit from the application format. The limit bounds the
/// output but cannot detect truncation.
///
/// # Errors
/// Returns [`DecodeError::SymbolLimit`] if more than `max_symbols` symbols
/// precede EOF, or a configuration or read error.
pub fn decode_from_slice<M: Model>(
    model: M,
    bytes: &[u8],
    max_symbols: usize,
) -> Result<Vec<M::Symbol>, DecodeError> {
    let mut decoder = Decoder::new(model, BitReader::endian(bytes, BigEndian))?;
    let mut output = Vec::new();
    while let Some(symbol) = decoder.decode()? {
        if output.len() == max_symbols {
            return Err(DecodeError::SymbolLimit { max_symbols });
        }
        output.push(symbol);
    }
    Ok(output)
}
