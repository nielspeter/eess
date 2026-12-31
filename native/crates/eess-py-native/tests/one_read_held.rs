//! A run right after a change reads the project once for all its rules, and a handle never holds two reads of one project at
//! once (bug 1085). What a file held is compared where its stamp is too young to say that it is as it was (the kernel's
//! `door`; plan 1102), so the read made just after the change is kept while every file is what it read; and a read that is not
//! is let go before the next is made. Counted where a read is made, where a text is parsed and where a read ends
//! ([`eess_py_native::disk::most_held_at_once`]), for the whole process, so this file holds one test and nothing else runs
//! beside it.
#![expect(
    clippy::unwrap_used,
    reason = "a case runner: it stops on what it cannot read"
)]

#[expect(
    dead_code,
    reason = "shared with the other runners; this one reads no inputs folder"
)]
mod common;

use std::path::{Path, PathBuf};

use common::{Kind, STACK, json_file};
use eess_py_native::judge::{Held, rule_request_held};
use serde_json::{Value, json};

const RULES: Kind = Kind {
    folder: "py-rules",
    recorder: "rules.py",
};

fn request(module: &str, environment: &Value) -> Value {
    json!({
        "plan": { "chain": [
            { "name": "modules", "args": [{ "chain": [{ "name": "project", "args": [{ "root": "." }] }] }] },
            { "name": "should", "args": [] },
            { "name": "notImport", "args": [{ "chain": [{ "name": "modulesNamed", "args": [module] }] }] },
        ] },
        "environment": environment,
        "roots": [{ "path": ".", "reason": "the test's" }],
    })
}

/// A project of its own for the test, of `files` in the package `pkg`, written now.
fn project(name: &str, files: &[(String, String)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("eess-py-one-read-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("pkg")).unwrap();
    for (file, text) in files {
        std::fs::write(dir.join("pkg").join(file), text).unwrap();
    }
    dir.canonicalize().unwrap()
}

/// How many findings each rule has, that no module of the project at `dir` imports one of `modules`, with how many reads of the
/// project the handle has made and how many texts were parsed for them.
fn judged(
    dir: &Path,
    held: &mut Held,
    modules: &[&str],
    environment: &Value,
) -> (Vec<usize>, u64, u64) {
    let parsed = eess_py_native::parses();
    let mut found = Vec::new();
    for module in modules {
        let asked = request(module, environment);
        let cwd = dir.to_string_lossy();
        let answer = rule_request_held(asked.as_object().unwrap(), false, &cwd, held).unwrap();
        assert_eq!(answer.said["judged"], true, "{}", answer.said);
        found.push(answer.said["findings"].as_array().map_or(0, Vec::len));
    }
    (found, held.reads(), eess_py_native::parses() - parsed)
}

fn a_run_right_after_a_change(environment: &Value) {
    let file = |name: &str, text: &str| (name.to_string(), text.to_string());
    let small = project(
        "small",
        &[
            file("__init__.py", ""),
            file("a.py", "import json\nfrom pkg import b\n"),
            file("b.py", "import json\n"),
        ],
    );
    let mut held = Held::default();
    let three = judged(
        &small,
        &mut held,
        &["json", "pkg.b", "sqlite3"],
        environment,
    );
    assert_eq!(
        three,
        (vec![2, 1, 0], 1, 3),
        "three rules right after the files were written: one read, and each text parsed once"
    );
    // Changed again at once: the read that was kept is not what the disk holds, so the next rule makes another.
    std::fs::write(small.join("pkg/b.py"), "import sqlite3\n").unwrap();
    let changed = judged(&small, &mut held, &["json", "sqlite3"], environment);
    assert_eq!(changed, (vec![1, 1], 2, 3), "read again, once");
    drop(held);
    std::fs::remove_dir_all(&small).unwrap();

    // The project that spike 1074 counted, five rules over 31 files: five reads and 155 parses before.
    let mut files = vec![file("__init__.py", "")];
    files.extend((0..30).map(|n| {
        let text = format!("import json\nfrom pkg import m{}\n", (n + 1) % 30);
        (format!("m{n}.py"), text)
    }));
    let larger = project("larger", &files);
    let modules = ["json", "pkg.m1", "sqlite3", "pkg.m2", "os"];
    let five = judged(&larger, &mut Held::default(), &modules, environment);
    assert_eq!(five, (vec![30, 1, 0, 1, 0], 1, 31), "five rules, one read");
    std::fs::remove_dir_all(&larger).unwrap();
}

#[test]
fn a_run_right_after_a_change_reads_the_project_once_and_never_holds_two_reads() {
    let doc = json_file(&RULES.set("imports").join("cases.json"));
    let environment = doc["answers"]["3.12"]["environment"].clone();
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || a_run_right_after_a_change(&environment))
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(
        eess_py_native::disk::most_held_at_once(),
        1,
        "the read that is not handed out again is let go before the next is made"
    );
}
