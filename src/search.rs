//! Choosing a move: look ahead a fixed number of moves and assume both
//! sides always play their best reply.
//!
//! Negamax: a position's score is always from the side to move's point
//! of view, so the score of a move for me is minus the score of the
//! position it leaves for you. One function then covers both sides.
//!
//! Alpha-beta: the same search, but it skips moves that can't change the
//! result. `alpha` is the score I'm already sure of, `beta` is the most
//! the opponent will allow me (they have a better option elsewhere).
//! As soon as one reply proves a move reaches `beta`, the opponent would
//! never let us get here, so the remaining moves don't need looking at.
//! The answer is exactly the one plain negamax gives, but far fewer
//! positions are visited.
//!
//! Quiescence search: stopping dead at depth 0 and evaluating is
//! dangerous in the middle of an exchange. If the last move was QxP the
//! evaluation sees a pawn won, even when the queen is lost next move (the
//! "horizon effect"). So at depth 0 we keep searching, but only captures,
//! until the position is quiet and the evaluation can be trusted.

use crate::board::Board;
use crate::eval::{PIECE_VALUES, evaluate};
use crate::moves::Move;
use crate::types::PieceKind;

/// Score for being checkmated right now. Mates further away are scored
/// a little closer to zero (one point per ply), so the engine goes for
/// the fastest mate and puts off being mated as long as it can.
pub const MATE: i32 = 30_000;

/// Bigger than any real score; used as the starting window.
const INFINITY: i32 = 32_000;

/// Any score this far from zero must be a mate (no position is worth
/// that much material).
const MATE_THRESHOLD: i32 = MATE - 1_000;

#[derive(Debug, Clone, Copy)]
pub struct SearchResult {
    /// None only when the side to move has no legal moves.
    pub best_move: Option<Move>,
    /// From the side to move's point of view, in centipawns.
    pub score: i32,
    /// Positions visited.
    pub nodes: u64,
}

/// Best move found with an alpha-beta search to `depth` plies.
pub fn search(board: &Board, depth: u32) -> SearchResult {
    // At the root, alpha is the best score so far: a move only matters
    // if it beats that, so each child is searched with that window.
    root(board, depth, |b, d, alpha, nodes| {
        -alpha_beta(b, d, -INFINITY, -alpha, 1, nodes)
    })
}

/// The same search without pruning. Much slower; it's kept so the tests
/// can check that alpha-beta gives the same answer.
pub fn search_negamax(board: &Board, depth: u32) -> SearchResult {
    root(board, depth, |b, d, _alpha, nodes| -negamax(b, d, 1, nodes))
}

/// Tries every move at the root and keeps the best one. `score_child`
/// scores the position after a move, from our side's point of view,
/// given the best score found so far.
fn root(
    board: &Board,
    depth: u32,
    mut score_child: impl FnMut(&Board, u32, i32, &mut u64) -> i32,
) -> SearchResult {
    let mut nodes = 1;
    let moves = board.legal_moves();
    if moves.is_empty() {
        let score = if board.in_check() { -MATE } else { 0 };
        return SearchResult {
            best_move: None,
            score,
            nodes,
        };
    }

    let depth = depth.max(1);
    let mut best_move = moves[0];
    let mut best_score = -INFINITY;
    for &mv in &moves {
        let mut next = board.clone();
        next.make_move(mv);
        let score = score_child(&next, depth - 1, best_score, &mut nodes);
        // Strictly greater: on a tie the earlier move stays, so both
        // searches pick the same move.
        if score > best_score {
            best_score = score;
            best_move = mv;
        }
    }
    SearchResult {
        best_move: Some(best_move),
        score: best_score,
        nodes,
    }
}

/// Plain negamax. `ply` is how many moves we are from the root, used to
/// score nearer mates higher.
fn negamax(board: &Board, depth: u32, ply: i32, nodes: &mut u64) -> i32 {
    *nodes += 1;
    // Check for mate and stalemate before stopping at depth 0, so that a
    // mate on the last move searched is still seen as a mate.
    let moves = board.legal_moves();
    if moves.is_empty() {
        return if board.in_check() { -MATE + ply } else { 0 };
    }
    if depth == 0 {
        // Same capture search as alpha-beta uses, with a window that
        // cuts nothing off, so the two searches still agree exactly.
        return quiescence(board, -INFINITY, INFINITY, nodes);
    }

    let mut best = -INFINITY;
    for &mv in &moves {
        let mut next = board.clone();
        next.make_move(mv);
        let score = -negamax(&next, depth - 1, ply + 1, nodes);
        best = best.max(score);
    }
    best
}

/// Negamax with alpha-beta pruning. Returns a score clamped to the
/// window [alpha, beta]: if the true score is below alpha we only learn
/// "at most alpha", if it's above beta only "at least beta". Inside the
/// window the score is exact, which is all the parent needs.
fn alpha_beta(
    board: &Board,
    depth: u32,
    mut alpha: i32,
    beta: i32,
    ply: i32,
    nodes: &mut u64,
) -> i32 {
    *nodes += 1;
    let moves = board.legal_moves();
    if moves.is_empty() {
        return if board.in_check() { -MATE + ply } else { 0 };
    }
    if depth == 0 {
        return quiescence(board, alpha, beta, nodes);
    }

    for &mv in &moves {
        let mut next = board.clone();
        next.make_move(mv);
        // The child's window is ours flipped round: what is good for us
        // is bad for them.
        let score = -alpha_beta(&next, depth - 1, -beta, -alpha, ply + 1, nodes);
        if score >= beta {
            // Cutoff: this move is already too good, the opponent will
            // avoid this position. No need to try the other moves.
            return beta;
        }
        if score > alpha {
            alpha = score;
        }
    }
    alpha
}

/// Searches captures only, until the position is quiet. Same window
/// rules as `alpha_beta`.
///
/// "Stand pat": the side to move is never forced to capture, so it can
/// always settle for the static evaluation. That makes the evaluation a
/// lower bound on the score, and if it already reaches beta we can stop.
///
/// There is no depth limit: every capture removes a piece, so capture
/// sequences always run out.
///
/// Known simplification: when in check, standing pat isn't really
/// allowed (the side to move must get out of check), and only captures
/// are tried. Handling that properly can come later.
fn quiescence(board: &Board, mut alpha: i32, beta: i32, nodes: &mut u64) -> i32 {
    *nodes += 1;

    let stand_pat = evaluate(board);
    if stand_pat >= beta {
        return beta;
    }
    if stand_pat > alpha {
        alpha = stand_pat;
    }

    let mut captures = board.legal_captures();
    // Most valuable victim first: taking a queen is more likely to be
    // good (and cause a cutoff) than taking a pawn.
    captures.sort_unstable_by_key(|&mv| -victim_value(board, mv));

    for &mv in &captures {
        let mut next = board.clone();
        next.make_move(mv);
        let score = -quiescence(&next, -beta, -alpha, nodes);
        if score >= beta {
            return beta;
        }
        if score > alpha {
            alpha = score;
        }
    }
    alpha
}

/// What a capture or promotion wins, ignoring what happens next: the
/// captured piece, plus the gain from promoting a pawn. Only used to
/// decide which move to try first.
fn victim_value(board: &Board, mv: Move) -> i32 {
    let captured = if mv.is_en_passant() {
        PIECE_VALUES[PieceKind::Pawn.index()]
    } else {
        board
            .piece_on(mv.to())
            .map_or(0, |p| PIECE_VALUES[p.kind.index()])
    };
    let promotion = mv.promoted_to().map_or(0, |kind| {
        PIECE_VALUES[kind.index()] - PIECE_VALUES[PieceKind::Pawn.index()]
    });
    captured + promotion
}

/// Number of moves until mate if `score` is a mate score: positive when
/// the side to move gives mate, negative when it gets mated.
pub fn mate_in(score: i32) -> Option<i32> {
    if score.abs() < MATE_THRESHOLD {
        return None;
    }
    let plies = MATE - score.abs();
    let moves = (plies + 1) / 2;
    Some(if score > 0 { moves } else { -moves })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn best(fen: &str, depth: u32) -> (String, i32) {
        let r = search(&Board::from_fen(fen).unwrap(), depth);
        (r.best_move.unwrap().to_string(), r.score)
    }

    #[test]
    fn mate_in_one() {
        // Back-rank mate: Ra8.
        let fen = "6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1";
        assert_eq!(best(fen, 1), ("a1a8".to_string(), MATE - 1));
        // Deeper searches still take the quickest mate.
        assert_eq!(best(fen, 3), ("a1a8".to_string(), MATE - 1));
    }

    #[test]
    fn mate_in_two() {
        // King and rook against king. Rh8+ is not mate (Ka7), but Kb6 or
        // Kc7 first leaves the black king one square and then mates.
        let fen = "k7/8/2K5/8/8/8/8/7R w - - 0 1";
        let (mv, score) = best(fen, 3);
        assert_eq!(score, MATE - 3);
        assert_eq!(mate_in(score), Some(2));
        assert!(mv == "c6b6" || mv == "c6c7", "{mv}");
        // Two plies is not enough to see it.
        let (_, shallow) = best(fen, 2);
        assert!(mate_in(shallow).is_none());
    }

    #[test]
    fn no_moves_is_mate_or_stalemate() {
        // Black is checkmated.
        let mated = search(
            &Board::from_fen("R5k1/5ppp/8/8/8/8/8/6K1 b - - 0 1").unwrap(),
            3,
        );
        assert_eq!(mated.best_move, None);
        assert_eq!(mated.score, -MATE);
        assert_eq!(mate_in(mated.score), Some(0));
        // Black is stalemated.
        let stalemate = search(
            &Board::from_fen("k7/2Q5/1K6/8/8/8/8/8 b - - 0 1").unwrap(),
            3,
        );
        assert_eq!(stalemate.best_move, None);
        assert_eq!(stalemate.score, 0);
    }

    #[test]
    fn avoids_getting_mated() {
        // Black to move, white threatens Ra8 mate. Black has to make
        // luft or cover the back rank; the score must not be a mate.
        let fen = "6k1/5ppp/8/8/8/8/8/R5K1 b - - 0 1";
        let (_, score) = best(fen, 3);
        assert!(mate_in(score).is_none(), "{score}");
    }

    #[test]
    fn takes_hanging_queen() {
        let fen = "4k3/8/8/3q4/8/8/3R4/4K3 w - - 0 1";
        for depth in 1..=3 {
            let (mv, score) = best(fen, depth);
            assert_eq!(mv, "d2d5", "depth {depth}");
            assert!(score > 300, "depth {depth}: {score}");
        }
    }

    #[test]
    fn takes_hanging_knight() {
        let fen = "4k3/8/8/3n4/8/8/3R4/4K3 w - - 0 1";
        let (mv, score) = best(fen, 1);
        assert_eq!(mv, "d2d5");
        assert!(score > 200, "{score}");
    }

    #[test]
    fn leaves_pawn_defended_by_pawn() {
        // Qxd6 wins a pawn, but cxd6 then wins the queen. Without
        // quiescence a depth 1 search stops right after Qxd6 and takes.
        let fen = "4k3/2p5/3p4/8/8/8/3Q4/4K3 w - - 0 1";
        for depth in 1..=3 {
            let (mv, score) = best(fen, depth);
            assert_ne!(mv, "d2d6", "depth {depth}");
            assert!(score < 795, "depth {depth}: {score}");
        }
    }

    #[test]
    fn no_fake_advantage_after_e4_e5() {
        // Before quiescence, depth 3 rated White at +130: the search ended
        // on a capture and never saw the recapture.
        let b = Board::from_fen("rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2")
            .unwrap();
        for depth in 1..=3 {
            let r = search(&b, depth);
            assert!(r.score.abs() <= 60, "depth {depth}: {}", r.score);
        }
    }

    #[test]
    fn quiescence_finds_recapture() {
        // White to move, already a pawn up on material, nothing to take:
        // quiescence is just the evaluation.
        let quiet = Board::from_fen("4k3/8/8/8/8/8/4P3/4K3 w - - 0 1").unwrap();
        let mut nodes = 0;
        assert_eq!(quiescence(&quiet, -INFINITY, INFINITY, &mut nodes), evaluate(&quiet));
        assert_eq!(nodes, 1);
        // Black just played ...Rxd4 and White can take back with the
        // pawn on c3, so the position is worth a rook to White, not
        // what the static evaluation says.
        let b = Board::from_fen("4k3/8/8/8/3r4/2P5/8/4K3 w - - 0 1").unwrap();
        let mut nodes = 0;
        let q = quiescence(&b, -INFINITY, INFINITY, &mut nodes);
        assert!(q > evaluate(&b) + 400, "{q} vs {}", evaluate(&b));
    }

    #[test]
    fn alpha_beta_matches_negamax() {
        // Plain negamax runs the capture search with no pruning at all,
        // which gets very slow in positions full of captures, so the
        // busy middlegames are only checked to depth 2.
        let fens = [
            ("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", 3),
            ("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1", 2),
            ("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1", 3),
            ("r1bqkb1r/pppp1ppp/2n2n2/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R b KQkq - 4 4", 2),
        ];
        for (fen, max_depth) in fens {
            let b = Board::from_fen(fen).unwrap();
            for depth in 1..=max_depth {
                let ab = search(&b, depth);
                let nm = search_negamax(&b, depth);
                assert_eq!(ab.best_move, nm.best_move, "{fen} depth {depth}");
                assert_eq!(ab.score, nm.score, "{fen} depth {depth}");
                assert!(ab.nodes <= nm.nodes);
            }
        }
    }

    #[test]
    fn mate_in_reports_moves() {
        assert_eq!(mate_in(MATE - 1), Some(1));
        assert_eq!(mate_in(MATE - 3), Some(2));
        assert_eq!(mate_in(-(MATE - 2)), Some(-1));
        assert_eq!(mate_in(150), None);
    }
}
