//! The tree a `read` sends (finding 4543): `handoff::tree::tree_text` against the value's way
//! (`node_json`, `adapt`, `to_string`), every document of each file list, both readings, compared
//! byte for byte; and each way's time, one thread.
//!
//!   tree_text_same <file list>...
use std::time::Instant;

use eess_md_native::cmd::documents::tree_value_text;
use eess_md_native::handoff::tree::{tree_text, typed_text};

fn main() {
    let mut differ = 0;
    for list in std::env::args().skip(1) {
        let files = std::fs::read_to_string(&list).unwrap_or_default();
        let texts: Vec<(String, String)> = files
            .lines()
            .filter_map(|f| std::fs::read_to_string(f).ok().map(|t| (f.to_string(), t)))
            .collect();
        let bytes: usize = texts.iter().map(|(_, t)| t.len()).sum();
        for front_matter in [true, false] {
            let (mut old_s, mut new_s, mut out, mut left) = (0.0, 0.0, 0usize, 0usize);
            for (file, text) in &texts {
                let t = Instant::now();
                let old = tree_value_text(text, front_matter);
                old_s += t.elapsed().as_secs_f64();
                let t = Instant::now();
                let new = tree_text(text, front_matter);
                new_s += t.elapsed().as_secs_f64();
                out += new.len();
                if typed_text(text, front_matter).is_none() {
                    left += 1;
                }
                if old != new {
                    differ += 1;
                    eprintln!("DIFFERENT: {file} (front matter {front_matter})");
                }
            }
            println!(
                "{list} fm={front_matter}: {} documents, {bytes} bytes, {out} bytes of trees; value's way {:.0} ms, typed {:.0} ms; {left} left to the value's way",
                texts.len(),
                old_s * 1e3,
                new_s * 1e3
            );
        }
    }
    println!("{differ} different");
    if differ > 0 {
        std::process::exit(1);
    }
}
