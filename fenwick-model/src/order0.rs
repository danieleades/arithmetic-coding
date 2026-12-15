use std::num::NonZeroUsize;

use arithmetic_coding_core::Model;

use super::Weights;
use crate::{InvalidDistribution, InvalidSymbol};

/// One adaptive distribution for all positions, regardless of the preceding
/// symbol.
#[derive(Debug, Clone)]
pub struct Order0 {
    weights: Weights,
    max_denominator: u64,
}

impl Order0 {
    /// Create a model of `size` symbols, each starting with one count.
    ///
    /// EOF also has one count. Counts stop increasing once their total
    /// reaches `max_denominator`.
    ///
    /// # Errors
    /// Returns an error unless `size` is less than `max_denominator`.
    pub fn with_symbols(
        size: NonZeroUsize,
        max_denominator: u64,
    ) -> Result<Self, InvalidDistribution> {
        let n = crate::validate_size(size, max_denominator)?;
        Ok(Self {
            weights: Weights::new(n),
            max_denominator,
        })
    }

    /// Create a model with an initial count for each symbol.
    ///
    /// EOF has one count. Counts stop increasing once their total reaches
    /// `max_denominator`.
    ///
    /// # Errors
    /// Returns an error if `counts` is empty, contains a zero, or sums to
    /// `max_denominator` or more.
    pub fn from_counts(counts: &[u64], max_denominator: u64) -> Result<Self, InvalidDistribution> {
        let total = counts
            .iter()
            .try_fold(1u64, |sum, &x| sum.checked_add(x))
            .ok_or(InvalidDistribution)?;
        if counts.is_empty() || counts.contains(&0) || total > max_denominator {
            return Err(InvalidDistribution);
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

impl Model for Order0 {
    type B = u64;
    type Error = InvalidSymbol;
    type Symbol = usize;

    fn probability(
        &self,
        symbol: Option<&Self::Symbol>,
    ) -> Result<std::ops::Range<Self::B>, Self::Error> {
        match symbol {
            None => Ok(self.weights.range(None)),
            Some(&s) if s < self.weights.len() => Ok(self.weights.range(Some(s))),
            Some(&s) => Err(InvalidSymbol(s)),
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
        assert!(Order0::from_counts(counts, 5).is_err());
    }
    let mut m = Order0::from_counts(&[1, 2], 5).unwrap();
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
    assert!(Order0::with_symbols(n, 2).is_err());
    let mut m = Order0::with_symbols(n, 3).unwrap();
    m.update(Some(&1));
    assert_eq!(m.denominator(), 3);
}
