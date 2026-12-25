//! Legal move generation and making moves.
//!
//! The approach is the simple, reliable one:
//!
//! 1. Generate "pseudo-legal" moves: every move the pieces can make,
//!    ignoring whether it leaves our own king in check.
//! 2. Throw away the ones that leave our king attacked. Most moves can't,
//!    so only the few that might are played on a copy of the board to
//!    find out.
//!
//! Castling is the exception: the king may not castle out of, through or
//! into check, so those squares are checked while generating.
//!
//! This is not the fastest method, but it is hard to get wrong, and perft
//! proves it right.

use crate::attacks::{
    bishop_attacks, king_attacks, knight_attacks, pawn_attacks, queen_attacks, rook_attacks,
};
use crate::bitboard::Bitboard;
use crate::board::{Board, CastlingRights};
use crate::moves::{Move, MoveList};
use crate::types::{Color, Piece, PieceKind, Square};

const PROMOTION_PIECES: [PieceKind; 4] = [
    PieceKind::Queen,
    PieceKind::Rook,
    PieceKind::Bishop,
    PieceKind::Knight,
];

/// For each square, the castling rights that survive a move from or to
/// it. Moving the king loses both of its rights; moving a rook, or
/// capturing it on its home square, loses that side's right.
const CASTLING_KEEP: [u8; 64] = {
    let mut keep = [15u8; 64];
    keep[0] = 15 & !CastlingRights::WHITE_QUEENSIDE; // a1
    keep[4] = 15 & !(CastlingRights::WHITE_KINGSIDE | CastlingRights::WHITE_QUEENSIDE); // e1
    keep[7] = 15 & !CastlingRights::WHITE_KINGSIDE; // h1
    keep[56] = 15 & !CastlingRights::BLACK_QUEENSIDE; // a8
    keep[60] = 15 & !(CastlingRights::BLACK_KINGSIDE | CastlingRights::BLACK_QUEENSIDE); // e8
    keep[63] = 15 & !CastlingRights::BLACK_KINGSIDE; // h8
    keep
};

impl Board {
    /// Is `sq` attacked by any piece of color `by`?
    ///
    /// Trick: put each kind of piece on `sq` and see if it hits an enemy
    /// piece of the same kind. A knight on `sq` attacks exactly the
    /// squares that knights can attack `sq` from, and so on.
    pub fn is_attacked(&self, sq: Square, by: Color) -> bool {
        let occupied = self.occupied();
        let queens = self.pieces(by, PieceKind::Queen);

        // A pawn of `by` attacks `sq` if a pawn of the other color on
        // `sq` would attack the pawn's square.
        !(pawn_attacks(by.flip(), sq) & self.pieces(by, PieceKind::Pawn)).is_empty()
            || !(knight_attacks(sq) & self.pieces(by, PieceKind::Knight)).is_empty()
            || !(king_attacks(sq) & self.pieces(by, PieceKind::King)).is_empty()
            || !(bishop_attacks(sq, occupied) & (self.pieces(by, PieceKind::Bishop) | queens))
                .is_empty()
            || !(rook_attacks(sq, occupied) & (self.pieces(by, PieceKind::Rook) | queens))
                .is_empty()
    }

    pub fn in_check(&self) -> bool {
        let us = self.side_to_move;
        self.is_attacked(self.king_square(us), us.flip())
    }

    /// Plays a move. The move must come from the move generator for this
    /// position; anything else may leave the board in a broken state.
    pub fn make_move(&mut self, mv: Move) {
        let us = self.side_to_move;
        let (from, to) = (mv.from(), mv.to());
        let piece = self
            .remove(from)
            .expect("no piece on the move's from square");

        self.halfmove_clock += 1;
        self.en_passant = None;

        if mv.is_en_passant() {
            // The captured pawn is beside us, not on the target square.
            let captured = match us {
                Color::White => Square::new(to.index() as u8 - 8),
                Color::Black => Square::new(to.index() as u8 + 8),
            };
            self.remove(captured);
        } else if self.remove(to).is_some() {
            self.halfmove_clock = 0;
        }

        let kind = mv.promoted_to().unwrap_or(piece.kind);
        self.put(to, Piece::new(us, kind));

        if piece.kind == PieceKind::Pawn {
            self.halfmove_clock = 0;
            if mv.is_double_push() {
                // The skipped square sits halfway between from and to.
                let skipped = (from.index() + to.index()) / 2;
                self.en_passant = Some(Square::new(skipped as u8));
            }
        }

        if mv.is_castle() {
            let rank = from.rank();
            let (rook_from, rook_to) = if mv.flag() == Move::KING_CASTLE {
                (Square::from_coords(7, rank), Square::from_coords(5, rank))
            } else {
                (Square::from_coords(0, rank), Square::from_coords(3, rank))
            };
            let rook = self.remove(rook_from).expect("castling without a rook");
            self.put(rook_to, rook);
        }

        self.castling.0 &= CASTLING_KEEP[from.index()] & CASTLING_KEEP[to.index()];

        if us == Color::Black {
            self.fullmove_number += 1;
        }
        self.side_to_move = us.flip();
    }

    /// Hands the turn to the other side without moving. Not legal in
    /// chess, but useful in the search. Don't call it when in check.
    pub fn pass(&mut self) {
        self.en_passant = None;
        // A position from before the pass coming back is no repetition,
        // as it took an illegal move to get there. With the clock at zero
        // the search won't look that far back.
        self.halfmove_clock = 0;
        if self.side_to_move == Color::Black {
            self.fullmove_number += 1;
        }
        self.side_to_move = self.side_to_move.flip();
    }

    /// All legal moves in this position.
    pub fn legal_moves(&self) -> MoveList {
        let mut moves = self.pseudo_legal_moves();
        let us = self.side_to_move;
        let king = self.king_square(us);
        let in_check = self.in_check();
        // Seen from the king along ranks, files and diagonals, these are
        // the first pieces in each direction. Only they can be shielding it.
        let shields = queen_attacks(king, self.occupied());
        moves.retain(|mv| {
            // En passant is special because it takes two pawns off a line
            // at once.
            let risky =
                in_check || mv.from() == king || shields.contains(mv.from()) || mv.is_en_passant();
            if !risky {
                return true;
            }
            let mut after = self.clone();
            after.make_move(mv);
            !after.is_attacked(after.king_square(us), us.flip())
        });
        moves
    }

    /// Legal captures and queen promotions: the moves that change the
    /// material balance, which is what quiescence search looks at.
    /// Underpromotions are left out; they almost never beat a queen.
    ///
    /// For now this just filters the full legal move list. A generator
    /// that only produces captures would be faster.
    pub fn legal_captures(&self) -> MoveList {
        let mut moves = self.legal_moves();
        moves.retain(|mv| match mv.promoted_to() {
            Some(kind) => kind == PieceKind::Queen,
            None => mv.is_capture(),
        });
        moves
    }

    /// Finds the legal move written in UCI notation, e.g. "e2e4" or
    /// "e7e8q". Returns None if there is no such legal move.
    pub fn parse_move(&self, text: &str) -> Option<Move> {
        self.legal_moves()
            .iter()
            .copied()
            .find(|m| m.to_string() == text)
    }

    /// Every move the pieces can make, including ones that leave our own
    /// king in check.
    pub fn pseudo_legal_moves(&self) -> MoveList {
        let mut moves = MoveList::new();
        let us = self.side_to_move;
        let own = self.color(us);
        let enemy = self.color(us.flip());
        let occupied = self.occupied();

        self.pawn_moves(&mut moves);

        let targets = !own;
        let mut add = |from: Square, attacks: Bitboard| {
            for to in attacks & targets {
                let flag = if enemy.contains(to) {
                    Move::CAPTURE
                } else {
                    Move::QUIET
                };
                moves.push(Move::new(from, to, flag));
            }
        };

        for from in self.pieces(us, PieceKind::Knight) {
            add(from, knight_attacks(from));
        }
        for from in self.pieces(us, PieceKind::Bishop) {
            add(from, bishop_attacks(from, occupied));
        }
        for from in self.pieces(us, PieceKind::Rook) {
            add(from, rook_attacks(from, occupied));
        }
        for from in self.pieces(us, PieceKind::Queen) {
            add(from, queen_attacks(from, occupied));
        }
        let king = self.king_square(us);
        add(king, king_attacks(king));

        self.castling_moves(&mut moves);
        moves
    }

    fn pawn_moves(&self, moves: &mut MoveList) {
        let us = self.side_to_move;
        let pawns = self.pieces(us, PieceKind::Pawn);
        let enemy = self.color(us.flip());
        let empty = !self.occupied();

        // Pushes are done for all pawns at once by shifting the whole
        // bitboard one rank forward. `back` undoes the shift to find the
        // from square again.
        let (single, double, promo_rank, back): (Bitboard, Bitboard, Bitboard, i8) = match us {
            Color::White => {
                let single = (pawns << 8) & empty;
                let double = ((single & Bitboard::rank(2)) << 8) & empty;
                (single, double, Bitboard::RANK_8, -8)
            }
            Color::Black => {
                let single = (pawns >> 8) & empty;
                let double = ((single & Bitboard::rank(5)) >> 8) & empty;
                (single, double, Bitboard::RANK_1, 8)
            }
        };
        let from_of = |to: Square, steps: i8| Square::new((to.index() as i8 + back * steps) as u8);

        for to in single {
            let from = from_of(to, 1);
            if promo_rank.contains(to) {
                for kind in PROMOTION_PIECES {
                    moves.push(Move::promotion(from, to, kind, false));
                }
            } else {
                moves.push(Move::new(from, to, Move::QUIET));
            }
        }
        for to in double {
            moves.push(Move::new(from_of(to, 2), to, Move::DOUBLE_PUSH));
        }

        for from in pawns {
            for to in pawn_attacks(us, from) & enemy {
                if promo_rank.contains(to) {
                    for kind in PROMOTION_PIECES {
                        moves.push(Move::promotion(from, to, kind, true));
                    }
                } else {
                    moves.push(Move::new(from, to, Move::CAPTURE));
                }
            }
        }

        if let Some(ep) = self.en_passant {
            // Our pawns that could capture onto the en passant square are
            // the ones an enemy pawn standing there would attack.
            for from in pawn_attacks(us.flip(), ep) & pawns {
                moves.push(Move::new(from, ep, Move::EN_PASSANT));
            }
        }
    }

    fn castling_moves(&self, moves: &mut MoveList) {
        let us = self.side_to_move;
        let them = us.flip();
        let (kingside, queenside, rank) = match us {
            Color::White => (
                CastlingRights::WHITE_KINGSIDE,
                CastlingRights::WHITE_QUEENSIDE,
                0,
            ),
            Color::Black => (
                CastlingRights::BLACK_KINGSIDE,
                CastlingRights::BLACK_QUEENSIDE,
                7,
            ),
        };
        if !self.castling.has(kingside) && !self.castling.has(queenside) {
            return;
        }

        let sq = |file| Square::from_coords(file, rank);
        let king = sq(4);
        let rook = Piece::new(us, PieceKind::Rook);
        if self.king_square(us) != king || self.is_attacked(king, them) {
            return;
        }
        let empty = |files: &[u8]| files.iter().all(|&f| self.piece_on(sq(f)).is_none());
        let safe = |files: &[u8]| files.iter().all(|&f| !self.is_attacked(sq(f), them));

        // King goes e -> g, passing f. Rook goes h -> f.
        if self.castling.has(kingside)
            && self.piece_on(sq(7)) == Some(rook)
            && empty(&[5, 6])
            && safe(&[5, 6])
        {
            moves.push(Move::new(king, sq(6), Move::KING_CASTLE));
        }
        // King goes e -> c, passing d. Rook goes a -> d, passing b, so b
        // must be empty but may be attacked.
        if self.castling.has(queenside)
            && self.piece_on(sq(0)) == Some(rook)
            && empty(&[1, 2, 3])
            && safe(&[2, 3])
        {
            moves.push(Move::new(king, sq(2), Move::QUEEN_CASTLE));
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::board::Board;
    use crate::fen::STARTPOS;
    use crate::types::{Color, Piece, PieceKind, Square};

    fn sq(s: &str) -> Square {
        Square::parse(s).unwrap()
    }

    fn board(fen: &str) -> Board {
        Board::from_fen(fen).unwrap()
    }

    fn moves(fen: &str) -> Vec<String> {
        let mut list: Vec<String> = board(fen)
            .legal_moves()
            .iter()
            .map(|m| m.to_string())
            .collect();
        list.sort();
        list
    }

    fn has(fen: &str, mv: &str) -> bool {
        moves(fen).iter().any(|m| m == mv)
    }

    /// Plays a move given in UCI notation, after checking it is legal.
    fn play(b: &mut Board, text: &str) {
        let mv = *b
            .legal_moves()
            .iter()
            .find(|m| m.to_string() == text)
            .unwrap_or_else(|| panic!("{text} is not legal in {}", b.to_fen()));
        b.make_move(mv);
    }

    /// Small move counter for testing this step. Step 4 turns it into
    /// the proper perft command.
    fn count(b: &Board, depth: u32) -> u64 {
        if depth == 0 {
            return 1;
        }
        b.legal_moves()
            .iter()
            .map(|&mv| {
                let mut next = b.clone();
                next.make_move(mv);
                count(&next, depth - 1)
            })
            .sum()
    }

    #[test]
    fn move_counts_of_known_positions() {
        // (FEN, legal moves at depth 1) from the standard perft suite.
        let cases = [
            (STARTPOS, 20),
            (
                "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
                48,
            ),
            ("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1", 14),
            (
                "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
                6,
            ),
            (
                "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
                44,
            ),
            (
                "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
                46,
            ),
        ];
        for (fen, expected) in cases {
            assert_eq!(board(fen).legal_moves().len(), expected, "{fen}");
        }
    }

    #[test]
    fn deeper_counts_from_start() {
        let b = Board::startpos();
        assert_eq!(count(&b, 2), 400);
        assert_eq!(count(&b, 3), 8_902);
    }

    #[test]
    fn deeper_counts_kiwipete() {
        let b = board("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1");
        assert_eq!(count(&b, 2), 2_039);
    }

    #[test]
    fn castling_both_sides() {
        let fen = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1";
        assert!(has(fen, "e1g1"));
        assert!(has(fen, "e1c1"));

        let mut b = board(fen);
        play(&mut b, "e1g1");
        assert_eq!(
            b.piece_on(sq("g1")),
            Some(Piece::new(Color::White, PieceKind::King))
        );
        assert_eq!(
            b.piece_on(sq("f1")),
            Some(Piece::new(Color::White, PieceKind::Rook))
        );
        assert_eq!(b.piece_on(sq("h1")), None);
        assert_eq!(b.castling.to_string(), "kq");

        play(&mut b, "e8c8");
        assert_eq!(
            b.piece_on(sq("c8")),
            Some(Piece::new(Color::Black, PieceKind::King))
        );
        assert_eq!(
            b.piece_on(sq("d8")),
            Some(Piece::new(Color::Black, PieceKind::Rook))
        );
        assert_eq!(b.castling.to_string(), "-");
    }

    #[test]
    fn no_castling_out_of_or_through_check() {
        // Rook on e8 gives check: no castling at all.
        assert!(!has("4r1k1/8/8/8/8/8/8/R3K2R w KQ - 0 1", "e1g1"));
        assert!(!has("4r1k1/8/8/8/8/8/8/R3K2R w KQ - 0 1", "e1c1"));
        // Rook on f8 covers f1, which the king passes on the way to g1.
        assert!(!has("5rk1/8/8/8/8/8/8/R3K2R w KQ - 0 1", "e1g1"));
        assert!(has("5rk1/8/8/8/8/8/8/R3K2R w KQ - 0 1", "e1c1"));
        // b1 attacked is fine for queenside: only the rook crosses it.
        assert!(has("1r4k1/8/8/8/8/8/8/R3K2R w KQ - 0 1", "e1c1"));
        // But b1 occupied is not.
        assert!(!has("6k1/8/8/8/8/8/8/RN2K2R w KQ - 0 1", "e1c1"));
    }

    #[test]
    fn rook_moves_and_captures_remove_rights() {
        let mut b = board("r3k2r/8/8/8/8/8/6b1/R3K2R b KQkq - 0 1");
        play(&mut b, "g2h1"); // bishop captures the h1 rook
        assert_eq!(b.castling.to_string(), "Qkq");
        play(&mut b, "a1b1"); // the other white rook moves
        assert_eq!(b.castling.to_string(), "kq");
        play(&mut b, "h8h2"); // a black rook moves
        assert_eq!(b.castling.to_string(), "q");
    }

    #[test]
    fn en_passant() {
        let mut b = board("4k3/8/8/8/1p6/8/P7/4K3 w - - 0 1");
        play(&mut b, "a2a4");
        assert_eq!(b.en_passant, Some(sq("a3")));
        play(&mut b, "b4a3");
        assert_eq!(b.piece_on(sq("a4")), None, "captured pawn is removed");
        assert_eq!(
            b.piece_on(sq("a3")),
            Some(Piece::new(Color::Black, PieceKind::Pawn))
        );
    }

    #[test]
    fn en_passant_that_exposes_the_king() {
        // Taking en passant would remove both pawns from rank 5 and let
        // the rook on h5 hit the king on a5.
        assert!(!has("8/8/8/KPp4r/8/8/8/6k1 w - c6 0 1", "b5c6"));
    }

    #[test]
    fn promotions() {
        let fen = "1n2k3/P7/8/8/8/8/8/4K3 w - - 0 1";
        for p in ["a7a8q", "a7a8r", "a7a8b", "a7a8n", "a7b8q", "a7b8n"] {
            assert!(has(fen, p), "{p}");
        }
        let mut b = board(fen);
        play(&mut b, "a7b8n");
        assert_eq!(
            b.piece_on(sq("b8")),
            Some(Piece::new(Color::White, PieceKind::Knight))
        );
        assert_eq!(b.pieces(Color::White, PieceKind::Pawn).count(), 0);
    }

    #[test]
    fn pinned_piece_cannot_leave_the_line() {
        // The e4 knight is pinned by the e8 rook against the e1 king.
        let list = moves("4r1k1/8/8/8/4N3/8/8/4K3 w - - 0 1");
        assert!(!list.iter().any(|m| m.starts_with("e4")));
    }

    #[test]
    fn checkmate_and_stalemate_have_no_moves() {
        // Fool's mate.
        let mate = board("rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq - 1 3");
        assert!(mate.in_check());
        assert_eq!(mate.legal_moves().len(), 0);

        let stalemate = board("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1");
        assert!(!stalemate.in_check());
        assert_eq!(stalemate.legal_moves().len(), 0);
    }

    #[test]
    fn counters_update() {
        let mut b = Board::startpos();
        play(&mut b, "g1f3");
        assert_eq!((b.halfmove_clock, b.fullmove_number), (1, 1));
        play(&mut b, "g8f6");
        assert_eq!((b.halfmove_clock, b.fullmove_number), (2, 2));
        play(&mut b, "e2e4");
        assert_eq!(b.halfmove_clock, 0);
        assert_eq!(b.side_to_move, Color::Black);
    }

    #[test]
    fn legal_captures() {
        assert_eq!(Board::startpos().legal_captures().len(), 0);
        // Kiwipete has 8 captures at the root.
        let kiwi = board("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1");
        assert_eq!(kiwi.legal_captures().len(), 8);
        // Pawn on b7 can push to b8 or take on a8 or c8. Only the queen
        // promotions are kept: b8q, bxa8q, bxc8q. Plus Rxa8 (the rook on
        // a1 sees a8 up the open file).
        let promo = board("r1n1k3/1P6/8/8/8/8/8/R3K3 w - - 0 1");
        let mut found: Vec<String> = promo
            .legal_captures()
            .iter()
            .map(|m| m.to_string())
            .collect();
        found.sort();
        assert_eq!(found, ["a1a8", "b7a8q", "b7b8q", "b7c8q"]);
    }
}
