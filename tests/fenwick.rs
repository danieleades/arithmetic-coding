#![cfg(feature = "fenwick")]
use std::num::NonZeroUsize;

use arithmetic_coding::{Model, fenwick};

#[test]
fn reexport_preserves_types_and_context_selection() {
    let n = NonZeroUsize::new(2).unwrap();
    let mut global: fenwick_model::Order0 = fenwick::Order0::with_symbols(n, 10).unwrap();
    let mut conditional: fenwick_model::Order1 = fenwick::Order1::with_symbols(n, 10).unwrap();
    global.update(Some(&1));
    conditional.update(Some(&1));
    assert_eq!(global.denominator(), 4);
    assert_eq!(conditional.denominator(), 3);
    conditional.update(Some(&0));
    assert_eq!(conditional.denominator(), 4);
    conditional.update(None);
    assert_eq!(conditional.denominator(), 3);
}
