use std::num::NonZeroUsize;

use arithmetic_coding_core::Model;

use super::Weights;
use crate::{InvalidCounts, ValueError};

/// An adaptive distribution for each preceding symbol.
///
/// The first symbol uses the table for previous symbol zero. EOF selects its
/// own table. Each table stops learning independently at the count limit.
/// Storage grows quadratically with the alphabet size.
#[derive(Debug, Clone)]
pub struct Order1 {
    contexts: Vec<Weights>,
    current_context: usize,
    max_denominator: u64,
}

impl Order1 {
    /// Allocate one uniform table per previous symbol and one for EOF.
    ///
    /// # Errors
    /// The limit must accommodate one count per symbol and one for EOF.
    pub fn with_symbols(size: NonZeroUsize, max_denominator: u64) -> Result<Self, InvalidCounts> {
        let symbols = crate::validate_size(size, max_denominator)?;
        if symbols >= isize::MAX as usize / size_of::<Weights>() {
            return Err(InvalidCounts);
        }
        let mut contexts = Vec::with_capacity(symbols + 1);

        for _ in 0..=symbols {
            contexts.push(Weights::new(symbols));
        }

        Ok(Self {
            contexts,
            current_context: 1,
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
    type Symbol = usize;
    type ValueError = ValueError;

    fn probability(&self, symbol: Option<&usize>) -> Result<std::ops::Range<u64>, ValueError> {
        let context = self.context();
        if let Some(&index) = symbol
            && index >= context.len()
        {
            return Err(ValueError(index));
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
        self.current_context = symbol.map(|x| x + 1).unwrap_or_default();
    }
}

#[test]
fn saturated_contexts_still_switch() {
    let size = NonZeroUsize::new(2).unwrap();
    assert!(Order1::with_symbols(size, 2).is_err());
    let mut model = Order1::with_symbols(size, 4).unwrap();
    assert!(model.probability(Some(&2)).is_err());
    model.update(Some(&0));
    assert_eq!(model.denominator(), 4);
    model.update(Some(&1));
    assert_eq!(model.denominator(), 3);
    model.update(Some(&0));
    assert_eq!(model.denominator(), 4);
}
