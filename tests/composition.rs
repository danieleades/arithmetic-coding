//! Borrow an adaptive model across fields without ending the stream.
use arithmetic_coding::{Decoder, Encoder, Model, decoder, encoder};
use bitstream_io::{BigEndian, BitReader, BitWrite, BitWriter};
use fenwick_model::simple::FenwickModel;

fn model() -> FenwickModel {
    FenwickModel::builder(3, 100).build()
}

#[test]
fn borrowed_model_resumes_with_exactly_the_same_history() {
    let mut writer = BitWriter::endian(Vec::new(), BigEndian);
    let mut stream = encoder::State::new(12, &mut writer);
    let mut a = model();
    assert!(stream.with_model(&mut a).encode(Some(&3)).is_err());
    assert_eq!(a.denominator(), 4);
    stream.with_model(&mut a).encode(Some(&0)).unwrap();
    stream.with_model(model()).encode(Some(&1)).unwrap();
    assert_eq!(a.denominator(), 5);
    Encoder::with_state(stream, &mut a)
        .encode_all([0, 2])
        .unwrap();
    assert_eq!(a.denominator(), 8);
    writer.byte_align().unwrap();
    let bytes = writer.into_writer();

    let mut stream = decoder::State::new(12, BitReader::endian(bytes.as_slice(), BigEndian));
    let mut a = model();
    assert_eq!(stream.with_model(&mut a).decode().unwrap(), Some(0));
    assert_eq!(stream.with_model(model()).decode().unwrap(), Some(1));
    assert_eq!(a.denominator(), 5);
    let rest = Decoder::with_state(stream, &mut a)
        .decode_all()
        .collect::<std::io::Result<Vec<_>>>()
        .unwrap();
    assert_eq!(rest, [0, 2]);
    assert_eq!(a.denominator(), 8);
}

#[test]
#[should_panic(expected = "not enough bits of precision")]
fn rebind_checks_the_next_model() {
    let mut state = encoder::State::new(7, BitWriter::endian(Vec::new(), BigEndian));
    let _ = state.with_model(FenwickModel::builder(2, 8).build());
    let _ = state.with_model(model());
}

#[derive(Clone, Copy)]
struct Bit;
impl arithmetic_coding::one_shot::Model for Bit {
    type B = u64;
    type Symbol = bool;
    type ValueError = std::convert::Infallible;

    fn probability(&self, &value: &bool) -> Result<std::ops::Range<u64>, Self::ValueError> {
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
    let mut s = encoder::State::new(12, &mut writer);
    s.encode_one(Bit, &true).unwrap();
    s.with_model(model())
        .encode_sequence([] as [usize; 0])
        .unwrap();
    s.with_model(model()).encode_sequence([2, 1]).unwrap();
    let input = [0, 1, 2];
    s.with_model(model()).encode_sequence(input.iter()).unwrap();
    s.encode_one(Bit, &false).unwrap();
    Encoder::with_state(s, model()).encode_all([]).unwrap();
    writer.byte_align().unwrap();
    let data = writer.into_writer();
    let mut d = decoder::State::new(12, BitReader::endian(data.as_slice(), BigEndian));
    assert!(d.decode_one(Bit).unwrap());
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
    assert!(!d.decode_one(Bit).unwrap());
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
    let mut d = decoder::State::new(12, BitReader::endian(Failed, BigEndian));
    let mut m = model();
    let mut seq = d.with_model(&mut m).decode_sequence();
    assert!(seq.next().unwrap().is_err());
    assert!(seq.next().is_none());
    drop(seq);
    assert_eq!(m.denominator(), 4);
}
