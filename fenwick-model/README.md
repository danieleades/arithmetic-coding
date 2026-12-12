# Fenwick Model

Adaptive integer distributions for arithmetic coding. Each symbol has a
positive count. The model also reserves one count for the end symbol.

```rust
use arithmetic_coding_core::Model;
use fenwick_model::simple::FenwickModel;

let mut model = FenwickModel::from_counts(&[1, 3], 100).unwrap();
assert_eq!(model.probability(None).unwrap(), 0..1);
assert_eq!(model.probability(Some(&1)).unwrap(), 2..5);
model.update(Some(&1));
assert_eq!(model.probability(Some(&1)).unwrap(), 2..6);
```

Use the same counts and limit on both sides. The model increments the
observed count until the total reaches the limit, then keeps the distribution
fixed. Choose a limit that fits the arithmetic coder's precision.

For explicit context selection, keep one model per context and choose which
one to use before each symbol. For automatic switching based on the preceding
symbol, see `context_switching::FenwickModel`. It allocates a full table for
every previous symbol, so its storage grows quadratically with alphabet size.

For a uniform alphabet, use a nonzero size and allow room for EOF.

```rust
use std::num::NonZeroUsize;
use fenwick_model::simple::FenwickModel;

let size = NonZeroUsize::new(256).unwrap();
let model = FenwickModel::builder(size, 4096).build()?;
# Ok::<(), fenwick_model::InvalidCounts>(())
```
