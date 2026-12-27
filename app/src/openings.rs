//! Opening names ("C45 Scotch Game: Scotch Gambit"), looked up by position.
//!
//! The table is `openings/openings.bin`, built from the lichess opening list (CC0) by
//! `cargo run --release --example gen_openings`. It is embedded in the program as plain
//! read-only data, so nothing is loaded or copied into memory: a lookup is a binary
//! search over sorted position hashes, and only the few pages it touches are read.
//! Looking up by position (not by move text) also finds an opening reached by a
//! different move order.
use shakmaty::{
    zobrist::{Zobrist64, ZobristHash},
    Chess, EnPassantMode, Position,
};

static DATA: &[u8] = include_bytes!("../openings/openings.bin");

/// No opening in the list is longer than this many half-moves, so deeper positions are not looked up.
const MAX_PLY: usize = 40;

fn u32_at(i: usize) -> usize {
    u32::from_le_bytes(DATA[i..i + 4].try_into().unwrap()) as usize
}

fn key_at(n: usize, i: usize) -> u64 {
    let at = 4 + 8 * i;
    debug_assert!(i < n);
    u64::from_le_bytes(DATA[at..at + 8].try_into().unwrap())
}

/// The name of the opening this exact position is, if the list has it.
pub fn name_of(pos: &Chess) -> Option<&'static str> {
    let n = u32_at(0);
    let want = u64::from(pos.zobrist_hash::<Zobrist64>(EnPassantMode::Legal));
    let (mut lo, mut hi) = (0, n);
    while lo < hi {
        let mid = (lo + hi) / 2;
        match key_at(n, mid).cmp(&want) {
            std::cmp::Ordering::Less => lo = mid + 1,
            std::cmp::Ordering::Greater => hi = mid,
            std::cmp::Ordering::Equal => {
                let names = 4 + 12 * n;
                let at = names + u32_at(4 + 8 * n + 4 * mid);
                let len = DATA[at] as usize;
                return std::str::from_utf8(&DATA[at + 1..at + 1 + len]).ok();
            }
        }
    }
    None
}

/// The opening of a game: the name of the latest position in it that is in the list
/// (so "Sicilian Defense: Najdorf Variation" stays after the game leaves the book).
/// `before` are the positions before each move, `now` is the current one.
pub fn of_game(before: &[Chess], now: &Chess) -> Option<&'static str> {
    if before.len() >= MAX_PLY {
        // past the book: only the positions inside it can match
        return before[..MAX_PLY].iter().rev().find_map(name_of);
    }
    name_of(now).or_else(|| before.iter().rev().find_map(name_of))
}

#[cfg(test)]
mod tests {
    use super::*;
    use shakmaty::{san::San, Position};

    fn after(moves: &str) -> (Vec<Chess>, Chess) {
        let (mut before, mut pos) = (vec![], Chess::default());
        for t in moves.split_whitespace() {
            before.push(pos.clone());
            let m = t.parse::<San>().unwrap().to_move(&pos).unwrap();
            pos.play_unchecked(&m);
        }
        (before, pos)
    }

    fn opening(moves: &str) -> Option<&'static str> {
        let (before, now) = after(moves);
        of_game(&before, &now)
    }

    #[test]
    fn the_start_has_no_opening_and_known_lines_are_named() {
        assert_eq!(opening(""), None);
        assert_eq!(opening("e4"), Some("B00 King's Pawn Game"));
        assert_eq!(opening("e4 e5 Nf3 Nc6 Bb5"), Some("C60 Ruy Lopez"));
        assert!(opening("e4 c5 Nf3 d6 d4 cxd4 Nxd4 Nf6 Nc3 a6")
            .unwrap()
            .contains("Najdorf"));
    }

    #[test]
    fn a_different_move_order_gives_the_same_opening() {
        assert_eq!(
            opening("d4 Nf6 c4 e6 Nc3 Bb4"),
            opening("c4 e6 d4 Nf6 Nc3 Bb4")
        );
        assert!(opening("d4 Nf6 c4 e6 Nc3 Bb4").unwrap().contains("Nimzo"));
    }

    #[test]
    fn the_name_stays_after_the_game_leaves_the_book() {
        let line =
            "e4 e5 Nf3 Nc6 Bb5 a6 Ba4 Nf6 O-O Be7 Re1 b5 Bb3 d6 c3 O-O h3 Nb8 Qe2 Nbd7 a3 h6 g3";
        let (before, now) = after(line);
        assert_eq!(
            name_of(&now),
            None,
            "this exact position is not in the list"
        );
        assert!(of_game(&before, &now).unwrap().contains("Ruy Lopez"));
    }
}
