//! eess-py at the seam (plan 0686, tasks 22 and 23): each answer a file can have and each refusal of
//! a request, the recorded resolution cases judged through `judge`, and the stack a request is
//! judged on, whatever the caller's.
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

use crate::support::{request, scratch};

/// The conformance folder, beside the crates.
fn conformance() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance")
        .canonicalize()
        .unwrap()
}

/// An environment as eess-py's host reads it, naming Python 3.`minor`.
pub fn environment(minor: u64) -> Value {
    json!({
        "version_info": [3, minor, 0, "final", 0],
        "sys_path": [],
        "builtin_module_names": ["sys"],
        "frozen_module_names": [],
        "frozen_package_names": [],
        "stdlib_module_names": ["sys", "importlib"],
        "extension_suffixes": [".so"],
        "meta_path_finders": [],
        "pth_import_lines": [],
        "builtin_names": ["print"],
        "named_stdlib_modules": { "sys": ["argv"], "winreg": null }
    })
}

/// The whole answer `judge` gives.
fn judged(request: &Value) -> Value {
    serde_json::from_str(&eess_seam::judge(&request.to_string())).unwrap()
}

/// The judged answer's line: red, naming the answer, where the request was not judged.
fn said(request: &Value) -> Value {
    let answer = judged(request);
    let stdout = answer["stdout"]
        .as_str()
        .unwrap_or_else(|| panic!("not judged: {answer}"));
    serde_json::from_str(stdout).unwrap()
}

/// Each file's answer, by its name.
fn by_file(answer: &Value) -> serde_json::Map<String, Value> {
    answer["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| (row["file"].as_str().unwrap().to_owned(), row.clone()))
        .collect()
}

fn facts(dir: &Path, minor: u64, files: &[&str]) -> Value {
    request(
        "eess-py",
        "facts",
        Some(dir),
        json!({ "environment": environment(minor), "files": files }),
    )
}

/// Each answer a file can have: its facts, CPython's syntax error with its offset, a decline by its
/// code (not UTF-8, nested too deeply, not read), each read as the Python the environment names.
#[test]
fn each_answer_a_file_can_have_is_given_by_name() {
    let dir = scratch("py-files");
    // A bracket never closed: a syntax error, its offset a byte offset in the source (here where the
    // bracket opens). Whether the message is CPython's is the parse cases' to say (`tests/parse_cases.rs`).
    std::fs::write(dir.join("open.py"), "x = (1,\n").unwrap();
    // A module's annotation: compiled where it is written on Python 3.12 (the name looked up as a
    // name), from 3.14 on inside its `__annotate__` function (looked up as a global).
    std::fs::write(dir.join("annotated.py"), "x: Foo = 1\n").unwrap();
    std::fs::write(dir.join("latin.py"), b"x = '\xe9'\n").unwrap();
    std::fs::copy(
        conformance().join("cases/py-parse/nesting/inputs/worst-stack.py"),
        dir.join("deep.py"),
    )
    .unwrap();
    let files = [
        "open.py",
        "annotated.py",
        "latin.py",
        "deep.py",
        "missing.py",
    ];
    let on_312 = by_file(&said(&facts(&dir, 12, &files)));
    let syntax = &on_312["open.py"]["syntax"];
    assert!(
        syntax["message"].as_str().is_some_and(|m| !m.is_empty()),
        "{syntax}"
    );
    assert_eq!(syntax["offset"], 4, "{syntax}");
    assert_eq!(on_312["latin.py"]["declined"], "not-utf-8");
    assert_eq!(on_312["deep.py"]["declined"], "nested-too-deeply");
    assert_eq!(on_312["missing.py"]["declined"], "not-read");
    // The Python the environment names is the one read.
    let on_314 = by_file(&said(&facts(&dir, 14, &["annotated.py"])));
    let lookup = |answer: &serde_json::Map<String, Value>| {
        answer["annotated.py"]["facts"]["references"][0]["lookup"].clone()
    };
    assert_eq!(lookup(&on_312), "name", "{}", on_312["annotated.py"]);
    assert_eq!(lookup(&on_314), "global", "{}", on_314["annotated.py"]);
}

/// A rule over a `project()` that cannot be read is refused by what is wrong with it, and never judged over another.
#[test]
fn a_rule_over_no_project_eess_py_can_read_is_refused_naming_what_is_wrong() {
    let dir = scratch("py-no-project");
    let project = |args: Value| json!({ "chain": [{ "name": "project", "args": args }] });
    let cases = [
        (
            json!({ "chain": [{ "name": "other", "args": [] }] }),
            "not one project() call",
        ),
        (project(json!([])), "takes one options object"),
        (project(json!([{}, {}])), "takes one options object"),
        (project(json!(["x"])), "not an options object"),
        (project(json!([{ "root": 1 }])), "project({ root }) is 1"),
        (
            project(json!([{ "root": "nowhere" }])),
            "project({ root: 'nowhere' }) is no folder in",
        ),
        (project(json!([{ "ignore": "x" }])), "not a list of texts"),
        (project(json!([{ "ignore": [1] }])), "holds 1, not a text"),
    ];
    for (subject, named) in cases {
        let plan = json!({ "chain": [
            { "name": "modules", "args": [subject] },
            { "name": "should", "args": [] },
            { "name": "notImport", "args": [{ "chain": [{ "name": "stdlib", "args": [] }] }] },
        ] });
        let body = json!({ "plan": plan, "environment": environment(12), "roots": [] });
        let said = said(&request("eess-py", "rule", Some(&dir), body));
        assert_eq!(said["judged"], false, "{said}");
        assert!(said["reason"].as_str().unwrap().contains(named), "{said}");
    }
}

/// A request missing what it needs is refused, naming what; a Python eess-py does not read is
/// judged, and refused by name.
#[test]
fn a_request_missing_what_it_needs_is_refused_naming_it() {
    let dir = scratch("py-refused");
    let without = |key: &str| {
        let mut environment = environment(12);
        environment.as_object_mut().unwrap().remove(key);
        environment
    };
    let version_info = |info: Value| {
        let mut environment = environment(12);
        environment["version_info"] = info;
        environment
    };
    let named_stdlib_modules = |modules: Value| {
        let mut environment = environment(12);
        environment["named_stdlib_modules"] = modules;
        environment
    };
    let compiled_classes = |modules: Value| {
        let mut environment = environment(12);
        environment["compiled_classes"] = modules;
        environment
    };
    let rule = |environment: Value| json!({ "plan": { "chain": [] }, "environment": environment, "roots": [] });
    let extend = json!({ "chain": [{ "name": "classes" }, { "name": "extend", "args": ["a.B"] }] });
    let cases = [
        (json!({ "files": [] }), "facts", "`environment`"),
        (
            json!({ "environment": environment(12), "files": [] }),
            "resolve",
            "`roots`",
        ),
        (
            json!({ "environment": without("version_info"), "files": [] }),
            "facts",
            "`version_info`",
        ),
        (
            json!({ "environment": without("sys_path"), "files": [] }),
            "facts",
            "sys_path",
        ),
        (
            json!({ "environment": version_info(json!([])), "files": [] }),
            "facts",
            "two numbers",
        ),
        (
            json!({ "environment": version_info(json!(["3", "12"])), "files": [] }),
            "facts",
            "two numbers",
        ),
        // What says whether a name that a rule asks for is there: left out, a misspelt one would pass.
        (rule(without("builtin_names")), "rule", "no `builtin_names`"),
        (
            rule(without("named_stdlib_modules")),
            "rule",
            "no `named_stdlib_modules`",
        ),
        (
            rule(named_stdlib_modules(json!(["os"]))),
            "rule",
            "`named_stdlib_modules` that is not an object",
        ),
        (
            rule(named_stdlib_modules(json!({ "os": 0 }))),
            "rule",
            "`named_stdlib_modules.os` that is not a list of texts",
        ),
        // What says what a class of Python's extends: left out, a class would be under none.
        (
            json!({ "plan": extend, "environment": environment(12), "roots": [] }),
            "rule",
            "no `compiled_classes`",
        ),
        (
            rule(compiled_classes(json!(["builtins"]))),
            "rule",
            "`compiled_classes` that is not an object of modules",
        ),
        (
            rule(compiled_classes(json!({ "_io": null }))),
            "rule",
            "`compiled_classes._io` that is neither an object of classes nor why the module cannot be imported",
        ),
        (
            rule(compiled_classes(json!({ "_io": { "FileIO": 0 } }))),
            "rule",
            "`compiled_classes._io.FileIO` that is not a list of texts",
        ),
        (
            rule(compiled_classes(json!({ "_io": { "FileIO": [] } }))),
            "rule",
            "`compiled_classes._io.FileIO` that names no class",
        ),
        (
            json!({ "plan": { "chain": [] }, "environment": environment(12), "roots": [1] }),
            "rule",
            "a root that is not `{\"path\", \"reason\"}`",
        ),
    ];
    for (body, op, named) in cases {
        let answer = judged(&request("eess-py", op, Some(&dir), body.clone()));
        assert_eq!(answer["declined"], "operation-not-read", "{body}: {answer}");
        assert!(
            answer["detail"]
                .as_str()
                .unwrap_or_default()
                .contains(named),
            "{body}: {answer} does not name {named}"
        );
    }
    let mut old = environment(11);
    old["version_info"] = json!([3, 11, 9]);
    let refused = said(&request(
        "eess-py",
        "facts",
        Some(&dir),
        json!({ "environment": old, "files": [] }),
    ));
    assert_eq!(refused["judged"], true, "{refused}");
    assert!(
        refused["refused"].as_str().unwrap().contains("Python 3.11"),
        "{refused}"
    );
}

/// `value` with each path made relative to `tree`, as the recorder writes them.
fn relative(value: Value, tree: &Path) -> Value {
    match value {
        Value::String(text) => Value::String(
            Path::new(&text)
                .strip_prefix(tree)
                .map_or(text.clone(), |path| path.to_string_lossy().into_owned()),
        ),
        Value::Array(items) => Value::Array(items.into_iter().map(|v| relative(v, tree)).collect()),
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(key, v)| (key, relative(v, tree)))
                .collect(),
        ),
        other => other,
    }
}

/// The resolution fixture's recorded cases (`cases/py-resolve`), each Python's environment as the
/// recorder read it, answer through `judge` as importlib's finders did, every field of every import;
/// and an import by a computed name is listed.
#[test]
fn the_recorded_resolution_cases_answer_through_judge() {
    let set = conformance().join("cases/py-resolve");
    let doc: Value =
        serde_json::from_str(&std::fs::read_to_string(set.join("cases.json")).unwrap()).unwrap();
    let tree = set.join("fixture/tree").canonicalize().unwrap();
    let files = doc["files"].clone();
    let mut compared = 0;
    for (name, recorded) in doc["answers"].as_object().unwrap() {
        let minor: u64 = name.strip_prefix("3.").unwrap().parse().unwrap();
        let mut environment = recorded["environment"].clone();
        environment["version_info"] = json!([3, minor, 0]);
        environment["sys_path"] = json!(["site", "site2", "root_a/vendored"]);
        environment["meta_path_finders"] = json!([]);
        environment["pth_import_lines"] = json!([]);
        let answer = said(&request(
            "eess-py",
            "resolve",
            Some(&tree),
            json!({
                "environment": environment,
                "roots": [{ "path": "root_a", "reason": "recorded" }, { "path": "root_b", "reason": "recorded" }],
                "files": files,
            }),
        ));
        let answered = by_file(&answer);
        for file in files.as_array().unwrap() {
            let file = file.as_str().unwrap();
            let got: Vec<Value> = answered[file]["imports"]
                .as_array()
                .unwrap_or_else(|| panic!("{file} · {name}: {}", answered[file]))
                .iter()
                .map(|import| {
                    let mut row = json!({
                        "line": import["line"],
                        "level": import["level"],
                        "import": import["import"],
                        "name": import["name"],
                    });
                    let resolved = relative(import["resolved"].clone(), &tree);
                    for (key, value) in resolved.as_object().unwrap() {
                        row[key] = value.clone();
                    }
                    row
                })
                .collect();
            let want: Vec<Value> = recorded["imports"][file]
                .as_array()
                .unwrap()
                .iter()
                .map(|row| {
                    let mut row = row.clone();
                    row.as_object_mut().unwrap().remove("executing");
                    row
                })
                .collect();
            assert_eq!(got, want, "{file} · {name}");
            compared += want.len();
        }
    }
    assert!(compared > 200, "{compared} imports compared");
    let dir = scratch("py-dynamic");
    std::fs::write(
        dir.join("m.py"),
        "import importlib\nimportlib.import_module('x')\n",
    )
    .unwrap();
    // A project's own `importlib`: the name a relative import binds is qualified by the module it
    // resolves to, so this call imports by a computed name too.
    std::fs::create_dir(dir.join("importlib")).unwrap();
    std::fs::write(
        dir.join("importlib/__init__.py"),
        "from . import import_module\nimport_module('y')\n",
    )
    .unwrap();
    let answer = said(&request(
        "eess-py",
        "resolve",
        Some(&dir),
        json!({
            "environment": environment(12),
            "roots": [{ "path": ".", "reason": "here" }],
            "files": ["m.py", "importlib/__init__.py"],
        }),
    ));
    let answered = by_file(&answer);
    let m = &answered["m.py"];
    assert_eq!(m["module"], "m", "{m}");
    assert_eq!(m["package"], false, "{m}");
    assert_eq!(
        m["dynamic"],
        json!([{ "line": 2, "col": 0, "callee": "importlib.import_module" }]),
        "{m}"
    );
    let own = &answered["importlib/__init__.py"];
    assert_eq!(own["module"], "importlib", "{own}");
    assert_eq!(own["package"], true, "{own}");
    assert_eq!(
        own["dynamic"],
        json!([{ "line": 2, "col": 0, "callee": "import_module" }]),
        "{own}"
    );
}

/// Set in the child run of the stack test.
const SMALL_STACK: &str = "EESS_SEAM_PY_SMALL_STACK";
/// What the child prints when its request was judged.
const JUDGED: &str = "eess-py judged the deepest input on a 64 KiB caller";

/// A request is judged on a stack of its own (spike 0687), whatever thread calls and whatever
/// `RUST_MIN_STACK` says: this test binary is run again with `RUST_MIN_STACK` at 64 KiB, and there
/// the deepest input the depth guard was measured on is judged from a thread that size. Without
/// eess-py's own thread, or with that thread's size left to `RUST_MIN_STACK`, the child overflows
/// its stack and aborts. In the child, this test is that judging.
#[test]
fn a_request_is_judged_on_its_own_stack_whatever_the_callers() {
    let dir = scratch("py-stack");
    if std::env::var_os(SMALL_STACK).is_some() {
        std::fs::copy(
            conformance().join("cases/py-parse/nesting/inputs/worst-stack.py"),
            dir.join("deep.py"),
        )
        .unwrap();
        // No size given: the thread takes `RUST_MIN_STACK`'s.
        let answer = std::thread::spawn(move || said(&facts(&dir, 14, &["deep.py"])))
            .join()
            .unwrap();
        assert_eq!(
            answer["files"][0]["declined"], "nested-too-deeply",
            "{answer}"
        );
        println!("{JUDGED}");
        return;
    }
    let child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "py::a_request_is_judged_on_its_own_stack_whatever_the_callers",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(SMALL_STACK, "1")
        .env("RUST_MIN_STACK", (64 << 10).to_string())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&child.stdout);
    assert!(
        child.status.success() && stdout.contains(JUDGED),
        "{}\n{stdout}\n{}",
        child.status,
        String::from_utf8_lossy(&child.stderr)
    );
}

/// A project in `dir`: each `(path, text)` written, folders made as they are named.
fn project_files(dir: &Path, files: &[(&str, &[u8])]) {
    for (path, text) in files {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
}

/// `{"op": "rule"}` over `dir` (spike 0695): `subject(project(options))` and `steps`, with the
/// environment and the roots beside the plan.
fn rule_request(dir: &Path, subject: &str, options: Value, steps: Value, minor: u64) -> Value {
    let mut chain = vec![
        json!({ "name": subject, "args": [{ "chain": [{ "name": "project", "args": [options] }] }] }),
    ];
    chain.extend(steps.as_array().cloned().unwrap_or_default());
    request(
        "eess-py",
        "rule",
        Some(dir),
        json!({
            "plan": { "chain": chain },
            "environment": environment(minor),
            "roots": [{ "path": ".", "reason": "the project folder" }],
        }),
    )
}

fn step(name: &str, args: Value) -> Value {
    json!({ "name": name, "args": args })
}

/// A rule reaches the engine as the family's `op: "rule"` (spike 0695): its modules selected from
/// the project's walk, which keeps a package whatever its name and leaves out, and lists, a venv, a
/// hidden folder and `node_modules`; a rule with no condition asserts nothing, which is the kernel's
/// finding, beside what it examined.
#[test]
fn a_rule_is_read_off_its_plan_and_its_modules_selected_from_the_walk() {
    let dir = scratch("py-rule");
    project_files(
        &dir,
        &[
            ("app/__init__.py", b""),
            ("app/a.py", b"import os\n"),
            ("build/__init__.py", b""),
            ("build/wheel.py", b"X = 1\n"),
            ("tools/t.py", b""),
            ("env/pyvenv.cfg", b"home = /usr\n"),
            ("env/lib/site.py", b""),
            (".tox/x.py", b""),
            ("node_modules/n.py", b""),
            ("README.md", b"# a project\n"),
        ],
    );
    let said = said(&rule_request(
        &dir,
        "modules",
        json!({}),
        json!([step("should", json!([]))]),
        12,
    ));
    assert_eq!(said["judged"], true, "{said}");
    assert_eq!(said["examined"], 5, "{said}");
    let findings = said["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{said}");
    assert!(
        findings[0]["message"]
            .as_str()
            .unwrap()
            .contains("asserts nothing"),
        "{said}"
    );
    let left: Vec<(String, String, Value)> = said["leftOut"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            (
                l["path"].as_str().unwrap().to_owned(),
                l["reason"].as_str().unwrap().to_owned(),
                l["files"].clone(),
            )
        })
        .collect();
    assert_eq!(left.len(), 3, "{said}");
    assert!(
        left.iter()
            .any(|(p, r, n)| p == "env" && r.contains("pyvenv.cfg") && *n == 1),
        "{said}"
    );
    assert!(
        left.iter()
            .any(|(p, r, _)| p == ".tox" && r.contains("hidden")),
        "{said}"
    );
    // Its reason says what it is, not that it holds no source: it holds one `.py` file here.
    assert!(
        left.iter().any(|(p, r, n)| p == "node_modules"
            && r == "node_modules, which is not the project's source"
            && *n == 1),
        "{said}"
    );
    let app = said_rule(
        &dir,
        json!([
            step("resideIn", json!(["app/**"])),
            step("should", json!([]))
        ]),
    );
    assert_eq!(app["examined"], 2, "{app}");
    let not_app = said_rule(
        &dir,
        json!([
            step("doNotResideIn", json!(["app/**"])),
            step("should", json!([]))
        ]),
    );
    assert_eq!(not_app["examined"], 3, "{not_app}");
}

fn said_rule(dir: &Path, steps: Value) -> Value {
    said(&rule_request(dir, "modules", json!({}), steps, 12))
}

/// A filter after `.should()` narrows what the conditions run over, so the rule asserts nothing:
/// the kernel's advice says the filter is misplaced. A walk that keeps no Python file is the
/// kernel's zero-loaded finding (`sourceEmpty`), whatever the rule declares.
#[test]
fn a_misplaced_filter_and_an_empty_project_are_the_kernels_findings() {
    let dir = scratch("py-rule-shape");
    project_files(&dir, &[("app/a.py", b""), ("docs/x.md", b"")]);
    let misplaced = said_rule(
        &dir,
        json!([
            step("should", json!([])),
            step("resideIn", json!(["app/**"]))
        ]),
    );
    let suggestion = misplaced["findings"][0]["suggestion"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(
        suggestion.contains("\"reside in 'app/**'\" is a predicate, which filters"),
        "{misplaced}"
    );
    // Not the advice for a rule that reached `.should()` and simply has no condition.
    assert!(!suggestion.contains("no condition follows"), "{misplaced}");
    let empty = said(&rule_request(
        &dir,
        "modules",
        json!({ "root": "docs" }),
        json!([step("should", json!([])), step("expectEmpty", json!([]))]),
        12,
    ));
    assert_eq!(empty["sourceEmpty"], true, "{empty}");
    assert_eq!(empty["examined"], 0, "{empty}");
    assert_eq!(empty["findings"].as_array().unwrap().len(), 1, "{empty}");
}

/// A rule with a condition, through the seam (plan 0686, task 33): each finding the host's object,
/// with the rule's id and reason, on the line its definition starts on.
#[test]
fn a_functions_type_hints_are_judged_through_the_seam() {
    let dir = scratch("py-rule-hints");
    project_files(
        &dir,
        &[(
            "app/a.py",
            b"import functools\n\n\n@functools.cache\ndef f(x): ...\n\n\ndef g() -> None: ...\n",
        )],
    );
    let said = said(&rule_request(
        &dir,
        "functions",
        json!({}),
        json!([
            step("should", json!([])),
            step("haveTypeHints", json!([])),
            step(
                "rule",
                json!([{ "id": "py/hints", "because": "a reader needs them" }])
            )
        ]),
        12,
    ));
    assert_eq!(said["examined"], 2, "{said}");
    let findings = said["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{said}");
    assert_eq!(
        json!([
            findings[0]["element"],
            findings[0]["file"],
            findings[0]["line"],
            findings[0]["ruleId"],
            findings[0]["because"],
        ]),
        json!([
            "f",
            dir.join("app/a.py").to_string_lossy(),
            4,
            "py/hints",
            "a reader needs them"
        ]),
        "{said}"
    );
}

/// A dead selector's diagnosis is the kernel's finding and is carried in the answer (spike 0695,
/// point 9); an ignore glob that matches nothing reds a rule that examined something.
#[test]
fn a_dead_glob_is_a_finding_carried_with_its_diagnosis() {
    let dir = scratch("py-rule-dead-glob");
    project_files(&dir, &[("app/a.py", b"def f() -> None: ...\n")]);
    let hinted = |options: Value, glob: &str| {
        said(&rule_request(
            &dir,
            "functions",
            options,
            json!([
                step("resideIn", json!([glob])),
                step("should", json!([])),
                step("haveTypeHints", json!([]))
            ]),
            12,
        ))
    };
    let dead = hinted(json!({}), "app");
    // The request names no host, so a step is said by the plan's own name (task 43).
    let why = "resideIn('app') matches no file: it names a folder, and a glob matches files: write 'app/**'";
    assert_eq!(dead["deadGlob"], why, "{dead}");
    assert_eq!(
        dead["findings"][0]["message"],
        format!("this rule examined zero units — {why}"),
        "{dead}"
    );
    let ignored = hinted(json!({ "ignore": ["gen/**"] }), "app/**");
    assert_eq!(ignored["examined"], 1, "{ignored}");
    assert!(ignored.get("deadGlob").is_none(), "{ignored}");
    let found = &ignored["findings"][0];
    assert!(
        found["message"].as_str().unwrap().contains(
            "project({ ignore }) glob 'gen/**' matches no file, so it leaves nothing out"
        ),
        "{ignored}"
    );
    assert_eq!(found["bypassFilters"], true, "{ignored}");
}

/// What a rule cannot be judged on is refused by name, never judged in part (ADR-025 clause 5): a
/// subject there is none of, a step or an option on a subject that does not read it, a function the caller
/// wrote, a selection that holds a file with no facts, which `.select()` has no finding to say, a script
/// folder the roots do not hold, and a Python eess-py does not read.
#[test]
fn what_a_rule_cannot_be_judged_on_is_refused_by_name() {
    let dir = scratch("py-rule-refused");
    project_files(
        &dir,
        &[("app/a.py", b""), ("app/latin.py", b"x = '\xe9'\n")],
    );
    let refused = |request: Value| {
        let said = said(&request);
        assert_eq!(said["judged"], false, "{said}");
        said["reason"].as_str().unwrap_or_default().to_owned()
    };
    let should = json!([step("should", json!([]))]);
    let option = step("haveTypeHints", json!([{ "ignoreStarArgs": true }]));
    let of_functions = json!([step("should", json!([])), option]);
    assert!(
        refused(rule_request(&dir, "variables", json!({}), of_functions, 12))
            .contains("option `ignoreStarArgs` reads on functions(), not on variables()")
    );
    assert!(
        refused(rule_request(
            &dir,
            "packages",
            json!({}),
            should.clone(),
            12
        ))
        .contains("no subject of eess-py's")
    );
    assert!(
        refused(rule_request(
            &dir,
            "modules",
            json!({}),
            json!([step("areAsync", json!([]))]),
            12
        ))
        .contains("not on modules()")
    );
    assert!(
        refused(rule_request(
            &dir,
            "modules",
            json!({}),
            json!([step("satisfy", json!([{ "host": 0 }]))]),
            12
        ))
        .contains("satisfy() reads on functions(), calls(), not on modules()")
    );
    assert!(
        refused(rule_request(
            &dir,
            "modules",
            json!({ "scriptDirs": ["scripts"] }),
            should.clone(),
            12
        ))
        .contains("scriptDirs")
    );
    let mut select = rule_request(&dir, "modules", json!({}), should.clone(), 12);
    select["select"] = json!(true);
    let select = refused(select);
    assert!(
        select.starts_with("select() cannot answer: a predicate cannot judge a subject")
            && select.contains("`app/latin.py` cannot be read: its bytes are not UTF-8"),
        "{select}"
    );
    let mut old = rule_request(&dir, "modules", json!({}), should, 12);
    old["environment"]["version_info"] = json!([3, 11, 9]);
    assert!(refused(old).contains("Python 3.11"));
}

/// What a rule cannot judge is a finding nothing suppresses, with the others (ADR-021): a file with no
/// facts and a folder that cannot be read, each a subject counted in `undecided`, and an import that
/// resolves to nothing, on its own line. Run as root, a folder of mode 000 can be read, so the test
/// fails rather than pass unseen.
#[cfg(unix)]
#[test]
fn what_a_rule_cannot_judge_is_a_cause_beside_its_findings() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("py-rule-causes");
    project_files(
        &dir,
        &[
            ("app/a.py", b"import os\nimport gone\n"),
            ("app/broken.py", b"x = 1\ndef f(:\n"),
            ("locked/b.py", b""),
        ],
    );
    let locked = dir.join("locked");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    let readable_anyway = std::fs::read_dir(&locked).is_ok();
    let stdlib = json!([{ "chain": [step("stdlib", json!([]))] }]);
    let over = |glob: &str| {
        let steps = json!([
            step("resideIn", json!([glob])),
            step("should", json!([])),
            step("notImport", stdlib.clone())
        ]);
        let mut request = rule_request(&dir, "modules", json!({}), steps, 12);
        request["environment"]["stdlib_module_names"] = json!(["os"]);
        said(&request)
    };
    let (all, app) = (over("**"), over("app/**"));
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(
        !readable_anyway,
        "a folder of mode 000 can be read here (run as root?): this test cannot see the cause"
    );
    let found = |answer: &Value| -> Vec<(String, Value, bool)> {
        answer["findings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| {
                (
                    f["file"].as_str().unwrap().to_owned(),
                    f["line"].clone(),
                    f["bypassFilters"] == true,
                )
            })
            .collect()
    };
    // Each file by its absolute path, as the family names it (bug 0788).
    let at = |path: &str| dir.join(path).to_string_lossy().into_owned();
    let in_app = [
        (at("app/a.py"), json!(1), false),
        (at("app/broken.py"), json!(2), true),
        (at("app/a.py"), json!(2), true),
    ];
    assert_eq!(found(&app), in_app, "{app}");
    assert_eq!(
        (&app["examined"], &app["undecided"]),
        (&json!(1), &json!(1))
    );
    assert_eq!(all["undecided"], 2, "{all}");
    assert!(
        found(&all).contains(&(at("locked"), json!(0), true)),
        "{all}"
    );
    // Where the rule does not depend on it, the folder is disclosed and nothing more.
    assert!(
        app["leftOut"][0]["reason"]
            .as_str()
            .unwrap()
            .starts_with("a folder that cannot be read"),
        "{app}"
    );
}

/// `.select()` hands back each element the filters hold of, by what a finding names it by.
#[test]
fn a_selection_is_handed_back_by_name_file_and_line() {
    let dir = scratch("py-rule-select");
    project_files(
        &dir,
        &[(
            "app/a.py",
            b"import functools\n\n\n@functools.cache\ndef f(x): ...\n\n\nasync def g(): ...\n",
        )],
    );
    let mut request = rule_request(
        &dir,
        "functions",
        json!({}),
        json!([step("haveDecorator", json!(["functools.cache"]))]),
        12,
    );
    request["select"] = json!(true);
    assert_eq!(
        said(&request),
        json!({
            "judged": true,
            "elements": [{ "element": "f", "file": dir.join("app/a.py").to_string_lossy(), "line": 4 }],
            "sourceEmpty": false
        })
    );
}

/// `describe` reads the rule off its plan, loading nothing.
#[test]
fn a_rule_is_described_off_its_plan() {
    let dir = scratch("py-rule-describe");
    let mut request = rule_request(
        &dir,
        "modules",
        json!({}),
        json!([
            step("resideIn", json!(["app/**"])),
            step("rule", json!([{ "id": "app/no-db" }])),
            step("because", json!(["one home"]))
        ]),
        12,
    );
    request["describe"] = json!(true);
    let said = said(&request);
    assert_eq!(
        said["described"]["rule"], "modules that reside in 'app/**'",
        "{said}"
    );
    assert_eq!(said["described"]["id"], "app/no-db", "{said}");
    assert_eq!(said["described"]["because"], "one home", "{said}");
}

/// What a green rests on (plan 0686, task 97): a rule judged as the caller declared its tests run, which the
/// project's configuration contradicts, says so beside its terminal (`notes`, in the kernel's words), and the
/// `eess` command's run says it once beside its summary however many rules carry it (task 57); a declaration
/// nothing contradicts says nothing.
#[test]
fn a_declaration_the_configuration_contradicts_is_said_beside_a_green() {
    let dir = scratch("py-declared");
    project_files(&dir, &[("app/a.py", b"import sys\n"), ("lib/b.py", b"")]);
    let mut asked = rule_request(
        &dir,
        "modules",
        json!({}),
        json!([
            step("should", json!([])),
            step(
                "notImport",
                json!([{ "chain": [{ "name": "files", "args": ["lib/**"] }] }])
            )
        ]),
        12,
    );
    asked["terminal"] = json!("check");
    let note = "judged as the caller declared its tests run (runs=\"members\"), which the project's configuration contradicts: the root's testpaths";
    let mut contradicted = asked.clone();
    contradicted["declared"] = json!({ "runs": "members", "contradicts": "the root's testpaths" });
    let mut declared = asked.clone();
    declared["declared"] = json!({ "runs": "together" });
    let green = said(&contradicted);
    assert!(green["threw"].is_null(), "{green}");
    let noted = &green["notes"];
    assert_eq!(noted[0], json!({ "text": note, "warns": true }), "{green}");
    let of = |answer: &Value| answer["notes"].as_array().unwrap().clone();
    assert!(
        of(&said(&declared))
            .iter()
            .all(|note| note["warns"] == false),
        "{declared}"
    );
    // The command's run: what each rule's verdict rests on, said once beside the summary line.
    let mut violations = contradicted.clone();
    violations["terminal"] = json!("violations");
    let judged = said(&violations);
    assert_eq!(&judged["notes"], noted, "each terminal says the same");
    let builder = json!({ "receipt": judged["result"] });
    let twice = [of(&judged), of(&judged)].concat();
    let run = |format: &str| {
        let ended = request(
            "eess",
            "run",
            Some(&dir),
            json!({ "run": "eess", "format": format, "started": 0, "notes": twice,
                    "ruleFiles": [{ "file": "rules.py", "builders": [builder, builder, builder] }] }),
        );
        said(&ended)
    };
    let terminal = run("terminal");
    let json_run = run("json");
    let github = run("github");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(terminal["count"], 0, "{terminal}");
    let writes: Vec<&str> = terminal["writes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w[1].as_str().unwrap())
        .collect();
    assert!(
        writes
            .iter()
            .any(|w| w.contains("✓ eess — 3 rules across 1 file · 0 failing")),
        "{writes:?}"
    );
    assert_eq!(
        writes.iter().filter(|w| w.contains(note)).count(),
        1,
        "{writes:?}"
    );
    // In JSON, the document's `notes`; on GitHub, an annotation of the one that warns, and lines of the log.
    let document = json_run["writes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w[0] == "stdout")
        .and_then(|w| w[1].as_str())
        .unwrap();
    let document: Value = serde_json::from_str(document).unwrap();
    let texts: Vec<Value> = noted
        .as_array()
        .unwrap()
        .iter()
        .map(|n| json!({ "text": n["text"], "warns": n["warns"] }))
        .collect();
    assert_eq!(document["notes"].as_array().unwrap()[..3], texts[..3]);
    assert_eq!(
        texts.len(),
        5,
        "the declaration, the walk, the environment, the roots, the rule: {texts:?}"
    );
    assert_eq!(document["notes"].as_array().unwrap().len(), 5, "{json_run}");
    // How much the rules looked at is said once, and each is among the document's `rules`, which come last. Of the three
    // receipts two have a note of it, and the third is counted.
    let every =
        "every rule looked at everything (1 other rule does not say): all 2 Python files read";
    assert_eq!(document["notes"][4]["text"], every, "{json_run}");
    assert_eq!(
        document.as_object().unwrap().keys().next_back().unwrap(),
        "rules"
    );
    let looked = json!({ "rule": judged["notes"][4]["looked"]["rule"], "ruleId": null, "examined": 2, "of": 2, "unit": "modules" });
    assert_eq!(document["rules"], json!([looked, looked]), "{json_run}");
    assert!(document["summary"].is_object(), "{json_run}");
    let annotation = format!("::warning title=eess::{note}\n");
    assert!(
        github["writes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w[1] == annotation.as_str()),
        "{github}"
    );
    assert_eq!(github.to_string().matches("::").count(), 2, "{github}");
    // Both write the lines whole: the terminal beside the summary, and GitHub in the log.
    let line = format!("  {every}\n");
    for (run, stream) in [(&terminal, "stderr"), (&github, "stdout")] {
        let writes = run["writes"].as_array().unwrap();
        assert!(
            writes.contains(&json!([stream, line])),
            "{stream}: {writes:?}"
        );
    }
}

/// What a preset or a rule's `.check()` found as a rule file was loaded is in the run's report as the kernel wrote it,
/// each finding at its own place, before the one that says the file stopped there.
#[test]
fn what_a_rule_file_found_as_it_was_loaded_is_reported_at_its_own_place() {
    let dir = scratch("py-stopped");
    let found = json!([
        { "rule": "a tier is one", "ruleId": "adr/tiers", "element": "row 1", "file": "/adr/1.md", "line": 5, "message": "9 is none" },
        { "rule": "a tier is one", "element": "row 2", "file": "", "line": 0, "message": "nothing was read" },
    ]);
    let ended = request(
        "eess",
        "run",
        Some(&dir),
        json!({ "run": "eess", "format": "json", "started": 0, "host": python_host(),
                "ruleFiles": [{ "file": "rules.py", "threw": { "rule": { "message": "m", "violations": found } } }] }),
    );
    let ran = said(&ended);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(ran["count"], 3, "{ran}");
    let report = ran["writes"][0][1].as_str().unwrap();
    let report: Value = serde_json::from_str(report).unwrap();
    let places: Vec<Value> = report["violations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| json!([v["ruleId"], v["rule"], v["file"], v["line"]]))
        .collect();
    assert_eq!(
        json!(places),
        json!([
            ["adr/tiers", "a tier is one", "/adr/1.md", 5],
            [null, "a tier is one", "rules.py", 1],
            [null, "eess: rule file", "rules.py", 1],
        ])
    );
}

/// Bug 1091: `--format github` of a run in a subfolder of its repository. An annotation's `file` is named from the
/// repository's folder where the run's environment gives it (`GITHUB_WORKSPACE`), for Python's command and for
/// eess-ts's alike, whose end is the kernel's; with none given it is named from the working folder, as it was.
#[test]
fn a_github_annotation_names_its_file_from_the_workspace_for_either_command() {
    let repo = scratch("github-workspace");
    let service = repo.join("service");
    std::fs::create_dir_all(service.join("lending")).unwrap();
    let found = json!({ "rule": "settings are read in one place", "ruleId": "lending/one-desk", "element": "os.getenv",
        "file": format!("{}/lending/loans.py", service.display()), "line": 3, "message": "`os.getenv` is used here" });
    let receipt = json!({ "violations": [found], "evidence": { "examined": 1 } });
    let files = json!([{ "file": "rules.py", "builders": [{ "receipt": receipt }] }]);
    let ran = |run: &str, env: Value| -> String {
        let mut asked =
            json!({ "run": run, "format": "github", "started": 0, "ruleFiles": files, "env": env });
        if run == "eess" {
            asked["host"] = python_host();
        }
        let ran = said(&request("eess", "run", Some(&service), asked));
        assert_eq!(ran["count"], 1, "{ran}");
        let all = ran["writes"].as_array().unwrap().iter();
        all.map(|w| w[1].as_str().unwrap()).collect()
    };
    let workspace =
        json!({ "GITHUB_WORKSPACE": repo.display().to_string(), "GITHUB_ACTIONS": "true" });
    for run in ["eess", "eess-ts"] {
        let before = ran(run, json!({}));
        assert!(
            before.contains("::error file=lending/loans.py,line=3,"),
            "{run}: {before}"
        );
        let after = ran(run, workspace.clone());
        assert!(
            after.contains("::error file=service/lending/loans.py,line=3,"),
            "{run}: {after}"
        );
        // A workspace that is not the file's: as it was.
        let elsewhere = ran(run, json!({ "GITHUB_WORKSPACE": "/nowhere" }));
        assert!(
            elsewhere.contains("::error file=lending/loans.py,line=3,"),
            "{run}: {elsewhere}"
        );
    }
    let _ = std::fs::remove_dir_all(&repo);
}

/// A baseline for rules written in Python (plan 1063): `eess baseline` writes what the rules find now, through the
/// kernel's own `baseline` command, and leaves out and lists what may not be filtered (a cause, a rule that examined
/// nothing), answering 1 for it; `eess check --baseline` reads the file its `filters` name, holds back what it knows
/// and says how many, fails on a new finding with that one alone, never holds back a cause, and says of a baseline
/// whose rule was edited what a Python author runs. A finding is known by its rule, its file and its text, as often as
/// the file holds it: one more of a known text is new, in another file (alone in the report) or in the same (that
/// file's shown, with the count that grew). eess-ts's run, which names the same file and is handed no baseline,
/// filters nothing: its own is called back, and its `withBaseline` refuses a file `eess baseline` wrote, by name.
#[test]
fn a_python_run_writes_a_baseline_and_fails_only_on_what_is_new() {
    let dir = scratch("py-baseline");
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    let rule = "comments should have a reason";
    let here = dir.display().to_string();
    // Every finding says the same, as eess-py's of a comment do: only its file and its line tell two apart.
    let at = |file: &str, line: usize| {
        json!({ "rule": rule, "ruleId": "app/reasons", "element": "# type: ignore",
        "file": format!("{here}/{file}"), "line": line, "message": "`# type: ignore` gives no reason" })
    };
    let finding = |n: usize| at(&format!("app/m{n}.py"), n);
    let cause = json!({ "rule": rule, "element": "app/open.py", "file": "app/open.py", "line": 1,
        "message": "whether it has a reason is not known", "bypassFilters": true });
    let files = |found: Vec<Value>, examined: usize| {
        let receipt = json!({ "violations": found, "evidence": { "examined": examined } });
        json!([{ "file": "rules.py", "builders": [{ "receipt": receipt }] }])
    };
    let ask = |run: &str, more: Value| {
        let mut asked =
            json!({ "run": run, "format": "terminal", "started": 0, "host": python_host() });
        asked
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        said(&request("eess", "run", Some(&dir), asked))
    };
    let writes = |ran: &Value| -> String {
        let all = ran["writes"].as_array().unwrap().iter();
        all.map(|w| w[1].as_str().unwrap()).collect()
    };
    let three: Vec<Value> = (1..=3).map(finding).collect();
    let file = || -> Value {
        serde_json::from_str(&std::fs::read_to_string(dir.join("base.json")).unwrap()).unwrap()
    };

    // Written: three entries, and exit 0. With a cause beside them: the three, the cause listed, exit 1.
    let wrote = ask(
        "eess-baseline",
        json!({ "ruleFiles": files(three.clone(), 9), "output": "base.json" }),
    );
    assert_eq!(wrote["code"], 0, "{wrote}");
    assert!(
        writes(&wrote).contains("Baseline created: 3 entries accepted"),
        "{wrote}"
    );
    assert_eq!(
        (&file()["count"], &file()["hashVersion"], &file()["root"]),
        (&json!(3), &json!(5), &json!("."))
    );
    assert_eq!(file()["identity"], "file-and-count");
    let with_cause = [three.clone(), vec![cause.clone()]].concat();
    let refused = ask(
        "eess-baseline",
        json!({ "ruleFiles": files(with_cause.clone(), 9), "output": "base.json" }),
    );
    assert_eq!(refused["code"], 1, "{refused}");
    assert!(
        writes(&refused).contains("1 finding(s) could NOT be baselined"),
        "{refused}"
    );
    assert!(
        writes(&refused).contains("whether it has a reason is not known"),
        "{refused}"
    );
    assert_eq!(file()["count"], 3, "the cause is in no baseline");
    // A rule that examined nothing is no baseline's to accept: the gate's finding is listed, and the run fails.
    let empty = ask(
        "eess-baseline",
        json!({ "ruleFiles": files(Vec::new(), 0), "output": "empty.json" }),
    );
    assert_eq!(empty["code"], 1, "{empty}");
    assert!(writes(&empty).contains("could NOT be baselined"), "{empty}");
    // A rule file with no `RULES` is said as `eess`'s, in the command that writes a baseline too.
    let none = ask(
        "eess-baseline",
        json!({ "ruleFiles": [{ "file": "none.py", "builders": [] }], "output": "none.json" }),
    );
    assert!(writes(&none).contains("eess: rule file"), "{none}");
    assert_eq!(none["code"], 1, "{none}");

    // Applied: the three are held back, and the summary says so; without it, they fail the run.
    let named = json!({ "baseline": "base.json", "changed": false });
    let check = |found: Vec<Value>, examined: usize, filters: Value| {
        ask(
            "eess",
            json!({ "ruleFiles": files(found, examined), "filters": filters }),
        )
    };
    let bare = check(
        three.clone(),
        9,
        json!({ "baseline": null, "changed": false }),
    );
    assert_eq!(bare["count"], 3, "{bare}");
    assert!(!writes(&bare).contains("held back"), "{bare}");
    let held = check(three.clone(), 9, named.clone());
    assert_eq!(held["count"], 0, "{held}");
    assert!(
        writes(&held)
            .contains("✓ eess — 1 rule across 1 file · 0 failing · 3 held back by the baseline"),
        "{held}"
    );
    // A new finding fails the run, alone in its report; a moved line is the finding it was.
    let mut moved = three.clone();
    moved[0]["line"] = json!(400);
    let grown = check([moved, vec![finding(4)]].concat(), 9, named.clone());
    assert_eq!(
        (&grown["count"], &grown["written"]),
        (&json!(1), &json!(1)),
        "{grown}"
    );
    let said_grown = writes(&grown);
    assert!(
        said_grown.contains("app/m4.py:4") && !said_grown.contains("app/m1.py"),
        "{said_grown}"
    );
    assert!(
        said_grown.contains("1 violation · 3 held back by the baseline"),
        "{said_grown}"
    );
    // One more of the same text in a file that holds one: that file's two, and the count that grew; two are held back.
    let same = check(
        [three.clone(), vec![at("app/m2.py", 9)]].concat(),
        9,
        named.clone(),
    );
    let said_same = writes(&same);
    assert_eq!(same["count"], 3, "the file's two, and what grew: {same}");
    assert!(
        said_same.contains("accepted 1 of")
            && said_same.contains("in app/m2.py, and this run finds 2: 1 of them is new"),
        "{said_same}"
    );
    assert!(
        said_same.contains("app/m2.py:2") && said_same.contains("app/m2.py:9"),
        "{said_same}"
    );
    assert!(
        !said_same.contains("app/m1.py") && said_same.contains("2 held back by the baseline"),
        "{said_same}"
    );
    // One mended and one added in a file: the count the baseline holds. The limit that stays.
    let swapped = check(
        vec![finding(1), at("app/m2.py", 77), finding(3)],
        9,
        named.clone(),
    );
    assert_eq!(swapped["count"], 0, "{swapped}");
    // A cause is never held back, whatever the file says: nor is a rule that examined nothing.
    let open = check(with_cause, 9, named.clone());
    assert_eq!(open["count"], 1, "{open}");
    assert!(
        writes(&open).contains("whether it has a reason is not known"),
        "{open}"
    );
    assert_eq!(check(Vec::new(), 0, named.clone())["count"], 1);
    // The rule edited: every finding is new, and the baseline says why, and what a Python author runs.
    let edited: Vec<Value> = three
        .iter()
        .cloned()
        .map(|mut v| {
            v["rule"] = json!("comments should give a reason");
            v
        })
        .collect();
    let stale = check(edited, 9, named.clone());
    assert_eq!(stale["count"], 4, "{stale}");
    let said_stale = writes(&stale);
    assert!(
        said_stale.contains("no longer matches 1 rule whose description changed"),
        "{said_stale}"
    );
    assert!(
        said_stale.contains("`eess baseline <your-rule-files> --output "),
        "{said_stale}"
    );
    assert!(!said_stale.contains("npx"), "{said_stale}");
    assert!(
        said_stale.contains("0 held back by the baseline"),
        "{said_stale}"
    );
    // A baseline another command wrote (eess-ts's knows a finding by its rule and text alone) is said, and not read.
    let mut theirs = file();
    theirs.as_object_mut().unwrap().remove("identity");
    std::fs::write(dir.join("theirs.json"), theirs.to_string()).unwrap();
    let other = check(
        three.clone(),
        9,
        json!({ "baseline": "theirs.json", "changed": false }),
    );
    assert_eq!(other["count"], 4, "{other}");
    let said_other = writes(&other);
    assert!(
        said_other.contains("was not written by `eess baseline`")
            && said_other.contains("0 held back by the baseline"),
        "{said_other}"
    );
    // And eess-ts refuses the one `eess baseline` wrote, before a rule runs, naming what to write.
    let with_baseline = |path: &str| {
        let call = json!({ "function": "withBaseline", "args": [path, {}] });
        said(&request("eess-ts", "call", Some(&dir), call))
    };
    let refused = with_baseline("base.json");
    let message = refused["threw"]["message"].as_str().unwrap_or_default();
    assert!(
        message.contains("was not written by eess-ts")
            && message.contains("\"identity\": \"file-and-count\"")
            && message.contains("`npx eess-ts baseline <your-rule-files> --output "),
        "{refused}"
    );
    let own = with_baseline("theirs.json");
    assert_eq!(
        own["value"]["known"].as_array().map(Vec::len),
        Some(3),
        "its own file is read as it was: {own}"
    );
    // A file that is not there is an empty baseline, as the family reads it: everything is new.
    let missing = check(
        three.clone(),
        9,
        json!({ "baseline": "nowhere.json", "changed": false }),
    );
    assert_eq!(missing["count"], 3, "{missing}");
    // One that is no JSON ends the run, by name: no verdict is made of it.
    std::fs::write(dir.join("broken.json"), "{").unwrap();
    let asked = json!({ "run": "eess", "format": "terminal", "started": 0, "host": python_host(),
        "ruleFiles": files(three.clone(), 9), "filters": { "baseline": "broken.json", "changed": false } });
    let broken = judged(&request("eess", "run", Some(&dir), asked));
    assert!(
        broken["stdout"].is_null() && broken.to_string().contains("baseline-not-read"),
        "{broken}"
    );
    // A baseline whose root does not hold a finding's file is refused by name, and nothing is written (bug 1087): a
    // folder no repository and no project's file is above, and the baseline in a folder beside the file's.
    let bare = scratch("py-baseline-bare");
    std::fs::create_dir_all(bare.join("tools")).unwrap();
    let outside = json!({ "rule": rule, "element": "# type: ignore", "line": 1,
        "file": format!("{}/app/m.py", bare.display()), "message": "`# type: ignore` gives no reason" });
    let asked = json!({ "run": "eess-baseline", "format": "terminal", "started": 0, "host": python_host(),
        "ruleFiles": files(vec![outside], 9), "output": "tools/base.json" });
    let refused = judged(&request("eess", "run", Some(&bare), asked));
    assert!(
        refused["stdout"].is_null()
            && refused.to_string().contains(
                "baseline-root-holds-not-every-file: a baseline knows a finding by its file"
            ),
        "{refused}"
    );
    assert!(!bare.join("tools/base.json").exists(), "nothing is written");
    let _ = std::fs::remove_dir_all(&bare);
    // eess-ts's command names the file and hands its own baseline, called back: named alone, nothing is filtered here.
    let ts = said(&request(
        "eess",
        "run",
        Some(&dir),
        json!({ "run": "eess-ts", "format": "terminal", "started": 0,
        "ruleFiles": files(three, 9), "filters": named }),
    ));
    assert_eq!(ts["count"], 3, "{ts}");
    assert!(!writes(&ts).contains("held back"), "{ts}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A rule file that throws, one with no rules and one that printed findings while it loaded give the same findings in
/// eess-ts's `check` and in `eess check` (plan 0686, task 101: the kernel's `rule_file`), each filed under its command
/// and said in the words of the host that wrote the file: TypeScript's name an `export default`, Python's a `RULES`.
#[test]
fn a_rule_files_findings_are_the_same_in_each_host_and_said_in_its_words() {
    let dir = scratch("py-rule-files");
    let found = json!([
        { "rule": "a tier is one", "ruleId": "adr/tiers", "element": "row 1", "file": "/adr/1.md", "line": 5, "message": "9 is none" },
    ]);
    let run = |tool: &str, host: Option<Value>| -> Vec<Value> {
        let mut asked = json!({ "run": tool, "format": "json", "started": 0, "filters": { "baseline": null, "changed": true },
            "ruleFiles": [
                { "file": "threw.rules", "threw": { "error": "it raised" } },
                { "file": "none.rules", "builders": [] },
                { "file": "printed.rules", "leaked": true, "threw": { "rule": { "message": "m", "violations": found } } },
                { "file": "judging.rules", "builders": [{ "threw": { "config": { "subject": "db/one", "message": "no", "cause": null } } }] },
            ] });
        if let Some(host) = host {
            asked["host"] = host;
        }
        let ran = said(&request("eess", "run", Some(&dir), asked));
        assert_eq!(ran["count"], 6, "{ran}");
        let report: Value = serde_json::from_str(ran["writes"][0][1].as_str().unwrap()).unwrap();
        report["violations"].as_array().unwrap().clone()
    };
    let (ts, py) = (run("eess-ts", None), run("eess", Some(python_host())));
    // The same findings: each of the same kind, about the same thing, at the same place.
    let kinds = |found: &[Value], tool: &str| -> Vec<Value> {
        let kind = |v: &Value| v["rule"].as_str().unwrap().replacen(tool, "<tool>", 1);
        let each = found.iter();
        each.map(|v| json!([kind(v), v["element"], v["file"], v["line"]]))
            .collect()
    };
    assert_eq!(kinds(&ts, "eess-ts"), kinds(&py, "eess"));
    assert_eq!(
        json!(kinds(&py, "eess")),
        json!([
            ["<tool>: rule file", "threw.rules", "threw.rules", 1],
            ["<tool>: rule file", "none.rules", "none.rules", 1],
            ["a tier is one", "row 1", "/adr/1.md", 5],
            ["<tool>: rule file", "printed.rules", "printed.rules", 1],
            ["<tool>: reporting", "printed.rules", "printed.rules", 1],
            ["<tool>: rule file", "db/one", "judging.rules", 1],
        ])
    );
    // Two requests no host sends, pinned: a Python rule error thrown while one builder is judged, not while the file
    // loads, is its findings alone, with none that the file stopped; and `eess` asked with no `host` is said in the
    // words of a request that names none, TypeScript's, as every request is.
    let asked = |host: Option<Value>, files: Value| -> Vec<Value> {
        let mut asked =
            json!({ "run": "eess", "format": "json", "started": 0, "ruleFiles": files });
        if let Some(host) = host {
            asked["host"] = host;
        }
        let ran = said(&request("eess", "run", Some(&dir), asked));
        let report: Value = serde_json::from_str(ran["writes"][0][1].as_str().unwrap()).unwrap();
        report["violations"].as_array().unwrap().clone()
    };
    let judging = asked(
        Some(python_host()),
        json!([{ "file": "one.rules", "builders": [{ "threw": { "rule": { "message": "m", "violations": found } } }] }]),
    );
    assert_eq!(judging.len(), 1, "{judging:?}");
    assert_eq!(judging[0]["rule"], "a tier is one");
    // The line of the rule file a host says its throw is about is where the finding opens it.
    let raised = asked(
        Some(python_host()),
        json!([{ "file": "raised.rules", "threw": { "error": "it raised", "line": 6 } }]),
    );
    assert_eq!(raised[0]["line"], 6, "{raised:?}");
    let hostless = asked(None, json!([{ "file": "none.rules", "builders": [] }]));
    assert_eq!(hostless[0]["rule"], "eess: rule file");
    assert!(
        hostless[0]["suggestion"]
            .as_str()
            .unwrap()
            .contains("export default"),
        "{hostless:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
    // Each in its host's words: what to do names what that host's author writes.
    let fixes = |found: &[Value]| -> Vec<String> {
        let each = found.iter();
        each.map(|v| format!("{} {}", v["message"], v["suggestion"]))
            .collect()
    };
    let (ts, py) = (fixes(&ts), fixes(&py));
    for (at, in_ts, in_py) in [
        (
            0,
            "If it names a builder method",
            "it is a fault of the rule file, not a finding",
        ),
        (
            1,
            "export default [...recommended(p)]",
            "`RULES = [rule1, rule2]`",
        ),
        (
            3,
            "stopped evaluating at the finding above",
            "stopped at what is found above",
        ),
        (
            4,
            "`eess-ts init` scaffolds both forms",
            "Hold this file's rules in `RULES = [rule1, rule2]`",
        ),
        (
            5,
            "db/one is misconfigured in this rule file",
            "db/one is refused in this rule file",
        ),
    ] {
        assert!(
            ts[at].contains(in_ts) && !ts[at].contains(in_py),
            "{}",
            ts[at]
        );
        assert!(
            py[at].contains(in_py) && !py[at].contains(in_ts),
            "{}",
            py[at]
        );
    }
}

/// The words the Python host sends with each request: its generated spelling table (`eess_py/_steps.py`), read as
/// it is, so what is tested is what the package sends.
fn python_host() -> Value {
    let steps = conformance().join("../../packages/py/src/eess_py/_steps.py");
    let steps = std::fs::read_to_string(steps).unwrap();
    let (_, table) = steps.split_once("SPELLING: dict[str, str] = {\n").unwrap();
    let table = table.trim_end().trim_end_matches('}').trim_end();
    let table = table.trim_end_matches(',');
    let spelling: Value = serde_json::from_str(&format!("{{{table}}}")).unwrap();
    assert_eq!(spelling["doNotResideIn"], "do_not_reside_in");
    json!({ "language": "python", "spelling": spelling })
}

/// What a host's author reads is in their language (plan 0686, task 43): every finding, refusal and report eess-py
/// answers a Python host over the recorded rule cases, through each terminal, names no step by its TypeScript
/// spelling (`expectMissing(`, `resideIn(`) and offers no remedy only TypeScript has (`.asSeverity(`, a
/// `// eess-exclude` comment, a preset's `overrides`); and names many as Python writes them.
#[test]
fn what_eess_py_says_names_no_typescript_spelling() {
    let cases = conformance().join("cases/py-rules");
    let camel = |text: &str| -> Option<String> {
        // A camelCase word, called or not: `.expectMissing(`, and `exceptHandlers` in a rule's sentence.
        text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .find(|word| {
                word.starts_with(|c: char| c.is_ascii_lowercase())
                    && word.contains(|c: char| c.is_ascii_uppercase())
            })
            .map(str::to_owned)
    };
    let typescript = [
        ".asSeverity(",
        "// eess-exclude",
        "overrides:",
        "export default",
        "crossProject(",
        "report: 'builders'",
    ];
    let mut sets: Vec<PathBuf> = std::fs::read_dir(&cases)
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    sets.sort();
    let host = python_host();
    let (mut asked, mut found, mut spelt) = (0, Vec::new(), BTreeSet::new());
    for set in sets {
        let rules: Value =
            serde_json::from_str(&std::fs::read_to_string(set.join("rules.json")).unwrap())
                .unwrap();
        let doc: Value =
            serde_json::from_str(&std::fs::read_to_string(set.join("cases.json")).unwrap())
                .unwrap();
        let fixture = set.join("fixture").canonicalize().unwrap();
        for case in rules["rules"].as_array().unwrap() {
            if case["pending"].is_string() || case["select"] == true {
                continue;
            }
            let mut environment = doc["answers"]["3.12"]["environment"].clone();
            for (key, value) in case["environment"].as_object().into_iter().flatten() {
                environment[key] = value.clone();
            }
            let roots: Vec<Value> = case["roots"]
                .as_array()
                .cloned()
                .unwrap_or_else(|| vec![json!(".")])
                .into_iter()
                .map(|path| json!({ "path": path, "reason": "the case's" }))
                .collect();
            for terminal in [None, Some("check"), Some("violations")] {
                let mut r = request(
                    "eess-py",
                    "rule",
                    Some(&fixture),
                    json!({ "plan": case["plan"], "environment": environment, "roots": roots, "host": host }),
                );
                if let Some(terminal) = terminal {
                    r["terminal"] = json!(terminal);
                }
                asked += 1;
                let answer = judged(&r);
                let said: Value = answer["stdout"]
                    .as_str()
                    .map_or(Value::Null, |out| serde_json::from_str(out).unwrap());
                let (prose, fixes) = what_it_says(&said);
                let words = format!("{prose} {}", fixes.join(" "));
                for step in [
                    ".expect_missing(\"",
                    "do_not_reside_in(\"",
                    "modules_named(\"",
                    "not_call(\"",
                    ".expect_empty()",
                    ".expect_non_empty()",
                    "project(ignore=…)",
                    "be_free_of_cycles(ignoring=\"deferred-imports\")",
                ] {
                    spelt.extend(words.contains(step).then_some(step));
                }
                let own = prose.lines().chain(fixes.iter().map(String::as_str));
                let bad = own
                    .map(|said| unquoted(said, '"'))
                    .find_map(|own| camel(&own));
                let bad = bad.or_else(|| {
                    typescript
                        .iter()
                        .find(|t| words.contains(*t))
                        .map(|t| (*t).to_owned())
                });
                if let Some(bad) = bad {
                    found.push(format!(
                        "{} · {} ({terminal:?}): {bad}",
                        set.file_name().unwrap().to_string_lossy(),
                        case["name"]
                    ));
                }
            }
        }
    }
    eprintln!(
        "eess-py's words: {asked} answers read, {} with a TypeScript spelling",
        found.len()
    );
    assert!(asked > 3000, "too few answers read: {asked}");
    assert_eq!(
        spelt.len(),
        8,
        "not every step is met as Python writes it: {spelt:?}"
    );
    assert!(
        found.is_empty(),
        "{} answers name a TypeScript spelling:\n{}",
        found.len(),
        found
            .iter()
            .take(40)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

/// What an answer says to its reader: each finding's rule and message, a refusal's reason, and the report written, less what
/// quotes the project's own code (an element, a code frame, a span in backticks) and the rule's own texts; and each
/// suggestion whole, for what one puts between backticks is what to write.
fn what_it_says(said: &Value) -> (String, Vec<String>) {
    let mut findings: Vec<&Value> = Vec::new();
    for list in [
        &said["findings"],
        &said["result"]["violations"],
        &said["threw"]["violations"],
    ] {
        findings.extend(list.as_array().into_iter().flatten());
    }
    let mut text: Vec<String> = Vec::new();
    text.extend(
        findings
            .iter()
            .filter_map(|f| f["message"].as_str())
            .map(str::to_owned),
    );
    let rules = findings.iter().filter_map(|f| f["rule"].as_str());
    let rules: BTreeSet<&str> = rules.collect();
    text.extend(rules.iter().map(|rule| unquoted(rule, '\'')));
    let fixes = findings.iter().filter_map(|f| f["suggestion"].as_str());
    let fixes: Vec<String> = fixes.map(str::to_owned).collect();
    text.extend(said["reason"].as_str().map(str::to_owned));
    for write in said["writes"].as_array().into_iter().flatten() {
        // A report's place line (`file:line — element`) quotes the code.
        let mut written: String = write[1]
            .as_str()
            .unwrap_or_default()
            .lines()
            .filter(|line| !line.contains(" — ") || !line.contains(".py:"))
            // A code frame's: its number, and the line.
            .filter(|line| {
                let numbered = line.trim_start_matches(['>', ' ']);
                !numbered.starts_with(|c: char| c.is_ascii_digit()) || !numbered.contains(" | ")
            })
            .collect::<Vec<_>>()
            .join("\n");
        for finding in &findings {
            if let Some(element) = finding["element"].as_str().filter(|e| !e.is_empty()) {
                written = written.replace(element, "");
            }
        }
        for rule in &rules {
            written = written.replace(rule, "");
        }
        text.push(written);
    }
    let joined = text.join("\n");
    // A span in backticks quotes the code.
    (unquoted(&joined, '`'), fixes)
}

/// `said` less what stands between two of `quote`: the code, or a text the rule or the project gives.
fn unquoted(said: &str, quote: char) -> String {
    said.split(quote).step_by(2).collect::<Vec<_>>().join(" ")
}

/// A rule that holds functions of its author's (plan 0686, task 58), whole and by its description: the request, each call the engine makes, each
/// answer and the line are the schema's, and what the functions say is what the rule finds. With no host to ask, it is refused by name.
#[test]
fn an_authors_function_is_called_back_as_the_schema_says() {
    let path = conformance().join("eess-plan-1.schema.json");
    let schema = crate::support::schema::Schema::read(&path);
    let dir = scratch("py-author");
    let source = b"def one(flag: bool = True, /, *rest, k): ...\n\n\ndef _two() -> int: ...\n\n\none(True, *[], k=1, **{})\n";
    project_files(&dir, &[("app/a.py", source)]);
    let steps = json!([
        step(
            "satisfy",
            json!([{ "host": 0, "as": "predicate", "description": "are public" }])
        ),
        step("should", json!([])),
        step(
            "satisfy",
            json!([{ "host": 1, "as": "condition", "description": "be short", "each": "is long", "source": null }])
        ),
    ]);
    let request = rule_request(&dir, "functions", json!({}), steps, 12);
    let check = |def: &str, value: &Value| {
        let wrong = schema.check(def, value).err();
        assert_eq!(wrong, None, "{def}: {value}");
    };
    check("request", &request);
    let engine = eess_seam::Engine::new();
    let with = |request: &Value, answers: &[Value]| -> Value {
        let mut answers = answers.iter();
        let said = engine.judge_with(&request.to_string(), &mut |call: String| {
            check("eess-py-host-call", &serde_json::from_str(&call).unwrap());
            let answer = answers.next().unwrap();
            check("eess-py-host-answer", answer);
            Ok(answer.to_string())
        });
        assert_eq!(answers.next(), None, "every answer was asked for");
        let said: Value = serde_json::from_str(&said).unwrap();
        check("answer", &said);
        let line = serde_json::from_str(said["stdout"].as_str().unwrap()).unwrap();
        check("eess-dialect-rule-said", &line);
        line
    };
    let cause = json!([{ "file": "/x/a.py", "line": 3, "element": "one", "message": "no idea" }]);
    let keeps_one = json!({ "values": [true, false] });
    let messages = |said: &Value| -> Vec<Value> {
        let findings = said["findings"].as_array().unwrap();
        findings.iter().map(|f| f["message"].clone()).collect()
    };
    let no = with(&request, &[keeps_one.clone(), json!({ "values": [false] })]);
    assert_eq!(
        (messages(&no), &no["examined"]),
        (vec![json!("is long")], &json!(1))
    );
    let unknown = with(&request, &[keeps_one.clone(), json!({ "values": [cause] })]);
    assert_eq!(messages(&unknown), [json!("no idea")]);
    let threw = with(&request, &[keeps_one, json!({ "threw": "KeyError: 'x'" })]);
    assert_eq!(threw, json!({ "judged": false, "threw": "KeyError: 'x'" }));
    // Of a call, whose record is another (plan 1069): an argument of each kind.
    let of_a_call = json!([
        step("should", json!([])),
        step(
            "satisfy",
            json!([{ "host": 0, "as": "condition", "description": "be short", "each": "is long", "source": null }])
        ),
    ]);
    let of_a_call = rule_request(&dir, "calls", json!({}), of_a_call, 12);
    let no = with(&of_a_call, &[json!({ "values": [false] })]);
    assert_eq!(
        (messages(&no), &no["examined"]),
        (vec![json!("is long")], &json!(1))
    );
    let mut described = request.clone();
    described["describe"] = json!(true);
    let described = said(&described);
    assert_eq!(
        described["described"]["rule"], "functions that are public should be short",
        "{described}"
    );
    let alone = said(&request);
    assert_eq!(
        alone["reason"], "a function the caller wrote, and no host to call it on",
        "{alone}"
    );
}
