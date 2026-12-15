#![doc = include_str!("../README.md")]

use std::ops::Range;

mod order0;
mod order1;

pub use order0::Order0;
pub use order1::Order1;

/// The alphabet is too large or the initial counts are invalid.
///
/// A uniform alphabet must fit in memory and have fewer symbols than
/// `max_denominator`, leaving room for EOF.
///
/// Every symbol needs a positive count, and one count is reserved for EOF.
/// The counts must therefore be nonempty, positive and sum to less than
/// `max_denominator`.
#[derive(Debug, thiserror::Error)]
#[error("alphabet too large or invalid counts for the maximum denominator")]
pub struct InvalidDistribution;

const fn validate_size(
    size: std::num::NonZeroUsize,
    limit: u64,
) -> Result<usize, InvalidDistribution> {
    let n = size.get();
    if n as u64 >= limit || n >= isize::MAX as usize / size_of::<u64>() {
        return Err(InvalidDistribution);
    }
    Ok(n)
}

/// A wrapper around a vector of fenwick counts, with one additional weight for
/// EOF.
#[derive(Debug, Clone)]
struct Weights {
    fenwick_counts: Vec<u64>,
    total: u64,
}

impl Weights {
    fn new(n: usize) -> Self {
        // we add one extra value here to account for the EOF
        let mut fenwick_counts = vec![0; n + 1];

        for i in 0..fenwick_counts.len() {
            fenwick::array::update(&mut fenwick_counts, i, 1);
        }

        let total = fenwick_counts.len() as u64;
        Self {
            fenwick_counts,
            total,
        }
    }

    fn update(&mut self, i: Option<usize>, delta: u64) {
        let index = i.map_or_default(|i| i + 1);
        fenwick::array::update(&mut self.fenwick_counts, index, delta);
        self.total += delta;
    }

    fn prefix_sum(&self, i: Option<usize>) -> u64 {
        let index = i.map_or_default(|i| i + 1);
        fenwick::array::prefix_sum(&self.fenwick_counts, index)
    }

    fn range(&self, i: Option<usize>) -> Range<u64> {
        let index = i.map_or_default(|i| i + 1);

        let upper = fenwick::array::prefix_sum(&self.fenwick_counts, index);

        let lower = if index == 0 {
            0
        } else {
            fenwick::array::prefix_sum(&self.fenwick_counts, index - 1)
        };
        lower..upper
    }

    const fn len(&self) -> usize {
        self.fenwick_counts.len() - 1
    }

    fn symbol(&self, prefix_sum: u64) -> Option<usize> {
        if prefix_sum < self.prefix_sum(None) {
            return None;
        }

        // we seek the lowest number i such that prefix_sum(i) > prefix_sum
        let mut low = 0;
        let mut high = self.len();
        // Ensure the search range is valid (low < high)
        debug_assert!(low < high, "Invalid search range");

        // Verify that prefix_sum is within the valid range of cumulative
        // weights
        debug_assert!(
            prefix_sum < self.prefix_sum(Some(high - 1)),
            "'prefix_sum' is out of bounds"
        );
        while low + 1 < high {
            let i = (low + high - 1) / 2;
            if self.prefix_sum(Some(i)) > prefix_sum {
                // i could be our answer, so set high just above it.
                high = i + 1;
            } else {
                // i could not be our answer, so set low just above it.
                low = i + 1;
            }
        }
        Some(low)
    }

    const fn total(&self) -> u64 {
        self.total
    }
}

/// A symbol outside the model's alphabet.
///
/// Symbols are numbered from zero, so the field is at least the alphabet
/// size.
#[derive(Debug, thiserror::Error)]
#[error("symbol {0} is outside the alphabet")]
pub struct InvalidSymbol(pub usize);

#[cfg(test)]
mod tests {
    use super::Weights;

    #[test]
    fn total() {
        let weights = Weights::new(3);
        assert_eq!(weights.total(), 4);
    }

    #[test]
    fn range() {
        let weights = Weights::new(3);
        assert_eq!(weights.range(None), 0..1);
        assert_eq!(weights.range(Some(0)), 1..2);
        assert_eq!(weights.range(Some(1)), 2..3);
        assert_eq!(weights.range(Some(2)), 3..4);
    }

    #[test]
    #[should_panic(expected = "index out of bounds: the len is 4 but the index is 4")]
    fn range_out_of_bounds() {
        let weights = Weights::new(3);
        weights.range(Some(3));
    }

    #[test]
    fn symbol() {
        let weights = Weights::new(3);
        assert_eq!(weights.symbol(0), None);
        assert_eq!(weights.symbol(1), Some(0));
        assert_eq!(weights.symbol(2), Some(1));
        assert_eq!(weights.symbol(3), Some(2));
    }

    // This precondition is checked by a debug assertion.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "'prefix_sum' is out of bounds")]
    fn symbol_out_of_bounds() {
        let weights = Weights::new(3);
        weights.symbol(4);
    }
}
