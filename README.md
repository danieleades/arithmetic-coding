# Arithmetic Coding

[![Continuous integration](https://github.com/danieleades/arithmetic-coding/actions/workflows/CI.yml/badge.svg)](https://github.com/danieleades/arithmetic-coding/actions/workflows/CI.yml)
[![Latest Docs](https://docs.rs/arithmetic-coding/badge.svg)](https://docs.rs/arithmetic-coding/)
[![codecov](https://codecov.io/gh/danieleades/arithmetic-coding/branch/main/graph/badge.svg?token=1qITX2tR0J)](https://codecov.io/gh/danieleades/arithmetic-coding)


A symbolic [arithmetic coding](https://en.wikipedia.org/wiki/Arithmetic_coding) library.

Extending this library is as simple as implementing the `Model` trait for your own type, and then plugging it in the provided `Encoder`/`Decoder`. Supports both fixed-length and variable-length encoding, as well as both adaptive and non-adaptive models.

Take a look at the  [API docs](https://docs.rs/arithmetic-coding/) or the [examples](https://github.com/danieleades/arithmetic-coding/tree/main/examples).

## Finishing a stream

Use `encode_all` for a complete message. It encodes the end symbol (EOF)
and calls `finish()`. Both methods consume the encoder and return the bit
writer, so you can recover a buffer you gave the encoder by value.

```rust
let writer = BitWriter::endian(Vec::new(), BigEndian);
let mut writer = Encoder::new(model, writer)?.encode_all(symbols)?;
writer.byte_align()?;
let bytes = writer.into_writer();
```

You can still pass `&mut writer` to `Encoder::new` and ignore the returned
reference. With manual encoding, call `encoder.encode(None)?` for EOF before
finishing. A message with only one possible value can take zero bytes.

### Which ending should I use?

**Use `finish()` by default.** Once it returns, any bits you append are safe
for the message you just encoded. The decoder may read ahead, so keep track of
where the next field starts. To switch models within one arithmetic stream,
use `with_model` and finish only after the last model. An incompatible
binding returns an error and leaves the stream available for another model.

```rust
let mut stream = encoder::Stream::new(precision, writer)?;
stream.with_model(first)?.encode_sequence(&header)?;
stream.with_model(second)?.encode_sequence(&body)?;
let writer = stream.finish()?;
```

See the [concatenation example](examples/concatenated.rs) for both directions.

**Use `finish_with_implicit_zeros()` when you know the encoded byte length
on the receiving side.** It saves bits by letting the decoder supply zeros
when it runs out of input. Call `byte_align()` to fill the last partial byte
with zeros. Give the reader only this message's bytes.

For example, suppose a packet contains three encoded bytes and a checksum.

```text
packet      [ message ][ message ][ message ][ checksum ]
reader      |---------- &packet[..3] -------|
```

Reading the whole packet could silently change the decoded message because
the decoder would read checksum bits where it expects zeros.

This crate is heavily inspired by

- [arcode-rs](https://github.com/cgburgess/arcode-rs)
- [Data Compression With Arithmetic Coding - *Mark Nelson*, 2014](https://marknelson.us/posts/2014/10/19/data-compression-with-arithmetic-coding.html)

*Was this useful? [Buy me a coffee](https://github.com/sponsors/danieleades/sponsorships?sponsor=danieleades&preview=true&frequency=recurring&amount=5)*

### Optional Fenwick models

Enable the `fenwick` feature and import `arithmetic_coding::fenwick`.
Use `fenwick::Order0` for a single adaptive distribution or `fenwick::Order1`
to choose a distribution by the previous symbol. Both types come from the
standalone [fenwick-model](fenwick-model) crate. The default build has no
runtime dependency on either Fenwick crate.
