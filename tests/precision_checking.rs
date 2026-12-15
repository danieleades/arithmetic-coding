use std::{io::Cursor, ops::Range};

use arithmetic_coding::{Decoder, Encoder, decoder, encoder};
use arithmetic_coding_core::one_shot;
use bitstream_io::{BigEndian, BitReader, BitWriter};

#[derive(Copy, Clone)]
struct SmallModel;
impl one_shot::Model for SmallModel {
    type B = u64;
    type Error = !;
    type Symbol = u64;

    fn probability(&self, &value: &Self::Symbol) -> Result<Range<Self::B>, Self::Error> {
        #[allow(clippy::range_plus_one)]
        Ok(value..value + 1)
    }

    fn max_denominator(&self) -> Self::B {
        2
    }

    fn symbol(&self, value: Self::B) -> Self::Symbol {
        value
    }
}

#[derive(Copy, Clone)]
struct BigModel;
impl one_shot::Model for BigModel {
    type B = u64;
    type Error = !;
    type Symbol = u64;

    fn probability(&self, &value: &Self::Symbol) -> Result<Range<Self::B>, Self::Error> {
        #[allow(clippy::range_plus_one)]
        Ok(value..value + 1)
    }

    fn max_denominator(&self) -> Self::B {
        u64::from(u32::MAX) / 2
    }

    fn symbol(&self, value: Self::B) -> Self::Symbol {
        value
    }
}

// this is one bit short of what it must be
const PRECISION: u32 = 32;

#[test]
fn encoder_new_selects_precision() {
    Encoder::new(
        one_shot::Wrapper::new(BigModel),
        &mut BitWriter::endian(Vec::new(), BigEndian),
    )
    .unwrap();
}

#[test]
fn encoder_with_precision_rejects_invalid_model() {
    assert!(
        Encoder::with_precision(
            one_shot::Wrapper::new(BigModel),
            &mut BitWriter::endian(Vec::new(), BigEndian),
            PRECISION,
        )
        .is_err()
    );
}

#[test]
fn encoder_with_stream_rejects_invalid_model() {
    assert!(
        Encoder::with_stream(
            one_shot::Wrapper::new(BigModel),
            encoder::Stream::new(&mut BitWriter::endian(Vec::new(), BigEndian), PRECISION).unwrap(),
        )
        .is_err()
    );
}

#[test]
fn encoder_rejects_incompatible_binding_without_losing_stream() {
    let mut writer = BitWriter::endian(Vec::new(), BigEndian);
    let encoder =
        Encoder::with_precision(one_shot::Wrapper::new(SmallModel), &mut writer, PRECISION)
            .unwrap();

    let (original, mut stream) = encoder.into_inner();
    assert!(stream.with_model(one_shot::Wrapper::new(BigModel)).is_err());
    stream.with_model(original).unwrap();
}

#[test]
fn decoder_new_selects_precision() {
    Decoder::new(
        one_shot::Wrapper::new(BigModel),
        BitReader::endian(Cursor::new(&[]), BigEndian),
    )
    .unwrap();
}

#[test]
fn decoder_with_precision_rejects_invalid_model() {
    assert!(
        Decoder::with_precision(
            one_shot::Wrapper::new(BigModel),
            BitReader::endian(Cursor::new(&[]), BigEndian),
            PRECISION,
        )
        .is_err()
    );
}

#[test]
fn decoder_with_stream_rejects_invalid_model() {
    assert!(
        Decoder::with_stream(
            one_shot::Wrapper::new(BigModel),
            decoder::Stream::new(BitReader::endian(Cursor::new(&[]), BigEndian), PRECISION)
                .unwrap(),
        )
        .is_err()
    );
}

#[test]
fn decoder_rejects_incompatible_binding_without_losing_stream() {
    let decoder = Decoder::with_precision(
        one_shot::Wrapper::new(SmallModel),
        BitReader::endian(Cursor::new(&[]), BigEndian),
        PRECISION,
    )
    .unwrap();

    let (original, mut stream) = decoder.into_inner();
    assert!(stream.with_model(one_shot::Wrapper::new(BigModel)).is_err());
    stream.with_model(original).unwrap();
}

#[test]
fn precision_cannot_shift_out_the_entire_register() {
    assert!(encoder::Stream::<u32, _>::new(BitWriter::endian(Vec::new(), BigEndian), 32).is_err());
}

#[test]
fn precision_must_represent_quarters() {
    assert!(decoder::Stream::<u32, _>::new(BitReader::endian(&[][..], BigEndian), 1).is_err());
}

#[test]
fn default_precision_is_usable_or_explains_why_no_precision_fits() {
    use arithmetic_coding::{ConfigError, default_precision};
    assert_eq!(default_precision(0u32), Err(ConfigError::ZeroDenominator));
    assert_eq!(default_precision(32767u32), Ok(17));
    for max in [32768u32, 65536, u32::MAX] {
        assert_eq!(
            default_precision(max),
            Err(ConfigError::ModelTooLarge {
                bits: 32,
                denominator_bits: max.bit_width(),
            })
        );
    }
}

#[test]
fn incompatible_precision_reports_the_valid_range() {
    use arithmetic_coding::ConfigError;
    let mut stream =
        encoder::Stream::new(BitWriter::endian(Vec::new(), BigEndian), PRECISION).unwrap();
    let error = stream.encode_one(BigModel, &0).unwrap_err();
    assert!(matches!(
        error,
        arithmetic_coding::Error::Config(ConfigError::IncompatibleModel {
            precision: 32,
            bits: 64,
            denominator_bits: 31,
        })
    ));
    assert!(error.to_string().contains("33..=33"));
}

#[test]
#[should_panic(expected = "probability must return a nonempty range")]
fn one_shot_rejects_a_range_past_the_denominator() {
    let mut stream =
        encoder::Stream::new(BitWriter::endian(Vec::new(), BigEndian), PRECISION).unwrap();
    stream.encode_one(SmallModel, &2).unwrap();
}
