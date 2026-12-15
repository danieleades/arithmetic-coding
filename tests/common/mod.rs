use arithmetic_coding::{Decoder, Encoder, Model};
use bitstream_io::{BigEndian, BitReader, BitWrite, BitWriter};

pub fn round_trip<M>(model: M, input: &[M::Symbol])
where
    M: Model + Clone,
    M::Symbol: PartialEq + std::fmt::Debug,
{
    let buffer = encode(model.clone(), input);
    let output = decode(model, &buffer);

    assert_eq!(input, output.as_slice());
}

fn encode<M>(model: M, input: &[M::Symbol]) -> Vec<u8>
where
    M: Model,
{
    let bitwriter = BitWriter::endian(Vec::new(), BigEndian);
    let mut encoder = Encoder::new(model, bitwriter).unwrap();

    encoder.encode_sequence(input).unwrap();
    let mut bitwriter = encoder.finish().unwrap();
    bitwriter.byte_align().unwrap();

    bitwriter.into_writer()
}

fn decode<M>(model: M, buffer: &[u8]) -> Vec<M::Symbol>
where
    M: Model,
{
    let bitreader = BitReader::endian(buffer, BigEndian);
    let mut decoder = Decoder::new(model, bitreader).unwrap();

    decoder.decode_sequence().map(Result::unwrap).collect()
}
