//! Static evaluation: how good a position looks without searching.
//!
//! This is the baseline version: material plus piece-square tables. The
//! values are Tomasz Michniewski's "Simplified Evaluation Function" from
//! the Chess Programming Wiki, a well known starting set.
//!
//! On top of that there is a "mop-up" bonus for mating a lone king. A
//! mate with king and rook can be sixteen moves away, much further than
//! the search sees, and until then every position is just "a rook up".
//! The bonus makes the steps on the way there count as progress.
//!
//! Scores are in centipawns (100 = one pawn). `evaluate` returns the score
//! from the point of view of the side to move: positive means the side to
//! move is better. That is what a negamax search wants.

use crate::board::Board;
use crate::types::{Color, PieceKind, Square};

/// Material value of each piece kind, indexed by `PieceKind::index()`.
/// The king gets 0: both sides always have one, so it cancels out.
pub const PIECE_VALUES: [i32; 6] = [100, 320, 330, 500, 900, 0];

// Piece-square tables.
//
// Each table is written the way you'd look at the board from white's side:
// the first row is rank 8, the last row is rank 1, files a..h left to right.
// Our squares are numbered a1 = 0 ... h8 = 63, so the first row of the
// table (rank 8) holds squares 56..63. `table_index` handles the flip.

#[rustfmt::skip]
const PAWN_TABLE: [i32; 64] = [
     0,   0,   0,   0,   0,   0,   0,   0,
    50,  50,  50,  50,  50,  50,  50,  50,
    10,  10,  20,  30,  30,  20,  10,  10,
     5,   5,  10,  25,  25,  10,   5,   5,
     0,   0,   0,  20,  20,   0,   0,   0,
     5,  -5, -10,   0,   0, -10,  -5,   5,
     5,  10,  10, -20, -20,  10,  10,   5,
     0,   0,   0,   0,   0,   0,   0,   0,
];

#[rustfmt::skip]
const KNIGHT_TABLE: [i32; 64] = [
   -50, -40, -30, -30, -30, -30, -40, -50,
   -40, -20,   0,   0,   0,   0, -20, -40,
   -30,   0,  10,  15,  15,  10,   0, -30,
   -30,   5,  15,  20,  20,  15,   5, -30,
   -30,   0,  15,  20,  20,  15,   0, -30,
   -30,   5,  10,  15,  15,  10,   5, -30,
   -40, -20,   0,   5,   5,   0, -20, -40,
   -50, -40, -30, -30, -30, -30, -40, -50,
];

#[rustfmt::skip]
const BISHOP_TABLE: [i32; 64] = [
   -20, -10, -10, -10, -10, -10, -10, -20,
   -10,   0,   0,   0,   0,   0,   0, -10,
   -10,   0,   5,  10,  10,   5,   0, -10,
   -10,   5,   5,  10,  10,   5,   5, -10,
   -10,   0,  10,  10,  10,  10,   0, -10,
   -10,  10,  10,  10,  10,  10,  10, -10,
   -10,   5,   0,   0,   0,   0,   5, -10,
   -20, -10, -10, -10, -10, -10, -10, -20,
];

#[rustfmt::skip]
const ROOK_TABLE: [i32; 64] = [
     0,   0,   0,   0,   0,   0,   0,   0,
     5,  10,  10,  10,  10,  10,  10,   5,
    -5,   0,   0,   0,   0,   0,   0,  -5,
    -5,   0,   0,   0,   0,   0,   0,  -5,
    -5,   0,   0,   0,   0,   0,   0,  -5,
    -5,   0,   0,   0,   0,   0,   0,  -5,
    -5,   0,   0,   0,   0,   0,   0,  -5,
     0,   0,   0,   5,   5,   0,   0,   0,
];

#[rustfmt::skip]
const QUEEN_TABLE: [i32; 64] = [
   -20, -10, -10,  -5,  -5, -10, -10, -20,
   -10,   0,   0,   0,   0,   0,   0, -10,
   -10,   0,   5,   5,   5,   5,   0, -10,
    -5,   0,   5,   5,   5,   5,   0,  -5,
     0,   0,   5,   5,   5,   5,   0,  -5,
   -10,   5,   5,   5,   5,   5,   0, -10,
   -10,   0,   5,   0,   0,   0,   0, -10,
   -20, -10, -10,  -5,  -5, -10, -10, -20,
];

/// Middlegame king: stay behind the pawns, ideally castled.
#[rustfmt::skip]
const KING_MIDDLEGAME_TABLE: [i32; 64] = [
   -30, -40, -40, -50, -50, -40, -40, -30,
   -30, -40, -40, -50, -50, -40, -40, -30,
   -30, -40, -40, -50, -50, -40, -40, -30,
   -30, -40, -40, -50, -50, -40, -40, -30,
   -20, -30, -30, -40, -40, -30, -30, -20,
   -10, -20, -20, -20, -20, -20, -20, -10,
    20,  20,   0,   0,   0,   0,  20,  20,
    20,  30,  10,   0,   0,  10,  30,  20,
];

/// Endgame king: few attackers left, so walk to the centre and fight.
#[rustfmt::skip]
const KING_ENDGAME_TABLE: [i32; 64] = [
   -50, -40, -30, -20, -20, -30, -40, -50,
   -30, -20, -10,   0,   0, -10, -20, -30,
   -30, -10,  20,  30,  30,  20, -10, -30,
   -30, -10,  30,  40,  40,  30, -10, -30,
   -30, -10,  30,  40,  40,  30, -10, -30,
   -30, -10,  20,  30,  30,  20, -10, -30,
   -30, -30,   0,   0,   0,   0, -30, -30,
   -50, -30, -30, -30, -30, -30, -30, -50,
];

/// Where to look up a piece of `color` standing on `sq`.
///
/// For white, rank 1 is the last row of the table, so we flip the rank
/// (`^ 56` turns rank r into rank 7 - r and keeps the file). For black we
/// use the square as is: that is the same as mirroring the table top to
/// bottom, so a black pawn on e7 reads the same entry as a white pawn on e2.
fn table_index(color: Color, sq: Square) -> usize {
    match color {
        Color::White => sq.index() ^ 56,
        Color::Black => sq.index(),
    }
}

/// The piece-square bonus for one piece.
fn pst_value(kind: PieceKind, color: Color, sq: Square, endgame: bool) -> i32 {
    let table = match kind {
        PieceKind::Pawn => &PAWN_TABLE,
        PieceKind::Knight => &KNIGHT_TABLE,
        PieceKind::Bishop => &BISHOP_TABLE,
        PieceKind::Rook => &ROOK_TABLE,
        PieceKind::Queen => &QUEEN_TABLE,
        PieceKind::King if endgame => &KING_ENDGAME_TABLE,
        PieceKind::King => &KING_MIDDLEGAME_TABLE,
    };
    table[table_index(color, sq)]
}

/// Michniewski's endgame rule: we are in the endgame when neither side has
/// a queen, or every side that still has a queen has at most one minor
/// piece besides it (no rooks, no second queen).
pub fn is_endgame(board: &Board) -> bool {
    Color::ALL.iter().all(|&color| {
        let queens = board.pieces(color, PieceKind::Queen).count();
        if queens == 0 {
            return true;
        }
        let rooks = board.pieces(color, PieceKind::Rook).count();
        let minors = board.pieces(color, PieceKind::Knight).count()
            + board.pieces(color, PieceKind::Bishop).count();
        queens == 1 && rooks == 0 && minors <= 1
    })
}

/// Mop-up points for each step the lone king is away from the centre.
const MOP_UP_EDGE: i32 = 10;

/// Mop-up points for each step closer together the two kings are.
const MOP_UP_KINGS: i32 = 20;

/// The bonus for `color` when the opponent has only the king left and
/// `color` still has a rook or queen: drive that king to the edge, best
/// of all into a corner, and bring our own king closer, because neither
/// a rook nor a queen can mate without its help.
fn mop_up(board: &Board, color: Color) -> i32 {
    let them = color.flip();
    if board.color(them).count() > 1 {
        return 0;
    }
    let majors = board.pieces(color, PieceKind::Rook) | board.pieces(color, PieceKind::Queen);
    if majors.is_empty() {
        return 0;
    }
    let ours = board.king_square(color);
    let theirs = board.king_square(them);
    MOP_UP_EDGE * centre_distance(theirs) + MOP_UP_KINGS * (14 - distance(ours, theirs))
}

/// Steps along ranks and files from the nearest of the four centre
/// squares: 0 on those, 6 in a corner.
fn centre_distance(sq: Square) -> i32 {
    let from_middle = |x: u8| (3 - x as i32).max(x as i32 - 4);
    from_middle(sq.file()) + from_middle(sq.rank())
}

/// Steps along ranks and files between two squares, at most 14.
fn distance(a: Square, b: Square) -> i32 {
    (a.file().abs_diff(b.file()) + a.rank().abs_diff(b.rank())) as i32
}

/// The parts of the evaluation, kept apart so the `eval` command can show
/// where the score comes from. Index 0 is white, 1 is black.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EvalParts {
    pub material: [i32; 2],
    pub pst: [i32; 2],
    pub mop_up: [i32; 2],
    pub endgame: bool,
}

impl EvalParts {
    /// Total from white's point of view.
    pub fn white_score(&self) -> i32 {
        let total = |side: usize| self.material[side] + self.pst[side] + self.mop_up[side];
        total(0) - total(1)
    }
}

pub fn eval_parts(board: &Board) -> EvalParts {
    let endgame = is_endgame(board);
    let mut parts = EvalParts { endgame, ..EvalParts::default() };

    for color in Color::ALL {
        for kind in PieceKind::ALL {
            for sq in board.pieces(color, kind) {
                parts.material[color.index()] += PIECE_VALUES[kind.index()];
                parts.pst[color.index()] += pst_value(kind, color, sq, endgame);
            }
        }
        parts.mop_up[color.index()] = mop_up(board, color);
    }
    parts
}

/// The score of the position from the side to move's point of view.
pub fn evaluate(board: &Board) -> i32 {
    let score = eval_parts(board).white_score();
    match board.side_to_move {
        Color::White => score,
        Color::Black => -score,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Piece;

    fn eval_fen(fen: &str) -> i32 {
        evaluate(&Board::from_fen(fen).unwrap())
    }

    /// The same position with colors swapped: every piece moves to the
    /// mirrored square (e2 -> e7) and changes color, and the other side
    /// is to move. Castling and en passant don't matter for the eval.
    fn color_flip(board: &Board) -> Board {
        let mut flipped = Board::empty();
        for i in 0..64 {
            let sq = Square::new(i);
            if let Some(p) = board.piece_on(sq) {
                let mirrored = Square::new(i ^ 56);
                flipped.put(mirrored, Piece::new(p.color.flip(), p.kind));
            }
        }
        flipped.side_to_move = board.side_to_move.flip();
        flipped
    }

    #[test]
    fn startpos_is_zero() {
        let b = Board::startpos();
        assert_eq!(evaluate(&b), 0);
        let mut black_to_move = b.clone();
        black_to_move.side_to_move = Color::Black;
        assert_eq!(evaluate(&black_to_move), 0);
    }

    #[test]
    fn symmetric_positions_are_zero() {
        let fens = [
            "r1bqkb1r/pppp1ppp/2n2n2/4p3/4P3/2N2N2/PPPP1PPP/R1BQKB1R w KQkq - 4 4",
            "r4rk1/ppp2ppp/2nb1n2/3qp3/3QP3/2NB1N2/PPP2PPP/R4RK1 b - - 0 1",
            "8/pp3kpp/8/8/8/8/PP3KPP/8 w - - 0 1",
        ];
        for fen in fens {
            assert_eq!(eval_fen(fen), 0, "{fen}");
        }
    }

    #[test]
    fn queen_up_is_clearly_positive() {
        // Start position without black's queen.
        let white_to_move = "rnb1kbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
        assert!(eval_fen(white_to_move) > 800);
        // Same position, black to move: black is a queen down.
        let black_to_move = "rnb1kbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR b KQkq - 0 1";
        assert!(eval_fen(black_to_move) < -800);
    }

    #[test]
    fn color_flip_gives_same_score() {
        // Lopsided positions where the two sides are not mirror images.
        let fens = [
            "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1",
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
            "4k3/8/8/3q4/8/8/2N5/4K3 b - - 0 1",
            "8/8/2k5/8/4K3/8/8/7R w - - 0 1",
        ];
        for fen in fens {
            let b = Board::from_fen(fen).unwrap();
            assert_eq!(evaluate(&b), evaluate(&color_flip(&b)), "{fen}");
        }
    }

    #[test]
    fn piece_square_tables_point_the_right_way() {
        // Knight on the rim is worse than in the centre.
        let rim = "4k3/8/8/8/N7/8/8/4K3 w - - 0 1";
        let centre = "4k3/8/8/8/3N4/8/8/4K3 w - - 0 1";
        assert!(eval_fen(centre) > eval_fen(rim));
        // An advanced pawn is worth more than one at home.
        let home = "4k3/8/8/8/8/8/4P3/4K3 w - - 0 1";
        let advanced = "4k3/4P3/8/8/8/8/8/4K3 w - - 0 1";
        assert!(eval_fen(advanced) > eval_fen(home));
        // Same pawn read from black's side: e7 for black matches e2 for white.
        let black_home = "4k3/4p3/8/8/8/8/8/4K3 b - - 0 1";
        assert_eq!(eval_fen(black_home), eval_fen(home));
    }

    #[test]
    fn king_table_switches_in_the_endgame() {
        // All pieces still on: middlegame.
        let castled = "r1bq1rk1/pppp1ppp/2n2n2/2b1p3/2B1P3/2N2N2/PPPP1PPP/R1BQ1RK1 w - - 0 1";
        assert!(!is_endgame(&Board::from_fen(castled).unwrap()));

        // Kings and pawns only: endgame table, the central king is better.
        let corner = "4k3/pppp4/8/8/8/8/PPPP4/7K w - - 0 1";
        let central = "4k3/pppp4/8/8/3K4/8/PPPP4/8 w - - 0 1";
        assert!(is_endgame(&Board::from_fen(corner).unwrap()));
        assert!(eval_fen(central) > eval_fen(corner));

        // Queen plus one minor still counts as endgame; queen plus rook does not.
        assert!(is_endgame(&Board::from_fen("4k3/8/8/8/8/8/8/2NQK3 w - - 0 1").unwrap()));
        assert!(!is_endgame(&Board::from_fen("4k3/8/8/8/8/8/8/R2QK3 w - - 0 1").unwrap()));
    }

    #[test]
    fn mop_up_rewards_progress() {
        // The lone king is pushed back, always five steps from ours.
        let centre = eval_fen("8/8/4k3/8/1K6/8/8/7R w - - 0 1");
        let edge = eval_fen("2k5/8/8/8/1K6/8/8/7R w - - 0 1");
        let corner = eval_fen("k7/8/8/8/1K6/8/8/7R w - - 0 1");
        assert!(centre < edge && edge < corner);

        // Our king comes closer. Both squares are equally good in the
        // king table, so the difference is all mop-up.
        let far = eval_fen("k7/8/8/8/4K3/8/8/7R w - - 0 1");
        let near = eval_fen("k7/8/8/3K4/8/8/8/7R w - - 0 1");
        assert!(far < near);
    }

    #[test]
    fn mop_up_only_against_a_lone_king() {
        let bonus = |fen: &str| eval_parts(&Board::from_fen(fen).unwrap()).mop_up;
        let [white, black] = bonus("k7/8/8/8/3K4/8/8/7R w - - 0 1");
        assert!(white > 0 && black == 0);
        let [white, black] = bonus("k7/8/8/8/3K4/8/8/7q w - - 0 1");
        assert!(white == 0 && black > 0);
        // The other side still has a pawn, or there is nothing to mate with.
        assert_eq!(bonus("k7/p7/8/8/3K4/8/8/7R w - - 0 1"), [0, 0]);
        assert_eq!(bonus("k7/8/8/8/3K4/8/P7/7B w - - 0 1"), [0, 0]);
    }
}
