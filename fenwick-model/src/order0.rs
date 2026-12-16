use std::num::NonZeroUsize;

use arithmetic_coding_core::Model;

use super::Weights;
use crate::{InvalidDistribution, InvalidSymbol};

/// One adaptive distribution for all positions, regardless of the preceding
/// symbol.
#[derive(Debug, Clone)]
pub struct Order0<const MAX: u64> {
    weights: Weights,
}

impl<const MAX: u64> Order0<MAX> {
    /// Create a model of `size` symbols, each starting with one count.
    ///
    /// EOF also has one count. Counts stop increasing once their total
    /// reaches `MAX`.
    ///
    /// # Errors
    /// Returns an error unless `size` is less than `MAX`.
    pub fn with_symbols(size: NonZeroUsize) -> Result<Self, InvalidDistribution> {
        let n = crate::validate_size(size, MAX)?;
        Ok(Self {
            weights: Weights::new(n),
        })
    }

    /// Create a model with an initial count for each symbol.
    ///
    /// EOF has one count. Counts stop increasing once their total reaches
    /// `MAX`.
    ///
    /// # Errors
    /// Returns an error if `counts` is empty, contains a zero, or sums to
    /// `MAX` or more.
    pub fn from_counts(counts: &[u64]) -> Result<Self, InvalidDistribution> {
        let total = counts
            .iter()
            .try_fold(1u64, |sum, &x| sum.checked_add(x))
            .ok_or(InvalidDistribution)?;
        if counts.is_empty() || counts.contains(&0) || total > MAX {
            return Err(InvalidDistribution);
        }
        let mut weights = Weights::new(counts.len());
        for (i, &count) in counts.iter().enumerate() {
            weights.update(Some(i), count - 1);
        }
        Ok(Self { weights })
    }
}

impl<const MAX: u64> Model for Order0<MAX> {
    type B = u64;
    type Error = InvalidSymbol;
    type Symbol = usize;

    const MAX_DENOMINATOR: u64 = MAX;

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

    fn symbol(&self, value: Self::B) -> Option<Self::Symbol> {
        self.weights.symbol(value)
    }

    fn denominator(&self) -> Self::B {
        self.weights.total()
    }

    fn update(&mut self, symbol: Option<&Self::Symbol>) {
        if self.denominator() < MAX {
            self.weights.update(symbol.copied(), 1);
        }
    }
}

#[test]
fn seeded_distribution() {
    for counts in [&[][..], &[0], &[u64::MAX], &[5]] {
        assert!(Order0::<5>::from_counts(counts).is_err());
    }
    let mut m = Order0::<5>::from_counts(&[1, 2]).unwrap();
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
    assert!(Order0::<2>::with_symbols(n).is_err());
    let mut m = Order0::<3>::with_symbols(n).unwrap();
    m.update(Some(&1));
    assert_eq!(m.denominator(), 3);
}
