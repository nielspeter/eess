//! What a file a handle keeps for the calls about its nodes holds once every reading of it is made
//! (bug 0703), in RSS on the system allocator: `/proc/self/status`'s `VmRSS`. Sets
//! `called::WEIGHT_PER_TEXT_BYTE` and `called::WEIGHT_PER_FILE`.
//!
//!   held_file_memory [--drop] <file>…
//!     each file kept as a handle keeps it, read by `getElementName` of the first node of each
//!     kind in its walk (a name table a kind), `cyclomaticComplexity` and `linesOfCode` of its
//!     source file (its walk and the reader's facts) and `createViolation` (its line breaks): the
//!     files' text, the RSS they add held, and the bytes a byte of text. With `--drop`, each file
//!     is dropped once read: what reading alone leaves the allocator holding, to take from the
//!     first (2026-12-14, eess's `packages/*/{src,tests}`, 1,077 files, 5.97 MB: 40.1 and 2.2
//!     bytes a byte of text; eess-ts's `src`, 1.11 MB: 33.9 and 6.7; 20,000 files of one line,
//!     0.38 MB: 139.7 MB and 3.6 MB of RSS, 6.8 kB a file).
use serde_json::{Value, json};

use eess_ts_native::called::{Called, HeldFiles, answer_held};

fn rss_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmRSS:"))
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|n| n.parse::<u64>().ok())
        })
        .unwrap_or(0)
}

/// The byte offset `byte` of `text` in UTF-16 units.
fn units(text: &str, byte: u32) -> u64 {
    text.get(..byte as usize)
        .map_or(0, |s| s.encode_utf16().count() as u64)
}

fn main() {
    let mut paths: Vec<String> = std::env::args().skip(1).collect();
    let dropping = paths.first().is_some_and(|p| p == "--drop");
    if dropping {
        paths.remove(0);
    }
    let mut kept = 0;
    let run = eess_kernel::Invocation::at("/");
    let mut held = HeldFiles::default();
    let (mut text_bytes, mut calls, mut failed) = (0usize, 0usize, 0usize);
    let before = rss_kb();
    for (id, path) in (1u64..).zip(&paths) {
        let Ok(text) = std::fs::read_to_string(path) else {
            eprintln!("{path}: not read");
            continue;
        };
        text_bytes += text.len();
        let named = json!({ "realm": "m", "id": id, "version": 1 });
        let node = |kind: &str, start: u64, end: u64| json!({ "$node": { "file": path, "held": named, "kind": kind, "start": start, "end": end } });
        let sent = json!({ "$node": { "file": path, "held": named, "text": text, "kind": "SourceFile", "start": 0, "end": 0 } });
        if held.receive(std::slice::from_ref(&sent)).is_err() {
            continue;
        }
        let file = node("SourceFile", 0, text.encode_utf16().count() as u64);
        let mut asked: Vec<(&str, Value)> = vec![
            ("cyclomaticComplexity", file.clone()),
            ("linesOfCode", file.clone()),
        ];
        let mut kinds = std::collections::HashSet::new();
        if let Ok(tree) = eess_ts_native::ts_kinds::file_tree(path, &text) {
            for n in tree.nodes.iter().skip(1) {
                if kinds.insert(n.kind) {
                    asked.push((
                        "getElementName",
                        node(n.kind, units(&text, n.start), units(&text, n.end)),
                    ));
                }
            }
        }
        for (function, arg) in asked {
            calls += 1;
            if !matches!(
                answer_held(function, &[arg], &run, Some(&held)),
                Ok(Called::Value(..))
            ) {
                failed += 1;
            }
        }
        let violation = [node("SourceFile", 0, 0), json!(1)];
        if !matches!(
            answer_held("createViolation", &violation, &run, Some(&held)),
            Ok(Called::Value(..))
        ) {
            failed += 1;
        }
        kept += 1;
        if dropping {
            held = HeldFiles::default();
        }
    }
    let after = rss_kb();
    let added = after.saturating_sub(before) * 1024;
    println!(
        "{} files {} ({} of {} calls not answered), {:.2} MB of text: rss +{:.1} MB, {:.1} bytes a byte of text",
        kept,
        if dropping { "read and dropped" } else { "kept" },
        failed,
        calls,
        text_bytes as f64 / 1e6,
        added as f64 / 1e6,
        added as f64 / text_bytes.max(1) as f64,
    );
    drop(held);
    println!("dropped: rss {:.1} MB", rss_kb() as f64 / 1e3);
}
