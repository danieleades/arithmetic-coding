use std::num::NonZeroUsize;

use arithmetic_coding_core::Model;

use super::Weights;
use crate::{InvalidDistribution, InvalidSymbol};

/// An adaptive distribution for each preceding symbol.
///
/// The first symbol and the symbol after each EOF share a table.
/// Each table stops learning once its total reaches `max_denominator`.
/// Storage grows quadratically with the alphabet size.
#[derive(Debug, Clone)]
pub struct Order1 {
    contexts: Vec<Weights>,
    current_context: usize,
    max_denominator: u64,
}

impl Order1 {
    /// Create a model of `size` symbols, with a table for each previous
    /// symbol and one for the start of a sequence.
    ///
    /// Every table starts with one count per symbol and one for EOF.
    ///
    /// # Errors
    /// Returns an error unless `size` is less than `max_denominator`.
    pub fn with_symbols(
        size: NonZeroUsize,
        max_denominator: u64,
    ) -> Result<Self, InvalidDistribution> {
        let symbols = crate::validate_size(size, max_denominator)?;
        if symbols >= isize::MAX as usize / size_of::<Weights>() {
            return Err(InvalidDistribution);
        }
        let mut contexts = Vec::with_capacity(symbols + 1);

        for _ in 0..=symbols {
            contexts.push(Weights::new(symbols));
        }

        Ok(Self {
            contexts,
            current_context: 0,
            max_denominator,
        })
    }

    fn context(&self) -> &Weights {
        &self.contexts[self.current_context]
    }

    fn context_mut(&mut self) -> &mut Weights {
        &mut self.contexts[self.current_context]
    }
}

impl Model for Order1 {
    type B = u64;
    type Error = InvalidSymbol;
    type Symbol = usize;

    fn probability(&self, symbol: Option<&usize>) -> Result<std::ops::Range<u64>, InvalidSymbol> {
        let context = self.context();
        if let Some(&index) = symbol
            && index >= context.len()
        {
            return Err(InvalidSymbol(index));
        }
        Ok(context.range(symbol.copied()))
    }

    fn denominator(&self) -> u64 {
        self.context().total
    }

    fn max_denominator(&self) -> u64 {
        self.max_denominator
    }

    fn symbol(&self, value: u64) -> Option<usize> {
        self.context().symbol(value)
    }

    fn update(&mut self, symbol: Option<&usize>) {
        if self.denominator() < self.max_denominator {
            self.context_mut().update(symbol.copied(), 1);
        }
        self.current_context = symbol.map_or_default(|x| x + 1);
    }
}

#[test]
fn saturated_contexts_still_switch() {
    let size = NonZeroUsize::new(2).unwrap();
    assert!(Order1::with_symbols(size, 2).is_err());
    let mut model = Order1::with_symbols(size, 4).unwrap();
    assert!(model.probability(Some(&2)).is_err());
    model.update(Some(&0));
    assert_eq!(model.denominator(), 3);
    model.update(Some(&1));
    assert_eq!(model.denominator(), 3);
    model.update(Some(&0));
    assert_eq!(model.denominator(), 4);
    model.update(Some(&1));
    assert_eq!(model.denominator(), 4);
    model.update(None);
    assert_eq!(model.probability(Some(&0)).unwrap(), 1..3);
}

#[test]
fn message_starts_and_transitions_from_zero_learn_separately() {
    let mut model = Order1::with_symbols(8.try_into().unwrap(), 100).unwrap();
    model.update(Some(&0));
    // The leading zero was not a zero-to-zero transition.
    assert_eq!(model.denominator(), 9);
    model.update(Some(&7));
    model.update(None);

    // The next message starts with the history of previous starts.
    assert_eq!(model.probability(Some(&0)).unwrap(), 1..3);
    model.update(Some(&0));
    assert_eq!(model.probability(Some(&0)).unwrap(), 1..2);
    assert_eq!(model.probability(Some(&7)).unwrap(), 8..10);
}
