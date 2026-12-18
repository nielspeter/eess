//! The seam's own `judge` on each request on standard input, one request a line, one answer a
//! line: how the wide comparison's resolution (plan 0686, task 28;
//! `conformance/record/py/wide_resolve.py`) asks eess-py, through the door a host uses.
//!
//!     cargo run --profile quick --offline -p eess-seam --no-default-features --features py \
//!         --example judge [-- --kept] < requests.jsonl
//!
//! Each request is judged on a fresh handle; with `--kept`, on one handle per working directory, kept
//! for the whole input, as `eess check` and pytest judge a project's rules on one handle: the random
//! comparison asks its requests again so, and each answer must be the fresh handle's (plan 0795).
use std::collections::HashMap;
use std::io::{BufRead, Write};

fn main() -> std::io::Result<()> {
    let kept = std::env::args().skip(1).any(|arg| arg == "--kept");
    let mut handles: HashMap<String, eess_seam::Engine> = HashMap::new();
    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        let answer = if kept {
            let cwd = serde_json::from_str::<serde_json::Value>(&line)
                .ok()
                .and_then(|request| request["cwd"].as_str().map(str::to_owned))
                .unwrap_or_default();
            handles.entry(cwd).or_default().judge(&line)
        } else {
            eess_seam::judge(&line)
        };
        writeln!(out, "{answer}")?;
    }
    out.flush()
}
