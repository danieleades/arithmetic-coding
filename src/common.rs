use std::ops::Range;

use arithmetic_coding_core::BitStore;

use crate::ConfigError;

#[derive(Debug)]
pub struct State<B: BitStore> {
    pub precision: u32,
    denominator_limit: B,
    pub low: B,
    pub high: B,
}

impl<B> State<B>
where
    B: BitStore,
{
    pub fn new(precision: u32) -> Result<Self, ConfigError> {
        if !(2..B::BITS).contains(&precision) {
            return Err(ConfigError::InvalidPrecision {
                precision,
                bits: B::BITS,
            });
        }
        // Reserve two interval bits for renormalisation. The product of
        // the full range and the denominator must also fit in the register.
        let denominator_limit = B::ONE << (precision - 2).min(B::BITS - precision);
        let low = B::ZERO;
        let high = (B::ONE << precision) - B::ONE;

        Ok(Self {
            precision,
            denominator_limit,
            low,
            high,
        })
    }

    pub fn check_model(&self, max: B) -> Result<(), ConfigError> {
        if max == B::ZERO {
            return Err(ConfigError::ZeroDenominator);
        }
        if max >= self.denominator_limit {
            let denominator_bits = checked_width(max)?;
            return Err(ConfigError::IncompatibleModel {
                denominator_bits,
                precision: self.precision,
                bits: B::BITS,
            });
        }
        Ok(())
    }

    pub fn half(&self) -> B {
        B::ONE << (self.precision - 1)
    }

    pub fn quarter(&self) -> B {
        B::ONE << (self.precision - 2)
    }

    pub fn three_quarter(&self) -> B {
        self.half() + self.quarter()
    }

    pub fn contains_lower_half(&self) -> bool {
        self.low == B::ZERO && self.high >= self.half()
    }

    pub fn contains_upper_half(&self) -> bool {
        self.low < self.half() && self.high == (B::ONE << self.precision) - B::ONE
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

/// Return the highest precision compatible with `max_denominator`, as used
/// by [`Encoder::new`](crate::Encoder::new) and [`Decoder::new`](crate::Decoder::new).
///
/// # Precision
///
/// The coder represents the endpoints of its interval in the low `precision`
/// bits of `B`, the [`BitStore`] type. The register width is
/// [`BitStore::BITS`], the total number of bits in `B`. Higher precision
/// reduces rounding error when splitting the interval. Encoding and decoding
/// must use the same precision.
///
/// A maximum denominator with bit width `n` requires
/// `n + 2 <= precision <= B::BITS - n`. The lower bound reserves two bits
/// for renormalisation. The upper bound leaves room to multiply the interval
/// width by a cumulative count without overflowing.
///
/// For a stream with several models, pass the largest maximum denominator
/// to this function.
///
/// # Errors
/// Returns an error if the maximum denominator is zero or no precision
/// can accommodate it in `B`.
pub fn default_precision<B: BitStore>(max_denominator: B) -> Result<u32, ConfigError> {
    Ok(B::BITS - checked_width(max_denominator)?)
}

fn checked_width<B: BitStore>(max: B) -> Result<u32, ConfigError> {
    if max == B::ZERO {
        return Err(ConfigError::ZeroDenominator);
    }
    let denominator_bits = max.log2() + 1;
    if denominator_bits + 2 > B::BITS - denominator_bits {
        return Err(ConfigError::ModelTooLarge {
            bits: B::BITS,
            denominator_bits,
        });
    }
    Ok(denominator_bits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_zero_before_taking_logarithms() {
        assert_eq!(default_precision(0u32), Err(ConfigError::ZeroDenominator));
        assert_eq!(
            State::<u32>::new(12).unwrap().check_model(0),
            Err(ConfigError::ZeroDenominator)
        );
    }

    #[test]
    fn cached_limit_matches_both_precision_constraints() {
        for precision in 2..32 {
            let state = State::<u32>::new(precision).unwrap();
            for shift in 0..32 {
                for max in [1u32 << shift, (1u32 << shift) - 1] {
                    let bits = max.bit_width();
                    assert_eq!(
                        state.check_model(max).is_ok(),
                        max > 0 && bits + 2 <= precision && bits + precision <= 32
                    );
                }
            }
        }
    }
}
