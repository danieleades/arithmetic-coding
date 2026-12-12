#![no_main]
use fenwick_model::simple::FenwickModel;
use libfuzzer_sys::fuzz_target;

mod round_trip;

fuzz_target!(|data: &[u8]| {
    let model =
        FenwickModel::with_symbols(std::num::NonZeroUsize::new(256).unwrap(), 1 << 20).unwrap();
    let input: Vec<usize> = data.into_iter().copied().map(usize::from).collect();

    round_trip::round_trip(model, input);
});
