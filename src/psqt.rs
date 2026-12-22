//! Scores with a middlegame and an endgame half, and the table that says
//! what every piece is worth on every square.
//!
//! The same piece on the same square can be good early and bad late: a
//! king in the centre is in danger while the queens are on, and strong
//! once they're gone. So everything gets two values, and `Score::taper`
//! blends them according to how many pieces are left.
//!
//! The values are those of PeSTO by Ronald Friederich, from the Chess
//! Programming Wiki. They were tuned on many games to work without any
//! other knowledge.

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
    Score::new(82, 94),
    Score::new(337, 281),
    Score::new(365, 297),
    Score::new(477, 512),
    Score::new(1025, 936),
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
      98,  134,   61,   95,   68,  126,   34,  -11,
      -6,    7,   26,   31,   65,   56,   25,  -20,
     -14,   13,    6,   21,   23,   12,   17,  -23,
     -27,   -2,   -5,   12,   17,    6,   10,  -25,
     -26,   -4,   -4,  -10,    3,    3,   33,  -12,
     -35,   -1,  -20,  -23,  -15,   24,   38,  -22,
       0,    0,    0,    0,    0,    0,    0,    0,
];

#[rustfmt::skip]
const PAWN_ENDGAME: [i32; 64] = [
       0,    0,    0,    0,    0,    0,    0,    0,
     178,  173,  158,  134,  147,  132,  165,  187,
      94,  100,   85,   67,   56,   53,   82,   84,
      32,   24,   13,    5,   -2,    4,   17,   17,
      13,    9,   -3,   -7,   -7,   -8,    3,   -1,
       4,    7,   -6,    1,    0,   -5,   -1,   -8,
      13,    8,    8,   10,   13,    0,    2,   -7,
       0,    0,    0,    0,    0,    0,    0,    0,
];

#[rustfmt::skip]
const KNIGHT_MIDDLEGAME: [i32; 64] = [
    -167,  -89,  -34,  -49,   61,  -97,  -15, -107,
     -73,  -41,   72,   36,   23,   62,    7,  -17,
     -47,   60,   37,   65,   84,  129,   73,   44,
      -9,   17,   19,   53,   37,   69,   18,   22,
     -13,    4,   16,   13,   28,   19,   21,   -8,
     -23,   -9,   12,   10,   19,   17,   25,  -16,
     -29,  -53,  -12,   -3,   -1,   18,  -14,  -19,
    -105,  -21,  -58,  -33,  -17,  -28,  -19,  -23,
];

#[rustfmt::skip]
const KNIGHT_ENDGAME: [i32; 64] = [
     -58,  -38,  -13,  -28,  -31,  -27,  -63,  -99,
     -25,   -8,  -25,   -2,   -9,  -25,  -24,  -52,
     -24,  -20,   10,    9,   -1,   -9,  -19,  -41,
     -17,    3,   22,   22,   22,   11,    8,  -18,
     -18,   -6,   16,   25,   16,   17,    4,  -18,
     -23,   -3,   -1,   15,   10,   -3,  -20,  -22,
     -42,  -20,  -10,   -5,   -2,  -20,  -23,  -44,
     -29,  -51,  -23,  -15,  -22,  -18,  -50,  -64,
];

#[rustfmt::skip]
const BISHOP_MIDDLEGAME: [i32; 64] = [
     -29,    4,  -82,  -37,  -25,  -42,    7,   -8,
     -26,   16,  -18,  -13,   30,   59,   18,  -47,
     -16,   37,   43,   40,   35,   50,   37,   -2,
      -4,    5,   19,   50,   37,   37,    7,   -2,
      -6,   13,   13,   26,   34,   12,   10,    4,
       0,   15,   15,   15,   14,   27,   18,   10,
       4,   15,   16,    0,    7,   21,   33,    1,
     -33,   -3,  -14,  -21,  -13,  -12,  -39,  -21,
];

#[rustfmt::skip]
const BISHOP_ENDGAME: [i32; 64] = [
     -14,  -21,  -11,   -8,   -7,   -9,  -17,  -24,
      -8,   -4,    7,  -12,   -3,  -13,   -4,  -14,
       2,   -8,    0,   -1,   -2,    6,    0,    4,
      -3,    9,   12,    9,   14,   10,    3,    2,
      -6,    3,   13,   19,    7,   10,   -3,   -9,
     -12,   -3,    8,   10,   13,    3,   -7,  -15,
     -14,  -18,   -7,   -1,    4,   -9,  -15,  -27,
     -23,   -9,  -23,   -5,   -9,  -16,   -5,  -17,
];

#[rustfmt::skip]
const ROOK_MIDDLEGAME: [i32; 64] = [
      32,   42,   32,   51,   63,    9,   31,   43,
      27,   32,   58,   62,   80,   67,   26,   44,
      -5,   19,   26,   36,   17,   45,   61,   16,
     -24,  -11,    7,   26,   24,   35,   -8,  -20,
     -36,  -26,  -12,   -1,    9,   -7,    6,  -23,
     -45,  -25,  -16,  -17,    3,    0,   -5,  -33,
     -44,  -16,  -20,   -9,   -1,   11,   -6,  -71,
     -19,  -13,    1,   17,   16,    7,  -37,  -26,
];

#[rustfmt::skip]
const ROOK_ENDGAME: [i32; 64] = [
      13,   10,   18,   15,   12,   12,    8,    5,
      11,   13,   13,   11,   -3,    3,    8,    3,
       7,    7,    7,    5,    4,   -3,   -5,   -3,
       4,    3,   13,    1,    2,    1,   -1,    2,
       3,    5,    8,    4,   -5,   -6,   -8,  -11,
      -4,    0,   -5,   -1,   -7,  -12,   -8,  -16,
      -6,   -6,    0,    2,   -9,   -9,  -11,   -3,
      -9,    2,    3,   -1,   -5,  -13,    4,  -20,
];

#[rustfmt::skip]
const QUEEN_MIDDLEGAME: [i32; 64] = [
     -28,    0,   29,   12,   59,   44,   43,   45,
     -24,  -39,   -5,    1,  -16,   57,   28,   54,
     -13,  -17,    7,    8,   29,   56,   47,   57,
     -27,  -27,  -16,  -16,   -1,   17,   -2,    1,
      -9,  -26,   -9,  -10,   -2,   -4,    3,   -3,
     -14,    2,  -11,   -2,   -5,    2,   14,    5,
     -35,   -8,   11,    2,    8,   15,   -3,    1,
      -1,  -18,   -9,   10,  -15,  -25,  -31,  -50,
];

#[rustfmt::skip]
const QUEEN_ENDGAME: [i32; 64] = [
      -9,   22,   22,   27,   27,   19,   10,   20,
     -17,   20,   32,   41,   58,   25,   30,    0,
     -20,    6,    9,   49,   47,   35,   19,    9,
       3,   22,   24,   45,   57,   40,   57,   36,
     -18,   28,   19,   47,   31,   34,   39,   23,
     -16,  -27,   15,    6,    9,   17,   10,    5,
     -22,  -23,  -30,  -16,  -16,  -23,  -36,  -32,
     -33,  -28,  -22,  -43,   -5,  -32,  -20,  -41,
];

/// Middlegame king: stay behind the pawns, ideally castled.
#[rustfmt::skip]
const KING_MIDDLEGAME: [i32; 64] = [
     -65,   23,   16,  -15,  -56,  -34,    2,   13,
      29,   -1,  -20,   -7,   -8,   -4,  -38,  -29,
      -9,   24,    2,  -16,  -20,    6,   22,  -22,
     -17,  -20,  -12,  -27,  -30,  -25,  -14,  -36,
     -49,   -1,  -27,  -39,  -46,  -44,  -33,  -51,
     -14,  -14,  -22,  -46,  -44,  -30,  -15,  -27,
       1,    7,   -8,  -64,  -43,  -16,    9,    8,
     -15,   36,   12,  -54,    8,  -28,   24,   14,
];

/// Endgame king: few attackers left, so walk to the centre and fight.
#[rustfmt::skip]
const KING_ENDGAME: [i32; 64] = [
     -74,  -35,  -18,  -18,  -11,   15,    4,  -17,
     -12,   17,   14,   17,   17,   38,   23,   11,
      10,   17,   23,   15,   20,   45,   44,   13,
      -8,   22,   24,   27,   26,   33,   26,    3,
     -18,   -4,   21,   24,   27,   23,    9,  -11,
     -19,   -3,   11,   21,   23,   16,    7,   -9,
     -27,  -11,    4,   13,   14,    4,   -5,  -17,
     -53,  -34,  -21,  -11,  -28,  -14,  -24,  -43,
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
        // Second row of the table for white is rank 7, one step from promoting.
        assert_eq!(pawn(Color::White, "a7"), Score::new(82 + 98, 94 + 178));
        assert_eq!(pawn(Color::White, "g2"), Score::new(82 + 38, 94 + 2));
        assert_eq!(pawn(Color::Black, "g7"), -pawn(Color::White, "g2"));
    }
}
