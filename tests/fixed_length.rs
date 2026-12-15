use std::ops::Range;

use arithmetic_coding::fixed_length;

mod common;

#[derive(Debug, PartialEq, Clone, Eq)]
pub enum Symbol {
    A,
    B,
    C,
}

#[derive(Clone)]
pub struct MyModel(usize);

impl fixed_length::Model for MyModel {
    type B = u32;
    type Error = !;
    type Symbol = Symbol;

    fn probability(&self, symbol: &Self::Symbol) -> Result<Range<u32>, Self::Error> {
        match symbol {
            Symbol::A => Ok(0..1),
            Symbol::B => Ok(1..2),
            Symbol::C => Ok(2..3),
        }
    }

    fn symbol(&self, value: u32) -> Self::Symbol {
        match value {
            0..1 => Symbol::A,
            1..2 => Symbol::B,
            2..3 => Symbol::C,
            _ => unreachable!(),
        }
    }

    fn update(&mut self, _: &Symbol) {
        self.0 += 1;
    }

    fn max_denominator(&self) -> u32 {
        3
    }

    fn length(&self) -> usize {
        3
    }
}

#[test]
fn round_trip() {
    let input = &[Symbol::A, Symbol::B, Symbol::C];

    common::round_trip(fixed_length::Wrapper::new(MyModel(0)), input);
}

#[test]
fn recover_learning_and_reset_the_length() {
    use arithmetic_coding::{Model, buffer};

    let mut wrapper = fixed_length::Wrapper::new(MyModel(0));
    let symbols = [Symbol::A, Symbol::B, Symbol::C];
    buffer::encode_to_vec(&mut wrapper, &symbols).unwrap();
    assert!(matches!(
        wrapper.probability(Some(&Symbol::A)),
        Err(fixed_length::Error::TooManySymbols { expected: 3 })
    ));
    let model = wrapper.into_inner();
    assert_eq!(model.0, 3);
    let mut wrapper = fixed_length::Wrapper::new(model);
    buffer::encode_to_vec(&mut wrapper, &symbols).unwrap();
    assert_eq!(wrapper.into_inner().0, 6);
}

#[test]
fn early_eof_reports_required_length() {
    use arithmetic_coding::{Error, buffer};

    let model = fixed_length::Wrapper::new(MyModel(0));
    assert!(matches!(
        buffer::encode_to_vec(model, [Symbol::A]),
        Err(Error::Model(fixed_length::Error::TooFewSymbols {
            expected: 3
        }))
    ));
}
