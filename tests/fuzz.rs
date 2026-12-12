use fenwick_model::simple::FenwickModel;

mod common;

#[test]
fn round_trip() {
    let model =
        FenwickModel::with_symbols(std::num::NonZeroUsize::new(256).unwrap(), 1 << 20).unwrap();
    let bytes: &[u8] = &[220, 255, 255];
    let input: Vec<usize> = bytes.iter().copied().map(usize::from).collect();

    common::round_trip(model, &input);
}
