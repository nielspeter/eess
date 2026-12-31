//! The plan schema `eess-plan/1` against the seam (finding 4161): every request the seam judges in
//! these tests validates as the schema's `request`, every answer it gives as its `answer`, a request
//! the seam turns away for its shape does not validate, and the closed lists in the schema are the
//! seam's own.
use std::path::{Path, PathBuf};

use crate::support::schema::Schema;
use crate::support::{blank, md_requests, request, scratch, strict_plan, ts_project};
use eess_seam::{Declined, Engine, Fault, READS};
use serde_json::{Value, json};

fn schema() -> Schema {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/eess-plan-1.schema.json");
    Schema::read(&path)
}

/// The declines that say the request itself is not one this library reads: its shape, version,
/// dialect or operation. A request so declined must not validate either.
const SHAPE: &[&str] = &[
    "not-a-request",
    "plan-version-not-read",
    "dialect-not-in-this-binding",
    "operation-not-read",
];

struct Checked {
    judged: usize,
    declined_for_shape: usize,
    faults: usize,
}

/// Judges each request on one handle, in order, and checks it and its answer against the schema.
/// The planted panics' requests are the test build's own, not the schema's: only their answers are.
/// Each request that is an object is judged framed too, on a second handle given the same requests
/// (finding 4546): its framed answer must be the same answer, with `stdout` unescaped after the head.
/// It says the form its host reads there too (`answers`, plan 1203), which no engine writes by yet: a
/// request without it is a host's released before it, and is answered the same.
fn judge_and_check(schema: &Schema, requests: &[Value], checked: &mut Checked) -> Vec<Value> {
    let engine = Engine::new();
    let framing = Engine::new();
    requests
        .iter()
        .map(|r| {
            let text = if let Value::String(raw) = r {
                raw.clone()
            } else {
                r.to_string()
            };
            let plain = engine.judge(&text);
            let answer: Value = serde_json::from_str(&plain).unwrap();
            schema
                .check("answer", &answer)
                .unwrap_or_else(|e| panic!("an answer outside the schema: {e}\n{answer}"));
            let reason = answer["declined"].as_str();
            let as_request = schema.check("request", r);
            if r.is_object() {
                let mut framed = r.clone();
                framed["framed"] = json!(true);
                framed["answers"] = json!(1);
                assert_eq!(
                    schema.check("request", &framed).is_ok(),
                    as_request.is_ok(),
                    "framed or not, with its form or without, the same request: {r}"
                );
                same_framed(schema, &plain, &answer, &framing.judge(&framed.to_string()));
            }
            // The planted panics are no published request (`version()`'s `planted`).
            let planted =
                r["dialect"] == "eess-seam" || (r["dialect"] == "eess-py" && r["op"] == "panic");
            if planted {
                checked.faults += usize::from(answer.get("fault").is_some());
            } else if reason.is_some_and(|r| SHAPE.contains(&r)) {
                checked.declined_for_shape += 1;
                // An `operation-not-read` of a request the dialect reads, but whose shape it refuses
                // (a check with no plans list), is the schema's refusal too.
                assert!(
                    as_request.is_err(),
                    "declined {reason:?}, yet valid: {r}\n{answer}"
                );
            } else if reason == Some("no-working-directory") && r.get("cwd").is_none() {
                // The schema requires the `cwd` this request lacks.
                checked.declined_for_shape += 1;
                assert!(as_request.is_err(), "no cwd, yet valid: {r}");
            } else {
                as_request
                    .unwrap_or_else(|e| panic!("a request judged outside the schema: {e}\n{r}"));
                if answer.get("fault").is_some() {
                    checked.faults += 1;
                } else {
                    checked.judged += 1;
                }
            }
            answer
        })
        .collect()
}

/// A framed answer is the plain one: a judged answer as its head (the schema's `judged-head`), a
/// line break and `stdout` as it is; any other answer the same one line, with no line break.
fn same_framed(schema: &Schema, plain: &str, answer: &Value, framed: &str) {
    if answer.get("stdout").is_none() {
        assert!(!framed.contains('\n'), "{framed}");
        assert_eq!(blank(framed), blank(plain));
        return;
    }
    let (head, stdout) = framed
        .split_once('\n')
        .unwrap_or_else(|| panic!("a judged answer framed has a head: {framed}"));
    let head: Value = serde_json::from_str(head).unwrap();
    schema
        .check("judged-head", &head)
        .unwrap_or_else(|e| panic!("a head outside the schema: {e}\n{head}"));
    let unframed = json!({ "stdout": stdout, "stderr": head["stderr"], "exit": head["exit"] });
    assert_eq!(
        but_for_the_ticket(blank(&unframed.to_string())),
        but_for_the_ticket(blank(plain))
    );
}

/// An answer to a load of eess-md's without its ticket and what is held then: each load takes a
/// ticket of its own, so the same request asked twice is answered with two. Any other as it is.
fn but_for_the_ticket(answer: String) -> String {
    let mut whole: Value = serde_json::from_str(&answer).unwrap();
    let said = whole["stdout"].as_str().map(serde_json::from_str::<Value>);
    let Some(Ok(mut said)) = said else {
        return answer;
    };
    if said.get("ticket").is_none() {
        return answer;
    }
    said["ticket"] = json!("its own");
    said["held"] = json!("with it");
    whole["stdout"] = json!(said.to_string());
    whole.to_string()
}

fn fixtures() -> (PathBuf, PathBuf) {
    let dir = scratch("schema");
    ts_project(&dir.join("loose"), 2, false);
    std::fs::create_dir_all(dir.join("features")).unwrap();
    std::fs::write(
        dir.join("features/a.feature"),
        "Feature: A\n\n  Scenario: one\n    Given x\n",
    )
    .unwrap();
    std::fs::write(dir.join("a.md"), "# A\n\nSee [b](b.md).\n").unwrap();
    (dir.clone(), dir.join("loose"))
}

#[test]
fn every_request_judged_and_every_answer_given_is_the_schemas() {
    let schema = schema();
    assert_eq!(
        READS,
        [schema.id()],
        "the library reads the schema's version"
    );
    let (dir, loose) = fixtures();
    let mut checked = Checked {
        judged: 0,
        declined_for_shape: 0,
        faults: 0,
    };

    let mut requests: Vec<Value> = vec![
        // Not requests, by their shape.
        json!("{"),
        json!("[1]"),
        json!({ "version": "eess-plan/0", "dialect": "eess-ts", "op": "rule" }),
        json!({ "version": "eess-plan/9", "dialect": "eess-ts", "op": "rule" }),
        json!({ "dialect": "eess-ts", "op": "rule" }),
        request("eess-go", "x", None, json!({})),
        request("eess-ts", "x", Some(&loose), json!({})),
        request("eess-ts", "check", Some(&loose), json!({})),
        request("eess-mermaid", "parse", None, json!({})),
        json!({ "version": "eess-plan/1", "dialect": "eess-ts", "op": "rule", "cwd": "here" }),
        json!({ "version": "eess-plan/1", "dialect": "eess-ts", "op": "rule", "cwd": loose, "env": [] }),
        json!({ "version": "eess-plan/1", "dialect": "eess-ts", "op": "rule", "cwd": loose, "env": { "A": 1 } }),
        // Requests the seam reads, judged or declined for want of a working directory.
        request(
            "eess-ts",
            "rule",
            None,
            json!({ "id": "t/strict", "plan": strict_plan() }),
        ),
        request(
            "eess-ts",
            "rule",
            Some(&loose),
            json!({ "id": "t/strict", "plan": strict_plan() }),
        ),
        request(
            "eess-ts",
            "expand",
            Some(&loose),
            json!({ "expand": { "name": "noSuchPreset", "args": [] } }),
        ),
        request(
            "eess-ts",
            "check",
            Some(&loose),
            json!({ "plans": [{ "file": "a.rules.ts", "plan": [{ "id": "t/strict", "plan": strict_plan() }] }] }),
        ),
        request(
            "eess-ts",
            "check",
            Some(&loose),
            json!({ "plans": [{ "file": "a.rules.ts", "plan": 7 }] }),
        ),
        request(
            "eess-mermaid",
            "parse",
            None,
            json!({ "grammar": "class", "text": "classDiagram\n  class A\n  A <|-- B" }),
        ),
        request(
            "eess-mermaid",
            "parse",
            None,
            json!({ "grammar": "class", "text": "not a diagram" }),
        ),
        request(
            "eess-gherkin",
            "features",
            Some(&dir),
            json!({ "roots": ["features/**/*.feature"] }),
        ),
        request(
            "eess-crossvalidate",
            "bindings",
            Some(&dir),
            json!({ "cases": [] }),
        ),
        request(
            "eess-crossvalidate",
            "bindings",
            Some(&dir),
            json!({ "cases": {} }),
        ),
        request(
            "eess-md",
            "documents",
            Some(&dir),
            json!({ "files": ["a.md"], "out": "payload.bin" }),
        ),
        {
            let mut r = request(
                "eess-md",
                "documents",
                Some(&dir),
                json!({ "files": ["a.md"], "out": "payload.bin" }),
            );
            r["env"] = json!({ "EESS_MD_NATIVE_TIMINGS": "1" });
            r
        },
        request("eess-md", "drop", None, json!({ "id": "nothing-held" })),
    ];
    requests.extend(md_requests("c1"));
    // A corpus loaded, named in the request that judges on it, and given back.
    let load = |walk: Value| {
        let body = json!({ "root": dir.to_string_lossy(), "walk": walk, "options": { "roots": ["a.md"] }, "texts": null });
        request("eess-md", "load", Some(&dir), body)
    };
    requests.push(load(json!(true)));
    requests.push(load(json!({ "ignoreDirs": ["dist"] })));
    let docs = json!({ "chain": [
        { "name": "docs", "args": [{ "corpus": "c0" }] },
        { "name": "should", "args": [] },
        { "name": "haveTitle", "args": [] },
    ] });
    let named = json!({ "c0": { "ticket": 1_000_000, "key": "k" } });
    requests.push(request(
        "eess-md",
        "judge",
        None,
        json!({ "kind": "rule", "context": true, "corpora": named, "plan": docs }),
    ));
    // The same, written in Python, whose waivers stand in Markdown.
    let python = json!({ "language": "python", "spelling": { "haveTitle": "have_title" }, "comment": "<!--" });
    requests.push(request(
        "eess-md",
        "judge",
        None,
        json!({ "kind": "rule", "context": true, "corpora": named, "plan": docs, "host": python }),
    ));
    requests.push(request(
        "eess-md",
        "release",
        None,
        json!({ "ticket": 1_000_000 }),
    ));
    // The rules of two more dialects and a call of a binding, asked for as the kernel takes them.
    let python = json!({ "language": "python", "spelling": {} });
    let made = |name: &str, args: Value| json!({ "chain": [{ "name": name, "args": args }] });
    let features = made("features", json!([{ "roots": ["features/**"] }]));
    let diagram = json!({ "chain": [{ "name": "diagram", "from": "@nielspeter/eess-mermaid", "args": ["classDiagram\nclass A"] }] });
    let should = json!({ "name": "should", "args": [] });
    requests.extend([
        request(
            "eess-gherkin",
            "rule",
            Some(&dir),
            json!({ "context": true, "host": python, "plan": { "chain": [
                { "name": "scenarios", "args": [features] },
                should,
                { "name": "haveUniqueTitles", "args": [] },
            ] } }),
        ),
        request(
            "eess-mermaid",
            "rule",
            Some(&dir),
            json!({ "context": true, "host": python, "plan": { "chain": [
                { "name": "classes", "from": "@nielspeter/eess-mermaid", "args": [diagram] },
                should,
                { "name": "notExist", "args": [] },
            ] } }),
        ),
        request(
            "eess-crossvalidate",
            "call",
            Some(&dir),
            json!({ "context": true, "function": "scenarioCitationsResolve", "args": [
                made("corpus", json!([{ "roots": ["a.md"] }])),
                features,
            ] }),
        ),
    ]);
    // `matchers: null` is no matchers.
    requests.push(request(
        "eess-ts",
        "check",
        Some(&loose),
        json!({ "plans": [{ "file": "a.rules.ts", "plan": [{ "id": "t/strict", "plan": strict_plan() }] }], "matchers": null }),
    ));
    // eess-ts's calls about a node: its file sent with it, named by the version the handle keeps
    // and sent once (bug 0703), and named without having been sent (`heldMissing`).
    let text = "export function f() {}\n";
    let node = |held: bool, text: Option<&str>| {
        let mut n =
            json!({ "file": "/m/a.ts", "kind": "FunctionDeclaration", "start": 0, "end": 22 });
        if held {
            n["held"] = json!({ "realm": "r", "id": 1, "version": 1 });
        }
        if let Some(text) = text {
            n["text"] = json!(text);
        }
        json!({ "function": "getElementName", "args": [{ "$node": n }] })
    };
    // A node naming its file neither way: refused by the engine, and outside the schema.
    requests.push(request("eess-ts", "call", Some(&loose), node(false, None)));
    // Where the four answered node calls begin, so their checks read them by place, not from the end.
    let node_calls = requests.len();
    requests.extend([
        request("eess-ts", "call", Some(&loose), node(false, Some(text))),
        request("eess-ts", "call", Some(&loose), node(true, Some(text))),
        request("eess-ts", "call", Some(&loose), node(true, None)),
    ]);
    requests.push({
        let mut missing = node(true, None);
        missing["args"][0]["$node"]["held"]["id"] = json!(2);
        request("eess-ts", "call", Some(&loose), missing)
    });
    // eess-py (plan 0686, tasks 22 and 23): facts and resolution over the resolution fixture, a
    // Python it does not read refused by name, and requests missing what they need declined.
    let tree = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/cases/py-resolve/fixture/tree")
        .canonicalize()
        .unwrap();
    let environment = |minor: u32| {
        json!({
            "version_info": [3, minor, 0],
            "sys_path": ["site", "site2"],
            "builtin_module_names": ["sys"],
            "frozen_module_names": ["os"],
            "frozen_package_names": [],
            "stdlib_module_names": ["os", "sys", "json"],
            "extension_suffixes": [".abi3.so", ".so"],
            "meta_path_finders": [],
            "pth_import_lines": []
        })
    };
    let roots =
        json!([{ "path": "root_a", "reason": "given" }, { "path": "root_b", "reason": "given" }]);
    // eess-py's rule (spike 0695): judged over a small project, with what its walk left out;
    // described off its plan; and refused by name for a step on a subject that does not read it.
    let py_project = scratch("schema-py-rule");
    for (path, text) in [
        ("app/a.py", "import os\n"),
        (".venv/pyvenv.cfg", ""),
        (".venv/x.py", ""),
    ] {
        let path = py_project.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let py_rule = |steps: Value, describe: bool| {
        let mut chain = vec![
            json!({ "name": "modules", "args": [{ "chain": [{ "name": "project", "args": [{}] }] }] }),
        ];
        chain.extend(steps.as_array().cloned().unwrap_or_default());
        let mut r = request(
            "eess-py",
            "rule",
            Some(&py_project),
            json!({
                "plan": { "chain": chain },
                "environment": {
                    "version_info": [3, 12, 0], "sys_path": [], "builtin_module_names": ["sys"],
                    "frozen_module_names": [], "frozen_package_names": [], "stdlib_module_names": ["os", "sys"],
                    "extension_suffixes": [".so"], "meta_path_finders": [], "pth_import_lines": [],
                    "builtin_names": ["print"], "named_stdlib_modules": { "os": ["getenv"], "winreg": null }
                },
                "roots": [{ "path": ".", "reason": "the project folder" }],
            }),
        );
        if describe {
            r["describe"] = json!(true);
        }
        r
    };
    requests.extend([
        py_rule(
            json!([{ "name": "resideIn", "args": ["app/**"] }, { "name": "should", "args": [] }]),
            false,
        ),
        py_rule(
            json!([{ "name": "rule", "args": [{ "id": "py/x" }] }]),
            true,
        ),
        py_rule(json!([{ "name": "areAsync", "args": [] }]), false),
        py_rule(
            json!([{ "name": "resideIn", "args": ["ap/**"] }, { "name": "should", "args": [] }]),
            false,
        ),
    ]);
    // With a cause beside its findings, over the file added below; and its selection, refused for that
    // file and handed back without it.
    std::fs::write(py_project.join("app/b.py"), "def f(:\n").unwrap();
    let no_stdlib =
        json!({ "name": "notImport", "args": [{ "chain": [{ "name": "stdlib", "args": [] }] }] });
    requests.push(py_rule(
        json!([{ "name": "should", "args": [] }, no_stdlib.clone()]),
        false,
    ));
    for glob in ["app/**", "app/a.py"] {
        let mut selected = py_rule(json!([{ "name": "resideIn", "args": [glob] }]), false);
        selected["select"] = json!(true);
        requests.push(selected);
    }
    // A project's runs of pytest in one request, and what the caller declared of them (plan 0686,
    // task 97); and the kernel's terminals over the receipt (task 56).
    let mut runs = py_rule(
        json!([{ "name": "should", "args": [] }, no_stdlib.clone()]),
        false,
    );
    runs["roots"] = json!([]);
    runs["runs"] = json!([
        { "folder": ".", "reason": "the project's", "roots": [{ "path": ".", "reason": "the project folder" }] },
        { "folder": "app", "reason": "app's tests", "roots": [] },
    ]);
    runs["declared"] = json!({ "runs": "members", "contradicts": "the root's testpaths" });
    let runs_at = requests.len();
    requests.push(runs);
    for (terminal, format) in [
        ("check", "terminal"),
        ("warn", "json"),
        ("violations", "github"),
    ] {
        let mut asked = py_rule(
            json!([{ "name": "should", "args": [] }, no_stdlib.clone()]),
            false,
        );
        asked["terminal"] = json!(terminal);
        asked["format"] = json!(format);
        requests.push(asked);
    }
    // A rule judged needs the environment and the roots, which the schema requires as the engine
    // does (the architecture review of tasks 30 to 32); described, it needs neither.
    for (missing, describe) in [("environment", false), ("roots", false), ("both", true)] {
        let mut r = py_rule(json!([{ "name": "should", "args": [] }]), describe);
        let object = r.as_object_mut().unwrap();
        for key in ["environment", "roots"] {
            if missing == key || missing == "both" {
                object.remove(key);
            }
        }
        requests.push(r);
    }
    // And of the environment, what says whether a name that a rule asks for is there.
    for (key, sent) in [
        ("builtin_names", None),
        ("named_stdlib_modules", None),
        ("named_stdlib_modules", Some(json!(["os"]))),
        ("named_stdlib_modules", Some(json!({ "os": 0 }))),
        (
            "compiled_classes",
            Some(json!({ "builtins": { "object": ["object"] }, "_tkinter": "no library" })),
        ),
        ("compiled_classes", Some(json!(["builtins"]))),
        ("compiled_classes", Some(json!({ "_io": null }))),
        (
            "compiled_classes",
            Some(json!({ "_io": { "FileIO": "_io.FileIO" } })),
        ),
        ("compiled_classes", Some(json!({ "_io": { "FileIO": [] } }))),
    ] {
        let mut r = py_rule(json!([{ "name": "should", "args": [] }]), false);
        let environment = r["environment"].as_object_mut().unwrap();
        environment.remove(key);
        environment.extend(sent.map(|sent| (key.to_owned(), sent)));
        requests.push(r);
    }
    // The kernel's `derived` (bugs 0797 and 0832), as eess-py's host asks it: what a host saw, judged;
    // one whose stamp is not one refused for its shape.
    requests.extend([
        request(
            "eess",
            "derived",
            Some(&py_project),
            json!({ "derived": { "at": 1.0, "torn": false, "seen": [
                ["app/a.py", "follow", ["file", 10, [1, 0], [1, 0], "7", "8"]],
                ["app", "listed", null],
            ] } }),
        ),
        request(
            "eess",
            "derived",
            Some(&py_project),
            json!({ "derived": { "at": 1.0, "torn": false, "seen": [["app/a.py", "follow", ["file"]]] } }),
        ),
    ]);
    requests.extend([
        request(
            "eess-py",
            "facts",
            Some(&tree),
            json!({ "environment": environment(12), "files": ["root_a/app/core.py", "root_a/nowhere.py"] }),
        ),
        request(
            "eess-py",
            "resolve",
            Some(&tree),
            json!({ "environment": environment(15), "roots": roots, "files": ["root_a/app/sub/leaf.py"] }),
        ),
        request(
            "eess-py",
            "resolve",
            Some(&tree),
            json!({ "environment": environment(11), "roots": roots, "files": [] }),
        ),
        request(
            "eess-py",
            "resolve",
            Some(&tree),
            json!({ "environment": environment(12), "files": [] }),
        ),
        request("eess-py", "facts", Some(&tree), json!({ "files": [] })),
    ]);
    let answers = judge_and_check(&schema, &requests, &mut checked);

    // What the answers say, where the shape alone does not show it.
    let said = |i: usize| answers[i].clone();
    // eess-py's: the last five requests.
    let py = |back: usize| -> Value {
        let answer = &answers[answers.len() - back];
        let stdout = answer["stdout"]
            .as_str()
            .unwrap_or_else(|| panic!("not judged: {answer}"));
        serde_json::from_str(stdout).unwrap()
    };
    let facts = py(5);
    assert_eq!(
        facts["files"][0]["facts"]["variables"][0]["name"], "VALUE",
        "{facts}"
    );
    assert_eq!(facts["files"][1]["declined"], "not-read", "{facts}");
    let resolved = py(4);
    let leaf = &resolved["files"][0];
    assert_eq!(leaf["module"], "app.sub.leaf", "{resolved}");
    assert_eq!(
        leaf["imports"][0]["resolved"]["submodule"]["module"], "app.sub.sibling",
        "{resolved}"
    );
    assert!(
        py(3)["refused"].as_str().unwrap().contains("3.11"),
        "{}",
        py(3)
    );
    // The runs' receipt carries the declaration; each terminal answers its writes and what it threw.
    let stdout =
        |i: usize| -> Value { serde_json::from_str(said(i)["stdout"].as_str().unwrap()).unwrap() };
    let apart = stdout(runs_at);
    assert_eq!(apart["declared"]["runs"], "members", "{apart}");
    assert_eq!(apart["examined"], 1, "{apart}");
    let (check, warn, violations) = (
        stdout(runs_at + 1),
        stdout(runs_at + 2),
        stdout(runs_at + 3),
    );
    assert!(
        check["threw"]["violations"]
            .as_array()
            .is_some_and(|v| !v.is_empty()),
        "{check}"
    );
    assert!(
        check["writes"].as_array().is_some_and(|w| !w.is_empty()),
        "{check}"
    );
    // `warn()` writes both, and throws the one cause no `.warn()` suppresses (ADR-021), as eess-ts's does.
    let escalated = warn["threw"]["violations"].as_array().unwrap();
    assert!(
        escalated.len() == 1 && escalated[0]["bypassFilters"] == true,
        "{warn}"
    );
    assert!(
        warn["writes"].as_array().is_some_and(|w| !w.is_empty()),
        "{warn}"
    );
    assert_eq!(
        violations["result"]["evidence"]["examined"], 1,
        "{violations}"
    );
    let strict_check = &said(15);
    assert_eq!(strict_check["exit"], 0, "{strict_check}");
    assert!(
        strict_check["stdout"]
            .as_str()
            .unwrap()
            .contains("t/strict"),
        "{strict_check}"
    );
    // The timings `documents` writes on stderr when asked for are carried (finding 4178).
    let quiet = &said(22);
    let timed = &said(23);
    assert_eq!(quiet["stderr"], "", "{quiet}");
    assert!(!timed["stderr"].as_str().unwrap().is_empty(), "{timed}");
    // A command that stops on an error says so as its command line does, on stderr, exit 1.
    let not_a_list = &said(21);
    assert_eq!(
        (not_a_list["exit"].clone(), not_a_list["stderr"].clone()),
        (
            json!(1),
            json!("eess-crossvalidate-native: the cases are not a list\n")
        ),
        "{not_a_list}"
    );
    let calls: Vec<Value> = (node_calls..node_calls + 4)
        .map(|i| serde_json::from_str(said(i)["stdout"].as_str().unwrap()).unwrap())
        .collect();
    assert_eq!(
        calls,
        [
            json!({ "value": "f" }),
            json!({ "value": "f" }),
            json!({ "value": "f" }),
            json!({ "heldMissing": [{ "realm": "r", "id": 2, "version": 1 }] })
        ]
    );
    // The planted panics, and the handle that faulted (finding 4159).
    let panics = judge_and_check(
        &schema,
        &[
            json!({ "version": "eess-plan/1", "dialect": "eess-seam", "op": "panic" }),
            request(
                "eess-mermaid",
                "parse",
                None,
                json!({ "grammar": "class", "text": "classDiagram\n  class A" }),
            ),
        ],
        &mut checked,
    );
    assert_eq!(panics[0]["fault"], "panic", "{}", panics[0]);
    assert!(
        panics[0]["at"].as_str().unwrap().contains("planted.rs"),
        "{}",
        panics[0]
    );
    assert_eq!(panics[1]["fault"], "earlier-panic", "{}", panics[1]);
    let pool = judge_and_check(
        &schema,
        &[json!({ "version": "eess-plan/1", "dialect": "eess-seam", "op": "panic-in-pool" })],
        &mut checked,
    );
    assert_eq!(pool[0]["fault"], "panic", "{}", pool[0]);
    // On eess-py's own thread (plan 0686, task 23): the call's. Its place is kept only where the hook
    // knew the panic as the call's, which is where the hook prints nothing.
    let py = judge_and_check(
        &schema,
        &[request("eess-py", "panic", Some(Path::new("/")), json!({}))],
        &mut checked,
    );
    assert_eq!(py[0]["fault"], "panic", "{}", py[0]);
    assert_eq!(
        py[0]["detail"], "a planted panic on eess-py's thread",
        "{}",
        py[0]
    );
    assert!(
        py[0]["at"]
            .as_str()
            .unwrap_or_default()
            .contains("planted.rs"),
        "{}",
        py[0]
    );
    assert_eq!(
        pool[0]["detail"], "a planted panic on a rayon worker",
        "{}",
        pool[0]
    );

    assert_eq!(
        (checked.judged, checked.declined_for_shape, checked.faults),
        (44, 27, 4),
        "judged, declined for their shape, faults"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_closed_lists_are_the_seams() {
    let schema = schema();
    let declined: Vec<&str> = Declined::ALL.iter().map(|d| d.code()).collect();
    assert_eq!(schema.enum_of("declined", "declined"), declined);
    let faults: Vec<&str> = Fault::ALL.iter().map(|f| f.code()).collect();
    assert_eq!(schema.enum_of("fault", "fault"), faults);
    let dialects = schema.enum_of("envelope", "dialect");
    assert_eq!(
        dialects,
        eess_seam::dialects(),
        "every dialect of the schema is built in"
    );
    let version: Value = serde_json::from_str(&eess_seam::version()).unwrap();
    schema.check("version", &version).unwrap();
    for def in schema.defs() {
        assert!(!def.is_empty());
    }
}

/// The validator refuses what it should: else a schema check that passes proves nothing.
#[test]
fn the_validator_refuses_what_the_schema_does_not_allow() {
    let schema = schema();
    for (def, value) in [
        // The kernel's `derived` (bug 0832): a stamp of five items, an entry of four, a kind no stamp has,
        // an inode as a number, a time of nanoseconds alone.
        (
            "request",
            json!({ "version": "eess-plan/1", "dialect": "eess", "op": "derived", "cwd": "/",
                    "derived": { "at": 1.0, "torn": false, "seen": [["a", "follow", ["file", 1, [0, 0], [0, 0], "1"]]] } }),
        ),
        (
            "request",
            json!({ "version": "eess-plan/1", "dialect": "eess", "op": "derived", "cwd": "/",
                    "derived": { "at": 1.0, "torn": false, "seen": [["a", "follow", null, null]] } }),
        ),
        (
            "request",
            json!({ "version": "eess-plan/1", "dialect": "eess", "op": "derived", "cwd": "/",
                    "derived": { "at": 1.0, "torn": false, "seen": [["a", "follow", ["pipe", 1, [0, 0], [0, 0], "1", "1"]]] } }),
        ),
        (
            "request",
            json!({ "version": "eess-plan/1", "dialect": "eess", "op": "derived", "cwd": "/",
                    "derived": { "at": 1.0, "torn": false, "seen": [["a", "follow", ["file", 1, [0, 0], [0, 0], 1, "1"]]] } }),
        ),
        (
            "request",
            json!({ "version": "eess-plan/1", "dialect": "eess", "op": "derived", "cwd": "/",
                    "derived": { "at": 1.0, "torn": false, "seen": [["a", "follow", ["file", 1, 0, [0, 0], "1", "1"]]] } }),
        ),
        ("answer", json!({ "stdout": "", "stderr": "" })),
        ("answer", json!({ "stdout": "", "stderr": "", "exit": -1 })),
        (
            "answer",
            json!({ "stdout": "", "stderr": "", "exit": 0, "more": 1 }),
        ),
        ("answer", json!({ "declined": "because", "detail": "" })),
        ("answer", json!({ "fault": "panic" })),
        (
            "answer",
            json!({ "fault": "panic", "detail": "", "stdout": "" }),
        ),
        (
            "request",
            json!({ "version": "eess-plan/1", "dialect": "eess-ts", "op": "rule", "cwd": "/", "id": "x" }),
        ),
        (
            "request",
            json!({ "version": "eess-plan/1", "dialect": "eess-md", "op": "rule", "plan": {} }),
        ),
        (
            "request",
            json!({ "version": "eess-plan/1", "dialect": "eess-md", "op": "drop", "id": "c", "env": { "A": 1 } }),
        ),
        (
            "request",
            json!({ "version": "eess-plan/1", "dialect": "eess-md", "op": "drop", "id": "c", "framed": "yes" }),
        ),
        // A host whose waivers would open as no host's do.
        (
            "request",
            json!({ "version": "eess-plan/1", "dialect": "eess-md", "op": "judge", "plan": { "chain": [] },
                "host": { "language": "python", "spelling": {}, "comment": "--" } }),
        ),
        // A corpus named without its key, which another process's ticket would pass for, and a walk
        // that says nothing of what it does not enter.
        (
            "request",
            json!({ "version": "eess-plan/1", "dialect": "eess-md", "op": "judge", "plan": { "chain": [] },
                "corpora": { "c0": { "ticket": 1 } } }),
        ),
        (
            "request",
            json!({ "version": "eess-plan/1", "dialect": "eess-md", "op": "load", "cwd": "/", "root": "/", "walk": {}, "options": {} }),
        ),
        // eess-ts's call: a node with neither its text nor a held file, or a held file unnamed.
        (
            "request",
            json!({ "version": "eess-plan/1", "dialect": "eess-ts", "op": "call", "cwd": "/", "function": "f",
                "args": [{ "$node": { "file": "/a.ts", "kind": "SourceFile", "start": 0, "end": 0 } }] }),
        ),
        (
            "request",
            json!({ "version": "eess-plan/1", "dialect": "eess-ts", "op": "call", "cwd": "/", "function": "f",
                "args": [{ "$node": { "file": "/a.ts", "held": { "realm": "", "id": 1, "version": 1 },
                    "kind": "SourceFile", "start": 0, "end": 0 } }] }),
        ),
        (
            "request",
            json!({ "version": "eess-plan/1", "dialect": "eess-ts", "op": "call", "cwd": "/", "function": "f",
                "args": [{ "$node": { "file": "/a.ts", "held": { "realm": "r", "version": 1 },
                    "kind": "SourceFile", "start": 0, "end": 0 } }] }),
        ),
        ("judged-head", json!({ "stderr": "" })),
        (
            "judged-head",
            json!({ "stderr": "", "exit": 0, "stdout": "" }),
        ),
    ] {
        assert!(
            schema.check(def, &value).is_err(),
            "{def} let through {value}"
        );
    }
    assert!(
        schema
            .check(
                "answer",
                &json!({ "fault": "earlier-panic", "detail": "x", "at": "a.rs:1:2" })
            )
            .is_ok()
    );
}
