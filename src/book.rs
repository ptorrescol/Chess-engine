//! Opening book in the Polyglot format, which most chess programs can read
//! and edit.
//!
//! The file is a sorted list of 16-byte entries: the position's key (8
//! bytes), a move (2), its weight (2) and 4 bytes we don't need, all with
//! the highest byte first. A position with several moves has several
//! entries in a row.

use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::{fs, io};

use crate::attacks::pawn_attacks;
use crate::board::Board;
use crate::moves::Move;
use crate::polyglot_keys::RANDOM;
use crate::types::{Color, PieceKind, Square};

const ENTRY_SIZE: usize = 16;

/// Mayfly's own book: common openings that it judges good and that did
/// well in fast games against other engines.
static BUILT_IN: &[u8] = include_bytes!("book.bin");

// Where each part of the key starts in RANDOM.
const CASTLING: usize = 768;
const EN_PASSANT: usize = 772;
const WHITE_TO_MOVE: usize = 780;

struct Entry {
    key: u64,
    mv: u16,
    weight: u16,
}

#[derive(Default)]
pub struct Book {
    /// Sorted by key.
    entries: Vec<Entry>,
}

impl Book {
    /// The book that comes with the engine.
    pub fn built_in() -> Book {
        Book::from_bytes(BUILT_IN).expect("the built-in book is broken")
    }

    pub fn open(path: &str) -> io::Result<Book> {
        Book::from_bytes(&fs::read(path)?)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "not a Polyglot book"))
    }

    /// None if the data can't be a book.
    pub fn from_bytes(bytes: &[u8]) -> Option<Book> {
        if !bytes.len().is_multiple_of(ENTRY_SIZE) {
            return None;
        }
        let entries: Vec<Entry> = bytes
            .as_chunks::<ENTRY_SIZE>()
            .0
            .iter()
            .map(|b| Entry {
                key: u64::from_be_bytes(b[..8].try_into().unwrap()),
                mv: u16::from_be_bytes([b[8], b[9]]),
                weight: u16::from_be_bytes([b[10], b[11]]),
            })
            .collect();
        entries
            .is_sorted_by_key(|e| e.key)
            .then_some(Book { entries })
    }

    /// The legal book moves in this position, with their weights.
    pub fn moves(&self, board: &Board) -> Vec<(Move, u16)> {
        if self.entries.is_empty() {
            return Vec::new();
        }
        let key = key(board);
        let first = self.entries.partition_point(|e| e.key < key);
        let legal = board.legal_moves();
        self.entries[first..]
            .iter()
            .take_while(|e| e.key == key)
            .filter(|e| e.weight > 0)
            .filter_map(|e| {
                let mv = legal.iter().find(|&&mv| encode(mv) == e.mv)?;
                Some((*mv, e.weight))
            })
            .collect()
    }

    /// Picks a book move at random. One with twice the weight comes up
    /// twice as often.
    pub fn pick(&self, board: &Board) -> Option<Move> {
        let moves = self.moves(board);
        let total: u64 = moves.iter().map(|&(_, weight)| weight as u64).sum();
        if total == 0 {
            return None;
        }
        // The standard library seeds its hash maps at random, which saves
        // us a random number generator.
        let mut n = RandomState::new().hash_one(0) % total;
        for (mv, weight) in moves {
            if n < weight as u64 {
                return Some(mv);
            }
            n -= weight as u64;
        }
        None
    }
}

/// The position's key in Polyglot books. Not the one the search uses.
pub fn key(board: &Board) -> u64 {
    let mut key = 0;
    for i in 0..64 {
        if let Some(piece) = board.piece_on(Square::new(i)) {
            // Black pawn, white pawn, black knight, and so on.
            let kind = 2 * piece.kind.index() + (piece.color == Color::White) as usize;
            key ^= RANDOM[64 * kind + i as usize];
        }
    }
    // Our castling flags are in the same order.
    for i in 0..4 {
        if board.castling.has(1 << i) {
            key ^= RANDOM[CASTLING + i];
        }
    }
    // Only counts with a pawn next to the one that just moved.
    if let Some(sq) = board.en_passant {
        let us = board.side_to_move;
        let capturers = pawn_attacks(us.flip(), sq) & board.pieces(us, PieceKind::Pawn);
        if !capturers.is_empty() {
            key ^= RANDOM[EN_PASSANT + sq.file() as usize];
        }
    }
    if board.side_to_move == Color::White {
        key ^= RANDOM[WHITE_TO_MOVE];
    }
    key
}

/// A move the way Polyglot writes it: to square, from square, promotion.
pub fn encode(mv: Move) -> u16 {
    let to = match mv.flag() {
        // Castling is the king taking its own rook.
        Move::KING_CASTLE => mv.to().index() + 1,
        Move::QUEEN_CASTLE => mv.to().index() - 2,
        _ => mv.to().index(),
    };
    let promotion = mv.promoted_to().map_or(0, |kind| kind.index());
    (to | mv.from().index() << 6 | promotion << 12) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(moves: &str) -> Board {
        let mut board = Board::startpos();
        for text in moves.split_whitespace() {
            board.make_move(board.parse_move(text).unwrap());
        }
        board
    }

    fn book(entries: &[(&Board, &str, u16)]) -> Book {
        let mut entries: Vec<_> = entries
            .iter()
            .map(|&(board, mv, weight)| (key(board), encode(board.parse_move(mv).unwrap()), weight))
            .collect();
        entries.sort();
        let mut bytes = Vec::new();
        for (key, mv, weight) in entries {
            bytes.extend(key.to_be_bytes());
            bytes.extend(mv.to_be_bytes());
            bytes.extend(weight.to_be_bytes());
            bytes.extend([0; 4]);
        }
        Book::from_bytes(&bytes).unwrap()
    }

    /// The examples from the description of the format.
    #[test]
    fn keys() {
        for (moves, expected) in [
            ("", 0x463b96181691fc9c),
            ("e2e4", 0x823c9b50fd114196),
            ("e2e4 d7d5", 0x0756b94461c50fb0),
            ("e2e4 d7d5 e4e5", 0x662fafb965db29d4),
            ("e2e4 d7d5 e4e5 f7f5", 0x22a48b5a8e47ff78),
            ("e2e4 d7d5 e4e5 f7f5 e1e2", 0x652a607ca3f242c1),
            ("e2e4 d7d5 e4e5 f7f5 e1e2 e8f7", 0x00fdd303c946bdd9),
            ("a2a4 b7b5 h2h4 b5b4 c2c4", 0x3c8123ea7b067637),
            ("a2a4 b7b5 h2h4 b5b4 c2c4 b4c3 a1a3", 0x5c3f9b829b279560),
        ] {
            assert_eq!(key(&after(moves)), expected, "{moves}");
        }
    }

    #[test]
    fn castling_and_promotions() {
        let board = Board::from_fen("r3k2r/1P6/8/8/8/8/8/R3K2R w KQkq - 0 1").unwrap();
        let written = |text: &str| encode(board.parse_move(text).unwrap());
        // to file, to row, from file, from row, promotion
        assert_eq!(written("e1g1"), 7 | 4 << 6);
        assert_eq!(written("e1c1"), 4 << 6);
        assert_eq!(written("e1e2"), 4 | 1 << 3 | 4 << 6);
        assert_eq!(written("b7b8n"), 1 | 7 << 3 | 1 << 6 | 6 << 9 | 1 << 12);
        assert_eq!(written("b7a8q"), 7 << 3 | 1 << 6 | 6 << 9 | 4 << 12);
    }

    #[test]
    fn finds_the_moves_of_a_position() {
        let start = Board::startpos();
        let reply = after("e2e4");
        let book = book(&[
            (&start, "e2e4", 3),
            (&start, "d2d4", 1),
            (&start, "a2a3", 0),
            (&reply, "c7c5", 1),
        ]);
        let moves = |board| -> Vec<String> {
            let mut moves: Vec<_> = book.moves(board).iter().map(|m| m.0.to_string()).collect();
            moves.sort();
            moves
        };
        // A weight of 0 means never.
        assert_eq!(moves(&start), ["d2d4", "e2e4"]);
        assert_eq!(moves(&reply), ["c7c5"]);
        assert_eq!(book.pick(&reply).unwrap().to_string(), "c7c5");
        assert_eq!(book.pick(&after("d2d4")), None);
    }

    #[test]
    fn picks_by_weight() {
        let start = Board::startpos();
        let book = book(&[(&start, "e2e4", 3), (&start, "d2d4", 1)]);
        let e4 = (0..4000)
            .filter(|_| book.pick(&start).unwrap().to_string() == "e2e4")
            .count();
        // 3000 on average. This far off is out of the question by chance.
        assert!((2700..3300).contains(&e4), "{e4}");
    }

    #[test]
    fn built_in_book_covers_the_first_moves() {
        let book = Book::built_in();
        let start = Board::startpos();
        assert!(!book.moves(&start).is_empty());
        for &mv in &start.legal_moves() {
            let mut board = start.clone();
            board.make_move(mv);
            assert!(!book.moves(&board).is_empty(), "no answer to {mv}");
        }
    }

    /// Illegal moves are skipped, so a mistake would only show up here.
    #[test]
    fn built_in_book_moves_are_legal() {
        let book = Book::built_in();
        let start = Board::startpos();
        for (mv, _) in book.moves(&start) {
            let mut board = start.clone();
            board.make_move(mv);
            for &reply in &board.legal_moves() {
                let mut next = board.clone();
                next.make_move(reply);
                let k = key(&next);
                let entries = book.entries.iter().filter(|e| e.key == k && e.weight > 0);
                assert_eq!(entries.count(), book.moves(&next).len(), "{mv} {reply}");
            }
        }
    }

    #[test]
    fn rejects_other_files() {
        assert!(Book::from_bytes(&[0; 17]).is_none());
        let mut unsorted = [0; 32];
        unsorted[0] = 1;
        assert!(Book::from_bytes(&unsorted).is_none());
        assert!(Book::from_bytes(&[]).is_some());
    }
}
