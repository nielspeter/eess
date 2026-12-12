//! Where the ledger command's bytes are (finding 4547), by structure: each part of a ledger document
//! built for every Markdown file under `work/` and held, on one thread, on the system allocator,
//! RSS from `/proc/self/status` (as `corpus_memory parts`); or `ledger::Doc` for every file, held, as
//! the command holds them: with its tree (`Doc::load`) or with what its lanes read of it
//! (`Doc::load_for`, the command since finding 4547).
//!
//!   ledger_memory <repository root> parts|kept|lanes
use std::path::Path;
use std::time::Instant;

use eess_md_native::mention::{read_text, walk};
use eess_md_native::{ledger, ledger_lanes, parse, prose, re};

fn status(key: &str) -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with(key))
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|n| n.parse::<u64>().ok())
        })
        .unwrap_or(0)
}

/// RSS and its peak, in kB.
fn rss() -> (u64, u64) {
    (status("VmRSS:"), status("VmHWM:"))
}

fn reset_peak() {
    let _ = std::fs::write("/proc/self/clear_refs", "5");
}

fn step(name: &str, bytes: usize, started: Instant, before: u64) -> u64 {
    let (now, peak) = rss();
    println!(
        "{name:<34} {:>6.0} ms  rss {:>6.1} MB  {:>+7.1} MB  ({:>5.1} B/B)  peak {:>6.1} MB",
        started.elapsed().as_secs_f64() * 1e3,
        now as f64 / 1024.0,
        (now as f64 - before as f64) / 1024.0,
        (now as f64 - before as f64) * 1024.0 / bytes as f64,
        peak as f64 / 1024.0
    );
    reset_peak();
    now
}

fn main() {
    let Some(root) = std::env::args().nth(1) else {
        eprintln!("usage: ledger_memory <repository root>");
        std::process::exit(2);
    };
    let mode = std::env::args()
        .nth(2)
        .unwrap_or_else(|| "parts".to_string());
    let root = Path::new(&root);
    let mut paths = Vec::new();
    walk(&root.join("work"), "work", &mut paths);
    paths.retain(|p| p.ends_with(".md"));
    reset_peak();
    let (start, _) = rss();
    let t = Instant::now();
    let texts: Vec<(String, String)> = paths
        .into_iter()
        .filter_map(|rel| read_text(root, &rel).map(|text| (rel, text)))
        .collect();
    let bytes: usize = texts.iter().map(|(_, t)| t.len()).sum();
    println!("{} documents, {bytes} bytes of Markdown", texts.len());
    let mut at = step("texts", bytes, t, start);
    if mode != "parts" {
        let lanes = ledger_lanes::read(root)
            .map(|c| c.lanes)
            .unwrap_or_default();
        let t = Instant::now();
        let root_text = root.to_string_lossy();
        let docs: Vec<ledger::Doc> = texts
            .into_iter()
            .map(|(rel, text)| {
                if mode == "kept" {
                    return ledger::Doc::load(&root_text, rel, text);
                }
                let marks: Vec<&[(String, String)]> = lanes
                    .iter()
                    .filter(|l| {
                        rel.strip_prefix(l.dir.as_str())
                            .is_some_and(|r| r.starts_with('/'))
                    })
                    .map(|l| l.marks.as_slice())
                    .collect();
                ledger::Doc::load_for(&root_text, rel, text, &marks)
            })
            .collect();
        step(&format!("Doc for every file, held ({mode})"), bytes, t, at);
        println!("{} docs held", docs.len());
        return;
    }
    let t = Instant::now();
    let sources: Vec<re::Text> = texts.iter().map(|(_, text)| re::units(text)).collect();
    at = step("source (the text as UTF-16)", bytes, t, at);
    let t = Instant::now();
    let lines: Vec<Vec<re::Text>> = sources
        .iter()
        .map(|s| s.split(|c| *c == 0x0a).map(<[u16]>::to_vec).collect())
        .collect();
    at = step("lines (each line as UTF-16)", bytes, t, at);
    let t = Instant::now();
    let roots: Vec<serde_json::Value> = texts.iter().map(|(_, text)| parse::parse(text)).collect();
    at = step("root (the JSON tree)", bytes, t, at);
    let t = Instant::now();
    let facts: Vec<prose::Facts> = roots
        .iter()
        .zip(&lines)
        .map(|(r, l)| prose::facts(r, l))
        .collect();
    at = step("facts", bytes, t, at);
    let t = Instant::now();
    let proses: Vec<Vec<re::Text>> = lines
        .iter()
        .zip(&facts)
        .map(|(l, f)| prose::prose_lines(l, f, true))
        .collect();
    at = step("prose (the prose lines as UTF-16)", bytes, t, at);
    drop((sources, lines, roots, facts, proses));
    step("all of them dropped", bytes, Instant::now(), at);
}
