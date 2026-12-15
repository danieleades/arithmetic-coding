//! Borrow an adaptive model across fields without ending the stream.
use arithmetic_coding::{Decoder, Encoder, Model, decoder, encoder};
use bitstream_io::{BigEndian, BitReader, BitWrite, BitWriter};
// Keep the binding tests independent of any particular model crate.
struct Counts {
    eof: u64,
    limit: u64,
}

fn model() -> Counts {
    Counts { eof: 1, limit: 100 }
}

impl Model for Counts {
    type B = u64;
    type Error = std::io::Error;
    type Symbol = usize;

    fn max_denominator(&self) -> u64 {
        self.limit
    }

    fn denominator(&self) -> u64 {
        self.eof + 3
    }

    fn update(&mut self, _: Option<&usize>) {
        if self.denominator() < self.limit {
            self.eof += 1;
        }
    }

    fn probability(&self, symbol: Option<&usize>) -> std::io::Result<std::ops::Range<u64>> {
        match symbol {
            None => Ok(3..self.denominator()),
            Some(&n) if n < 3 => Ok(n as u64..n as u64 + 1),
            _ => Err(std::io::ErrorKind::InvalidInput.into()),
        }
    }

    fn symbol(&self, value: u64) -> Option<usize> {
        (value < 3).then(|| usize::try_from(value).unwrap())
    }
}

#[test]
fn borrowed_model_resumes_with_exactly_the_same_history() {
    let mut writer = BitWriter::endian(Vec::new(), BigEndian);
    let mut stream = encoder::Stream::new(&mut writer, 12).unwrap();
    let mut a = model();
    assert!(stream.with_model(&mut a).unwrap().encode(Some(&3)).is_err());
    assert_eq!(a.denominator(), 4);
    stream.with_model(&mut a).unwrap().encode(Some(&0)).unwrap();
    stream
        .with_model(model())
        .unwrap()
        .encode(Some(&1))
        .unwrap();
    assert_eq!(a.denominator(), 5);
    let mut encoder = Encoder::with_stream(&mut a, stream).unwrap();
    encoder.encode_sequence([0, 2]).unwrap();
    encoder.finish().unwrap();
    assert_eq!(a.denominator(), 8);
    writer.byte_align().unwrap();
    let bytes = writer.into_writer();

    let mut stream =
        decoder::Stream::new(BitReader::endian(bytes.as_slice(), BigEndian), 12).unwrap();
    let mut a = model();
    assert_eq!(
        stream.with_model(&mut a).unwrap().decode().unwrap(),
        Some(0)
    );
    assert_eq!(
        stream.with_model(model()).unwrap().decode().unwrap(),
        Some(1)
    );
    assert_eq!(a.denominator(), 5);
    let rest = Decoder::with_stream(&mut a, stream)
        .unwrap()
        .decode_sequence()
        .collect::<std::io::Result<Vec<_>>>()
        .unwrap();
    assert_eq!(rest, [0, 2]);
    assert_eq!(a.denominator(), 8);
}

#[test]
fn rebind_checks_the_next_model() {
    let mut state = encoder::Stream::new(BitWriter::endian(Vec::new(), BigEndian), 7).unwrap();
    state
        .with_model(Counts {
            limit: 8,
            ..model()
        })
        .unwrap();
    assert!(state.with_model(model()).is_err());
}

struct Bit;
impl arithmetic_coding::one_shot::Model for Bit {
    type B = u64;
    type Error = !;
    type Symbol = bool;

    fn probability(&self, &value: &bool) -> Result<std::ops::Range<u64>, Self::Error> {
        Ok(if value { 1..2 } else { 0..1 })
    }

    fn symbol(&self, value: u64) -> bool {
        value == 1
    }

    fn max_denominator(&self) -> u64 {
        2
    }
}

#[test]
fn fields_and_sequences_share_one_stream() {
    let mut writer = BitWriter::endian(Vec::new(), BigEndian);
    let mut s = encoder::Stream::new(&mut writer, 12).unwrap();
    let bit = Bit;
    s.encode_one(&bit, &true).unwrap();
    s.with_model(model())
        .unwrap()
        .encode_sequence([] as [usize; 0])
        .unwrap();
    s.with_model(model())
        .unwrap()
        .encode_sequence([2, 1])
        .unwrap();
    let input = [0, 1, 2];
    s.with_model(model())
        .unwrap()
        .encode_sequence(input.iter())
        .unwrap();
    s.encode_one(&bit, &false).unwrap();
    let mut encoder = Encoder::with_stream(model(), s).unwrap();
    encoder.encode_sequence([] as [usize; 0]).unwrap();
    encoder.finish().unwrap();
    writer.byte_align().unwrap();
    let data = writer.into_writer();
    let mut d = decoder::Stream::new(BitReader::endian(data.as_slice(), BigEndian), 12).unwrap();
    assert!(d.decode_one(&bit).unwrap());
    let mut empty = d.with_model(model()).unwrap().decode_sequence();
    assert!(empty.next().is_none());
    assert!(empty.next().is_none());
    drop(empty);
    let seq = d.with_model(model()).unwrap().decode_sequence();
    assert_eq!(seq.collect::<std::io::Result<Vec<_>>>().unwrap(), [2, 1]);
    let mut adaptive = model();
    assert_eq!(
        d.with_model(&mut adaptive)
            .unwrap()
            .decode_sequence()
            .next()
            .unwrap()
            .unwrap(),
        0
    );
    assert_eq!(
        d.with_model(&mut adaptive)
            .unwrap()
            .decode_sequence()
            .collect::<std::io::Result<Vec<_>>>()
            .unwrap(),
        [1, 2]
    );
    assert!(!d.decode_one(&bit).unwrap());
    assert_eq!(d.with_model(model()).unwrap().decode().unwrap(), None);
}

#[test]
fn read_failure_ends_the_iterator_without_updating_the_model() {
    struct Failed;
    impl std::io::Read for Failed {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("failed"))
        }
    }
    let mut owned = Decoder::new(model(), BitReader::endian(Failed, BigEndian)).unwrap();
    let mut iter = owned.decode_sequence();
    assert!(iter.next().unwrap().is_err());
    assert!(iter.next().is_none());
    drop(iter);
    assert_eq!(owned.into_inner().0.denominator(), 4);

    let mut d = decoder::Stream::new(BitReader::endian(Failed, BigEndian), 12).unwrap();
    let mut m = model();
    let mut seq = d.with_model(&mut m).unwrap().decode_sequence();
    assert!(seq.next().unwrap().is_err());
    assert!(seq.next().is_none());
    drop(seq);
    assert_eq!(m.denominator(), 4);
}

#[test]
fn incompatible_field_fails_before_io() {
    use arithmetic_coding::{ConfigError, Error};
    let mut s = encoder::Stream::new(BitWriter::endian(Vec::new(), BigEndian), 3).unwrap();
    assert!(matches!(
        s.encode_one(Bit, &false),
        Err(Error::Config(ConfigError::IncompatibleModel { .. }))
    ));
    let mut input = &[0xff][..];
    let mut d = decoder::Stream::new(BitReader::endian(&mut input, BigEndian), 3).unwrap();
    assert!(matches!(
        d.decode_one(Bit),
        Err(Error::Config(ConfigError::IncompatibleModel { .. }))
    ));
    assert_eq!(input.len(), 1);
}

#[test]
fn recovering_reader_preserves_its_position_after_read_ahead() {
    use arithmetic_coding::bitstream_io::BitRead;

    let bytes = [0, 0b0000_0010, 0];
    let reader = BitReader::endian(bytes.as_slice(), BigEndian);
    let mut decoder = Decoder::with_precision(model(), reader, 12).unwrap();
    assert_eq!(decoder.decode().unwrap(), Some(0));
    let (_, stream) = decoder.into_inner();
    let mut reader = stream.into_inner();
    // Initialisation reads twelve bits, then this symbol consumes two more.
    assert!(reader.read_bit().unwrap());
    assert!(!reader.read_bit().unwrap());
}
