Download the exe below and add it to your chess program (Cute Chess, Arena, En Croissant) as a UCI engine.

New since v0.1.0:

- A built-in opening book with 75,000 positions checked by Mayfly. Turn it off with the `OwnBook` option, or use another one with `BookFile`.
- A faster search that skips more of the moves that don't matter: futility pruning, late move pruning and better handling of captures that lose material.
- Checks are searched one move deeper.
- Better use of the clock, with more time for difficult moves.
- Pondering: Mayfly can think on the opponent's time.

Its strength is about 2579 Elo (± 52), estimated from 160 games at 1 minute + 0.5 seconds.
