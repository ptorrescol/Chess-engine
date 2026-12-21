use std::io::{self, BufRead, Write};
use std::time::{Duration, Instant};

use chess_engine::attacks;
use chess_engine::board::Board;
use chess_engine::eval;
use chess_engine::perft::divide;
use chess_engine::search;
use chess_engine::time::TimeBudget;
use chess_engine::types::Color;

const HELP: &str = "\
commands:
  position startpos [moves e2e4 ...]
  position fen <fen> [moves e2e4 ...]
  perft <depth>
  go depth <n>      search n moves ahead, print the best move
  go movetime <ms>  think for at most this long
  go wtime <ms> btime <ms> [winc <ms>] [binc <ms>]
                    think for a sensible share of the clock
  eval       show the static evaluation
  d          show the board
  quit";

fn main() {
    attacks::init();
    println!("chess-engine {}", env!("CARGO_PKG_VERSION"));

    let mut board = Board::startpos();
    let stdin = io::stdin();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        // The GUI's clock is already running, so ours starts here too.
        let received = Instant::now();
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            [] => {}
            ["quit"] => break,
            ["d"] => println!("{board}\nFEN: {}", board.to_fen()),
            ["position", rest @ ..] => match parse_position(rest) {
                Ok(b) => board = b,
                Err(e) => println!("error: {e}"),
            },
            ["perft", depth] => match depth.parse() {
                Ok(depth) => run_perft(&board, depth),
                Err(_) => println!("error: depth must be a number"),
            },
            ["go", rest @ ..] => match parse_go(rest, board.side_to_move, received) {
                Ok(limits) => run_search(&board, limits, received),
                Err(e) => println!("error: {e}"),
            },
            ["eval"] => print_eval(&board),
            ["help"] => println!("{HELP}"),
            _ => println!("unknown command: {line}\n{HELP}"),
        }
        io::stdout().flush().ok();
    }
}

/// Parses the arguments of a "position" command.
fn parse_position(args: &[&str]) -> Result<Board, String> {
    let moves_at = args.iter().position(|&w| w == "moves").unwrap_or(args.len());
    let (setup, moves) = args.split_at(moves_at);

    let mut board = match setup {
        ["startpos"] => Board::startpos(),
        ["fen", fen @ ..] => Board::from_fen(&fen.join(" ")).map_err(|e| e.to_string())?,
        _ => return Err("expected 'startpos' or 'fen <fen>'".to_string()),
    };

    for text in moves.iter().skip(1) {
        let mv = board
            .parse_move(text)
            .ok_or_else(|| format!("illegal move {text}"))?;
        board.make_move(mv);
    }
    Ok(board)
}

fn run_perft(board: &Board, depth: u32) {
    let start = Instant::now();
    let split = divide(board, depth);
    let nodes: u64 = split.iter().map(|(_, n)| n).sum();
    let elapsed = start.elapsed();

    for (mv, n) in &split {
        println!("{mv}: {n}");
    }
    println!("Nodes searched: {nodes}");

    // Timing goes to stderr so stdout stays in the standard format.
    let secs = elapsed.as_secs_f64();
    let nps = if secs > 0.0 { (nodes as f64 / secs) as u64 } else { 0 };
    eprintln!("time: {:.3}s, {nps} nodes/s", secs);
}

/// When a search should stop: at a depth, at a time, or whichever comes
/// first.
struct Limits {
    depth: u32,
    budget: Option<TimeBudget>,
}

/// Parses the arguments of a "go" command: pairs of a name and a number.
fn parse_go(args: &[&str], side: Color, received: Instant) -> Result<Limits, String> {
    let mut depth = None;
    let mut move_time = None;
    // Time left and increment, by color.
    let mut left = [None; 2];
    let mut increment = [Duration::ZERO; 2];

    for pair in args.chunks(2) {
        let [name, value] = pair else {
            return Err(format!("{} needs a number", pair[0]));
        };
        let value: i64 = value
            .parse()
            .map_err(|_| format!("{name} must be a number"))?;
        // Some GUIs send a negative clock when a player is out of time.
        let time = Duration::from_millis(value.max(0) as u64);
        match *name {
            "depth" => depth = Some(value.clamp(1, search::MAX_DEPTH as i64) as u32),
            "movetime" => move_time = Some(time),
            "wtime" => left[Color::White.index()] = Some(time),
            "btime" => left[Color::Black.index()] = Some(time),
            "winc" => increment[Color::White.index()] = time,
            "binc" => increment[Color::Black.index()] = time,
            _ => return Err(format!("unknown go option {name}")),
        }
    }

    let budget = match (move_time, left[side.index()]) {
        (Some(time), _) => Some(TimeBudget::move_time(received, time)),
        (None, Some(left)) => {
            Some(TimeBudget::from_clock(received, left, increment[side.index()]))
        }
        (None, None) => None,
    };
    if depth.is_none() && budget.is_none() {
        return Err("go needs a depth, a movetime or the side to move's clock".to_string());
    }
    Ok(Limits { depth: depth.unwrap_or(search::MAX_DEPTH), budget })
}

fn run_search(board: &Board, limits: Limits, start: Instant) {
    let result = match limits.budget {
        Some(budget) => search::search_timed(board, limits.depth, budget),
        None => search::search(board, limits.depth),
    };
    let ms = start.elapsed().as_millis();

    let score = match search::mate_in(result.score) {
        Some(n) => format!("mate {n}"),
        None => format!("cp {}", result.score),
    };
    println!(
        "info depth {} score {score} nodes {} time {ms}",
        result.depth, result.nodes
    );
    match result.best_move {
        Some(mv) => println!("bestmove {mv}"),
        None => println!("bestmove (none)"),
    }
}

fn print_eval(board: &Board) {
    let parts = eval::eval_parts(board);
    println!("             white   black");
    println!("material   {:7} {:7}", parts.material[0], parts.material[1]);
    println!("squares    {:7} {:7}", parts.pst[0], parts.pst[1]);
    println!("phase: {}", if parts.endgame { "endgame" } else { "middlegame" });
    println!("score (white's view): {}", parts.white_score());
    println!("score (side to move): {}", eval::evaluate(board));
}
