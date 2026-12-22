//! Scores with a middlegame and an endgame half, and the table that says
//! what every piece is worth on every square.
//!
//! The same piece on the same square can be good early and bad late: a
//! king in the centre is in danger while the queens are on, and strong
//! once they're gone. So everything gets two values, and `Score::taper`
//! blends them according to how many pieces are left.
//!
//! The values started out as those of PeSTO by Ronald Friederich, from the
//! Chess Programming Wiki. Together with the bonuses in `pawns` and `eval`
//! they were then tuned on 1.7 million positions from fast games Mayfly
//! played against itself, to predict a mix of what a search says about the
//! position (three quarters) and how the game ended (one quarter).

use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

use crate::types::{Piece, PieceKind, Square};

/// A middlegame and an endgame value in one number: the endgame value in
/// the upper 16 bits, the middlegame value in the lower 16. Adding two of
/// these adds both halves at once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Score(i32);

impl Score {
    pub const ZERO: Score = Score(0);

    pub const fn new(middlegame: i32, endgame: i32) -> Score {
        Score((endgame << 16) + middlegame)
    }

    pub const fn middlegame(self) -> i32 {
        self.0 as i16 as i32
    }

    pub const fn endgame(self) -> i32 {
        // A negative middlegame value has borrowed one from the upper
        // half. Rounding instead of cutting off gives it back.
        ((self.0 + 0x8000) >> 16) as i16 as i32
    }

    /// The blend for a phase from `MAX_PHASE` (all middlegame) down to 0
    /// (all endgame).
    pub const fn taper(self, phase: i32) -> i32 {
        (self.middlegame() * phase + self.endgame() * (MAX_PHASE - phase)) / MAX_PHASE
    }
}

impl Add for Score {
    type Output = Score;
    fn add(self, rhs: Score) -> Score {
        Score(self.0 + rhs.0)
    }
}

impl AddAssign for Score {
    fn add_assign(&mut self, rhs: Score) {
        self.0 += rhs.0;
    }
}

impl Sub for Score {
    type Output = Score;
    fn sub(self, rhs: Score) -> Score {
        Score(self.0 - rhs.0)
    }
}

impl SubAssign for Score {
    fn sub_assign(&mut self, rhs: Score) {
        self.0 -= rhs.0;
    }
}

impl Neg for Score {
    type Output = Score;
    fn neg(self) -> Score {
        Score(-self.0)
    }
}

impl Mul<i32> for Score {
    type Output = Score;
    fn mul(self, rhs: i32) -> Score {
        Score(self.0 * rhs)
    }
}

/// How much each piece kind counts towards the middlegame, indexed by
/// `PieceKind::index()`.
pub const PHASE_WEIGHTS: [i32; 6] = [0, 1, 1, 2, 4, 0];

/// The phase with all the pieces on the board.
pub const MAX_PHASE: i32 = 24;

/// Material, indexed by `PieceKind::index()`. The king gets 0: both sides
/// always have one, so it cancels out.
const MATERIAL: [Score; 6] = [
    Score::new(73, 106),
    Score::new(302, 321),
    Score::new(319, 335),
    Score::new(415, 575),
    Score::new(999, 995),
    Score::ZERO,
];

/// What a piece is worth where it stands, material included, from white's
/// point of view: black pieces count as negative.
pub fn piece_score(piece: Piece, sq: Square) -> Score {
    PIECE_SCORES[piece.color.index()][piece.kind.index()][sq.index()]
}

/// What a piece of this kind is worth anywhere.
pub fn material(kind: PieceKind) -> Score {
    MATERIAL[kind.index()]
}

/// Put together at compile time from the tables below.
///
/// Those have rank 8 in the first row, while our squares start at a1. For
/// white that means flipping the rank, which is what `^ 56` does. For
/// black the square is used as is: a black pawn on e7 reads the same
/// entry as a white pawn on e2.
static PIECE_SCORES: [[[Score; 64]; 6]; 2] = {
    let tables = [
        (&PAWN_MIDDLEGAME, &PAWN_ENDGAME),
        (&KNIGHT_MIDDLEGAME, &KNIGHT_ENDGAME),
        (&BISHOP_MIDDLEGAME, &BISHOP_ENDGAME),
        (&ROOK_MIDDLEGAME, &ROOK_ENDGAME),
        (&QUEEN_MIDDLEGAME, &QUEEN_ENDGAME),
        (&KING_MIDDLEGAME, &KING_ENDGAME),
    ];
    let mut scores = [[[Score::ZERO; 64]; 6]; 2];
    // `for` isn't allowed in constants.
    let mut kind = 0;
    while kind < 6 {
        let mut sq = 0;
        while sq < 64 {
            let (middlegame, endgame) = tables[kind];
            let square = Score::new(middlegame[sq], endgame[sq]);
            let score = MATERIAL[kind].0 + square.0;
            scores[0][kind][sq ^ 56] = Score(score);
            scores[1][kind][sq] = Score(-score);
            sq += 1;
        }
        kind += 1;
    }
    scores
};

// Written the way you'd look at the board from white's side: the first
// row is rank 8, the last row is rank 1, files a..h left to right.

#[rustfmt::skip]
const PAWN_MIDDLEGAME: [i32; 64] = [
       0,    0,    0,    0,    0,    0,    0,    0,
     103,  130,   68,   96,   65,  122,   35,  -12,
      -2,    1,   28,   29,   58,   53,   21,   -7,
     -13,    9,    5,   27,   24,   12,   13,  -14,
     -25,   -5,   -7,   14,   13,    9,    8,  -21,
     -21,   -6,   -8,   -7,    0,    4,   31,  -10,
     -30,   -7,  -23,  -25,  -16,   23,   37,  -19,
       0,    0,    0,    0,    0,    0,    0,    0,
];

#[rustfmt::skip]
const PAWN_ENDGAME: [i32; 64] = [
       0,    0,    0,    0,    0,    0,    0,    0,
     184,  173,  167,  135,  135,  133,  175,  178,
      93,   98,   80,   58,   44,   52,   77,   75,
      35,   24,   15,   -1,   -6,    3,   15,   14,
      17,   13,   -2,   -3,   -9,   -7,    2,   -1,
       9,    6,    0,   -2,    2,    1,    2,   -4,
      15,   16,   13,    8,    5,    5,    2,   -2,
       0,    0,    0,    0,    0,    0,    0,    0,
];

#[rustfmt::skip]
const KNIGHT_MIDDLEGAME: [i32; 64] = [
    -161,  -89,  -34,  -49,   60,  -97,  -15, -107,
     -67,  -34,   67,   39,   19,   65,    4,  -15,
     -45,   63,   39,   68,   86,  126,   70,   41,
      -4,   13,   22,   51,   31,   65,   12,   20,
      -7,    4,   18,    8,   24,   20,   16,   -6,
     -18,   -8,    8,   12,   20,   10,   24,  -14,
     -29,  -50,  -12,   -4,   -3,   19,  -15,  -17,
    -105,  -25,  -54,  -36,  -10,  -26,  -22,  -23,
];

#[rustfmt::skip]
const KNIGHT_ENDGAME: [i32; 64] = [
     -56,  -37,  -12,  -27,  -30,  -25,  -62,  -97,
     -21,   -4,  -26,    0,   -9,  -24,  -24,  -49,
     -23,  -16,   10,    8,   -1,  -11,  -20,  -45,
     -15,    6,   19,   18,   18,    5,    7,  -19,
     -15,   -3,   19,   22,   13,   11,    3,  -21,
     -20,   -4,    2,   12,    8,   -4,  -19,  -23,
     -41,  -17,   -8,  -10,   -3,  -19,  -24,  -43,
     -30,  -54,  -20,  -16,  -21,  -20,  -47,  -64,
];

#[rustfmt::skip]
const BISHOP_MIDDLEGAME: [i32; 64] = [
     -29,    3,  -82,  -38,  -26,  -43,    8,   -8,
     -25,   15,  -12,  -11,   28,   51,   16,  -47,
     -11,   32,   39,   42,   34,   54,   36,    3,
      -3,    5,   17,   51,   36,   31,    7,   -2,
      -4,   17,   11,   25,   32,   14,    6,   -3,
       5,   18,   14,   10,   10,   23,   26,    9,
       8,   11,   17,   -1,    6,   24,   29,    3,
     -30,   -2,  -12,  -17,  -15,  -14,  -37,  -16,
];

#[rustfmt::skip]
const BISHOP_ENDGAME: [i32; 64] = [
     -13,  -19,   -9,   -9,  -10,   -6,  -14,  -23,
      -8,   -4,    6,   -9,   -3,  -16,   -4,  -13,
      -1,   -5,   -1,    1,   -5,    4,   -4,    1,
       0,   12,   13,    5,   12,    4,    6,   -3,
      -4,    8,   14,   19,    6,   13,   -5,   -9,
     -13,    2,   15,    9,   16,    0,  -10,  -15,
     -11,  -13,  -10,   -1,    3,  -10,  -20,  -23,
     -21,   -6,  -28,   -4,  -13,  -23,   -3,  -15,
];

#[rustfmt::skip]
const ROOK_MIDDLEGAME: [i32; 64] = [
      31,   40,   31,   52,   59,    9,   31,   43,
      27,   31,   52,   61,   74,   69,   26,   45,
      -2,   17,   27,   38,   19,   42,   60,   16,
     -18,  -10,    5,   24,   19,   30,   -8,  -18,
     -34,  -26,  -15,    0,    7,   -7,    6,  -21,
     -44,  -23,  -15,  -15,    1,   -4,    1,  -30,
     -37,  -14,  -21,   -8,   -1,    2,   -7,  -68,
     -10,   -5,   -1,   10,   12,    4,  -35,  -17,
];

#[rustfmt::skip]
const ROOK_ENDGAME: [i32; 64] = [
      15,   12,   12,    8,    5,   10,    6,    7,
      18,   15,   10,    8,   -2,    4,    9,    6,
      12,   12,   10,    3,    3,   -3,   -3,    0,
      13,    9,   14,    4,    1,    0,    1,    3,
       6,    8,   11,    6,   -7,   -2,   -9,   -9,
      -1,    4,   -1,    3,   -5,  -16,   -7,  -14,
      -2,   -6,    0,   -3,  -16,  -13,  -12,   -5,
      -9,   -5,   -1,   -6,  -13,  -15,   -3,  -30,
];

#[rustfmt::skip]
const QUEEN_MIDDLEGAME: [i32; 64] = [
     -26,   -2,   29,   10,   52,   42,   42,   43,
     -21,  -29,   -3,    0,  -14,   57,   28,   46,
      -8,   -8,    5,    5,   31,   58,   50,   44,
     -20,  -19,  -13,  -11,    2,   12,   -7,    1,
      -6,  -23,   -6,  -10,   -4,   -8,   -3,   -3,
      -8,    4,  -10,   -3,   -4,   -2,    9,    3,
     -32,   -5,    7,    5,    5,   12,   -1,   -1,
      -6,  -19,   -6,    5,  -15,  -26,  -29,  -50,
];

#[rustfmt::skip]
const QUEEN_ENDGAME: [i32; 64] = [
      -6,   19,   22,   26,   20,   17,    9,   18,
     -14,   25,   35,   42,   60,   25,   30,   -2,
     -17,   11,   11,   48,   48,   37,   22,    4,
       6,   24,   26,   48,   59,   40,   53,   35,
     -15,   29,   19,   50,   32,   33,   34,   22,
     -14,  -24,   17,    5,   10,   16,    6,    4,
     -21,  -22,  -30,  -16,  -23,  -26,  -36,  -33,
     -35,  -27,  -20,  -47,   -6,  -33,  -20,  -41,
];

/// Middlegame king: stay behind the pawns, ideally castled.
#[rustfmt::skip]
const KING_MIDDLEGAME: [i32; 64] = [
     -64,   24,   17,  -14,  -55,  -33,    3,   14,
      29,   -1,  -19,   -6,   -7,   -5,  -36,  -28,
      -9,   22,   -1,  -16,  -20,    1,   16,  -22,
     -17,  -20,  -14,  -29,  -32,  -25,  -15,  -36,
     -48,   -1,  -28,  -40,  -47,  -44,  -31,  -51,
     -14,  -14,  -22,  -46,  -45,  -31,  -12,  -29,
       3,    5,  -11,  -61,  -46,  -13,   15,   18,
     -16,   28,    8,  -58,    4,  -25,   32,   20,
];

/// Endgame king: few attackers left, so walk to the centre and fight.
#[rustfmt::skip]
const KING_ENDGAME: [i32; 64] = [
     -72,  -31,  -18,  -17,   -8,   19,   11,  -14,
     -12,   12,   18,   19,   19,   34,   35,   13,
      12,   15,   12,   21,   28,   24,   21,   19,
      -8,   26,   19,   24,   28,   37,   33,   10,
     -19,    4,   22,   21,   24,   24,   20,   -9,
     -20,   -2,   11,   19,   23,   17,    9,   -5,
     -27,  -10,   -1,   12,   10,    3,   -3,  -15,
     -48,  -36,  -18,  -18,  -44,  -22,  -32,  -45,
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Color;

    #[test]
    fn both_halves_survive_packing() {
        for middlegame in [-5000, -1, 0, 1, 5000] {
            for endgame in [-5000, -1, 0, 1, 5000] {
                let score = Score::new(middlegame, endgame);
                assert_eq!((score.middlegame(), score.endgame()), (middlegame, endgame));
                let sum = score + Score::new(-7, 9) - Score::new(3, -2);
                assert_eq!((sum.middlegame(), sum.endgame()), (middlegame - 10, endgame + 11));
                let minus = -score * 3;
                assert_eq!((minus.middlegame(), minus.endgame()), (-3 * middlegame, -3 * endgame));
            }
        }
    }

    #[test]
    fn taper_blends() {
        let score = Score::new(100, -20);
        assert_eq!(score.taper(MAX_PHASE), 100);
        assert_eq!(score.taper(0), -20);
        assert_eq!(score.taper(MAX_PHASE / 2), 40);
    }

    #[test]
    fn tables_are_the_right_way_up() {
        let pawn = |color, sq: &str| {
            piece_score(Piece::new(color, PieceKind::Pawn), Square::parse(sq).unwrap())
        };
        let entry = |i: usize| MATERIAL[0] + Score::new(PAWN_MIDDLEGAME[i], PAWN_ENDGAME[i]);
        // Second row of the table for white is rank 7, one step from promoting.
        assert_eq!(pawn(Color::White, "a7"), entry(8));
        assert_eq!(pawn(Color::White, "g2"), entry(6 * 8 + 6));
        assert_eq!(pawn(Color::Black, "g7"), -pawn(Color::White, "g2"));
    }
}
