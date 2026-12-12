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
    panic_on_saturation: bool,
}

/// Configuration for a uniform initial distribution.
#[must_use]
#[derive(Debug)]
pub struct Builder {
    n_symbols: NonZeroUsize,
    max_denominator: u64,
    panic_on_saturation: bool,
}

impl Builder {
    /// Enable a debug assertion on updates after the total reaches the limit.
    pub const fn panic_on_saturation(mut self) -> Self {
        self.panic_on_saturation = true;
        self
    }

    /// Construct the configured model.
    ///
    /// # Errors
    /// The limit must accommodate one count per symbol and one for EOF.
    pub fn build(self) -> Result<FenwickModel, InvalidCounts> {
        let n = crate::validate_size(self.n_symbols, self.max_denominator)?;
        Ok(FenwickModel {
            weights: Weights::new(n),
            max_denominator: self.max_denominator,
            panic_on_saturation: self.panic_on_saturation,
        })
    }
}

impl FenwickModel {
    /// Start every symbol and EOF with one count.
    pub const fn builder(n_symbols: NonZeroUsize, max_denominator: u64) -> Builder {
        Builder {
            n_symbols,
            max_denominator,
            panic_on_saturation: false,
        }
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
        if self.panic_on_saturation {
            debug_assert!(
                self.denominator() < self.max_denominator,
                "hit max denominator!"
            );
        }
        if self.denominator() < self.max_denominator {
            self.weights.update(symbol.copied(), 1);
        }
    }
}

impl FenwickModel {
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
            panic_on_saturation: false,
        })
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
    assert!(FenwickModel::builder(n, 2).build().is_err());
    let mut m = FenwickModel::builder(n, 3).build().unwrap();
    m.update(Some(&1));
    assert_eq!(m.denominator(), 3);
}
