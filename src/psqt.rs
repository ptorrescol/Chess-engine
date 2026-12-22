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
    Score::new(74, 108),
    Score::new(314, 327),
    Score::new(337, 337),
    Score::new(436, 592),
    Score::new(1046, 1016),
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
     106,  127,   72,   95,   63,  119,   35,  -12,
      -1,   -3,   28,   27,   54,   51,   18,    3,
     -14,    6,    2,   26,   21,   10,   12,  -11,
     -24,   -8,   -7,   12,   12,   10,    7,  -20,
     -20,   -7,   -8,   -7,    1,    4,   31,   -8,
     -28,   -7,  -22,  -19,  -13,   25,   38,  -17,
       0,    0,    0,    0,    0,    0,    0,    0,
];

#[rustfmt::skip]
const PAWN_ENDGAME: [i32; 64] = [
       0,    0,    0,    0,    0,    0,    0,    0,
     187,  175,  172,  135,  128,  135,  182,  175,
      91,   98,   77,   52,   38,   51,   73,   69,
      37,   24,   16,   -4,   -7,    4,   16,   14,
      18,   16,   -2,   -3,   -8,   -6,    4,   -1,
      10,    6,    2,   -2,    3,    2,    3,   -4,
      14,   17,   13,   10,    5,    6,    3,   -3,
       0,    0,    0,    0,    0,    0,    0,    0,
];

#[rustfmt::skip]
const KNIGHT_MIDDLEGAME: [i32; 64] = [
    -156,  -89,  -34,  -49,   59,  -97,  -15, -107,
     -62,  -30,   63,   41,   15,   67,    1,  -14,
     -44,   63,   38,   66,   86,  123,   67,   39,
      -1,    8,   20,   48,   25,   61,    7,   18,
      -4,    3,   15,    5,   22,   21,   12,   -3,
     -18,  -10,    5,   12,   21,    8,   21,  -12,
     -28,  -47,  -13,    0,    1,   19,  -16,  -15,
    -105,  -19,  -50,  -35,   -2,  -23,  -17,  -22,
];

#[rustfmt::skip]
const KNIGHT_ENDGAME: [i32; 64] = [
     -54,  -36,  -11,  -27,  -29,  -23,  -61,  -95,
     -18,   -2,  -28,    0,   -9,  -24,  -24,  -47,
     -22,  -16,   10,    7,   -1,  -12,  -21,  -48,
     -15,    6,   17,   15,   15,    2,    5,  -19,
     -14,   -2,   19,   20,   11,    8,    2,  -21,
     -18,   -6,    1,   10,    6,   -6,  -20,  -22,
     -40,  -14,   -8,  -13,   -4,  -19,  -25,  -42,
     -30,  -49,  -17,  -15,  -19,  -21,  -41,  -64,
];

#[rustfmt::skip]
const BISHOP_MIDDLEGAME: [i32; 64] = [
     -29,    2,  -82,  -39,  -27,  -44,    9,   -8,
     -24,   13,   -9,  -10,   25,   44,   13,  -47,
      -9,   26,   34,   39,   31,   55,   35,    4,
      -4,    3,   13,   49,   31,   26,    4,   -2,
      -3,   17,    8,   23,   29,   10,    3,   -2,
       7,   19,   13,    8,    9,   24,   29,    9,
      11,   13,   19,    3,    9,   27,   32,    6,
     -25,    1,   -6,  -12,  -13,   -9,  -35,  -10,
];

#[rustfmt::skip]
const BISHOP_ENDGAME: [i32; 64] = [
     -12,  -18,   -8,  -10,  -13,   -5,  -12,  -22,
      -8,   -6,    3,   -8,   -5,  -19,   -5,  -12,
      -4,   -5,   -3,   -1,   -8,    2,   -8,   -2,
       1,   10,   12,    2,   11,    0,    6,   -6,
      -4,    8,   12,   18,    5,   12,   -7,   -7,
     -14,    4,   16,    6,   16,   -1,  -11,  -13,
      -9,  -10,  -11,    0,    1,  -10,  -20,  -19,
     -17,   -2,  -17,   -1,  -12,  -18,   -2,  -12,
];

#[rustfmt::skip]
const ROOK_MIDDLEGAME: [i32; 64] = [
      29,   38,   30,   53,   56,    9,   31,   42,
      25,   29,   47,   61,   69,   70,   26,   45,
      -2,   14,   27,   38,   20,   40,   59,   16,
     -15,  -11,    3,   22,   15,   27,   -8,  -17,
     -33,  -27,  -18,    0,    6,   -8,    6,  -20,
     -44,  -22,  -15,  -14,    0,   -5,    5,  -28,
     -34,  -14,  -21,   -4,    1,    0,   -7,  -65,
      -9,   -2,    1,   12,   16,    8,  -31,  -12,
];

#[rustfmt::skip]
const ROOK_ENDGAME: [i32; 64] = [
      15,   12,   10,    4,    1,    8,    4,    7,
      19,   14,    9,    7,   -1,    3,    8,    6,
      13,   14,   10,    2,    1,   -3,   -2,    1,
      16,   12,   15,    6,    2,    0,    3,    4,
       7,   10,   13,    8,   -7,    0,   -9,   -8,
       1,    6,    1,    5,   -3,  -17,   -6,  -12,
       0,   -7,    1,   -4,  -18,  -15,  -13,   -6,
      -9,   -9,   -3,   -9,  -16,  -15,   -6,  -31,
];

#[rustfmt::skip]
const QUEEN_MIDDLEGAME: [i32; 64] = [
     -24,   -5,   28,    7,   46,   40,   41,   41,
     -21,  -28,   -5,   -3,  -14,   56,   28,   41,
      -6,   -3,    1,    0,   31,   59,   52,   40,
     -16,  -16,  -14,  -12,    1,    8,   -8,    2,
      -6,  -23,   -6,  -14,   -7,  -10,   -4,   -1,
      -4,    4,  -11,   -3,   -3,   -1,    9,    4,
     -29,   -4,    8,    9,    8,   12,    2,   -2,
      -7,  -16,   -2,    8,   -9,  -25,  -27,  -49,
];

#[rustfmt::skip]
const QUEEN_ENDGAME: [i32; 64] = [
      -4,   16,   20,   24,   14,   15,    8,   16,
     -12,   27,   35,   42,   60,   24,   30,   -2,
     -16,   14,   12,   46,   48,   38,   24,    3,
       7,   24,   26,   49,   60,   40,   51,   35,
     -13,   29,   18,   52,   32,   33,   33,   22,
     -13,  -22,   17,    4,   11,   17,    5,    4,
     -20,  -22,  -30,  -16,  -27,  -28,  -36,  -34,
     -35,  -26,  -18,  -45,   -6,  -33,  -20,  -41,
];

/// Middlegame king: stay behind the pawns, ideally castled.
#[rustfmt::skip]
const KING_MIDDLEGAME: [i32; 64] = [
     -63,   25,   18,  -13,  -54,  -32,    4,   15,
      29,   -1,  -18,   -5,   -6,   -6,  -35,  -27,
      -9,   21,   -3,  -16,  -21,   -1,   12,  -23,
     -17,  -21,  -16,  -30,  -34,  -25,  -17,  -37,
     -47,   -2,  -29,  -40,  -48,  -44,  -31,  -51,
     -14,  -15,  -23,  -46,  -46,  -33,  -11,  -31,
       4,    3,  -13,  -59,  -46,  -12,   17,   23,
     -17,   28,    8,  -60,    4,  -21,   35,   23,
];

/// Endgame king: few attackers left, so walk to the centre and fight.
#[rustfmt::skip]
const KING_ENDGAME: [i32; 64] = [
     -70,  -28,  -18,  -16,   -5,   22,   16,  -11,
     -12,    8,   21,   21,   20,   31,   41,   14,
      13,   14,    6,   25,   32,   17,   14,   23,
      -8,   27,   17,   23,   29,   38,   35,   13,
     -20,    9,   23,   20,   24,   25,   23,   -8,
     -20,   -2,   11,   18,   23,   17,    8,   -4,
     -27,  -10,   -3,   10,    8,    1,   -6,  -18,
     -44,  -37,  -17,  -22,  -47,  -26,  -36,  -49,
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
