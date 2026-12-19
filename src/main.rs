use chess_engine::board::Board;
use chess_engine::fen::STARTPOS;

fn main() {
    println!("chess-engine {}", env!("CARGO_PKG_VERSION"));
    println!();

    // Optional FEN on the command line, start position otherwise.
    let args: Vec<String> = std::env::args().skip(1).collect();
    let fen = if args.is_empty() { STARTPOS.to_string() } else { args.join(" ") };

    match Board::from_fen(&fen) {
        Ok(board) => {
            println!("{board}");
            println!("FEN: {}", board.to_fen());
        }
        Err(e) => eprintln!("invalid FEN: {e}"),
    }
}
