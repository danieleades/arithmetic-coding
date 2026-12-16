use std::{
    marker::PhantomData,
    ops::{Range, RangeInclusive},
};

use crate::{BitStore, Model};

/// The register and interval precision for a stream.
///
/// Every [model](Model) supplies its highest compatible precision.
/// Use [Fixed] to specify an explicit precision instead.
///
/// If the maximum denominator uses `n` bits, the precision must be at least
/// `n + 2` for renormalisation and at most `Register::BITS - n` to leave
/// room for multiplication. The maximum must be positive.
///
/// The compiler evaluates these bounds when building a concrete coder.
/// Run `cargo build` or `cargo test` to check them. `cargo check` alone
/// can skip generic instantiations.
///
/// A 32-bit count leaves too little room in a 64-bit register.
///
/// ```compile_fail,E0080
/// use arithmetic_coding::Precision;
/// use fenwick_model::Order0;
/// const BITS: u32 = Order0::<{ 1 << 31 }>::PRECISION;
/// ```
///
/// Even a small alphabet needs a positive maximum.
///
/// ```compile_fail,E0080
/// use arithmetic_coding::Precision;
/// use fenwick_model::Order0;
/// const BITS: u32 = Order0::<0>::PRECISION;
/// ```
pub trait Precision {
    /// Integer used for interval arithmetic.
    type Register: BitStore;
    /// Number of bits per interval endpoint.
    const PRECISION: u32;
}

// Leave two bits for renormalisation and n bits for the intermediate
// product of the interval width and a cumulative count.
const fn precision_range<M: Model>() -> RangeInclusive<u32> {
    let n = M::MAX_DENOMINATOR.bit_width();
    assert!(n > 0, "maximum denominator must be positive");
    assert!(
        2 * n + 2 <= M::B::BITS,
        "maximum denominator too large for register"
    );
    n + 2..=M::B::BITS - n
}

impl<M: Model> Precision for M {
    type Register = M::B;

    const PRECISION: u32 = *precision_range::<M>().end();
}

/// Check a model's current count before using it in interval arithmetic.
pub fn denominator<M: Model>(model: &M) -> M::B {
    let count = model.denominator();
    assert!(
        count > M::B::ZERO && count <= M::B::from_count(M::MAX_DENOMINATOR),
        "denominator must be positive and at most MAX_DENOMINATOR"
    );
    count
}

/// A stream using register `B` with `N` bits of precision.
///
/// A 64-bit register cannot hold a 64-bit interval and its width.
///
/// ```compile_fail,E0080
/// use arithmetic_coding::{Fixed, encoder, bitstream_io::{BigEndian, BitWriter}};
/// let writer = BitWriter::endian(Vec::new(), BigEndian);
/// let _ = encoder::Stream::<Fixed<u64, 64>, _>::new(writer);
/// ```
///
/// Every new binding must fit. A maximum of 256 needs at least 11 bits
/// of precision, even if the initial counts are small.
///
/// ```compile_fail,E0080
/// use arithmetic_coding::{Fixed, encoder, bitstream_io::{BigEndian, BitWriter}};
/// use fenwick_model::Order0;
/// let writer = BitWriter::endian(Vec::new(), BigEndian);
/// let mut stream = encoder::Stream::<Fixed<u64, 10>, _>::new(writer);
/// let model = Order0::<256>::from_counts(&[1, 2]).unwrap();
/// stream.with_model(model);
/// ```
///
/// At the other end, the same model can use at most 55 bits.
///
/// ```compile_fail,E0080
/// use arithmetic_coding::{Decoder, bitstream_io::{BigEndian, BitReader}};
/// use fenwick_model::Order0;
/// let reader = BitReader::endian(&[][..], BigEndian);
/// let model = Order0::<256>::from_counts(&[1, 2]).unwrap();
/// let _ = Decoder::with_precision::<56>(model, reader);
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Fixed<B, const N: u32>(PhantomData<B>);

impl<B: BitStore, const N: u32> Precision for Fixed<B, N> {
    type Register = B;

    const PRECISION: u32 = N;
}

#[derive(Debug)]
pub struct State<P: Precision> {
    pub low: P::Register,
    pub high: P::Register,
}

impl<B: BitStore, P: Precision<Register = B>> State<P> {
    pub fn new() -> Self {
        const {
            assert!(
                P::PRECISION >= 3 && P::PRECISION < B::BITS,
                "invalid stream precision"
            );
        }
        Self {
            low: B::ZERO,
            high: (B::ONE << P::PRECISION) - B::ONE,
        }
    }

    pub const fn check_model<M: Model<B = B>>() {
        const {
            let range = precision_range::<M>();
            assert!(
                *range.start() <= P::PRECISION,
                "precision too low for model"
            );
            assert!(P::PRECISION <= *range.end(), "precision too high for model");
        }
    }

    pub fn half() -> B {
        B::ONE << (P::PRECISION - 1)
    }

    pub fn quarter() -> B {
        B::ONE << (P::PRECISION - 2)
    }

    pub fn contains_lower_half(&self) -> bool {
        self.low == B::ZERO && self.high >= Self::half()
    }

    pub fn contains_upper_half(&self) -> bool {
        self.low < Self::half() && self.high == (B::ONE << P::PRECISION) - B::ONE
    }

    pub fn scale(&mut self, p: Range<B>, denominator: B) {
        assert!(
            p.start < p.end && p.end <= denominator,
            "probability must return a nonempty range within 0..denominator"
        );
        let range = self.high - self.low + B::ONE;

        self.high = self.low + (range * p.end) / denominator - B::ONE;
        self.low += (range * p.start) / denominator;
    }
}
