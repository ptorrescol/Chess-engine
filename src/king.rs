//! King safety: how well a king is protected.
//!
//! The piece-square tables already like a king in the corner, but not every
//! corner is safe. Pawns in front of the king keep the enemy away, and
//! without them its rooks and queen look straight at it.
//!
//! This matters while there are pieces left to attack with. In the endgame
//! the king has to come out, so there staying behind the pawns costs a bit.

use crate::bitboard::Bitboard;
use crate::board::Board;
use crate::psqt::Score;
use crate::types::{Color, PieceKind};

/// For every pawn right in front of the king, straight or diagonally.
const COVER_NEAR: Score = Score::new(6, -7);

/// For every pawn one step further away.
const COVER_FAR: Score = Score::new(6, -8);

/// For every file at the king without any pawns.
const KING_OPEN_FILE: Score = Score::new(-14, -11);

/// For every file at the king where only the enemy has pawns.
const KING_HALF_OPEN_FILE: Score = Score::new(-11, 14);

/// How well `color`'s own pawns protect its king.
///
/// Looks at the king's file and the ones next to it. A king on the edge
/// counts as one step further in, so that it always has three files.
pub fn pawn_cover(board: &Board, color: Color) -> Score {
    let king = board.king_square(color);
    let middle = king.file().clamp(1, 6);
    let files = Bitboard::file(middle - 1) | Bitboard::file(middle) | Bitboard::file(middle + 1);
    let row = files & Bitboard::rank(king.rank());
    let (near, far) = match color {
        Color::White => (row << 8, row << 16),
        Color::Black => (row >> 8, row >> 16),
    };

    let ours = board.pieces(color, PieceKind::Pawn);
    let theirs = board.pieces(color.flip(), PieceKind::Pawn);
    let mut score =
        COVER_NEAR * (ours & near).count() as i32 + COVER_FAR * (ours & far).count() as i32;
    for file in middle - 1..=middle + 1 {
        let file = Bitboard::file(file);
        if (file & ours).is_empty() {
            score += if (file & theirs).is_empty() {
                KING_OPEN_FILE
            } else {
                KING_HALF_OPEN_FILE
            };
        }
    }
    score
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cover(fen: &str, color: Color) -> Score {
        pawn_cover(&Board::from_fen(fen).unwrap(), color)
    }

    #[test]
    fn pawns_in_front_of_the_king() {
        let fen = "6k1/5p1p/6p1/8/8/8/5PPP/6K1 w - - 0 1";
        assert_eq!(cover(fen, Color::White), COVER_NEAR * 3);
        assert_eq!(cover(fen, Color::Black), COVER_NEAR * 2 + COVER_FAR);
        // Too far away to protect anything, but the file is still closed.
        let fen = "6k1/8/8/6p1/6P1/8/5P1P/6K1 w - - 0 1";
        assert_eq!(cover(fen, Color::White), COVER_NEAR * 2);
    }

    #[test]
    fn open_files_at_the_king() {
        // No pawns on g, only a black one on f.
        let fen = "6k1/5p1p/8/8/8/8/7P/6K1 w - - 0 1";
        assert_eq!(
            cover(fen, Color::White),
            COVER_NEAR + KING_OPEN_FILE + KING_HALF_OPEN_FILE
        );
        assert_eq!(cover(fen, Color::Black), COVER_NEAR * 2 + KING_OPEN_FILE);
        // Files further away don't matter.
        let fen = "6k1/8/8/8/8/8/5PPP/6K1 w - - 0 1";
        assert_eq!(cover(fen, Color::White), COVER_NEAR * 3);
    }

    #[test]
    fn king_on_the_edge_has_three_files() {
        let fen = "7k/8/8/8/8/8/5PPP/7K w - - 0 1";
        assert_eq!(cover(fen, Color::White), COVER_NEAR * 3);
        assert_eq!(cover(fen, Color::Black), KING_HALF_OPEN_FILE * 3);
        // A king that has walked up the board leaves its pawns behind.
        let fen = "7k/8/8/8/7K/8/5PPP/8 w - - 0 1";
        assert_eq!(cover(fen, Color::White), Score::ZERO);
        let fen = "K7/8/8/8/8/8/PPP5/7k w - - 0 1";
        assert_eq!(cover(fen, Color::White), Score::ZERO);
    }
}
