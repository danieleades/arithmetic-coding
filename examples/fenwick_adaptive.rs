use std::{fs::File, io::Read, ops::Range};

use arithmetic_coding::Model;

mod common;

use fenwick_model::{InvalidSymbol, Order0};

type Distribution = Order0<{ 1 << 20 }>;

const ALPHABET: &str =
    "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 .,\n-':()[]#*;\"!?*&é/àâè%@$";

#[derive(Debug, Clone)]
struct StringModel {
    alphabet: Vec<char>,
    fenwick_model: Distribution,
}

impl StringModel {
    fn new() -> Self {
        let alphabet: Vec<_> = ALPHABET.chars().collect();
        let size =
            std::num::NonZeroUsize::new(alphabet.len()).expect("ALPHABET contains characters");
        let fenwick_model =
            Distribution::with_symbols(size).expect("the count budget covers ALPHABET and EOF");
        Self {
            alphabet,
            fenwick_model,
        }
    }
}

#[derive(Debug, thiserror::Error)]
#[error("invalid character: {0}")]
pub struct Error(char);

impl Model for StringModel {
    type B = u64;
    type Error = InvalidSymbol;
    type Symbol = char;

    const MAX_DENOMINATOR: u64 = Distribution::MAX_DENOMINATOR;

    fn probability(&self, symbol: Option<&Self::Symbol>) -> Result<Range<Self::B>, Self::Error> {
        let fenwick_symbol = symbol.map(|c| self.alphabet.iter().position(|x| x == c).unwrap());
        self.fenwick_model.probability(fenwick_symbol.as_ref())
    }

    fn symbol(&self, value: Self::B) -> Option<Self::Symbol> {
        let index = self.fenwick_model.symbol(value)?;
        self.alphabet.get(index).copied()
    }

    fn denominator(&self) -> Self::B {
        self.fenwick_model.denominator()
    }

    fn update(&mut self, symbol: Option<&Self::Symbol>) {
        let fenwick_symbol = symbol.map(|c| self.alphabet.iter().position(|x| x == c).unwrap());
        self.fenwick_model.update(fenwick_symbol.as_ref());
    }
}

fn main() {
    let model = StringModel::new();

    let mut input = String::new();
    File::open("./resources/sherlock.txt")
        .unwrap()
        .read_to_string(&mut input)
        .unwrap();

    common::round_trip_string(model, &input);
}
