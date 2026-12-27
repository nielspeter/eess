//! What the case runners share: a recorded set's folder and file, its inputs pinned to the bytes
//! they were recorded on, the CPython versions, and the check that a set is whole. A kind of case
//! is a folder under `conformance/cases` (`py-parse`, `py-facts`) with its recorder under
//! `conformance/record/py`.
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test helpers: they stop the test on what they cannot read"
)]

use std::fs;
use std::path::{Path, PathBuf};

use eess_py_native::PyVersion;
use serde_json::Value;
use sha2::{Digest, Sha256};

/// The stack each case runs on: below the 2 MiB of the seam pool's threads and of a test's, and
/// above the 291 KiB the worst input took in the release profile (spike 0687), so the guard's
/// budget, chains included (bug 0688), is pinned with room for this lighter-optimised build.
pub const STACK: usize = 512 << 10;

/// A kind of recorded case: its folder under `conformance/cases`, and its recorder.
pub struct Kind {
    pub folder: &'static str,
    pub recorder: &'static str,
}

impl Kind {
    /// The folder of the set `name`, or of the kind itself for `""`.
    pub fn set(&self, name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../conformance/cases")
            .join(self.folder)
            .join(name)
    }

    /// The sets recorded for this kind, by name, sorted.
    pub fn recorded_sets(&self) -> Vec<String> {
        let mut sets: Vec<String> = fs::read_dir(self.set(""))
            .unwrap()
            .map(|entry| entry.unwrap())
            .filter(|entry| entry.path().is_dir())
            .map(|entry| entry.file_name().into_string().unwrap())
            .collect();
        sets.sort();
        sets
    }

    /// The bytes of the input of `case` in the set `dir`, checked against those it was recorded on;
    /// or the source the case itself holds, beside its answers.
    pub fn input(&self, dir: &Path, case: &Value) -> Vec<u8> {
        if let Some(source) = case["source"].as_str() {
            return source.into();
        }
        let file = case["file"].as_str().unwrap();
        let bytes = fs::read(dir.join("inputs").join(file)).unwrap();
        let sha256: String = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(
            (bytes.len(), sha256.as_str()),
            (
                usize::try_from(case["bytes"].as_u64().unwrap()).unwrap(),
                case["sha256"].as_str().unwrap()
            ),
            "{file}: not the input its answers were recorded on: record it again ({})",
            self.recorder
        );
        bytes
    }

    /// The set's inputs and its cases name the same files, each once, and there is at least one (a
    /// set whose cases hold their sources has no inputs beside them);
    /// every case is answered on exactly the CPythons the set was recorded on (`pythons`), which are
    /// the ones eess-py claims. So a case dropped, an input left unrecorded, or a set emptied fails
    /// the replay rather than shrink it.
    pub fn check_the_set_is_whole(&self, name: &str, dir: &Path, doc: &Value) {
        let set = format!("{}/{name}", self.folder);
        let cases = doc["cases"].as_array().unwrap();
        let held = cases.iter().filter(|case| case["source"].is_string());
        let mut inputs: Vec<String> = held
            .map(|case| case["file"].as_str().unwrap().to_owned())
            .collect();
        if inputs.is_empty() {
            inputs = files_under(&dir.join("inputs"), "");
        }
        inputs.sort();
        let mut files: Vec<String> = cases
            .iter()
            .map(|case| case["file"].as_str().unwrap().to_owned())
            .collect();
        files.sort();
        let mut once = files.clone();
        once.dedup();
        assert_eq!(files, once, "{set}: a file has more than one case");
        assert!(!files.is_empty(), "{set}: the set has no cases");
        assert_eq!(
            inputs, files,
            "{set}: the inputs and the cases name different files: record the set again ({})",
            self.recorder
        );
        let mut pythons: Vec<&str> = doc["pythons"]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        pythons.sort_unstable();
        assert_eq!(
            pythons,
            PyVersion::ALL.map(PyVersion::name),
            "{set}: not recorded on each CPython eess-py claims"
        );
        for case in cases {
            let mut answered: Vec<&str> = case["answers"]
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect();
            answered.sort_unstable();
            assert_eq!(
                answered, pythons,
                "{}: not answered on each CPython the set was recorded on",
                case["file"]
            );
        }
    }
}

/// Every file under `folder`, by its path from it with `/` between its parts, after `prefix`.
fn files_under(folder: &Path, prefix: &str) -> Vec<String> {
    let mut files = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let entry = entry.unwrap();
        let name = format!("{prefix}{}", entry.file_name().into_string().unwrap());
        if entry.path().is_dir() {
            files.extend(files_under(&entry.path(), &format!("{name}/")));
        } else {
            files.push(name);
        }
    }
    files
}

pub fn json_file(path: &Path) -> Value {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The line and the 1-based column, in characters, of an error's `offset` in the source's `text`, a
/// byte-order mark no part of it, and each of Python's line breaks one.
pub fn place(text: &str, offset: u32) -> (usize, usize) {
    let before = text[..usize::try_from(offset).unwrap()]
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    (
        before.matches('\n').count() + 1,
        before[line_start..].chars().count() + 1,
    )
}

pub fn version(name: &str) -> PyVersion {
    PyVersion::ALL
        .into_iter()
        .find(|v| v.name() == name)
        .unwrap_or_else(|| panic!("recorded on CPython {name}, which eess-py does not claim"))
}
