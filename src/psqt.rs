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
    Score::new(71, 116),
    Score::new(321, 335),
    Score::new(343, 346),
    Score::new(445, 606),
    Score::new(1061, 1042),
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
     109,  125,   75,   94,   62,  116,   35,  -12,
       1,   -5,   29,   28,   52,   50,   16,    9,
     -13,    7,    3,   27,   22,    8,   11,  -10,
     -23,   -6,   -5,   13,   13,    8,    6,  -20,
     -19,   -5,   -7,   -7,    1,   -1,   28,  -11,
     -26,   -5,  -19,  -19,  -13,   19,   36,  -19,
       0,    0,    0,    0,    0,    0,    0,    0,
];

#[rustfmt::skip]
const PAWN_ENDGAME: [i32; 64] = [
       0,    0,    0,    0,    0,    0,    0,    0,
     187,  176,  174,  135,  125,  138,  187,  173,
      87,   97,   74,   49,   35,   52,   72,   64,
      35,   23,   16,   -4,   -7,    8,   18,   13,
      15,   15,   -3,   -3,   -7,   -2,    6,   -2,
       8,    4,    1,   -1,    4,    7,    7,   -3,
      11,   15,   12,   10,    6,   11,    5,   -3,
       0,    0,    0,    0,    0,    0,    0,    0,
];

#[rustfmt::skip]
const KNIGHT_MIDDLEGAME: [i32; 64] = [
    -152,  -89,  -34,  -49,   58,  -97,  -15, -107,
     -58,  -27,   60,   42,   12,   68,   -2,  -13,
     -43,   62,   37,   65,   86,  121,   64,   37,
       1,    6,   20,   47,   24,   59,    5,   17,
      -4,    2,   13,    5,   21,   21,   10,   -2,
     -19,  -10,    4,   11,   21,    8,   21,  -11,
     -28,  -45,  -13,    0,    2,   19,  -16,  -14,
    -105,  -18,  -47,  -34,    3,  -21,  -16,  -21,
];

#[rustfmt::skip]
const KNIGHT_ENDGAME: [i32; 64] = [
     -52,  -35,  -10,  -27,  -28,  -22,  -60,  -93,
     -16,   -1,  -29,    0,   -9,  -25,  -24,  -45,
     -22,  -16,    9,    6,   -1,  -13,  -23,  -51,
     -15,    5,   16,   14,   14,    1,    5,  -19,
     -13,   -1,   19,   18,   10,    6,    2,  -22,
     -17,   -7,    0,    9,    5,   -8,  -21,  -22,
     -39,  -12,   -8,  -14,   -5,  -20,  -26,  -41,
     -30,  -46,  -15,  -14,  -19,  -22,  -36,  -64,
];

#[rustfmt::skip]
const BISHOP_MIDDLEGAME: [i32; 64] = [
     -29,    1,  -82,  -40,  -27,  -45,   10,   -8,
     -24,   11,   -7,   -9,   23,   39,   11,  -47,
      -7,   23,   31,   38,   29,   56,   34,    3,
      -5,    3,   11,   49,   29,   23,    3,   -2,
      -2,   17,    8,   22,   28,   10,    1,   -2,
       8,   19,   13,    9,   10,   25,   30,    9,
      13,   13,   20,    3,   10,   29,   33,    8,
     -22,    3,   -6,   -9,  -11,   -8,  -33,   -6,
];

#[rustfmt::skip]
const BISHOP_ENDGAME: [i32; 64] = [
     -12,  -17,   -7,  -11,  -16,   -4,  -11,  -21,
      -8,   -7,    1,   -7,   -6,  -20,   -6,  -11,
      -7,   -4,   -4,   -1,   -9,    1,  -10,   -4,
       1,    9,   12,    2,   12,   -1,    7,   -8,
      -4,    8,   12,   19,    5,   12,   -8,   -5,
     -15,    5,   16,    5,   16,   -2,  -11,  -12,
      -7,   -9,  -11,    0,    0,  -11,  -21,  -15,
     -15,    1,  -13,    0,  -12,  -17,   -1,  -10,
];

#[rustfmt::skip]
const ROOK_MIDDLEGAME: [i32; 64] = [
      28,   36,   30,   55,   55,    9,   31,   41,
      23,   28,   45,   62,   66,   71,   26,   45,
      -2,   12,   27,   39,   21,   38,   58,   15,
     -13,  -12,    2,   20,   12,   25,   -8,  -17,
     -33,  -28,  -20,    0,    5,   -9,    6,  -20,
     -44,  -21,  -16,  -13,   -1,   -5,    8,  -27,
     -33,  -14,  -21,   -2,    3,    1,   -7,  -62,
      -9,   -1,    2,   14,   17,   10,  -27,   -8,
];

#[rustfmt::skip]
const ROOK_ENDGAME: [i32; 64] = [
      15,   12,    9,    3,    0,    7,    3,    7,
      20,   14,   10,    7,    1,    3,    8,    6,
      13,   15,   11,    2,    0,   -3,   -2,    1,
      16,   13,   16,    7,    3,    0,    4,    3,
       8,   11,   15,    9,   -7,    2,  -10,   -7,
       2,    7,    3,    6,   -2,  -19,   -6,  -11,
       1,   -7,    2,   -5,  -20,  -17,  -13,   -7,
     -10,  -11,   -4,  -10,  -18,  -17,   -9,  -33,
];

#[rustfmt::skip]
const QUEEN_MIDDLEGAME: [i32; 64] = [
     -23,   -7,   27,    4,   41,   39,   40,   40,
     -21,  -27,   -6,   -5,  -13,   56,   28,   39,
      -5,    0,   -2,   -2,   31,   60,   53,   38,
     -14,  -14,  -15,  -13,    1,    6,   -8,    2,
      -6,  -23,   -6,  -16,   -8,  -11,   -5,    0,
      -2,    4,  -12,   -3,   -3,    0,   10,    5,
     -26,   -3,    9,   11,   10,   13,    4,   -3,
      -8,  -14,   -1,    9,   -5,  -24,  -25,  -48,
];

#[rustfmt::skip]
const QUEEN_ENDGAME: [i32; 64] = [
      -2,   14,   19,   23,   10,   13,    7,   14,
     -10,   28,   35,   42,   61,   23,   30,   -2,
     -15,   15,   13,   46,   48,   39,   25,    3,
       8,   24,   27,   50,   62,   41,   50,   35,
     -11,   29,   17,   54,   33,   33,   32,   22,
     -12,  -21,   18,    3,   11,   17,    4,    4,
     -19,  -22,  -30,  -17,  -31,  -29,  -36,  -35,
     -35,  -25,  -17,  -44,   -7,  -33,  -20,  -41,
];

/// Middlegame king: stay behind the pawns, ideally castled.
#[rustfmt::skip]
const KING_MIDDLEGAME: [i32; 64] = [
     -62,   26,   19,  -12,  -53,  -31,    5,   15,
      29,   -1,  -17,   -4,   -5,   -7,  -35,  -27,
      -8,   20,   -4,  -16,  -22,   -2,    9,  -24,
     -16,  -21,  -16,  -30,  -35,  -26,  -20,  -38,
     -46,   -3,  -29,  -39,  -48,  -45,  -32,  -52,
     -14,  -16,  -23,  -45,  -46,  -35,  -12,  -34,
       5,    1,  -13,  -55,  -44,  -12,   17,   24,
     -18,   27,   13,  -57,    8,  -21,   30,   20,
];

/// Endgame king: few attackers left, so walk to the centre and fight.
#[rustfmt::skip]
const KING_ENDGAME: [i32; 64] = [
     -68,  -25,  -17,  -15,   -3,   24,   20,   -9,
     -12,    6,   24,   24,   21,   29,   43,   14,
      14,   15,    7,   29,   35,   14,    9,   23,
      -7,   29,   21,   28,   31,   37,   32,   12,
     -20,   13,   27,   26,   26,   22,   19,  -12,
     -21,   -3,   14,   23,   25,   12,    1,  -11,
     -28,  -10,   -1,   14,    8,   -2,  -13,  -27,
     -41,  -38,  -16,  -21,  -49,  -29,  -39,  -55,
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
                assert_eq!(
                    (sum.middlegame(), sum.endgame()),
                    (middlegame - 10, endgame + 11)
                );
                let minus = -score * 3;
                assert_eq!(
                    (minus.middlegame(), minus.endgame()),
                    (-3 * middlegame, -3 * endgame)
                );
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
            piece_score(
                Piece::new(color, PieceKind::Pawn),
                Square::parse(sq).unwrap(),
            )
        };
        let entry = |i: usize| MATERIAL[0] + Score::new(PAWN_MIDDLEGAME[i], PAWN_ENDGAME[i]);
        // Second row of the table for white is rank 7, one step from promoting.
        assert_eq!(pawn(Color::White, "a7"), entry(8));
        assert_eq!(pawn(Color::White, "g2"), entry(6 * 8 + 6));
        assert_eq!(pawn(Color::Black, "g7"), -pawn(Color::White, "g2"));
    }
}
