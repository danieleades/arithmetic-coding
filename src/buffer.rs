//! Complete, byte-aligned payloads in most-significant-bit-first order.
//!
//! Each slice must end exactly at the payload boundary. Store its length
//! separately when concatenating messages. Both sides must start with
//! equivalent models. For other bit orders or shared streams use
//! [`Encoder`] and [`Decoder`] with your own bit writer or reader.

use std::{borrow::Borrow, io};

use bitstream_io::{BigEndian, BitReader, BitWrite, BitWriter};

use crate::{Decoder, Encoder, Error, Model};

/// Encode symbols and EOF into one independent payload.
///
/// Uses [`Encoder::finish_with_implicit_zeros`] and aligns the last byte.
/// The result can be empty even for a nonempty input.
///
/// # Errors
/// Returns a configuration, symbol or write error.
pub fn encode_to_vec<M, I>(model: M, symbols: I) -> Result<Vec<u8>, Error<M::ValueError>>
where
    M: Model,
    I: IntoIterator,
    I::Item: Borrow<M::Symbol>,
{
    let mut encoder = Encoder::new(model, BitWriter::endian(Vec::new(), BigEndian))?;
    for symbol in symbols {
        encoder.encode(Some(symbol.borrow()))?;
    }
    encoder.encode(None)?;
    let mut writer = encoder.finish_with_implicit_zeros()?;
    writer.byte_align()?;
    Ok(writer.into_writer())
}

/// Decode one independent payload, returning at most `max_symbols` symbols.
///
/// The decoder supplies zero bits after the end of the slice. Corrupt input
/// can therefore produce symbols indefinitely. Choose a limit from the
/// application format. It bounds output length but cannot detect truncation.
///
/// # Errors
/// Returns a configuration or read error, including
/// [`io::ErrorKind::InvalidData`] if more than `max_symbols` symbols precede
/// EOF.
pub fn decode_from_slice<M: Model>(
    model: M,
    bytes: &[u8],
    max_symbols: usize,
) -> Result<Vec<M::Symbol>, Error> {
    let mut decoder = Decoder::new(model, BitReader::endian(bytes, BigEndian))?;
    let mut output = Vec::new();
    while let Some(symbol) = decoder.decode()? {
        if output.len() == max_symbols {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "symbol limit exceeded").into());
        }
        output.push(symbol);
    }
    Ok(output)
}
