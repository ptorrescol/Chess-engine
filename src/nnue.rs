//! Evaluation by a small neural network, of the kind called NNUE.
//!
//! The network gets 768 yes-or-no inputs: "is there a white knight on
//! f3?", for each of the 12 pieces and 64 squares. Every input that is on
//! adds its own row of numbers to `HIDDEN` sums, the accumulator. The sums
//! are clipped and squared, and a second set of weights turns them into
//! the score.
//!
//! There are two accumulators, one as White sees the board and one as
//! Black does (upside down, colours swapped). The side to move always goes
//! first, so the network knows whose turn it is and treats both colours
//! alike.
//!
//! The trick that makes it fast: a move only switches two to four inputs.
//! So instead of adding up all the rows again, the accumulator is copied
//! from the position before the move and changed by those few rows. That
//! waits until the position really needs an evaluation, because many are
//! cut off without one.
//!
//! All the arithmetic is in whole numbers. The first layer is scaled by
//! `QA` and the second by `QB`.

use std::sync::LazyLock;

use crate::board::Board;
use crate::moves::Move;
use crate::types::{Color, Piece, PieceKind, Square};

/// The trained network. "MAYFLYN1", the number of hidden sums, the scale,
/// 16 unused bytes, then the weights.
static FILE: &[u8] = include_bytes!("network.bin");
const FILE_LEN: usize = include_bytes!("network.bin").len();
const HEADER: usize = 32;

const INPUTS: usize = 768;
/// The second layer comes in eight versions, chosen by how many pieces are
/// left: an endgame needs other weights than an opening.
const BUCKETS: usize = 8;
/// How many sums each accumulator has. It follows from the file's size, so
/// another network only needs another file.
const HIDDEN: usize = (FILE_LEN - HEADER - 4 * BUCKETS) / 2 / (INPUTS + 1 + 2 * BUCKETS);

const QA: i32 = 255;
const QB: i32 = 64;
/// Far from the mate scores, whatever the network says.
const MAX_SCORE: i32 = 10_000;

/// Starts at a multiple of 64, the size of a block of the processor's
/// fast memory.
#[derive(Clone)]
#[repr(C, align(64))]
struct Row([i16; HIDDEN]);

struct Network {
    inputs: Vec<Row>,
    /// What the sums start from.
    bias: Row,
    /// For each bucket, the side to move and then the opponent.
    outputs: Vec<[Row; 2]>,
    output_bias: [i32; BUCKETS],
    scale: i64,
    avx2: bool,
}

static NETWORK: LazyLock<Network> = LazyLock::new(|| Network::read(FILE));

/// Reads the network now. Otherwise the first move of the first game
/// would have to wait for it.
pub fn prepare() {
    LazyLock::force(&NETWORK);
}

impl Network {
    fn read(file: &[u8]) -> Network {
        let word = |at: usize| i32::from_le_bytes(file[at..at + 4].try_into().unwrap());
        assert!(file.starts_with(b"MAYFLYN1") && word(8) == HIDDEN as i32);
        let row = |index: usize| {
            let start = HEADER + 2 * HIDDEN * index;
            Row(std::array::from_fn(|i| {
                i16::from_le_bytes([file[start + 2 * i], file[start + 2 * i + 1]])
            }))
        };
        Network {
            inputs: (0..INPUTS).map(row).collect(),
            bias: row(INPUTS),
            outputs: (0..BUCKETS)
                .map(|b| [row(INPUTS + 1 + 2 * b), row(INPUTS + 2 + 2 * b)])
                .collect(),
            output_bias: std::array::from_fn(|b| word(FILE_LEN - 4 * (BUCKETS - b))),
            scale: word(12) as i64,
            avx2: has_avx2(),
        }
    }

    fn row(&self, view: Color, (piece, square): (Piece, Square)) -> &Row {
        let (color, square) = match view {
            Color::White => (piece.color, square.index()),
            Color::Black => (piece.color.flip(), square.index() ^ 56),
        };
        &self.inputs[(color.index() * 6 + piece.kind.index()) * 64 + square]
    }
}

/// The input that is on for `piece` standing on `square`.
type Input = (Piece, Square);

/// The inputs a move switches off and on: at most two of each.
#[derive(Clone, Copy, Default)]
struct Change {
    off: [Option<Input>; 2],
    on: [Option<Input>; 2],
}

impl Change {
    /// `board` is the position before the move.
    fn new(board: &Board, mv: Move) -> Change {
        let (from, to) = (mv.from(), mv.to());
        let piece = board.piece_on(from).unwrap();
        let after = Piece::new(piece.color, mv.promoted_to().unwrap_or(piece.kind));
        let mut change = Change {
            off: [Some((piece, from)), None],
            on: [Some((after, to)), None],
        };
        if mv.is_castle() {
            let rook = Piece::new(piece.color, PieceKind::Rook);
            let (rook_from, rook_to) = if to.file() == 6 { (7, 5) } else { (0, 3) };
            change.off[1] = Some((rook, Square::from_coords(rook_from, from.rank())));
            change.on[1] = Some((rook, Square::from_coords(rook_to, from.rank())));
        } else if mv.is_capture() {
            // En passant takes a pawn that isn't on the target square.
            let square = if mv.is_en_passant() {
                Square::from_coords(to.file(), from.rank())
            } else {
                to
            };
            change.off[1] = Some((board.piece_on(square).unwrap(), square));
        }
        change
    }
}

/// The two accumulators of one position: White's view and Black's.
#[derive(Clone)]
struct Accumulator {
    sums: [Row; 2],
    /// How the position came from the one before it.
    change: Change,
    /// Whether `sums` is right already, or `change` is still to be done.
    ready: bool,
}

/// The accumulators of the line being searched, one per ply.
///
/// Each position is stored under its own ply, so trying the next move at
/// a ply simply overwrites the last one. Nothing has to be undone.
pub struct Accumulators(Vec<Accumulator>);

impl Accumulators {
    pub fn new(root: &Board) -> Accumulators {
        Accumulators(vec![Accumulator {
            sums: add_up(root),
            change: Change::default(),
            ready: true,
        }])
    }

    /// Notes that `mv` was played on `board`, the position at `ply`.
    pub fn make_move(&mut self, ply: i32, board: &Board, mv: Move) {
        self.put(ply + 1, Change::new(board, mv));
    }

    /// The same for passing, which moves no piece.
    pub fn pass(&mut self, ply: i32) {
        self.put(ply + 1, Change::default());
    }

    fn put(&mut self, ply: i32, change: Change) {
        let ply = ply as usize;
        if ply == self.0.len() {
            self.0.push(self.0[ply - 1].clone());
        }
        self.0[ply].change = change;
        self.0[ply].ready = false;
    }

    /// The network's score of `board`, the position at `ply`, from the
    /// side to move's point of view.
    pub fn evaluate(&mut self, ply: i32, board: &Board) -> i32 {
        let ply = ply as usize;
        let mut last = ply;
        while !self.0[last].ready {
            last -= 1;
        }
        for i in last + 1..=ply {
            let (before, after) = self.0.split_at_mut(i);
            let (before, after) = (&before[i - 1], &mut after[0]);
            for view in Color::ALL {
                let v = view.index();
                update(&before.sums[v], &mut after.sums[v], view, &after.change);
            }
            after.ready = true;
        }
        output(&self.0[ply].sums, board)
    }
}

/// The score of a single position, without a search around it.
pub fn evaluate(board: &Board) -> i32 {
    output(&add_up(board), board)
}

/// Both accumulators from nothing.
fn add_up(board: &Board) -> [Row; 2] {
    let net = &*NETWORK;
    Color::ALL.map(|view| {
        let mut sums = net.bias.clone();
        for square in board.occupied() {
            let input = (board.piece_on(square).unwrap(), square);
            for (sum, weight) in sums.0.iter_mut().zip(&net.row(view, input).0) {
                *sum += weight;
            }
        }
        sums
    })
}

fn update(before: &Row, after: &mut Row, view: Color, change: &Change) {
    let net = &*NETWORK;
    let row = |input: Option<Input>| input.map(|input| net.row(view, input));
    let (off, on) = (change.off.map(row), change.on.map(row));
    #[cfg(target_arch = "x86_64")]
    if net.avx2 {
        // Safe because the processor was asked whether it can do this.
        return unsafe { switch_rows_avx2(before, after, off, on) };
    }
    switch_rows(before, after, off, on);
}

fn output(sums: &[Row; 2], board: &Board) -> i32 {
    let net = &*NETWORK;
    let bucket = (board.occupied().count() as usize - 2) / 4;
    let us = board.side_to_move.index();
    let sums = [&sums[us], &sums[1 - us]];
    let sum = |side: usize| {
        let weights = &net.outputs[bucket][side];
        #[cfg(target_arch = "x86_64")]
        if net.avx2 {
            // Safe for the same reason as in `update`.
            return unsafe { weighted_sum_avx2(sums[side], weights) };
        }
        weighted_sum(sums[side], weights)
    };
    // Squaring brought in one QA too many.
    let total = sum(0).wrapping_add(sum(1)) / QA + net.output_bias[bucket];
    let score = total as i64 * net.scale / (QA * QB) as i64;
    (score as i32).clamp(-MAX_SCORE, MAX_SCORE)
}

// The two loops where the time goes. The compiler turns them into
// instructions that handle many numbers at once. Processors with AVX2, all
// but the oldest, do 16 at a time, but a program for every processor can't
// assume it. So each loop is compiled twice, and `Network::avx2` says which
// one to use.

#[inline(always)]
fn switch_rows(before: &Row, after: &mut Row, off: [Option<&Row>; 2], on: [Option<&Row>; 2]) {
    let (before, after) = (&before.0, &mut after.0);
    match (off, on) {
        // A quiet move.
        ([Some(a), None], [Some(b), None]) => {
            for i in 0..HIDDEN {
                after[i] = before[i] - a.0[i] + b.0[i];
            }
        }
        // A capture.
        ([Some(a), Some(c)], [Some(b), None]) => {
            for i in 0..HIDDEN {
                after[i] = before[i] - a.0[i] - c.0[i] + b.0[i];
            }
        }
        // Castling.
        ([Some(a), Some(c)], [Some(b), Some(d)]) => {
            for i in 0..HIDDEN {
                after[i] = before[i] - a.0[i] - c.0[i] + b.0[i] + d.0[i];
            }
        }
        // A pass.
        _ => *after = *before,
    }
}

/// Clips every sum to 0..QA, squares it and multiplies it by its weight.
///
/// The weights are at most 127, so a clipped sum times its weight still
/// fits in 16 bits. Doing that first and the second factor after it is
/// what makes this fast.
#[inline(always)]
fn weighted_sum(sums: &Row, weights: &Row) -> i32 {
    let mut total = 0i32;
    for (&sum, &weight) in sums.0.iter().zip(&weights.0) {
        let clipped = sum.clamp(0, QA as i16);
        let product = clipped.wrapping_mul(weight) as i32 * clipped as i32;
        total = total.wrapping_add(product);
    }
    total
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn switch_rows_avx2(
    before: &Row,
    after: &mut Row,
    off: [Option<&Row>; 2],
    on: [Option<&Row>; 2],
) {
    switch_rows(before, after, off, on);
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn weighted_sum_avx2(sums: &Row, weights: &Row) -> i32 {
    weighted_sum(sums, weights)
}

fn has_avx2() -> bool {
    #[cfg(target_arch = "x86_64")]
    return is_x86_feature_detected!("avx2");
    #[cfg(not(target_arch = "x86_64"))]
    return false;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::tests::color_flip;

    const FENS: [&str; 5] = [
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        "rnbqkbnr/ppp1p1pp/8/3pPp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3",
    ];

    /// Follows every line three plies deep, evaluating only some of the
    /// positions so that changes pile up, as they do in the search.
    fn walk(acc: &mut Accumulators, board: &Board, ply: i32, seen: &mut [u64; 4]) {
        if !board.hash().is_multiple_of(3) {
            assert_eq!(acc.evaluate(ply, board), evaluate(board), "{board:?}");
            assert!(acc.0[ply as usize].sums[0].0 == add_up(board)[0].0);
            assert!(acc.0[ply as usize].sums[1].0 == add_up(board)[1].0);
        }
        if ply == 3 {
            return;
        }
        for &mv in board.legal_moves().iter() {
            seen[0] += mv.is_castle() as u64;
            seen[1] += mv.is_en_passant() as u64;
            seen[2] += (mv.promoted_to().is_some() && mv.is_capture()) as u64;
            seen[3] += 1;
            if ply == 2 && !seen[3].is_multiple_of(8) {
                continue;
            }
            let mut next = board.clone();
            next.make_move(mv);
            acc.make_move(ply, board, mv);
            walk(acc, &next, ply + 1, seen);
        }
    }

    #[test]
    fn updating_equals_adding_up() {
        let mut seen = [0; 4];
        for fen in FENS {
            let board = Board::from_fen(fen).unwrap();
            walk(&mut Accumulators::new(&board), &board, 0, &mut seen);
        }
        assert!(seen.iter().all(|&n| n > 0), "{seen:?}");
    }

    #[test]
    fn passing_changes_only_the_side_to_move() {
        let board = Board::from_fen(FENS[1]).unwrap();
        let mut acc = Accumulators::new(&board);
        let mut next = board.clone();
        next.pass();
        acc.pass(0);
        assert_eq!(acc.evaluate(1, &next), evaluate(&next));
    }

    #[test]
    fn both_colors_are_treated_alike() {
        for fen in FENS {
            let board = Board::from_fen(fen).unwrap();
            assert_eq!(evaluate(&board), evaluate(&color_flip(&board)), "{fen}");
        }
    }

    #[test]
    fn both_versions_of_the_loops_agree() {
        let sums = Row(std::array::from_fn(|i| (i * 37 % 600) as i16 - 150));
        let weights = Row(std::array::from_fn(|i| (i * 53 % 255) as i16 - 127));
        let slow: i64 = (0..HIDDEN)
            .map(|i| sums.0[i].clamp(0, 255) as i64)
            .zip(weights.0)
            .map(|(x, w)| x * x * w as i64)
            .sum();
        assert_eq!(weighted_sum(&sums, &weights) as i64, slow);
        #[cfg(target_arch = "x86_64")]
        if has_avx2() {
            assert_eq!(unsafe { weighted_sum_avx2(&sums, &weights) } as i64, slow);
        }
    }

    #[test]
    fn knows_who_is_winning() {
        let queen_up = Board::from_fen("4k3/pppp4/8/8/8/8/PPPP4/3QK3 w - - 0 1").unwrap();
        assert!(evaluate(&queen_up) > 400);
        let queen_down = Board::from_fen("4k3/pppp4/8/8/8/8/PPPP4/3QK3 b - - 0 1").unwrap();
        assert!(evaluate(&queen_down) < -400);
    }
}
