//! The seam's own `judge` on each request on standard input, one request a line, one answer a
//! line: how the wide comparison's resolution (plan 0686, task 28;
//! `conformance/record/py/wide_resolve.py`) asks eess-py, through the door a host uses.
//!
//!     cargo run --profile quick --offline -p eess-seam --no-default-features --features py \
//!         --example judge < requests.jsonl
use std::io::{BufRead, Write};

fn main() -> std::io::Result<()> {
    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    for line in std::io::stdin().lock().lines() {
        writeln!(out, "{}", eess_seam::judge(&line?))?;
    }
    out.flush()
}
