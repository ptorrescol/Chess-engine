# Mayfly

[![Tests](https://github.com/ptorrescol/Mayfly/actions/workflows/tests.yml/badge.svg)](https://github.com/ptorrescol/Mayfly/actions/workflows/tests.yml)

A UCI chess engine written from scratch in Rust, with no dependencies. It is made for very fast games, where each side has about a second for the whole game.

Its strength is about 2585 Elo (± 76). That is an estimate from 80 games at 1 minute + 0.5 seconds against ten engines from the CCRL Blitz rating list.

Mayfly has no board of its own. To play against it, add it to a chess GUI such as Cute Chess, Arena or En Croissant.

## Download

There is a Windows version on the [releases page](https://github.com/ptorrescol/Mayfly/releases). Add the file to your GUI as a UCI engine. On other systems, build it yourself.

## Build

You need [Rust](https://www.rust-lang.org/tools/install) 1.88 or newer.

```sh
cargo build --release
```

The engine is then `target/release/mayfly` (`mayfly.exe` on Windows). Add that file to your GUI as a UCI engine.

The UCI options are:

- `Hash`: the size of the transposition table in MB (16 by default)
- `Ponder`: lets the GUI know that Mayfly can think on the opponent's time. Turn it on in the GUI.

## Using it by hand

You can also run it in a terminal and type commands. `help` lists them all.

```
position startpos moves e2e4 e7e5
go movetime 50
```

Times are in milliseconds. Besides the usual UCI commands there are a few extra ones:

- `d` shows the board
- `eval` shows the evaluation of the position, term by term
- `perft 5` counts all positions 5 moves deep, split by first move

## How it works

**Board:** bitboards, with magic bitboards for the sliding pieces. Move generation is checked with perft against published node counts.

**Search**

- Iterative deepening with principal variation search
- Quiescence search on captures, skipping those that lose material
- Transposition table
- Null-move pruning, futility pruning, late move pruning and late move reductions
- Check extensions
- Move ordering: table move, captures by MVV-LVA, killer moves, history, then losing captures (static exchange evaluation)

**Time:** each move gets a share of the clock. Obvious moves and recaptures are played faster, and difficult ones get more time.

**Evaluation:** written by hand, with separate middlegame and endgame values.

- Material and piece-square tables, starting from PeSTO's
- Pawn structure: passed, doubled and isolated pawns
- Mobility
- King safety: pawn cover and open files
- Bishop pair, rooks on open files
- A bonus for driving a lone king to the edge

The values were tuned on 1.7 million positions from games Mayfly played against itself.

## Tests

```sh
cargo test
```

Two slower tests only run when asked for:

```sh
cargo test --release --test perft -- --ignored
cargo test --release --test uci -- --ignored --nocapture
```

The first is a deeper perft, the second plays fast games against itself.

Changes that affect play are also tested in matches against the previous version, and kept only if they hold up.

## Ideas for later

- More pruning in the search
- A neural network evaluation (NNUE)
- An opening book

## License

[MIT](LICENSE)
