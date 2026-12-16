use arithmetic_coding::{Decoder, Encoder, Fixed, Precision, encoder, one_shot};
use bitstream_io::{BigEndian, BitReader, BitWriter};
use fenwick_model::Order0;

#[test]
fn largest_supported_model_has_one_precision() {
    type Largest = Order0<{ (1 << 31) - 1 }>;
    assert_eq!(Largest::PRECISION, 33);
    let model = Largest::with_symbols(2.try_into().unwrap()).unwrap();
    let writer = BitWriter::endian(Vec::new(), BigEndian);
    let encoder = Encoder::new(model.clone(), writer);
    let (_, stream) = encoder.into_inner();
    let _ = Encoder::with_stream(model.clone(), stream);
    let reader = BitReader::endian(&[][..], BigEndian);
    let _ = Decoder::with_precision::<33>(model, reader);
}

struct Bit;
impl one_shot::Model for Bit {
    type B = u32;
    type Error = !;
    type Symbol = u32;

    const MAX_DENOMINATOR: u64 = 2;

    fn probability(&self, &value: &u32) -> Result<std::ops::Range<u32>, !> {
        Ok(value..value + 1)
    }

    fn symbol(&self, value: u32) -> u32 {
        value
    }
}

#[test]
fn wrapped_and_borrowed_models_preserve_precision() {
    assert_eq!(one_shot::Wrapper::<Bit>::PRECISION, 30);
    assert_eq!(<&mut one_shot::Wrapper<&Bit>>::PRECISION, 30);
    let writer = BitWriter::endian(Vec::new(), BigEndian);
    let mut stream = encoder::Stream::<Fixed<_, 4>, _>::new(writer);
    stream.encode_one(&Bit, &1).unwrap();
}

#[test]
#[should_panic(expected = "probability must return a nonempty range")]
fn one_shot_rejects_a_range_past_the_denominator() {
    let writer = BitWriter::endian(Vec::new(), BigEndian);
    let mut stream = encoder::Stream::<one_shot::Wrapper<Bit>, _>::new(writer);
    stream.encode_one(Bit, &2).unwrap();
}
