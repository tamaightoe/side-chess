//! Builds `openings/openings.bin` from `openings/openings.tsv` (the lichess opening list, CC0).
//! Run from `app/`: `cargo run --release --example gen_openings`.
//!
//! The .bin file is what the app embeds. Layout (little endian):
//!   u32 count, then `count` position keys (u64, sorted, Zobrist hash of the position),
//!   then `count` u32 offsets into the names block, then the names block
//!   (each name is a u8 length followed by its UTF-8 bytes).
use shakmaty::{
    san::San,
    zobrist::{Zobrist64, ZobristHash},
    Chess, EnPassantMode, Position,
};
use std::{collections::BTreeMap, fs};

fn main() {
    let tsv = fs::read_to_string("openings/openings.tsv").expect("openings/openings.tsv");
    // one name per position; the first line listed for a position wins
    let mut table: BTreeMap<u64, String> = BTreeMap::new();
    for line in tsv.lines().skip(1) {
        let mut cols = line.split('\t');
        let (eco, name, pgn) = (
            cols.next().unwrap(),
            cols.next().unwrap(),
            cols.next().unwrap(),
        );
        let mut pos = Chess::default();
        for tok in pgn.split_whitespace().filter(|t| !t.ends_with('.')) {
            let san: San = tok
                .parse()
                .unwrap_or_else(|_| panic!("bad move {tok} in {pgn}"));
            let m = san
                .to_move(&pos)
                .unwrap_or_else(|_| panic!("illegal {tok} in {pgn}"));
            pos.play_unchecked(&m);
        }
        let key = u64::from(pos.zobrist_hash::<Zobrist64>(EnPassantMode::Legal));
        let full = format!("{eco} {name}");
        assert!(full.len() < 256, "name too long: {full}");
        table.entry(key).or_insert(full);
    }
    let mut keys = Vec::new();
    let mut offsets = Vec::new();
    let mut names = Vec::new();
    for (k, n) in &table {
        keys.extend_from_slice(&k.to_le_bytes());
        offsets.extend_from_slice(&(names.len() as u32).to_le_bytes());
        names.push(n.len() as u8);
        names.extend_from_slice(n.as_bytes());
    }
    let mut out = (table.len() as u32).to_le_bytes().to_vec();
    out.extend(keys);
    out.extend(offsets);
    out.extend(names);
    fs::write("openings/openings.bin", &out).unwrap();
    println!("{} positions, {} bytes", table.len(), out.len());
}
