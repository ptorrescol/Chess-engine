//! Mobility: how many useful squares each piece can go to.
//!
//! The piece-square tables only know where a piece stands. A bishop on a
//! good square is still a bad bishop when its own pawns block it, and this
//! is where that shows.
//!
//! A square counts when the piece attacks it, unless one of its own pieces
//! is there or an enemy pawn guards it: going there would just lose the
//! piece. Pins are ignored, to keep this fast.
//!
//! Every number of squares has its own value, because the steps are not
//! equally big: going from no squares to two matters more than from ten to
//! twelve.

use crate::attacks::{bishop_attacks, knight_attacks, rook_attacks};
use crate::bitboard::Bitboard;
use crate::board::Board;
use crate::psqt::Score;
use crate::types::{Color, PieceKind};

const KNIGHT: [Score; 9] = [
    Score::new(-13, -23),
    Score::new(-8, -9),
    Score::new(-2, -1),
    Score::new(0, 5),
    Score::new(2, 8),
    Score::new(4, 9),
    Score::new(4, 11),
    Score::new(4, 6),
    Score::new(12, -6),
];

const BISHOP: [Score; 14] = [
    Score::new(-15, -29),
    Score::new(-9, -18),
    Score::new(-8, -9),
    Score::new(-5, -3),
    Score::new(-2, 6),
    Score::new(-1, 10),
    Score::new(1, 16),
    Score::new(0, 19),
    Score::new(3, 14),
    Score::new(2, 16),
    Score::new(12, 5),
    Score::new(7, 5),
    Score::new(24, 8),
    Score::new(26, -7),
];

const ROOK: [Score; 15] = [
    Score::new(-11, -40),
    Score::new(-3, -19),
    Score::new(-3, -14),
    Score::new(-1, -11),
    Score::new(0, -5),
    Score::new(3, -3),
    Score::new(1, 4),
    Score::new(2, 5),
    Score::new(1, 8),
    Score::new(1, 11),
    Score::new(3, 12),
    Score::new(-5, 16),
    Score::new(-3, 17),
    Score::new(2, 14),
    Score::new(11, 7),
];

const QUEEN: [Score; 28] = [
    Score::new(-9, -26),
    Score::new(-13, -25),
    Score::new(-16, -33),
    Score::new(-12, -42),
    Score::new(-12, -38),
    Score::new(-11, -38),
    Score::new(-11, -18),
    Score::new(-11, -11),
    Score::new(-12, 1),
    Score::new(-12, 14),
    Score::new(-11, 11),
    Score::new(-11, 13),
    Score::new(-7, 17),
    Score::new(-8, 21),
    Score::new(-5, 24),
    Score::new(-1, 25),
    Score::new(-5, 32),
    Score::new(1, 28),
    Score::new(10, 27),
    Score::new(18, 21),
    Score::new(25, 6),
    Score::new(27, 0),
    Score::new(23, -7),
    Score::new(15, -18),
    Score::new(12, -6),
    Score::new(5, -22),
    Score::new(10, 13),
    Score::new(7, 1),
];

/// The mobility of all of `color`'s pieces, from its own point of view.
pub fn mobility(board: &Board, color: Color) -> Score {
    let occupied = board.occupied();
    let useful = !(board.color(color) | pawn_guarded(board, color.flip()));
    let mut score = Score::ZERO;
    for sq in board.pieces(color, PieceKind::Knight) {
        score += KNIGHT[(knight_attacks(sq) & useful).count() as usize];
    }
    for sq in board.pieces(color, PieceKind::Bishop) {
        score += BISHOP[(bishop_attacks(sq, occupied) & useful).count() as usize];
    }
    for sq in board.pieces(color, PieceKind::Rook) {
        score += ROOK[(rook_attacks(sq, occupied) & useful).count() as usize];
    }
    for sq in board.pieces(color, PieceKind::Queen) {
        let attacks = bishop_attacks(sq, occupied) | rook_attacks(sq, occupied);
        score += QUEEN[(attacks & useful).count() as usize];
    }
    score
}

/// Every square `color`'s pawns could capture on.
fn pawn_guarded(board: &Board, color: Color) -> Bitboard {
    let pawns = board.pieces(color, PieceKind::Pawn);
    let left = pawns & !Bitboard::FILE_A;
    let right = pawns & !Bitboard::FILE_H;
    match color {
        Color::White => left << 7 | right << 9,
        Color::Black => left >> 9 | right >> 7,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn white(fen: &str) -> Score {
        mobility(&Board::from_fen(fen).unwrap(), Color::White)
    }

    #[test]
    fn counts_reachable_squares() {
        assert_eq!(white("4k3/8/8/8/3N4/8/8/4K3 w - - 0 1"), KNIGHT[8]);
        assert_eq!(white("4k3/8/8/8/8/8/8/N3K3 w - - 0 1"), KNIGHT[2]);
        assert_eq!(white("4k3/8/8/8/3B4/8/8/4K3 w - - 0 1"), BISHOP[13]);
        // The king on e1 is in the rook's way.
        assert_eq!(white("4k3/8/8/8/8/8/8/R3K3 w - - 0 1"), ROOK[10]);
        assert_eq!(white("4k3/8/8/8/3Q4/8/8/4K3 w - - 0 1"), QUEEN[27]);
    }

    #[test]
    fn own_pieces_block_and_enemies_can_be_taken() {
        // c1 behind its own pawns on b2 and d2.
        assert_eq!(white("4k3/8/8/8/8/8/1P1P4/2B1K3 w - - 0 1"), BISHOP[0]);
        // Black pawns there instead: both can be captured, and what they
        // guard is not on the bishop's way.
        assert_eq!(white("4k3/8/8/8/8/8/1p1p4/2B1K3 w - - 0 1"), BISHOP[2]);
    }

    #[test]
    fn guarded_squares_do_not_count() {
        // The pawn on e7 takes d6 and f6 away from the knight on e4.
        assert_eq!(white("4k3/4p3/8/8/4N3/8/8/4K3 w - - 0 1"), KNIGHT[6]);
        // Pawns on the edge don't guard anything on the other side.
        let guarded =
            |fen: &str, color| pawn_guarded(&Board::from_fen(fen).unwrap(), color).count();
        assert_eq!(
            guarded("4k3/p6p/8/8/8/8/P6P/4K3 w - - 0 1", Color::White),
            2
        );
        assert_eq!(
            guarded("4k3/p6p/8/8/8/8/P6P/4K3 w - - 0 1", Color::Black),
            2
        );
    }
}
