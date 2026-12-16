#![no_main]
use fenwick_model::Order0;
use libfuzzer_sys::fuzz_target;

mod round_trip;

fuzz_target!(|data: &[u8]| {
    let model =
        Order0::<{ 1 << 20 }>::with_symbols(std::num::NonZeroUsize::new(256).unwrap()).unwrap();
    let input: Vec<usize> = data.into_iter().copied().map(usize::from).collect();

    round_trip::round_trip(model, input);
});
