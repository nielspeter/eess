//! The native half of the wide comparison (plan 0686, task 20; `conformance/record/py/wide.py`):
//! the facts of each file named on standard input, one per line, as one line of JSON each,
//! `{"file": …, "answer": …}`, read as the version named by the one argument (`3.12` to `3.15`)
//! reads it, each on a thread of 512 KiB as the facts cases read theirs. A file eess-py-native
//! declines answers `{"declined": <code>}`, one it refuses, or that cannot be read from the disk,
//! `{"not read": …}`.
//!
//!     cargo run --release --offline -p eess-py-native --example wide -- 3.15 < files.txt
#![expect(
    clippy::expect_used,
    reason = "a command line of the comparison: it stops on what it cannot read"
)]

use std::io::{BufRead, Write};

use eess_py_native::{Parse, PyVersion, facts, text};
use serde_json::{Value, json};

const STACK: usize = 512 << 10;

fn main() {
    let version = match std::env::args().nth(1).as_deref() {
        Some("3.12") => PyVersion::Py312,
        Some("3.13") => PyVersion::Py313,
        Some("3.14") => PyVersion::Py314,
        Some("3.15") => PyVersion::Py315,
        other => {
            eprintln!("usage: wide <3.12|3.13|3.14|3.15> < files (got {other:?})");
            std::process::exit(2);
        }
    };
    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    for line in std::io::stdin().lock().lines() {
        let file = line.expect("a file name on standard input");
        let answer = match std::fs::read(&file) {
            Ok(source) => read(source, version),
            Err(error) => json!({ "not read": error.to_string() }),
        };
        let row = json!({ "file": file, "answer": answer });
        writeln!(out, "{row}").expect("standard output");
    }
    out.flush().expect("standard output");
}

/// The facts of the source of these bytes on a thread of [`STACK`], or why there are none.
fn read(source: Vec<u8>, version: PyVersion) -> Value {
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            match text(&source, version).and_then(|source| Ok((source, facts(source, version)?))) {
                Ok((source, facts)) => facts.recorded(source).expect("the facts serialise"),
                Err(Parse::Declined { reason }) => json!({ "declined": reason.code() }),
                Err(answer) => json!({ "not read": format!("{answer:?}") }),
            }
        })
        .expect("a thread")
        .join()
        .expect("the thread ends")
}
