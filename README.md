# Arithmetic Coding

[![Continuous integration](https://github.com/danieleades/arithmetic-coding/actions/workflows/CI.yml/badge.svg)](https://github.com/danieleades/arithmetic-coding/actions/workflows/CI.yml)
[![Latest Docs](https://docs.rs/arithmetic-coding/badge.svg)](https://docs.rs/arithmetic-coding/)
[![codecov](https://codecov.io/gh/danieleades/arithmetic-coding/branch/main/graph/badge.svg?token=1qITX2tR0J)](https://codecov.io/gh/danieleades/arithmetic-coding)


A symbolic [arithmetic coding](https://en.wikipedia.org/wiki/Arithmetic_coding) library.

Extending this library is as simple as implementing the `Model` trait for your own type, and then plugging it in the provided `Encoder`/`Decoder`. Supports both fixed-length and variable-length encoding, as well as both adaptive and non-adaptive models.

Take a look at the  [API docs](https://docs.rs/arithmetic-coding/) or the [examples](https://github.com/danieleades/arithmetic-coding/tree/main/examples).

## Finishing a stream

Use `encode_all` for a complete message. It encodes EOF, calls `finish()`
and returns the bit writer.

```rust
let writer = BitWriter::endian(Vec::new(), BigEndian);
let mut writer = Encoder::new(model, writer).encode_all(symbols)?;
writer.byte_align()?;
let bytes = writer.into_writer();
```

If you encode symbols manually, encode EOF with `encoder.encode(None)?`
before finishing the last model.

- **`finish()`** lets arbitrary bits follow the arithmetic code. It writes
  pending bits plus zero to two termination bits. Eight equally likely
  binary decisions from a fresh encoder fit in one byte.
- **`finish_with_implicit_zeros()`** writes at most one bit. Use it only for an
  isolated payload whose reader ends at the payload boundary. The decoder
  supplies zeros at the end of its input. Following nonzero data could
  silently change the message.

Both methods consume the encoder and return its bit writer. Call `bitwriter.byte_align()?` separately
to pad a partial byte with zeros. A deterministic message can occupy zero
bytes. The decoder reads ahead, so use `chain()` to switch models within a
single stream or give each independent message its own bounded reader.

This crate is heavily inspired by

- [arcode-rs](https://github.com/cgburgess/arcode-rs)
- [Data Compression With Arithmetic Coding - *Mark Nelson*, 2014](https://marknelson.us/posts/2014/10/19/data-compression-with-arithmetic-coding.html)

*Was this useful? [Buy me a coffee](https://github.com/sponsors/danieleades/sponsorships?sponsor=danieleades&preview=true&frequency=recurring&amount=5)*
