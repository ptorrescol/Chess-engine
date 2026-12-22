//! Pawn structure: which pawns are strong or weak because of where the
//! other pawns are.
//!
//! - A passed pawn has no enemy pawn in front of it, on its own file or
//!   the ones next to it. Only pieces can stop it from promoting, so it
//!   is worth more the further it gets, most of all in the endgame.
//! - Doubled pawns stand on the same file. The one behind is stuck.
//! - An isolated pawn has no pawn of its own color on the files next to
//!   it, so no pawn can ever defend it.
//!
//! All of this is worked out again for every position. Storing the scores
//! per pawn structure was tried, but keeping track of which structure is on
//! the board cost more time than it saved.

use crate::bitboard::Bitboard;
use crate::board::Board;
use crate::psqt::Score;
use crate::types::{Color, PieceKind, Square};

/// By how far the pawn has come, from its own side's first rank. The
/// piece-square tables already reward advanced pawns, this is on top.
const PASSED: [Score; 8] = [
    Score::ZERO,
    Score::new(0, 4),
    Score::new(-3, 11),
    Score::new(-2, 39),
    Score::new(3, 74),
    Score::new(24, 96),
    Score::new(28, 92),
    Score::ZERO,
];

/// For every pawn with another one of its own in front of it.
const DOUBLED: Score = Score::new(-2, -28);

const ISOLATED: Score = Score::new(-15, -7);

/// The pawn structure of `color`, from its own point of view.
///
/// Works on all the pawns at once instead of one by one, which takes only
/// a handful of shifts.
pub fn pawn_structure(board: &Board, color: Color) -> Score {
    let ours = board.pieces(color, PieceKind::Pawn);
    let theirs = board.pieces(color.flip(), PieceKind::Pawn);

    let doubled = ours & ahead(color.flip(), ours);
    let files = ours | ahead(Color::White, ours) | ahead(Color::Black, ours);
    let isolated = ours & !beside(files);
    // An enemy pawn stops ours on every square it still has in front of
    // it and on the files next to those. Of two pawns on the same file
    // only the front one counts as passed.
    let guarded = ahead(color.flip(), theirs);
    let passed = ours & !(guarded | beside(guarded) | doubled);

    let mut score = DOUBLED * doubled.count() as i32 + ISOLATED * isolated.count() as i32;
    for sq in passed {
        score += PASSED[ranks_advanced(color, sq)];
    }
    score
}

/// All the squares in front of these, as seen by `color`.
fn ahead(color: Color, squares: Bitboard) -> Bitboard {
    // Each step doubles how far it reaches.
    match color {
        Color::White => {
            let mut fill = squares << 8;
            fill |= fill << 8;
            fill |= fill << 16;
            fill | fill << 32
        }
        Color::Black => {
            let mut fill = squares >> 8;
            fill |= fill >> 8;
            fill |= fill >> 16;
            fill | fill >> 32
        }
    }
}

/// The squares directly left and right of these.
fn beside(squares: Bitboard) -> Bitboard {
    (squares & !Bitboard::FILE_A) >> 1 | (squares & !Bitboard::FILE_H) << 1
}

fn ranks_advanced(color: Color, sq: Square) -> usize {
    match color {
        Color::White => sq.rank() as usize,
        Color::Black => 7 - sq.rank() as usize,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn structure(fen: &str, color: Color) -> Score {
        pawn_structure(&Board::from_fen(fen).unwrap(), color)
    }

    #[test]
    fn healthy_pawns_score_nothing() {
        assert_eq!(structure(crate::fen::STARTPOS, Color::White), Score::ZERO);
        assert_eq!(structure(crate::fen::STARTPOS, Color::Black), Score::ZERO);
    }

    #[test]
    fn passed_pawns() {
        // White's d5 and e4 are past everything. Black's a7 is too: the
        // white pawns are not on the a or b file.
        let fen = "4k3/p7/8/3P4/4P3/8/8/4K3 w - - 0 1";
        assert_eq!(structure(fen, Color::White), PASSED[4] + PASSED[3]);
        assert_eq!(structure(fen, Color::Black), PASSED[1] + ISOLATED);
        // A pawn on the next file still guards the way.
        let fen = "4k3/4p3/8/3P4/4P3/8/8/4K3 w - - 0 1";
        assert_eq!(structure(fen, Color::White), Score::ZERO);
        // Not once it's behind or level.
        let fen = "4k3/8/8/3Pp3/4P3/8/8/4K3 w - - 0 1";
        assert_eq!(structure(fen, Color::White), PASSED[4]);
        assert_eq!(structure(fen, Color::Black), ISOLATED);
    }

    #[test]
    fn doubled_and_isolated_pawns() {
        // Two pawns on c, one on b. Black's pawns stop all of them.
        let fen = "4k3/1pp5/8/8/2P5/1PP5/8/4K3 w - - 0 1";
        assert_eq!(structure(fen, Color::White), DOUBLED);
        assert_eq!(structure(fen, Color::Black), Score::ZERO);
        // Without the b-pawns both are isolated too.
        let fen = "4k3/2p5/8/8/2P5/2P5/8/4K3 w - - 0 1";
        assert_eq!(structure(fen, Color::White), DOUBLED + ISOLATED * 2);
        // Only the front one of a doubled pair is passed.
        let fen = "4k3/8/8/8/2P5/2P5/8/4K3 w - - 0 1";
        assert_eq!(
            structure(fen, Color::White),
            DOUBLED + ISOLATED * 2 + PASSED[3]
        );
    }

    #[test]
    fn edge_files_have_one_neighbour() {
        // The h-pawn doesn't count as next to the a-pawn.
        let fen = "4k3/8/8/8/8/8/P6P/4K3 w - - 0 1";
        assert_eq!(structure(fen, Color::White), (ISOLATED + PASSED[1]) * 2);
    }
}
