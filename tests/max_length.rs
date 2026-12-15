use std::ops::Range;

use arithmetic_coding::max_length;
use test_case::test_case;

mod common;

#[derive(Debug, PartialEq, Clone, Eq)]
pub enum Symbol {
    A,
    B,
    C,
}

/// This model encodes a variable number of symbols, up to a maximum of 3.
///
/// By taking advantage of the fact that the maximum number of symbols is known
/// ahead of time, compression is improved compared to a fully variable-length
/// model.
#[derive(Clone)]
pub struct MyModel(usize);

impl max_length::Model for MyModel {
    type B = u32;
    type Error = !;
    type Symbol = Symbol;

    fn probability(&self, symbol: Option<&Self::Symbol>) -> Result<Range<u32>, Self::Error> {
        match symbol {
            Some(Symbol::A) => Ok(0..1),
            Some(Symbol::B) => Ok(1..2),
            Some(Symbol::C) => Ok(2..3),
            None => Ok(3..4),
        }
    }

    fn symbol(&self, value: u32) -> Option<Self::Symbol> {
        match value {
            0..1 => Some(Symbol::A),
            1..2 => Some(Symbol::B),
            2..3 => Some(Symbol::C),
            3..4 => None,
            _ => unreachable!(),
        }
    }

    fn update(&mut self, _: &Symbol) {
        self.0 += 1;
    }

    fn max_denominator(&self) -> u32 {
        4
    }

    fn max_length(&self) -> usize {
        3
    }
}

#[test_case(&[Symbol::A, Symbol::B] ; "shorter")]
#[test_case(&[Symbol::A, Symbol::B, Symbol::C] ; "exact")]
fn round_trip(input: &[Symbol]) {
    common::round_trip(max_length::Wrapper::new(MyModel(0)), input);
}

#[test]
fn recover_learning_and_reset_the_length() {
    use arithmetic_coding::{Model, buffer};

    let mut wrapper = max_length::Wrapper::new(MyModel(0));
    let symbols = [Symbol::A, Symbol::B, Symbol::C];
    buffer::encode_to_vec(&mut wrapper, &symbols).unwrap();
    assert!(matches!(
        wrapper.probability(Some(&Symbol::A)),
        Err(max_length::Error::TooManySymbols { max_length: 3 })
    ));
    let model = wrapper.into_inner();
    assert_eq!(model.0, 3);
    let mut wrapper = max_length::Wrapper::new(model);
    buffer::encode_to_vec(&mut wrapper, &symbols).unwrap();
    assert_eq!(wrapper.into_inner().0, 6);
}
