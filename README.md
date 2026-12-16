# Arithmetic Coding

[![Continuous integration](https://github.com/danieleades/arithmetic-coding/actions/workflows/CI.yml/badge.svg)](https://github.com/danieleades/arithmetic-coding/actions/workflows/CI.yml)
[![Latest Docs](https://docs.rs/arithmetic-coding/badge.svg)](https://docs.rs/arithmetic-coding/)
[![codecov](https://codecov.io/gh/danieleades/arithmetic-coding/branch/main/graph/badge.svg?token=1qITX2tR0J)](https://codecov.io/gh/danieleades/arithmetic-coding)

A symbolic [arithmetic coding](https://en.wikipedia.org/wiki/Arithmetic_coding) library.

Use a built-in model or implement `Model` for your own type. Models can
be static or adapt as they learn from each symbol.

A **sequence** is a series of symbols coded with one model. The sequence
methods signal the end of the sequence with EOF (`None`). When the
length is known, the wrapper
predicts EOF with certainty, so it takes no extra bits. A **stream** can
combine sequences and individual one-shot symbols, which need no EOF.

See the [examples](https://github.com/danieleades/arithmetic-coding/tree/main/examples).

## Quick start

Enable the `fenwick` feature to use the built-in adaptive models.
This example encodes a message over four symbols and decodes it with
a fresh copy of the same model. The decoder stops with
`buffer::DecodeError::SymbolLimit` if the message exceeds 100 symbols.

```rust
# #[cfg(feature = "fenwick")]
use arithmetic_coding::{buffer, fenwick::Order0};

# #[cfg(feature = "fenwick")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let model = Order0::<65_536>::with_symbols(4.try_into()?)?;
    let symbols = [1, 3, 3, 2];
    let bytes = buffer::encode_to_vec(model.clone(), &symbols)?;
    let decoded = buffer::decode_from_slice(model, &bytes, 100)?;
    assert_eq!(decoded, symbols);
    Ok(())
}
# #[cfg(not(feature = "fenwick"))]
# fn main() {}
```

## Finishing a stream

Use `Encoder` and `Decoder` to work with bits directly. The crate
re-exports the compatible version of `bitstream_io`. The following
examples use the same `fenwick` feature as the quick start.

`encode_sequence` accepts owned or borrowed symbols and encodes EOF.
If you encode symbols individually, call `encode(None)` for EOF.
Call `finish()` to close the stream and recover the writer.

```rust
# #[cfg(feature = "fenwick")]
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use arithmetic_coding::{Decoder, Encoder, fenwick::Order0};
use arithmetic_coding::bitstream_io::{BigEndian, BitReader, BitWrite, BitWriter};

let model = Order0::<65_536>::with_symbols(4.try_into()?)?;
let symbols = [1, 3, 3, 2];
let writer = BitWriter::endian(Vec::new(), BigEndian);
let mut encoder = Encoder::new(model.clone(), writer);
encoder.encode_sequence(&symbols)?;
let mut writer = encoder.finish()?;
writer.byte_align()?;
let bytes = writer.into_writer();

let reader = BitReader::endian(bytes.as_slice(), BigEndian);
let mut decoder = Decoder::new(model, reader);
let decoded = decoder.decode_sequence().collect::<std::io::Result<Vec<_>>>()?;
assert_eq!(decoded, symbols);
# Ok(())
# }
# #[cfg(not(feature = "fenwick"))]
# fn main() {}
```

### Which ending should I use?

**Use `finish()` by default.** Appending bits after it returns is safe.
The decoder may read ahead, so record where the next field starts.

**Use `finish_with_implicit_zeros()` for an isolated payload.** This can
save bits by letting the decoder supply trailing zeros. Call `byte_align()`
to pad the last byte with zeros and give the reader exactly the payload's
bytes. For example, if a three-byte payload is followed by a checksum,
pass `&packet[..3]`. Reading the checksum in place of the omitted zeros
could silently change the decoded symbols.

## Precision

Precision is the number of bits used for each endpoint of the coder's
interval. Higher precision reduces rounding error. The arithmetic also
needs space for intermediate products, so only some precisions fit a
given model and integer type. `Encoder::new` and `Decoder::new` choose
the highest compatible precision. Both sides must use the same precision.

Declare a positive `const MAX_DENOMINATOR: u64` on each model. For an
adaptive model, implement `denominator()` to return the current total.
The compiler checks the bound when it builds a concrete coder. The coder
checks the current total as it processes symbols.

With the `Precision` trait in scope, `MyModel::PRECISION` gives the default
number of bits. If a file format specifies 24 bits, use
`Encoder::with_precision::<24>(model, writer)` and
`Decoder::with_precision::<24>(model, reader)`. Run `cargo build` or
`cargo test` to catch invalid combinations, since `cargo check` can skip
evaluation of constants inside generic functions.

## Several models in one stream

Choose the model with the largest maximum denominator as the stream's
precision parameter, or specify a precision with `Fixed<B, N>`. Switch
models with `with_model` at the same point on both sides and finish only
after the last sequence. An incompatible model fails to compile.

```rust
# #[cfg(feature = "fenwick")]
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use arithmetic_coding::{decoder, encoder, fenwick::Order0};
use arithmetic_coding::bitstream_io::{BigEndian, BitReader, BitWrite, BitWriter};

type Body = Order0<4096>;
let header = Order0::<256>::with_symbols(2.try_into()?)?;
let body = Body::with_symbols(4.try_into()?)?;

let writer = BitWriter::endian(Vec::new(), BigEndian);
let mut output = encoder::Stream::<Body, _>::new(writer);
output.with_model(header.clone()).encode_sequence([1, 0])?;
output.with_model(body.clone()).encode_sequence([3, 3, 0])?;
let mut writer = output.finish()?;
writer.byte_align()?;
let bytes = writer.into_writer();

let reader = BitReader::endian(bytes.as_slice(), BigEndian);
let mut input = decoder::Stream::<Body, _>::new(reader);
let first = input.with_model(header).decode_sequence()
    .collect::<std::io::Result<Vec<_>>>()?;
let second = input.with_model(body).decode_sequence()
    .collect::<std::io::Result<Vec<_>>>()?;
assert_eq!(first, [1, 0]);
assert_eq!(second, [3, 3, 0]);
# Ok(())
# }
# #[cfg(not(feature = "fenwick"))]
# fn main() {}
```

## Optional Fenwick models

Enable the `fenwick` feature and import `arithmetic_coding::fenwick`.
Use `fenwick::Order0` for a single adaptive distribution or `fenwick::Order1`
to choose a distribution by the previous symbol. Both types come from the
standalone [fenwick-model](https://docs.rs/fenwick-model) crate. The default
build has no runtime dependency on either Fenwick crate.

## Acknowledgements

This crate is heavily inspired by

- [arcode-rs](https://github.com/cgburgess/arcode-rs)
- [Data Compression With Arithmetic Coding - *Mark Nelson*, 2014](https://marknelson.us/posts/2014/10/19/data-compression-with-arithmetic-coding.html)

*Was this useful? [Buy me a coffee](https://github.com/sponsors/danieleades/sponsorships?sponsor=danieleades&preview=true&frequency=recurring&amount=5)*
