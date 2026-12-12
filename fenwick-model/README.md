# Fenwick Model

Adaptive integer distributions for arithmetic coding. The order is the number of
preceding symbols used to select a probability table.

- [`Order0`] uses one table for the entire stream.
- [`Order1`] chooses a table using the previous symbol. For example, it can
  learn that `u` is more likely after `q` than after `t`.

Both models learn from all observations in the selected table. Each symbol has a
positive count. The model also reserves one count for the end symbol.

```rust
use arithmetic_coding_core::Model;
use fenwick_model::Order0;

let mut model = Order0::from_counts(&[1, 3], 100).unwrap();
assert_eq!(model.probability(None).unwrap(), 0..1);
assert_eq!(model.probability(Some(&1)).unwrap(), 2..5);
model.update(Some(&1));
assert_eq!(model.probability(Some(&1)).unwrap(), 2..6);
```

Use the same counts and limit on both sides. The model increments the
observed count until the total reaches the limit, then keeps the distribution
fixed. Choose a limit that fits the arithmetic coder's precision.

Start with `Order0` for linear storage. If the format already identifies
fields, you can keep one `Order0` per field. Choose `Order1` when adjacent
symbols are predictive and the alphabet is small. Its storage grows
quadratically and each table has its own count limit.

For a uniform alphabet, use a nonzero size and allow room for EOF.

```rust
use std::num::NonZeroUsize;
use fenwick_model::Order1;

let size = NonZeroUsize::new(256).unwrap();
let model = Order1::with_symbols(size, 4096)?;
# Ok::<(), fenwick_model::InvalidCounts>(())
```
