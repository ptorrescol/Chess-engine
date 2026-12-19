//! Perft ("performance test"): count every position reachable in exactly
//! `depth` moves.
//!
//! The correct totals for many positions are known, so a matching count
//! is strong evidence the move generator is right. When a count is off,
//! the "divide" output (the count under each first move) shows which
//! move leads to the bug; compare it with another engine and keep
//! following the wrong branch down until only one position is left.

use crate::board::Board;
use crate::moves::Move;

pub fn perft(board: &Board, depth: u32) -> u64 {
    if depth == 0 {
        return 1;
    }
    let moves = board.legal_moves();
    // At the last level we only need the number of moves, not to play
    // them. This "bulk counting" makes perft several times faster.
    if depth == 1 {
        return moves.len() as u64;
    }
    let mut nodes = 0;
    for &mv in &moves {
        let mut next = board.clone();
        next.make_move(mv);
        nodes += perft(&next, depth - 1);
    }
    nodes
}

/// Perft split by first move, in generation order.
pub fn divide(board: &Board, depth: u32) -> Vec<(Move, u64)> {
    if depth == 0 {
        return Vec::new();
    }
    board
        .legal_moves()
        .iter()
        .map(|&mv| {
            let mut next = board.clone();
            next.make_move(mv);
            (mv, perft(&next, depth - 1))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fen::STARTPOS;

    #[test]
    fn depth_zero_is_one_node() {
        assert_eq!(perft(&Board::startpos(), 0), 1);
    }

    #[test]
    fn divide_adds_up() {
        let b = Board::from_fen(STARTPOS).unwrap();
        let split = divide(&b, 3);
        assert_eq!(split.len(), 20);
        assert_eq!(split.iter().map(|(_, n)| n).sum::<u64>(), 8_902);
        let e2e4 = split.iter().find(|(m, _)| m.to_string() == "e2e4").unwrap();
        assert_eq!(e2e4.1, 600);
    }
}
