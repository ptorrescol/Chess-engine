//! Bitboards: a set of squares packed into one 64-bit integer.
//!
//! Bit n is set when square n (a1 = 0 ... h8 = 63) is in the set. Set
//! operations become single CPU instructions: union is `|`, intersection
//! is `&`, complement is `!`.

use std::fmt;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, BitXor, BitXorAssign, Not, Shl, Shr};

use crate::types::Square;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Bitboard(pub u64);

impl Bitboard {
    pub const EMPTY: Bitboard = Bitboard(0);
    pub const FULL: Bitboard = Bitboard(!0);

    pub const FILE_A: Bitboard = Bitboard(0x0101_0101_0101_0101);
    pub const FILE_H: Bitboard = Bitboard(0x8080_8080_8080_8080);
    pub const RANK_1: Bitboard = Bitboard(0x0000_0000_0000_00FF);
    pub const RANK_8: Bitboard = Bitboard(0xFF00_0000_0000_0000);

    pub const fn from_square(sq: Square) -> Bitboard {
        Bitboard(1u64 << sq.index())
    }

    pub const fn file(file: u8) -> Bitboard {
        Bitboard(Self::FILE_A.0 << file)
    }

    pub const fn rank(rank: u8) -> Bitboard {
        Bitboard(Self::RANK_1.0 << (8 * rank))
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub const fn contains(self, sq: Square) -> bool {
        self.0 & (1u64 << sq.index()) != 0
    }

    pub const fn count(self) -> u32 {
        self.0.count_ones()
    }

    /// Lowest set square, if any.
    pub fn lsb(self) -> Option<Square> {
        if self.0 == 0 {
            None
        } else {
            Some(Square::new(self.0.trailing_zeros() as u8))
        }
    }

    pub fn set(&mut self, sq: Square) {
        self.0 |= 1u64 << sq.index();
    }

    pub fn clear(&mut self, sq: Square) {
        self.0 &= !(1u64 << sq.index());
    }
}

/// Iterating a bitboard yields its squares from a1 upwards. Each step
/// pops the lowest bit, which is cheap: `x & (x - 1)` clears it.
impl Iterator for Bitboard {
    type Item = Square;

    fn next(&mut self) -> Option<Square> {
        let sq = self.lsb()?;
        self.0 &= self.0 - 1;
        Some(sq)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = self.count() as usize;
        (n, Some(n))
    }
}

impl From<Square> for Bitboard {
    fn from(sq: Square) -> Bitboard {
        Bitboard::from_square(sq)
    }
}

macro_rules! bit_op {
    ($trait:ident, $fn:ident, $assign_trait:ident, $assign_fn:ident, $op:tt) => {
        impl $trait for Bitboard {
            type Output = Bitboard;
            fn $fn(self, rhs: Bitboard) -> Bitboard {
                Bitboard(self.0 $op rhs.0)
            }
        }
        impl $assign_trait for Bitboard {
            fn $assign_fn(&mut self, rhs: Bitboard) {
                self.0 = self.0 $op rhs.0;
            }
        }
    };
}

bit_op!(BitAnd, bitand, BitAndAssign, bitand_assign, &);
bit_op!(BitOr, bitor, BitOrAssign, bitor_assign, |);
bit_op!(BitXor, bitxor, BitXorAssign, bitxor_assign, ^);

impl Not for Bitboard {
    type Output = Bitboard;
    fn not(self) -> Bitboard {
        Bitboard(!self.0)
    }
}

impl Shl<u32> for Bitboard {
    type Output = Bitboard;
    fn shl(self, n: u32) -> Bitboard {
        Bitboard(self.0 << n)
    }
}

impl Shr<u32> for Bitboard {
    type Output = Bitboard;
    fn shr(self, n: u32) -> Bitboard {
        Bitboard(self.0 >> n)
    }
}

/// Prints the set as an 8x8 grid, rank 8 at the top, for debugging.
impl fmt::Display for Bitboard {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for rank in (0..8).rev() {
            for file in 0..8 {
                let c = if self.contains(Square::from_coords(file, rank)) {
                    'X'
                } else {
                    '.'
                };
                write!(f, "{c}")?;
                if file < 7 {
                    write!(f, " ")?;
                }
            }
            writeln!(f)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sq(s: &str) -> Square {
        Square::parse(s).unwrap()
    }

    #[test]
    fn set_clear_contains() {
        let mut bb = Bitboard::EMPTY;
        bb.set(sq("e4"));
        bb.set(sq("a1"));
        assert!(bb.contains(sq("e4")));
        assert!(bb.contains(sq("a1")));
        assert!(!bb.contains(sq("e5")));
        assert_eq!(bb.count(), 2);
        bb.clear(sq("e4"));
        assert!(!bb.contains(sq("e4")));
        assert_eq!(bb.count(), 1);
    }

    #[test]
    fn iterates_in_order() {
        let bb = Bitboard::from_square(sq("h8")) | sq("a1").into() | sq("d4").into();
        let squares: Vec<String> = bb.map(|s| s.to_string()).collect();
        assert_eq!(squares, ["a1", "d4", "h8"]);
    }

    #[test]
    fn files_and_ranks() {
        assert_eq!(Bitboard::file(0), Bitboard::FILE_A);
        assert_eq!(Bitboard::file(7), Bitboard::FILE_H);
        assert_eq!(Bitboard::rank(0), Bitboard::RANK_1);
        assert_eq!(Bitboard::rank(7), Bitboard::RANK_8);
        assert_eq!((Bitboard::FILE_A & Bitboard::RANK_1).lsb(), Some(sq("a1")));
        assert_eq!(Bitboard::file(4).count(), 8);
    }

    #[test]
    fn display_grid() {
        let bb = Bitboard::from_square(sq("a8")) | sq("h1").into();
        let text = bb.to_string();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "X . . . . . . .");
        assert_eq!(lines[7], ". . . . . . . X");
    }
}
