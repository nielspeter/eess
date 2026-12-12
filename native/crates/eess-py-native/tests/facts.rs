//! The facts' shape (plan 0686, task 11): `fixtures/facts/sample.py`, a source that reaches every
//! kind of fact and every branch of the reader, gives the JSON the eess-py spike's CPython recorder
//! wrote for it (`facts.json`; the eess-rust lab's `proto/eess-py-spike/oracle/record_facts.py`,
//! CPython 3.14.4, run on 2026-12-12). Task 12 brings that recorder into eess and compares every
//! committed file this way.

use std::fs;
use std::path::Path;

use eess_py_native::facts::to_json;
use eess_py_native::{PyVersion, facts};
use serde_json::Value;

#[test]
fn the_sample_gives_the_facts_cpython_gave_it() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/facts");
    let source = fs::read_to_string(folder.join("sample.py")).unwrap();
    let recorded: Value =
        serde_json::from_str(&fs::read_to_string(folder.join("sample.json")).unwrap()).unwrap();
    let native = to_json("sample.py", &facts(&source, PyVersion::Py314).unwrap());
    // The five lists, fact for fact, as the spike compared them. The recorder also notes the file's
    // encoding (`encoding`), which eess-py reads in task 8.
    assert_eq!(native["file"], recorded["file"]);
    for key in ["imports", "defs", "calls", "all", "comments"] {
        let (Value::Array(want), Value::Array(got)) = (&recorded[key], &native[key]) else {
            panic!("{key}: not a list on both sides");
        };
        assert!(!want.is_empty(), "{key}: the sample reaches none");
        for (at, (want, got)) in want.iter().zip(got).enumerate() {
            assert_eq!(got, want, "{key}[{at}]");
        }
        assert_eq!(got.len(), want.len(), "{key}: how many");
    }
}
