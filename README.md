# chess-engine

A UCI chess engine written in Rust, built phase by phase for fun and learning.

## Roadmap

1. **Move generation + perft.** Legal move generation, verified with a `perft N` command that prints each root move with its node count, then `Nodes searched: X`.
2. **UCI protocol.** Talk to GUIs such as Cute Chess, Arena or En Croissant.
3. **Search.** Alpha-beta, iterative deepening, move ordering, transposition table.
4. **Evaluation.** Hand-crafted first, then NNUE.
5. **Extras.** Own opening book, tuning for very fast time controls.

## Build

```sh
cargo build --release
./target/release/chess-engine
```

## License

MIT
