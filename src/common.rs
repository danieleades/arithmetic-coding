use std::ops::Range;

use arithmetic_coding_core::BitStore;

use crate::PrecisionError;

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
    pub fn new(precision: u32) -> Result<Self, PrecisionError> {
        if !(2..B::BITS).contains(&precision) {
            return Err(PrecisionError::InvalidPrecision {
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

    pub fn check_model(&self, max: B) -> Result<(), PrecisionError> {
        if max == B::ZERO {
            return Err(PrecisionError::ZeroDenominator);
        }
        if max >= self.denominator_limit {
            return Err(PrecisionError::IncompatibleModel {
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
        let range = self.high - self.low + B::ONE;

        self.high = self.low + (range * p.end) / denominator - B::ONE;
        self.low += (range * p.start) / denominator;
    }
}

pub fn default_precision<B: BitStore>(max: B) -> Result<u32, PrecisionError> {
    if max == B::ZERO {
        return Err(PrecisionError::ZeroDenominator);
    }
    Ok(B::BITS - (max.log2() + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_zero_before_taking_logarithms() {
        assert_eq!(
            default_precision(0u32),
            Err(PrecisionError::ZeroDenominator)
        );
        assert_eq!(
            State::<u32>::new(12).unwrap().check_model(0),
            Err(PrecisionError::ZeroDenominator)
        );
    }

    #[test]
    fn cached_limit_matches_both_precision_constraints() {
        for precision in 2..32 {
            let state = State::<u32>::new(precision).unwrap();
            for shift in 0..32 {
                for max in [1u32 << shift, (1u32 << shift) - 1] {
                    let bits = u32::BITS - max.leading_zeros();
                    assert_eq!(
                        state.check_model(max).is_ok(),
                        max > 0 && bits + 2 <= precision && bits + precision <= 32
                    );
                }
            }
        }
    }
}
