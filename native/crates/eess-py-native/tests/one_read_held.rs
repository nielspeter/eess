//! A handle never holds two reads of one project at once (bug 1085). A read made less than two seconds after
//! a file of the project changed is not trusted and is made again for the next rule, which is the kernel's rule
//! and stays; the read that is not handed out again is let go before the next is made, so the run right after a
//! change holds what a run at rest holds. Counted where a read is made and where it ends
//! ([`eess_py_native::disk::most_held_at_once`]), for the whole process, so this file holds one test and nothing
//! else runs beside it.

#[expect(
    dead_code,
    reason = "shared with the other runners; this one reads no inputs folder"
)]
mod common;

use common::{Kind, STACK, json_file};
use eess_py_native::judge;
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

#[test]
fn a_run_right_after_a_change_never_holds_two_reads_of_the_project() {
    let doc = json_file(&RULES.set("imports").join("cases.json"));
    let environment = doc["answers"]["3.12"]["environment"].clone();
    let dir = std::env::temp_dir().join(format!("eess-py-one-read-held-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("pkg")).unwrap();
    std::fs::write(dir.join("pkg/__init__.py"), "").unwrap();
    std::fs::write(dir.join("pkg/a.py"), "import json\nfrom pkg import b\n").unwrap();
    std::fs::write(dir.join("pkg/b.py"), "import json\n").unwrap();
    let cwd = dir.canonicalize().unwrap().to_string_lossy().into_owned();
    // The files are written just now: no read of them is settled, so each rule reads the project again.
    let (answers, reads) = std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            let mut held = judge::Held::default();
            let answers: Vec<Value> = ["json", "pkg.b", "sqlite3"]
                .iter()
                .map(|module| {
                    let asked = request(module, &environment);
                    let asked = asked.as_object().unwrap();
                    judge::rule_request_held(asked, false, &cwd, &mut held)
                        .unwrap()
                        .said
                })
                .collect();
            (answers, held.reads())
        })
        .unwrap()
        .join()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let found: Vec<usize> = answers
        .iter()
        .map(|a| a["findings"].as_array().map_or(0, Vec::len))
        .collect();
    assert_eq!(found, [2, 1, 0], "the findings of the three rules");
    // This count rests on the clock: the three rules must each begin within two seconds of the files being written. On a
    // machine stalled for longer than that between the writes and a rule, the read is settled and kept, and fewer reads
    // are made: a red here is then the clock's, not the fix's, which is the next assertion.
    assert_eq!(
        reads, 3,
        "a read of files changed less than two seconds before is made again for each rule"
    );
    assert_eq!(
        eess_py_native::disk::most_held_at_once(),
        1,
        "the read that is not handed out again is let go before the next is made"
    );
}
