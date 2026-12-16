//! Exercise finalisation at small precision, where endpoint cases are common.
use std::ops::Range;

use arithmetic_coding::{Decoder, Encoder, fixed_length};
use bitstream_io::{BigEndian, BitReader, BitWrite, BitWriter, BitsWritten};

#[derive(Clone, Copy)]
struct Alphabet {
    // Cumulative frequencies, including zero and the denominator.
    cuts: &'static [u32],
    length: usize,
}

impl fixed_length::Model for Alphabet {
    type B = u32;
    type Error = !;
    type Symbol = usize;

    const MAX_DENOMINATOR: u64 = 11;

    fn probability(&self, &symbol: &usize) -> Result<Range<u32>, !> {
        Ok(self.cuts[symbol]..self.cuts[symbol + 1])
    }

    fn denominator(&self) -> u32 {
        *self.cuts.last().unwrap()
    }

    fn symbol(&self, value: u32) -> usize {
        self.cuts.partition_point(|&x| x <= value) - 1
    }

    fn length(&self) -> usize {
        self.length
    }
}

fn decode(model: Alphabet, bytes: &[u8]) -> Vec<usize> {
    let reader = BitReader::endian(bytes, BigEndian);
    Decoder::with_precision::<6>(fixed_length::Wrapper::new(model), reader)
        .decode_sequence()
        .map(Result::unwrap)
        .collect()
}

#[derive(Clone, Copy)]
enum Finish {
    Ordinary,
    FollowedByOnes,
    ImplicitZeros,
}

fn encode_into<W: BitWrite>(model: Alphabet, input: &[usize], finish: Finish, writer: W) -> W {
    let mut encoder = Encoder::with_precision::<6>(fixed_length::Wrapper::new(model), writer);
    encoder.encode_sequence(input).unwrap();
    if matches!(finish, Finish::ImplicitZeros) {
        encoder.finish_with_implicit_zeros().unwrap()
    } else {
        encoder.finish().unwrap()
    }
}

fn encode(model: Alphabet, input: &[usize], finish: Finish) -> Vec<u8> {
    let writer = BitWriter::endian(Vec::new(), BigEndian);
    let mut writer = encode_into(model, input, finish, writer);
    if matches!(finish, Finish::FollowedByOnes) {
        // Start the suffix at the very next bit, even inside a byte.
        for _ in 0..8 {
            writer.write_bit(true).unwrap();
        }
    }
    writer.byte_align().unwrap();
    writer.into_writer()
}

// Equal thirds at six bits of precision. Count bits before byte alignment,
// since padding can hide a longer ending even when the bytes match exactly.
#[test_case::test_case(&[0], &[0x20], (2, &[0x00]), (1, &[0x00]); "lower third")]
#[test_case::test_case(&[1], &[0x60], (3, &[0x60]), (1, &[0x80]); "middle third")]
#[test_case::test_case(&[2], &[0xc0], (2, &[0xc0]), (2, &[0xc0]); "upper third")]
#[test_case::test_case(&[0; 5], &[0x00, 0x40], (8, &[0x00]), (8, &[0x00]); "exact byte")]
#[test_case::test_case(
    &[0, 1, 2, 0, 1], &[0x2f, 0x80], (9, &[0x2f, 0x80]), (4, &[0x30]);
    "implicit zeros save a byte"
)]
#[test_case::test_case(
    &[0, 0, 1, 1, 2, 0, 2], &[0x0e, 0x68], (11, &[0x0e, 0x60]), (11, &[0x0e, 0x60]);
    "shorter within a byte"
)]
fn golden_encodings(
    input: &[usize],
    legacy: &[u8],
    ordinary: (u32, &[u8]),
    implicit: (u32, &[u8]),
) {
    let model = Alphabet {
        cuts: &[0, 1, 2, 3],
        length: input.len(),
    };
    assert_eq!(decode(model, legacy), input);
    for (finish, (bits, bytes)) in [
        (Finish::Ordinary, ordinary),
        (Finish::ImplicitZeros, implicit),
    ] {
        let counter = encode_into(model, input, finish, BitsWritten::<u32>::new());
        assert_eq!(counter.written(), bits);
        assert_eq!(encode(model, input, finish), bytes);
        assert_eq!(decode(model, bytes), input);
    }
}

#[test]
fn binary_payload_ends_at_the_last_data_bit() {
    let model = Alphabet {
        cuts: &[0, 1, 2],
        length: 8,
    };
    for byte in 0..=u8::MAX {
        let symbols = (0..8)
            .rev()
            .map(|i| usize::from((byte >> i) & 1))
            .collect::<Vec<_>>();
        assert_eq!(encode(model, &symbols, Finish::Ordinary), [byte]);
        assert_eq!(encode(model, &symbols, Finish::ImplicitZeros), [byte]);
        // Legacy flush appended 01 followed by six padding bits.
        assert_eq!(decode(model, &[byte, 0x40]), symbols);
    }
}

#[test]
fn a_whole_half_needs_only_one_termination_bit() {
    let model = Alphabet {
        cuts: &[0, 1, 2, 3],
        length: 1,
    };
    // Each outer third emits one data bit. Appending ones immediately
    // after finishing exposes the exact boundary, even within a byte.
    assert_eq!(
        encode(model, &[0], Finish::FollowedByOnes),
        [0b0011_1111, 0b1100_0000]
    );
    assert_eq!(
        encode(model, &[2], Finish::FollowedByOnes),
        [0xff, 0b1100_0000]
    );
}

#[test]
fn no_information_can_take_zero_bytes() {
    let model = Alphabet {
        cuts: &[0, 1],
        length: 3,
    };
    assert_eq!(encode(model, &[0; 3], Finish::Ordinary), []);
    assert_eq!(decode(model, &[]), [0; 3]);
}

#[test]
fn deferred_bits_still_matter_after_returning_to_full_width() {
    // Each middle symbol rescales the middle half to the full interval.
    // The writer stays byte aligned throughout, with 256 complements due.
    let model = Alphabet {
        cuts: &[0, 1, 3, 4],
        length: 256,
    };
    let input = [1; 256];
    let ordinary = encode(model, &input, Finish::Ordinary);
    assert_eq!(ordinary.len(), 33);
    assert_eq!(decode(model, &ordinary), input);
    let compact = encode(model, &input, Finish::ImplicitZeros);
    assert_eq!(compact, [0x80]);
    assert_eq!(decode(model, &compact), input);
    assert_ne!(decode(model, &[0x80, 0xff]), input);
}

#[test]
fn every_short_ternary_message_round_trips() {
    for cuts in [&[0, 1, 2, 3], &[0, 1, 3, 4], &[0, 2, 5, 11]] {
        let model = Alphabet { cuts, length: 7 };
        for mut rank in 0..3_usize.pow(7) {
            let input: [usize; 7] = std::array::from_fn(|_| {
                let digit = rank % 3;
                rank /= 3;
                digit
            });
            let ordinary = encode(model, &input, Finish::Ordinary);
            let compact = encode(model, &input, Finish::ImplicitZeros);
            assert!(compact.len() <= ordinary.len());
            assert_eq!(decode(model, &ordinary), input);
            assert_eq!(decode(model, &compact), input);
            assert_eq!(
                decode(model, &encode(model, &input, Finish::FollowedByOnes)),
                input
            );
        }
    }
}

#[test]
fn complete_buffers_respect_output_limits() {
    use arithmetic_coding::buffer::{DecodeError, decode_from_slice, encode_to_vec};
    for input in [&[][..], &[0], &[1, 0, 1], &[1; 8], &[0; 9]] {
        let model = || {
            fixed_length::Wrapper::new(Alphabet {
                cuts: &[0, 1, 2],
                length: input.len(),
            })
        };
        let bytes = encode_to_vec(model(), input).unwrap();
        assert_eq!(bytes.len(), input.len().div_ceil(8));
        assert_eq!(
            decode_from_slice(model(), &bytes, input.len()).unwrap(),
            input
        );
        if !input.is_empty() {
            let limit = input.len() - 1;
            assert!(matches!(
                decode_from_slice(model(), &bytes, limit),
                Err(DecodeError::SymbolLimit { max_symbols }) if max_symbols == limit
            ));
        }
    }
}

#[test]
#[should_panic(expected = "probability must return a nonempty range")]
fn reject_empty_probability_range_before_scaling() {
    let model = Alphabet {
        cuts: &[0, 1, 1, 2],
        length: 1,
    };
    encode(model, &[1], Finish::Ordinary);
}
