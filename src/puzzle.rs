//! The chess puzzle: curated forced mates, played against a stubborn defender.
//!
//! A visitor is shown a **forced mate-in-N** position and must deliver
//! checkmate within `mate_in` moves. Legality and mate detection come straight
//! from `chess-core`, so *any* valid mate is accepted, not just one scripted
//! line. The defender is an exhaustive search over the same engine: it plays a
//! reply that escapes the mate whenever one exists, so a wrong first move is
//! always punished.
//!
//! Everything here is a pure function of the puzzle and the visitor's moves so
//! far. The server keeps no game state between requests.

use std::collections::{BTreeMap, BTreeSet};

use chess_core::{in_check, legal_moves, san, Board, Move, PieceType, Square};

/// One curated position. `mate_in` counts the visitor's own moves; the
/// defender replies in between.
#[derive(Debug)]
pub struct Puzzle {
    pub id: &'static str,
    pub fen: &'static str,
    pub mate_in: u8,
    pub title: &'static str,
    pub blurb: &'static str,
    pub hint: &'static str,
}

/// Curated forced mates. The test suite proves each one against the engine.
pub static PUZZLES: [Puzzle; 4] = [
    Puzzle {
        id: "back-rank",
        fen: "6k1/5ppp/8/8/8/8/5PPP/R5K1 w - - 0 1",
        mate_in: 1,
        title: "The back rank",
        blurb: "White to move. The king is boxed in by its own pawns. One move.",
        hint: "It's a back-rank mate. The king built his own cell with those f-, g- and h-pawns — bring the rook all the way home down the open a-file.",
    },
    Puzzle {
        id: "queen-sac-luft",
        fen: "6k1/5ppp/8/8/8/8/5PPP/3Q2K1 w - - 0 1",
        mate_in: 1,
        title: "Heavy piece, light work",
        blurb: "White to move. Same cage, a different key. Mate in one.",
        hint: "The queen does what the rook did — but she can land right on the back rank next to the king. Slide her home along the d-file and across.",
    },
    Puzzle {
        id: "king-and-queen",
        fen: "6k1/8/5K2/8/8/8/8/5Q2 w - - 0 1",
        mate_in: 2,
        title: "King and queen",
        blurb: "White to move. The bare essentials. Drive the king into the net — mate in two.",
        hint: "Don't check yet — box him in. Use the queen a knight's-move away to take squares, let your king do the cornering, then deliver mate.",
    },
    Puzzle {
        id: "battery",
        fen: "r5rk/5p1p/5R2/4Q3/8/8/7P/7K w - - 0 1",
        mate_in: 2,
        title: "The battery",
        blurb: "White to move. Rook and queen, working together. Mate in two.",
        hint: "Rook and queen are stacked on the same line for a reason. Sacrifice the front piece to crack open the king, then the one behind it finishes.",
    },
];

/// The puzzle a fresh visitor starts on.
pub fn first() -> &'static Puzzle {
    &PUZZLES[0]
}

/// Look up a puzzle by id.
pub fn find(id: &str) -> Option<&'static Puzzle> {
    PUZZLES.iter().find(|puzzle| puzzle.id == id)
}

/// The puzzle after `id`, wrapping around to the first.
pub fn next_after(id: &str) -> &'static Puzzle {
    let index = PUZZLES
        .iter()
        .position(|puzzle| puzzle.id == id)
        .map_or(0, |index| (index + 1) % PUZZLES.len());
    &PUZZLES[index]
}

/// A position seen from the side to move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Ongoing,
    Check,
    Checkmate,
    Stalemate,
}

/// Classify a position: no legal moves means the game is over, and whether the
/// side to move is in check tells mate from stalemate.
pub fn status(board: &Board) -> Status {
    match (legal_moves(board).is_empty(), in_check(board)) {
        (true, true) => Status::Checkmate,
        (true, false) => Status::Stalemate,
        (false, true) => Status::Check,
        (false, false) => Status::Ongoing,
    }
}

/// Can the side to move force checkmate within `n` of its own moves, against
/// *every* defence? An exhaustive search, so the answer is a proof.
pub fn forced_mate(board: &Board, n: u8) -> bool {
    n > 0
        && legal_moves(board)
            .into_iter()
            .any(|mv| mates_within(board, mv, n))
}

fn mates_within(board: &Board, mv: Move, n: u8) -> bool {
    let mut after_attacker = *board;
    after_attacker.make_move(mv);

    let replies = legal_moves(&after_attacker);
    if replies.is_empty() {
        // Checkmate wins; stalemate does not.
        return in_check(&after_attacker);
    }
    if n <= 1 {
        // Needed mate on this move and didn't deliver it.
        return false;
    }
    // Every reply must still leave a forced mate in n - 1.
    replies.into_iter().all(|reply| {
        let mut after_defender = after_attacker;
        after_defender.make_move(reply);
        forced_mate(&after_defender, n - 1)
    })
}

/// The defender's reply when the attacker has `attacker_moves_left` moves to
/// go: the first move (in UCI order, so it is reproducible) that escapes the
/// forced mate, or the first legal move when every reply loses. `None` only
/// when the side to move has no legal move at all.
pub fn defend(board: &Board, attacker_moves_left: u8) -> Option<Move> {
    let mut replies = legal_moves(board);
    replies.sort_by_cached_key(|mv| mv.to_uci());

    replies
        .iter()
        .copied()
        .find(|&reply| {
            let mut after = *board;
            after.make_move(reply);
            !forced_mate(&after, attacker_moves_left)
        })
        .or_else(|| replies.first().copied())
}

/// Every legal move from `from`, as `destination -> UCI`. Promotions collapse
/// to one entry per destination and default to the queen, which is enough for
/// click-to-move where the page only sends the destination square.
pub fn targets_from(board: &Board, from: &str) -> BTreeMap<String, String> {
    let mut targets = BTreeMap::new();
    for mv in legal_moves(board) {
        if mv.from.to_algebraic() != from {
            continue;
        }
        let is_queen = mv.promotion() == Some(PieceType::Queen);
        let to = mv.to.to_algebraic();
        if is_queen || !targets.contains_key(&to) {
            targets.insert(to, mv.to_uci());
        }
    }
    targets
}

/// The squares the side to move can pick a piece up from.
pub fn movable_squares(board: &Board) -> BTreeSet<String> {
    legal_moves(board)
        .into_iter()
        .map(|mv| mv.from.to_algebraic())
        .collect()
}

/// Why an attempt ended without mate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Miss {
    /// The visitor stalemated the defender.
    Stalemate,
    /// `mate_in` moves used without delivering mate.
    OutOfMoves,
}

/// Where a game stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// The visitor is to move.
    Playing,
    /// The visitor delivered checkmate.
    Solved,
    /// The line fizzled. The caller should offer a fresh board.
    Failed(Miss),
}

/// The move was not legal in the position, or the game was already over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IllegalMove;

/// A puzzle in progress, rebuilt from the visitor's moves on every request.
pub struct Game {
    pub puzzle: &'static Puzzle,
    /// The current position. While `Playing`, the visitor is to move.
    pub board: Board,
    /// The visitor's moves so far, in UCI.
    pub line: Vec<String>,
    /// Every move played by both sides, in SAN.
    pub history: Vec<String>,
    pub state: State,
}

impl Game {
    /// A fresh board for `puzzle`.
    pub fn start(puzzle: &'static Puzzle) -> Game {
        Game {
            puzzle,
            board: Board::from_fen(puzzle.fen).expect("curated puzzle FENs are valid"),
            line: Vec::new(),
            history: Vec::new(),
            state: State::Playing,
        }
    }

    /// Rebuild a game from the visitor's moves. The defender is deterministic,
    /// so the visitor's side of the line is all the state there is.
    pub fn replay(puzzle: &'static Puzzle, line: &[&str]) -> Result<Game, IllegalMove> {
        let mut game = Game::start(puzzle);
        for uci in line {
            game.play(uci)?;
        }
        Ok(game)
    }

    /// Apply the visitor's move (UCI, with a promotion suffix where needed)
    /// and, unless that decided the game, let the defender answer.
    pub fn play(&mut self, uci: &str) -> Result<(), IllegalMove> {
        if self.state != State::Playing {
            return Err(IllegalMove);
        }
        let mv = legal_moves(&self.board)
            .into_iter()
            .find(|mv| mv.to_uci() == uci)
            .ok_or(IllegalMove)?;

        self.history.push(san(&self.board, mv));
        self.board.make_move(mv);
        self.line.push(uci.to_string());

        let moves_left = self.moves_left();
        self.state = match status(&self.board) {
            Status::Checkmate => State::Solved,
            Status::Stalemate => State::Failed(Miss::Stalemate),
            // Out of moves without mate, so this wasn't the mating line.
            _ if moves_left == 0 => State::Failed(Miss::OutOfMoves),
            _ => self.defender_replies(moves_left),
        };
        Ok(())
    }

    fn defender_replies(&mut self, moves_left: u8) -> State {
        let Some(reply) = defend(&self.board, moves_left) else {
            return State::Failed(Miss::OutOfMoves);
        };
        self.history.push(san(&self.board, reply));
        self.board.make_move(reply);

        if legal_moves(&self.board).is_empty() {
            // The defender ended the game. Not a win for the visitor.
            State::Failed(Miss::OutOfMoves)
        } else {
            State::Playing
        }
    }

    /// How many of the visitor's moves remain.
    pub fn moves_left(&self) -> u8 {
        let made = u8::try_from(self.line.len()).unwrap_or(u8::MAX);
        self.puzzle.mate_in.saturating_sub(made)
    }
}

/// Parse algebraic coordinates, e.g. `"e4"`. A thin wrapper so callers outside
/// this module don't need `chess-core` in scope.
pub fn is_square(text: &str) -> bool {
    Square::from_algebraic(text).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    const BACK_RANK: &str = "6k1/5ppp/8/8/8/8/5PPP/R5K1 w - - 0 1";

    fn board(fen: &str) -> Board {
        Board::from_fen(fen).expect("test FEN is valid")
    }

    #[test]
    fn start_position_is_ongoing_with_twenty_moves() {
        let start = board(START);
        assert_eq!(status(&start), Status::Ongoing);
        assert_eq!(legal_moves(&start).len(), 20);
    }

    #[test]
    fn detects_checkmate_and_stalemate() {
        // The back-rank position after Ra8#.
        let mated = board("R5k1/5ppp/8/8/8/8/5PPP/6K1 b - - 1 1");
        assert_eq!(status(&mated), Status::Checkmate);

        // Black to move, no legal move, not in check.
        let stalemated = board("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1");
        assert_eq!(status(&stalemated), Status::Stalemate);
    }

    #[test]
    fn lists_a_rooks_legal_destinations() {
        let targets = targets_from(&board(BACK_RANK), "a1");
        assert_eq!(targets.get("a8").map(String::as_str), Some("a1a8"));
        // Up the a-file and along the first rank.
        assert!(targets.contains_key("a5"));
        assert!(targets.contains_key("f1"));
    }

    #[test]
    fn prefers_the_queen_for_a_promotion_destination() {
        // White pawn on b7, promote on b8.
        let targets = targets_from(&board("6k1/1P6/8/8/8/8/6K1/8 w - - 0 1"), "b7");
        assert_eq!(targets.get("b8").map(String::as_str), Some("b7b8q"));
    }

    #[test]
    fn movable_squares_are_the_side_to_moves_pieces() {
        let movable = movable_squares(&board(BACK_RANK));
        assert!(movable.contains("a1"));
        assert!(movable.contains("g1"));
        assert!(!movable.contains("g8"));
    }

    #[test]
    fn puzzle_ids_are_unique_and_lookups_wrap() {
        let ids: BTreeSet<_> = PUZZLES.iter().map(|puzzle| puzzle.id).collect();
        assert_eq!(ids.len(), PUZZLES.len());

        assert_eq!(first().id, "back-rank");
        assert_eq!(find("battery").map(|puzzle| puzzle.mate_in), Some(2));
        assert!(find("nope").is_none());
        assert_eq!(next_after("back-rank").id, "queen-sac-luft");
        assert_eq!(next_after("battery").id, "back-rank");
        assert_eq!(next_after("nope").id, "back-rank");
    }

    #[test]
    fn every_puzzle_is_a_forced_mate_in_exactly_its_count() {
        for puzzle in &PUZZLES {
            let start = board(puzzle.fen);
            assert!(
                forced_mate(&start, puzzle.mate_in),
                "{} is not a forced mate in {}",
                puzzle.id,
                puzzle.mate_in
            );
            assert!(
                !forced_mate(&start, puzzle.mate_in - 1),
                "{} mates faster than advertised",
                puzzle.id
            );
        }
    }

    #[test]
    fn the_back_rank_mate_solves_in_one() {
        let mut game = Game::start(first());
        assert_eq!(game.moves_left(), 1);

        game.play("a1a8").expect("Ra8 is legal");
        assert_eq!(game.state, State::Solved);
        assert_eq!(game.history, ["Ra8#"]);
        assert_eq!(game.moves_left(), 0);
    }

    #[test]
    fn a_move_that_misses_mate_fails_the_attempt() {
        let mut game = Game::start(first());
        game.play("a1a7").expect("Ra7 is legal");
        assert_eq!(game.state, State::Failed(Miss::OutOfMoves));
    }

    #[test]
    fn illegal_and_late_moves_are_rejected() {
        let mut game = Game::start(first());
        assert_eq!(game.play("a1h8"), Err(IllegalMove));
        assert_eq!(game.play("nonsense"), Err(IllegalMove));
        assert_eq!(game.state, State::Playing);

        game.play("a1a8").expect("Ra8 is legal");
        assert_eq!(game.play("g1h1"), Err(IllegalMove));
    }

    #[test]
    fn stalemating_the_defender_is_a_miss() {
        // A position built for the mistake: Qf7 takes every square from the
        // cornered king without giving check.
        static STALEMATE_TRAP: Puzzle = Puzzle {
            id: "trap",
            fen: "7k/8/6K1/8/8/8/8/5Q2 w - - 0 1",
            mate_in: 2,
            title: "",
            blurb: "",
            hint: "",
        };
        let mut game = Game::start(&STALEMATE_TRAP);
        game.play("f1f7").expect("Qf7 is legal");
        assert_eq!(game.state, State::Failed(Miss::Stalemate));
    }

    #[test]
    fn the_defender_refutes_every_wrong_first_move() {
        for puzzle in PUZZLES.iter().filter(|puzzle| puzzle.mate_in == 2) {
            let start = board(puzzle.fen);
            for first_move in legal_moves(&start) {
                let mut after = start;
                after.make_move(first_move);
                if status(&after) != Status::Ongoing && status(&after) != Status::Check {
                    continue;
                }
                let still_winning = legal_moves(&after).into_iter().all(|reply| {
                    let mut next = after;
                    next.make_move(reply);
                    forced_mate(&next, 1)
                });

                let mut game = Game::start(puzzle);
                game.play(&first_move.to_uci()).expect("legal first move");
                assert_eq!(game.state, State::Playing);
                assert_eq!(
                    forced_mate(&game.board, 1),
                    still_winning,
                    "{}: defender misjudged {}",
                    puzzle.id,
                    first_move.to_uci()
                );
            }
        }
    }

    #[test]
    fn every_puzzle_can_be_won_through_play() {
        for puzzle in &PUZZLES {
            let mut game = Game::start(puzzle);
            while game.state == State::Playing {
                let left = game.moves_left();
                let winning = legal_moves(&game.board)
                    .into_iter()
                    .find(|&mv| mates_within(&game.board, mv, left))
                    .unwrap_or_else(|| panic!("{}: no winning move", puzzle.id));
                game.play(&winning.to_uci()).expect("winning move is legal");
            }
            assert_eq!(game.state, State::Solved, "{} was not solved", puzzle.id);
            assert_eq!(game.line.len(), usize::from(puzzle.mate_in));

            let replayed: Vec<&str> = game.line.iter().map(String::as_str).collect();
            let again = Game::replay(puzzle, &replayed).expect("the line replays");
            assert_eq!(again.state, State::Solved);
            assert_eq!(again.history, game.history);
        }
    }

    #[test]
    fn replay_rejects_a_tampered_line() {
        assert!(Game::replay(first(), &["a1a8", "a8a1"]).is_err());
        assert!(Game::replay(first(), &["e2e4"]).is_err());
    }

    #[test]
    fn is_square_checks_coordinates() {
        assert!(is_square("a1"));
        assert!(is_square("h8"));
        assert!(!is_square("i9"));
        assert!(!is_square("a1a8"));
    }
}
