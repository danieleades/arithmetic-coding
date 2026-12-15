use arithmetic_coding::{Model, decoder, default_precision, encoder};
use bitstream_io::{BigEndian, BitReader, BitWrite, BitWriter};

mod integer {

    use std::ops::Range;

    pub struct Model;

    #[derive(Debug, thiserror::Error)]
    #[error("invalid symbol: {0}")]
    pub struct Error(u8);

    impl arithmetic_coding::Model for Model {
        type B = u32;
        type Error = Error;
        type Symbol = u8;

        fn probability(&self, symbol: Option<&Self::Symbol>) -> Result<Range<u32>, Error> {
            match symbol {
                None => Ok(0..1),
                Some(&1) => Ok(1..2),
                Some(&2) => Ok(2..3),
                Some(&3) => Ok(3..4),
                Some(x) => Err(Error(*x)),
            }
        }

        fn symbol(&self, value: u32) -> Option<Self::Symbol> {
            match value {
                0..1 => None,
                1..2 => Some(1),
                2..3 => Some(2),
                3..4 => Some(3),
                _ => unreachable!(),
            }
        }

        fn max_denominator(&self) -> u32 {
            4
        }
    }
}

mod symbolic {
    use std::ops::Range;

    #[derive(Debug, PartialEq, Eq)]
    pub enum Symbol {
        A,
        B,
        C,
    }

    pub struct Model;

    impl arithmetic_coding::Model for Model {
        type B = u32;
        type Error = !;
        type Symbol = Symbol;

        fn probability(&self, symbol: Option<&Self::Symbol>) -> Result<Range<u32>, !> {
            Ok(match symbol {
                None => 0..1,
                Some(&Symbol::A) => 1..2,
                Some(&Symbol::B) => 2..3,
                Some(&Symbol::C) => 3..4,
            })
        }

        fn symbol(&self, value: u32) -> Option<Self::Symbol> {
            match value {
                0..1 => None,
                1..2 => Some(Symbol::A),
                2..3 => Some(Symbol::B),
                3..4 => Some(Symbol::C),
                _ => unreachable!(),
            }
        }

        fn max_denominator(&self) -> u32 {
            4
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    use symbolic::Symbol;

    let precision = default_precision(
        integer::Model
            .max_denominator()
            .max(symbolic::Model.max_denominator()),
    )?;
    let letters = [Symbol::A, Symbol::B, Symbol::C];
    let numbers = [2, 1, 1, 2, 3];

    // Each sequence has its own end symbol. Finish the stream only once.
    let writer = BitWriter::endian(Vec::new(), BigEndian);
    let mut output = encoder::Stream::new(writer, precision)?;
    output
        .with_model(symbolic::Model)?
        .encode_sequence(&letters)?;
    output
        .with_model(integer::Model)?
        .encode_sequence(numbers)?;
    let mut writer = output.finish()?;
    writer.byte_align()?;
    let bytes = writer.into_writer();

    // Reuse the reader's lookahead when changing models.
    let reader = BitReader::endian(bytes.as_slice(), BigEndian);
    let mut input = decoder::Stream::new(reader, precision)?;
    let decoded_letters = input
        .with_model(symbolic::Model)?
        .decode_sequence()
        .collect::<std::io::Result<Vec<_>>>()?;
    let decoded_numbers = input
        .with_model(integer::Model)?
        .decode_sequence()
        .collect::<std::io::Result<Vec<_>>>()?;
    assert_eq!(decoded_letters, letters);
    assert_eq!(decoded_numbers, numbers);
    Ok(())
}
