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
    type Symbol = usize;
    type ValueError = std::io::Error;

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
    let mut stream = encoder::State::new(12, &mut writer).unwrap();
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
    Encoder::with_state(stream, &mut a)
        .unwrap()
        .encode_all([0, 2])
        .unwrap();
    assert_eq!(a.denominator(), 8);
    writer.byte_align().unwrap();
    let bytes = writer.into_writer();

    let mut stream =
        decoder::State::new(12, BitReader::endian(bytes.as_slice(), BigEndian)).unwrap();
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
    let rest = Decoder::with_state(stream, &mut a)
        .unwrap()
        .decode_all()
        .collect::<std::io::Result<Vec<_>>>()
        .unwrap();
    assert_eq!(rest, [0, 2]);
    assert_eq!(a.denominator(), 8);
}

#[test]
fn rebind_checks_the_next_model() {
    let mut state = encoder::State::new(7, BitWriter::endian(Vec::new(), BigEndian)).unwrap();
    state
        .with_model(Counts {
            limit: 8,
            ..model()
        })
        .unwrap();
    assert!(state.with_model(model()).is_err());
}
