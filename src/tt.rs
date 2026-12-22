//! The transposition table: a memory of positions already searched.
//!
//! Different move orders often lead to the same position (a
//! "transposition"). 1.e4 e5 2.Nf3 and 1.Nf3 e5 2.e4 end up in the same
//! place, and without a memory the search would do all the work twice.
//!
//! The table is one big array. A position's hash decides which slot it
//! uses, so looking one up is a single memory access. There are far more
//! positions than slots, so they overwrite each other all the time. The
//! full hash is stored too, to tell whose result is in the slot.

use crate::moves::Move;
use crate::search::MATE_THRESHOLD;

/// Size in megabytes unless the GUI asks for another one. That
/// is plenty for fast games, and quick to clear.
pub const DEFAULT_MB: usize = 16;
pub const MAX_MB: usize = 4096;

/// What a stored score says about the real one. Alpha-beta stops looking
/// as soon as a move is good enough, so often it only knows a limit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Bound {
    #[default]
    Empty,
    Exact,
    /// The real score is this or higher.
    Lower,
    /// The real score is this or lower.
    Upper,
}

/// 16 bytes, so four of them fit in a cache line.
#[derive(Clone, Copy, Default)]
struct Slot {
    key: u64,
    /// `Move::default()` (a1a1) stands for "no move".
    mv: Move,
    score: i16,
    depth: u8,
    bound: Bound,
    /// Which search wrote this.
    age: u8,
}

/// What the table knows about a position.
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    /// The best move found, worth trying first.
    pub best_move: Option<Move>,
    pub score: i32,
    pub depth: u32,
    pub bound: Bound,
}

impl Entry {
    /// The score to return without searching, if this entry settles the
    /// matter for a search `depth` plies deep with this window.
    pub fn cutoff(&self, depth: u32, alpha: i32, beta: i32) -> Option<i32> {
        if self.depth < depth {
            return None;
        }
        match self.bound {
            Bound::Exact => Some(self.score.clamp(alpha, beta)),
            Bound::Lower if self.score >= beta => Some(beta),
            Bound::Upper if self.score <= alpha => Some(alpha),
            _ => None,
        }
    }
}

pub struct TranspositionTable {
    slots: Vec<Slot>,
    age: u8,
}

impl TranspositionTable {
    pub fn new(megabytes: usize) -> TranspositionTable {
        let count = megabytes.clamp(1, MAX_MB) * 1024 * 1024 / size_of::<Slot>();
        TranspositionTable {
            slots: vec![Slot::default(); count],
            age: 0,
        }
    }

    /// Forgets everything, for a new game.
    pub fn clear(&mut self) {
        self.slots.fill(Slot::default());
        self.age = 0;
    }

    /// Call at the start of every search. What earlier searches found
    /// stays useful, but is the first to be overwritten.
    pub fn new_search(&mut self) {
        self.age = self.age.wrapping_add(1);
    }

    /// Scales the key down to the number of slots, which unlike taking
    /// the remainder needs no slow division.
    fn index(&self, key: u64) -> usize {
        ((key as u128 * self.slots.len() as u128) >> 64) as usize
    }

    /// `ply` is the distance from the root, see `score_to_table`.
    pub fn get(&self, key: u64, ply: i32) -> Option<Entry> {
        let slot = &self.slots[self.index(key)];
        if slot.key != key || slot.bound == Bound::Empty {
            return None;
        }
        Some(Entry {
            best_move: (slot.mv != Move::default()).then_some(slot.mv),
            score: score_from_table(slot.score as i32, ply),
            depth: slot.depth as u32,
            bound: slot.bound,
        })
    }

    pub fn put(&mut self, key: u64, ply: i32, entry: Entry) {
        let age = self.age;
        let index = self.index(key);
        let slot = &mut self.slots[index];
        // A deeper result of this search took more work, so it stays.
        if slot.age == age && slot.depth as u32 > entry.depth {
            return;
        }
        // When no move was good enough there is no best one. An older
        // guess is still better than nothing.
        let mv = match entry.best_move {
            Some(mv) => mv,
            None if slot.key == key => slot.mv,
            None => Move::default(),
        };
        *slot = Slot {
            key,
            mv,
            score: score_to_table(entry.score, ply) as i16,
            depth: entry.depth as u8,
            bound: entry.bound,
            age,
        };
    }
}

/// The search scores a mate by its distance from the root, but the same
/// position can come up at another distance. So the table keeps the
/// distance from the position itself.
fn score_to_table(score: i32, ply: i32) -> i32 {
    if score >= MATE_THRESHOLD {
        score + ply
    } else if score <= -MATE_THRESHOLD {
        score - ply
    } else {
        score
    }
}

fn score_from_table(score: i32, ply: i32) -> i32 {
    if score >= MATE_THRESHOLD {
        score - ply
    } else if score <= -MATE_THRESHOLD {
        score + ply
    } else {
        score
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::MATE;
    use crate::types::Square;

    fn entry(score: i32, depth: u32, bound: Bound) -> Entry {
        Entry {
            best_move: None,
            score,
            depth,
            bound,
        }
    }

    fn some_move() -> Move {
        Move::new(
            Square::parse("e2").unwrap(),
            Square::parse("e4").unwrap(),
            Move::DOUBLE_PUSH,
        )
    }

    #[test]
    fn slots_are_small() {
        assert_eq!(size_of::<Slot>(), 16);
    }

    #[test]
    fn remembers() {
        let mut tt = TranspositionTable::new(1);
        assert!(tt.get(0, 0).is_none());
        let mv = Some(some_move());
        tt.put(
            42,
            3,
            Entry {
                best_move: mv,
                ..entry(-120, 5, Bound::Lower)
            },
        );
        let found = tt.get(42, 7).unwrap();
        assert_eq!((found.best_move, found.score, found.depth), (mv, -120, 5));
        assert_eq!(found.bound, Bound::Lower);
        // Same slot, other position.
        assert!(tt.get(43, 3).is_none());
        tt.clear();
        assert!(tt.get(42, 3).is_none());
    }

    #[test]
    fn mates_count_from_the_position() {
        let mut tt = TranspositionTable::new(1);
        // Mate 5 plies from the root is 2 plies from a position at ply 3,
        // and so 9 from the root if that position comes up at ply 7.
        tt.put(1, 3, entry(MATE - 5, 4, Bound::Exact));
        assert_eq!(tt.get(1, 7).unwrap().score, MATE - 9);
        tt.put(1, 3, entry(-MATE + 5, 4, Bound::Exact));
        assert_eq!(tt.get(1, 7).unwrap().score, -MATE + 9);
    }

    #[test]
    fn deeper_results_stay_until_the_next_search() {
        let mut tt = TranspositionTable::new(1);
        tt.put(1, 0, entry(10, 6, Bound::Exact));
        tt.put(2, 0, entry(20, 3, Bound::Exact));
        assert!(tt.get(1, 0).is_some());
        tt.new_search();
        tt.put(2, 0, entry(20, 3, Bound::Exact));
        assert!(tt.get(1, 0).is_none());
        assert_eq!(tt.get(2, 0).unwrap().score, 20);
    }

    #[test]
    fn keeps_the_old_move_when_there_is_no_new_one() {
        let mut tt = TranspositionTable::new(1);
        tt.put(
            1,
            0,
            Entry {
                best_move: Some(some_move()),
                ..entry(10, 2, Bound::Exact)
            },
        );
        tt.put(1, 0, entry(5, 3, Bound::Upper));
        assert_eq!(tt.get(1, 0).unwrap().best_move, Some(some_move()));
    }

    #[test]
    fn cutoffs() {
        // Not deep enough.
        assert_eq!(entry(50, 3, Bound::Exact).cutoff(4, 0, 100), None);
        assert_eq!(entry(50, 4, Bound::Exact).cutoff(4, 0, 100), Some(50));
        assert_eq!(entry(150, 4, Bound::Exact).cutoff(4, 0, 100), Some(100));
        assert_eq!(entry(150, 4, Bound::Lower).cutoff(4, 0, 100), Some(100));
        assert_eq!(entry(-50, 4, Bound::Upper).cutoff(4, 0, 100), Some(0));
        // A limit inside the window doesn't say which side of it.
        assert_eq!(entry(50, 4, Bound::Lower).cutoff(4, 0, 100), None);
        assert_eq!(entry(50, 4, Bound::Upper).cutoff(4, 0, 100), None);
    }
}
