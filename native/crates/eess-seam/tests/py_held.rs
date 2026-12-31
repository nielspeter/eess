//! Plan 0686, task 56: one handle per project, shared by its rules, reads the project once, and reads
//! it again once a file of it changed (plan 0795, bug 0796). Counted by the engine's own count of
//! projects read, so this target runs alone in its process: no other test reads a project meanwhile.
#![expect(
    clippy::unwrap_used,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]
use std::path::{Path, PathBuf};

use eess_seam::Engine;
use serde_json::{Value, json};

/// A project of two modules in a folder of its own.
fn project() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("eess-py-held-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (file, text) in [("app/a.py", "import os\n"), ("app/b.py", "import app.a\n")] {
        std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
        std::fs::write(dir.join(file), text).unwrap();
    }
    dir
}

/// Waits until what the test wrote is settled (`eess_kernel::stamp::RACY`): what the host stamped less than two seconds after
/// a change is never kept, and a read of the project is kept by its stamps alone.
fn settle() {
    std::thread::sleep(eess_kernel::stamp::RACY + std::time::Duration::from_millis(200));
}

/// A rule over `dir`: its modules, then `steps`, with `roots`.
fn rule(dir: &Path, steps: Value, roots: &[&str]) -> String {
    let mut chain = vec![
        json!({ "name": "modules", "args": [{ "chain": [{ "name": "project", "args": [{}] }] }] }),
    ];
    chain.extend(steps.as_array().cloned().unwrap_or_default());
    json!({
        "version": "eess-plan/1", "dialect": "eess-py", "op": "rule", "cwd": dir.to_string_lossy(),
        "plan": { "chain": chain },
        "environment": {
            "version_info": [3, 12, 0], "sys_path": [], "builtin_module_names": [],
            "frozen_module_names": [], "frozen_package_names": [], "stdlib_module_names": ["os"],
            "extension_suffixes": [], "meta_path_finders": [], "pth_import_lines": [],
            "builtin_names": [], "named_stdlib_modules": {},
        },
        "roots": roots.iter().map(|path| json!({ "path": path, "reason": "the test's" })).collect::<Vec<_>>(),
    })
    .to_string()
}

/// What the engine answered (its stdout's JSON line).
fn said(answer: &str) -> Value {
    let answer: Value = serde_json::from_str(answer).unwrap();
    serde_json::from_str(answer["stdout"].as_str().unwrap()).unwrap()
}

#[test]
fn a_handle_reads_a_project_once_for_its_rules_and_again_once_cleared() {
    let dir = project();
    settle();
    let stdlib =
        json!({ "name": "notImport", "args": [{ "chain": [{ "name": "stdlib", "args": [] }] }] });
    let cycles = json!({ "name": "beFreeOfCycles", "args": [] });
    let one = rule(
        &dir,
        json!([{ "name": "should", "args": [] }, stdlib]),
        &["."],
    );
    let two = rule(
        &dir,
        json!([{ "name": "should", "args": [] }, cycles]),
        &["."],
    );
    let other_roots = rule(
        &dir,
        json!([{ "name": "should", "args": [] }, cycles]),
        &[".", "app"],
    );
    let read = eess_py_native::project::loads;
    let engine = Engine::new();
    let before = read();
    let first = said(&engine.judge(&one));
    let second = said(&engine.judge(&two));
    let again = said(&engine.judge(&one));
    assert_eq!(
        read() - before,
        1,
        "two rules of one project on one handle read it once"
    );
    assert_eq!(first["findings"].as_array().unwrap().len(), 1, "{first}");
    assert_eq!(again, first, "a project kept answers as one read");
    assert_eq!(second["examined"], 2, "{second}");
    // Read with other roots, the project is another; on another handle, read again.
    said(&engine.judge(&other_roots));
    assert_eq!(read() - before, 2);
    said(&Engine::new().judge(&one));
    assert_eq!(read() - before, 3);
    // A file changed since is read as it is now, on the same handle (bug 0796): no `clear()` needed.
    std::fs::write(dir.join("app/a.py"), "import json\nimport os\n").unwrap();
    settle();
    let changed = said(&engine.judge(&one));
    assert_eq!(
        read() - before,
        4,
        "a file changed since the read is read again"
    );
    assert_eq!(changed["findings"][0]["line"], 2, "{changed}");
    assert_eq!(said(&engine.judge(&one)), changed, "and kept again");
    assert_eq!(read() - before, 4);
    // Cleared, the handle forgets it.
    engine.clear().unwrap();
    assert_eq!(said(&engine.judge(&one)), changed);
    assert_eq!(read() - before, 5);
    // A rule on a fresh engine of its own (`eess_seam::judge`) keeps nothing.
    said(&eess_seam::judge(&one));
    said(&eess_seam::judge(&one));
    assert_eq!(read() - before, 7);
    let _ = std::fs::remove_dir_all(&dir);
}
