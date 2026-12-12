//! Adaptive counts for a single alphabet.

use arithmetic_coding_core::Model;

use super::Weights;
use crate::ValueError;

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
    model: FenwickModel,
}

impl Builder {
    fn new(n_symbols: usize, max_denominator: u64) -> Self {
        let weights = Weights::new(n_symbols);
        let model = FenwickModel {
            weights,
            max_denominator,
            panic_on_saturation: false,
        };
        Self { model }
    }

    /// Enable a debug assertion on updates after the total reaches the limit.
    pub const fn panic_on_saturation(mut self) -> Self {
        self.model.panic_on_saturation = true;
        self
    }

    #[must_use]
    /// Construct the configured model.
    pub fn build(self) -> FenwickModel {
        self.model
    }
}

impl FenwickModel {
    /// Start every symbol and EOF with one count.
    ///
    /// # Panics
    /// Panics for an empty alphabet or a limit too small for the initial
    /// counts.
    pub fn builder(n_symbols: usize, max_denominator: u64) -> Builder {
        assert!(n_symbols > 0 && (n_symbols as u64) < max_denominator);
        Builder::new(n_symbols, max_denominator)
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

/// The initial distribution cannot be represented within its count budget.
#[derive(Debug, thiserror::Error)]
#[error("expected nonempty positive counts with room for one EOF count")]
pub struct InvalidCounts;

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
