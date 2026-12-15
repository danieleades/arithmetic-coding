//! Choose a predictor while coding each four-bit sample (issue #34).
//! The decoder knows the sample count from the enclosing image dimensions.

use std::{io, ops::Range};

use arithmetic_coding::{decoder, encoder, one_shot};
use bitstream_io::{BigEndian, BitReader, BitWrite, BitWriter};

#[derive(Clone, Copy, PartialEq)]
enum Predictor {
    Repeat,
    Step,
    Offset,
    Literal,
}

use Predictor::{Literal, Offset, Repeat, Step};

const TAG: Alphabet<'static, Predictor> = Alphabet(&[Repeat, Step, Offset, Literal]);
const STEP: Alphabet<'static, i8> = Alphabet(&[-1, 1]);
const NEGATIVE: Alphabet<'static, bool> = Alphabet(&[false, true]);
const DISTANCE: Alphabet<'static, u8> = Alphabet(&[2, 3, 4]);
const SAMPLE: Alphabet<'static, u8> =
    Alphabet(&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // SAMPLE has the largest alphabet of all the fields.
    let precision =
        arithmetic_coding::default_precision(one_shot::Model::max_denominator(&SAMPLE))?;
    let samples = [0u8, 1, 4, 4, 2, 15, 14, 0];
    let writer = BitWriter::endian(Vec::new(), BigEndian);
    let mut output = encoder::Stream::new(writer, precision)?;
    let mut previous = 0u8;

    for sample in samples {
        let distance = sample.abs_diff(previous);
        match distance {
            0 => output.encode_one(TAG, &Repeat)?,
            1 => {
                output.encode_one(TAG, &Step)?;
                let step = if sample < previous { -1 } else { 1 };
                output.encode_one(STEP, &step)?;
            }
            2..=4 => {
                output.encode_one(TAG, &Offset)?;
                output.encode_one(NEGATIVE, &(sample < previous))?;
                output.encode_one(DISTANCE, &distance)?;
            }
            _ => {
                output.encode_one(TAG, &Literal)?;
                output.encode_one(SAMPLE, &sample)?;
            }
        }
        previous = sample;
    }

    let mut writer = output.finish()?;
    writer.byte_align()?;
    let bytes = writer.into_writer();
    let reader = BitReader::endian(bytes.as_slice(), BigEndian);
    let mut input = decoder::Stream::new(reader, precision)?;
    let mut previous = 0u8;

    // Read the tag before deciding which distributions to use next.
    for expected in samples {
        let sample = match input.decode_one(TAG)? {
            Repeat => previous,
            Step => previous
                .checked_add_signed(input.decode_one(STEP)?)
                .filter(|&v| v < 16)
                .ok_or("prediction outside the four-bit range")?,
            Offset => {
                let negative = input.decode_one(NEGATIVE)?;
                let distance = input.decode_one(DISTANCE)?;
                if negative {
                    previous.checked_sub(distance)
                } else {
                    previous.checked_add(distance)
                }
                .filter(|&v| v < 16)
                .ok_or("prediction outside the four-bit range")?
            }
            Literal => input.decode_one(SAMPLE)?,
        };
        assert_eq!(sample, expected);
        previous = sample;
    }
    Ok(())
}

// Each field uses a small uniform alphabet. The predictor logic lives entirely
// in the loops above. Replace any alphabet with a more accurate distribution.
struct Alphabet<'a, T>(&'a [T]);

impl<T: Copy + PartialEq> one_shot::Model for Alphabet<'_, T> {
    type B = u32;
    type Error = io::Error;
    type Symbol = T;

    fn max_denominator(&self) -> u32 {
        u32::try_from(self.0.len()).unwrap()
    }

    fn probability(&self, symbol: &T) -> io::Result<Range<u32>> {
        let index = self
            .0
            .iter()
            .position(|s| s == symbol)
            .ok_or(io::ErrorKind::InvalidInput)?;
        let start = u32::try_from(index).unwrap();
        Ok(start..start + 1)
    }

    fn symbol(&self, value: u32) -> T {
        self.0[value as usize]
    }
}
