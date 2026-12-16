use arithmetic_coding::{Fixed, Model, decoder, encoder};
use bitstream_io::{BigEndian, BitReader, BitWrite, BitWriter};
use symbolic::Symbol;

const PRECISION: u32 = 12;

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

        const MAX_DENOMINATOR: u64 = 4;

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

        const MAX_DENOMINATOR: u64 = 4;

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
    }
}

#[test]
fn round_trip() {
    let input1 = vec![Symbol::A, Symbol::B, Symbol::C];
    let input2 = vec![2, 1, 1, 2, 3];

    let buffer = encode2(symbolic::Model, &input1, integer::Model, &input2);

    let (output1, output2) = decode2(symbolic::Model, integer::Model, &buffer);

    assert_eq!(input1, output1);
    assert_eq!(input2, output2);
}

/// Encode two sets of symbols in sequence
fn encode2<M, N>(model1: M, input1: &[M::Symbol], model2: N, input2: &[N::Symbol]) -> Vec<u8>
where
    M: Model<B = N::B>,
    N: Model,
{
    let bitwriter = BitWriter::endian(Vec::default(), BigEndian);

    let mut stream = encoder::Stream::<Fixed<_, PRECISION>, _>::new(bitwriter);
    stream.with_model(model1).encode_sequence(input1).unwrap();
    stream.with_model(model2).encode_sequence(input2).unwrap();
    let mut bitwriter = stream.finish().unwrap();
    bitwriter.byte_align().unwrap();
    bitwriter.into_writer()
}

/// Decode two sets of symbols, in sequence
fn decode2<M, N>(model1: M, model2: N, buffer: &[u8]) -> (Vec<M::Symbol>, Vec<N::Symbol>)
where
    M: Model<B = N::B>,
    N: Model,
{
    let bitreader = BitReader::endian(buffer, BigEndian);

    let mut stream = decoder::Stream::<Fixed<_, PRECISION>, _>::new(bitreader);
    let output1 = stream
        .with_model(model1)
        .decode_sequence()
        .collect::<std::io::Result<_>>()
        .unwrap();
    let output2 = stream
        .with_model(model2)
        .decode_sequence()
        .collect::<std::io::Result<_>>()
        .unwrap();
    (output1, output2)
}
