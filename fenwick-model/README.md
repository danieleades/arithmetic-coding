# Fenwick Model

Adaptive integer distributions for arithmetic coding. The order is the number of
preceding symbols used to select a probability table.

- `Order0` uses one table for the entire stream.
- `Order1` chooses a table using the previous symbol. For example, it can
  learn that `u` is more likely after `q` than after `t`. A separate table
  predicts the first symbol of each message, including the first message.
  EOF selects that table again when you reuse the model.

Each symbol starts with a positive count. EOF starts with one count.

The examples use the standalone crates. With the `fenwick` feature of
`arithmetic-coding`, import `arithmetic_coding::Model` and use
`arithmetic_coding::fenwick` in place of `fenwick_model`.

```rust
use arithmetic_coding_core::Model;
use fenwick_model::Order0;

let mut model = Order0::<100>::from_counts(&[1, 3]).unwrap();
assert_eq!(model.probability(None).unwrap(), 0..1);
assert_eq!(model.probability(Some(&1)).unwrap(), 2..5);
model.update(Some(&1));
assert_eq!(model.probability(Some(&1)).unwrap(), 2..6);
```

The type parameter `MAX` sets the count budget, including EOF. In the
example above the budget is 100. Use the same counts and budget on both
sides. The model increments
the observed count until the total reaches `MAX`, then keeps the
distribution fixed. With the default precision, these `u64` models support
a positive `MAX` below 2³¹.

Start with `Order0` for linear storage. If the format already identifies
fields, you can keep one `Order0` per field. Choose `Order1` when adjacent
symbols are predictive and the alphabet is small. Its storage grows
quadratically and each table stops learning on its own.

For a uniform alphabet, use a nonzero size and allow room for EOF.

```rust
use std::num::NonZeroUsize;
use fenwick_model::Order1;

let size = NonZeroUsize::new(256).unwrap();
let model = Order1::<4096>::with_symbols(size)?;
# Ok::<(), fenwick_model::InvalidDistribution>(())
```
