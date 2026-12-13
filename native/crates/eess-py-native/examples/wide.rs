//! The native half of the wide comparison (plan 0686, task 20; `conformance/record/py/wide.py`):
//! the facts of each file named on standard input, one per line, as one line of JSON each,
//! `{"file": …, "answer": …}`, read as the version named by the one argument (`3.12` to `3.15`)
//! reads it, each on a thread of 512 KiB as the facts cases read theirs. A file that is not UTF-8
//! answers `{"not utf-8": …}` (encodings are task 8's), one eess-py-native declines answers
//! `{"not read": …}`.
//!
//!     cargo run --release --offline -p eess-py-native --example wide -- 3.15 < files.txt
#![expect(
    clippy::expect_used,
    reason = "a command line of the comparison: it stops on what it cannot read"
)]

use std::io::{BufRead, Write};

use eess_py_native::{PyVersion, facts};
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
        let answer = match std::fs::read(&file).map(String::from_utf8) {
            Ok(Ok(source)) => read(source, version),
            Ok(Err(error)) => json!({ "not utf-8": error.to_string() }),
            Err(error) => json!({ "not read": error.to_string() }),
        };
        let row = json!({ "file": file, "answer": answer });
        writeln!(out, "{row}").expect("standard output");
    }
    out.flush().expect("standard output");
}

/// The facts of `source` on a thread of [`STACK`], or why there are none.
fn read(source: String, version: PyVersion) -> Value {
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || match facts(&source, version) {
            Ok(facts) => serde_json::to_value(facts).expect("the facts serialise"),
            Err(answer) => json!({ "not read": format!("{answer:?}") }),
        })
        .expect("a thread")
        .join()
        .expect("the thread ends")
}
