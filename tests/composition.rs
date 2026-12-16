//! Borrow an adaptive model across fields without ending the stream.
use arithmetic_coding::{Decoder, Encoder, Model, decoder, encoder};
use bitstream_io::{BigEndian, BitReader, BitWrite, BitWriter};

type Format = arithmetic_coding::Fixed<u64, 12>;

// Keep the binding tests independent of any particular model crate.
struct Counts {
    eof: u64,
}

fn model() -> Counts {
    Counts { eof: 1 }
}

impl Model for Counts {
    type B = u64;
    type Error = std::io::Error;
    type Symbol = usize;

    const MAX_DENOMINATOR: u64 = 100;

    fn denominator(&self) -> u64 {
        self.eof + 3
    }

    fn update(&mut self, _: Option<&usize>) {
        if self.denominator() < Self::MAX_DENOMINATOR {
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
    let mut stream = encoder::Stream::<Format, _>::new(&mut writer);
    let mut a = model();
    assert!(stream.with_model(&mut a).encode(Some(&3)).is_err());
    assert_eq!(a.denominator(), 4);
    stream.with_model(&mut a).encode(Some(&0)).unwrap();
    stream.with_model(model()).encode(Some(&1)).unwrap();
    assert_eq!(a.denominator(), 5);
    let mut encoder = Encoder::with_stream(&mut a, stream);
    encoder.encode_sequence([0, 2]).unwrap();
    encoder.finish().unwrap();
    assert_eq!(a.denominator(), 8);
    writer.byte_align().unwrap();
    let bytes = writer.into_writer();

    let mut stream =
        decoder::Stream::<Format, _>::new(BitReader::endian(bytes.as_slice(), BigEndian));
    let mut a = model();
    assert_eq!(stream.with_model(&mut a).decode().unwrap(), Some(0));
    assert_eq!(stream.with_model(model()).decode().unwrap(), Some(1));
    assert_eq!(a.denominator(), 5);
    let rest = Decoder::with_stream(&mut a, stream)
        .decode_sequence()
        .collect::<std::io::Result<Vec<_>>>()
        .unwrap();
    assert_eq!(rest, [0, 2]);
    assert_eq!(a.denominator(), 8);
}

struct Bit;
impl arithmetic_coding::one_shot::Model for Bit {
    type B = u64;
    type Error = !;
    type Symbol = bool;

    const MAX_DENOMINATOR: u64 = 2;

    fn probability(&self, &value: &bool) -> Result<std::ops::Range<u64>, Self::Error> {
        Ok(if value { 1..2 } else { 0..1 })
    }

    fn symbol(&self, value: u64) -> bool {
        value == 1
    }
}

#[test]
fn fields_and_sequences_share_one_stream() {
    let mut writer = BitWriter::endian(Vec::new(), BigEndian);
    let mut s = encoder::Stream::<Format, _>::new(&mut writer);
    let bit = Bit;
    s.encode_one(&bit, &true).unwrap();
    s.with_model(model())
        .encode_sequence([] as [usize; 0])
        .unwrap();
    s.with_model(model()).encode_sequence([2, 1]).unwrap();
    let input = [0, 1, 2];
    s.with_model(model()).encode_sequence(input.iter()).unwrap();
    s.encode_one(&bit, &false).unwrap();
    let mut encoder = Encoder::with_stream(model(), s);
    encoder.encode_sequence([] as [usize; 0]).unwrap();
    encoder.finish().unwrap();
    writer.byte_align().unwrap();
    let data = writer.into_writer();
    let mut d = decoder::Stream::<Format, _>::new(BitReader::endian(data.as_slice(), BigEndian));
    assert!(d.decode_one(&bit).unwrap());
    let mut empty = d.with_model(model()).decode_sequence();
    assert!(empty.next().is_none());
    assert!(empty.next().is_none());
    drop(empty);
    let seq = d.with_model(model()).decode_sequence();
    assert_eq!(seq.collect::<std::io::Result<Vec<_>>>().unwrap(), [2, 1]);
    let mut adaptive = model();
    assert_eq!(
        d.with_model(&mut adaptive)
            .decode_sequence()
            .next()
            .unwrap()
            .unwrap(),
        0
    );
    assert_eq!(
        d.with_model(&mut adaptive)
            .decode_sequence()
            .collect::<std::io::Result<Vec<_>>>()
            .unwrap(),
        [1, 2]
    );
    assert!(!d.decode_one(&bit).unwrap());
    assert_eq!(d.with_model(model()).decode().unwrap(), None);
}

#[test]
fn read_failure_ends_the_iterator_without_updating_the_model() {
    struct Failed;
    impl std::io::Read for Failed {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("failed"))
        }
    }
    let mut owned = Decoder::new(model(), BitReader::endian(Failed, BigEndian));
    let mut iter = owned.decode_sequence();
    assert!(iter.next().unwrap().is_err());
    assert!(iter.next().is_none());
    drop(iter);
    assert_eq!(owned.into_inner().0.denominator(), 4);

    let mut d = decoder::Stream::<Format, _>::new(BitReader::endian(Failed, BigEndian));
    let mut m = model();
    let mut seq = d.with_model(&mut m).decode_sequence();
    assert!(seq.next().unwrap().is_err());
    assert!(seq.next().is_none());
    drop(seq);
    assert_eq!(m.denominator(), 4);
}

#[test]
fn recovering_reader_preserves_its_position_after_read_ahead() {
    use arithmetic_coding::bitstream_io::BitRead;

    let bytes = [0, 0b0000_0010, 0];
    let reader = BitReader::endian(bytes.as_slice(), BigEndian);
    let mut decoder = Decoder::with_precision::<12>(model(), reader);
    assert_eq!(decoder.decode().unwrap(), Some(0));
    let (_, stream) = decoder.into_inner();
    let mut reader = stream.into_inner();
    // Initialisation reads twelve bits, then this symbol consumes two more.
    assert!(reader.read_bit().unwrap());
    assert!(!reader.read_bit().unwrap());
}

#[test]
#[should_panic(expected = "denominator must be positive and at most MAX_DENOMINATOR")]
fn adaptive_model_cannot_exceed_its_declared_bound() {
    let writer = BitWriter::endian(Vec::new(), BigEndian);
    let mut encoder = Encoder::new(Counts { eof: 98 }, writer);
    encoder.encode(Some(&0)).unwrap();
}
