use chess_engine::board::Board;

fn main() {
    println!("chess-engine {}", env!("CARGO_PKG_VERSION"));
    println!();
    println!("{}", Board::startpos());
}
