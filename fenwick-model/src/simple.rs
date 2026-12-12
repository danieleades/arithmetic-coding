//! Adaptive counts for a single alphabet.

use std::num::NonZeroUsize;

use arithmetic_coding_core::Model;

use super::Weights;
use crate::{InvalidCounts, ValueError};

/// An adaptive distribution over consecutive symbols starting at zero.
#[derive(Debug, Clone)]
pub struct FenwickModel {
    weights: Weights,
    max_denominator: u64,
}

impl FenwickModel {
    /// Start each symbol and EOF with one count.
    /// Counts stop increasing when the total reaches the limit.
    ///
    /// # Errors
    /// The limit must accommodate the alphabet and one count for EOF.
    pub fn with_symbols(size: NonZeroUsize, max_denominator: u64) -> Result<Self, InvalidCounts> {
        let n = crate::validate_size(size, max_denominator)?;
        Ok(Self {
            weights: Weights::new(n),
            max_denominator,
        })
    }

    /// Start with one positive count per symbol and reserve one count for EOF.
    /// Counts stop increasing once their sum reaches the limit.
    ///
    /// # Errors
    /// Rejects empty alphabets, zero counts and totals exceeding the limit.
    pub fn from_counts(counts: &[u64], max_denominator: u64) -> Result<Self, InvalidCounts> {
        let total = counts
            .iter()
            .try_fold(1u64, |sum, &x| sum.checked_add(x))
            .ok_or(InvalidCounts)?;
        if counts.is_empty() || counts.contains(&0) || total > max_denominator {
            return Err(InvalidCounts);
        }
        let mut weights = Weights::new(counts.len());
        for (i, &count) in counts.iter().enumerate() {
            weights.update(Some(i), count - 1);
        }
        Ok(Self {
            weights,
            max_denominator,
        })
    }
}

impl Model for FenwickModel {
    type B = u64;
    type Symbol = usize;
    type ValueError = ValueError;

    fn probability(
        &self,
        symbol: Option<&Self::Symbol>,
    ) -> Result<std::ops::Range<Self::B>, Self::ValueError> {
        match symbol {
            None => Ok(self.weights.range(None)),
            Some(&s) if s < self.weights.len() => Ok(self.weights.range(Some(s))),
            Some(&s) => Err(ValueError(s)),
        }
    }

    fn max_denominator(&self) -> Self::B {
        self.max_denominator
    }

    fn symbol(&self, value: Self::B) -> Option<Self::Symbol> {
        self.weights.symbol(value)
    }

    fn denominator(&self) -> Self::B {
        self.weights.total()
    }

    fn update(&mut self, symbol: Option<&Self::Symbol>) {
        if self.denominator() < self.max_denominator {
            self.weights.update(symbol.copied(), 1);
        }
    }
}

#[test]
fn seeded_distribution() {
    for counts in [&[][..], &[0], &[u64::MAX], &[5]] {
        assert!(FenwickModel::from_counts(counts, 5).is_err());
    }
    let mut m = FenwickModel::from_counts(&[1, 2], 5).unwrap();
    assert_eq!(m.probability(Some(&1)).unwrap(), 2..4);
    m.update(Some(&0));
    m.update(None);
    assert_eq!(m.denominator(), 5);
    assert_eq!(m.symbol(2), Some(0));
    assert_eq!(m.symbol(3), Some(1));
}

#[test]
fn uniform_budget_includes_eof() {
    let n = NonZeroUsize::new(2).unwrap();
    assert!(FenwickModel::with_symbols(n, 2).is_err());
    let mut m = FenwickModel::with_symbols(n, 3).unwrap();
    m.update(Some(&1));
    assert_eq!(m.denominator(), 3);
}
