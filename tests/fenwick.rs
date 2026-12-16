#![cfg(feature = "fenwick")]
use std::num::NonZeroUsize;

use arithmetic_coding::{Model, fenwick};

#[test]
fn reexport_preserves_types_and_context_selection() {
    let n = NonZeroUsize::new(2).unwrap();
    let mut global: fenwick_model::Order0<10> = fenwick::Order0::<10>::with_symbols(n).unwrap();
    let mut conditional: fenwick_model::Order1<10> =
        fenwick::Order1::<10>::with_symbols(n).unwrap();
    global.update(Some(&1));
    conditional.update(Some(&1));
    assert_eq!(global.denominator(), 4);
    assert_eq!(conditional.denominator(), 3);
    conditional.update(Some(&0));
    assert_eq!(conditional.denominator(), 3);
    conditional.update(None);
    assert_eq!(conditional.denominator(), 4);
}

#[test]
fn order1_message_start_format() {
    use arithmetic_coding::buffer;
    let model = fenwick::Order1::<100>::with_symbols(8.try_into().unwrap()).unwrap();
    let symbols = [0, 7, 0, 7, 0, 0, 7];
    let bytes = buffer::encode_to_vec(model.clone(), symbols).unwrap();
    assert_eq!(bytes, [0x36, 0x5e, 0xa9]);
    assert_eq!(
        buffer::decode_from_slice(model, &bytes, symbols.len()).unwrap(),
        symbols
    );
}
