use fenwick_model::Order0;

mod common;

#[test]
fn round_trip() {
    let model =
        Order0::<{ 1 << 20 }>::with_symbols(std::num::NonZeroUsize::new(256).unwrap()).unwrap();
    let bytes: &[u8] = &[220, 255, 255];
    let input: Vec<usize> = bytes.iter().copied().map(usize::from).collect();

    common::round_trip(model, &input);
}
