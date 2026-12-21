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

## Usage

The engine reads commands from stdin:

```
position startpos moves e2e4 e7e5
position fen r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1
perft 5
d
quit
```

`perft N` prints the node count under each root move, then the total.

`go` searches for the best move:

```
go depth 6
go movetime 50
go wtime 60000 btime 60000 winc 1000 binc 1000
```

Times are in milliseconds.

## Tests

```sh
cargo test                            # unit tests + quick perft
cargo test --release -- --ignored     # full perft suite, slower
```

## License

MIT
