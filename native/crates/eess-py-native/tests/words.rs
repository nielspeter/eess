//! What a finding says to the author of a Python rule, and what it shows of the code (plan 0686, task 43): said in the words of
//! the host that sent the rule, framed by the lines the project's read holds, a cause's advice first in its fix. The recorded
//! cases compare what is found and in TypeScript's words, for a request that names no host is TypeScript's; the words of every
//! recorded rule in Python's are the seam's to hold (`eess-seam`, `tests/seam/py.rs`).
#![expect(
    clippy::unwrap_used,
    reason = "a case runner: it stops on what it cannot read"
)]

use std::path::{Path, PathBuf};

use eess_kernel::Violation;
use eess_kernel::report::OutputFormat;
use eess_kernel::rule_file::{Command, Filters, Met, Thrown, line_of};
use eess_kernel::words::Language;
use eess_py_native::judge::{Held, RuleAnswer, rule_request, rule_request_held, terminal_answer};
use serde_json::{Value, json};

/// `eess check`, the command of eess's Python packages.
const EESS: Command<'static> = Command {
    tool: "eess",
    language: Language::Python,
};

/// A project of the test's own: a call over several lines, one waived, an import nothing holds, and a file that bears its name
/// where no import reaches it.
fn project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("eess-py-words-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (file, text) in [
        (
            "app/a.py",
            "import os\nimport absentlib\n\nhere = (\n    os.\n    getenv(\"A\")\n)\n# eess-exclude app/env: read once\nthere = os.getenv(\"B\")\n",
        ),
        (".gen/absentlib.py", ""),
    ] {
        std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
        std::fs::write(dir.join(file), text).unwrap();
    }
    dir.canonicalize().unwrap()
}

/// The answer to the rule of `subject` and `steps` over the project in `dir`, as `eess_py` sends it.
fn asked(dir: &Path, subject: &str, steps: Value) -> RuleAnswer {
    let request = request(subject, steps);
    rule_request(request.as_object().unwrap(), false, &dir.to_string_lossy()).unwrap()
}

fn request(subject: &str, steps: Value) -> Value {
    let mut chain = vec![json!({ "name": subject, "args": [{ "chain": [
        { "name": "project", "args": [{ "root": "." }] },
    ] }] })];
    chain.extend(steps.as_array().unwrap().iter().cloned());
    json!({
        "plan": { "chain": chain },
        "host": { "language": "python", "spelling": {
            "notCall": "not_call", "notImport": "not_import", "modulesNamed": "modules_named", "expectMissing": "expect_missing",
            "excluding": "excluding", "scriptDirs": "script_dirs", "haveNameMatching": "have_name_matching",
        } },
        "environment": {
            "version_info": [3, 12, 0], "sys_path": [], "builtin_module_names": ["os"],
            "frozen_module_names": [], "frozen_package_names": [], "stdlib_module_names": ["os"],
            "extension_suffixes": [], "meta_path_finders": [], "pth_import_lines": [],
            "builtin_names": [], "named_stdlib_modules": { "os": ["getenv"] },
        },
        "roots": [{ "path": ".", "reason": "the test's" }],
    })
}

/// The rule that nothing calls `os.getenv`.
fn no_getenv() -> Value {
    json!([
        { "name": "should", "args": [] }, { "name": "notCall", "args": ["os.getenv"] },
        { "name": "rule", "args": [{ "id": "app/env", "because": "one module reads it" }] },
    ])
}

/// The rule that no module imports the module `name`.
fn no_import_of(name: &str) -> Value {
    json!([
        { "name": "should", "args": [] },
        { "name": "notImport", "args": [{ "chain": [{ "name": "modulesNamed", "args": [name] }] }] },
    ])
}

/// A decorated class is found at its first decorator, and shown to its `class`, as a decorated function is to its `def`.
#[test]
fn a_decorated_class_is_shown_from_its_first_decorator_to_its_class() {
    let dir = project("decorated");
    let text = "import app\n\n\n@app.held(\n    1,\n    2,\n    3,\n    4,\n    5,\n)\nclass Order:\n    pass\n";
    std::fs::write(dir.join("app/a.py"), text).unwrap();
    let steps = json!([{ "name": "should", "args": [] }, { "name": "notExist", "args": [] }]);
    let said = asked(&dir, "classes", steps).said;
    std::fs::remove_dir_all(&dir).unwrap();
    let found = &said["findings"][0];
    assert_eq!(
        (&found["element"], &found["line"]),
        (&json!("Order"), &json!(4))
    );
    let frame = found["codeFrame"].as_str().unwrap();
    assert!(
        frame.contains("@app.held(") && frame.contains("class Order:"),
        "{frame}"
    );
}

/// A filter by a pattern that keeps no class is written as the rule's file writes it (plan 1235, decision 11).
#[test]
fn a_pattern_that_keeps_no_class_is_said_as_the_host_writes_it() {
    let dir = project("pattern");
    std::fs::write(dir.join("app/a.py"), "class Order:\n    pass\n").unwrap();
    let said = |flags: &str| {
        let matching = json!({ "regex": "Repo\\d$", "flags": flags });
        let steps = json!([
            { "name": "haveNameMatching", "args": [matching] }, { "name": "should", "args": [] },
        ]);
        asked(&dir, "classes", steps).said["findings"][0]["message"].clone()
    };
    let (bare, flagged) = (said(""), said("i"));
    std::fs::remove_dir_all(&dir).unwrap();
    for (message, pattern) in [
        (bare, r#"pattern(r"Repo\d$")"#),
        (flagged, r#"pattern(r"Repo\d$", "i")"#),
    ] {
        assert_eq!(
            message,
            format!(
                "the only class in the 1 Python file read is not one that passes `have_name_matching({pattern})`, so this rule checked nothing"
            )
        );
    }
}

#[test]
fn a_finding_shows_the_lines_it_is_at_and_names_a_call_on_one() {
    let dir = project("frames");
    let said = asked(&dir, "calls", no_getenv()).said;
    std::fs::remove_dir_all(&dir).unwrap();
    let findings = said["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 2, "{said}");
    assert_eq!(
        (&findings[0]["element"], &findings[0]["line"]),
        (&json!("os.getenv"), &json!(5))
    );
    assert_eq!(
        findings[0]["message"],
        "`os.getenv()` calls `os.getenv`, which the rule forbids"
    );
    assert_eq!(
        findings[0]["codeFrame"],
        "    2 | import absentlib\n    3 | \n    4 | here = (\n  > 5 |     os.\n    6 |     getenv(\"A\")\n    7 | )\n    8 | # eess-exclude app/env: read once"
    );
}

#[test]
fn a_cause_shows_its_line_and_says_first_what_to_do_in_the_hosts_words() {
    let dir = project("cause");
    let said = asked(&dir, "modules", no_import_of("os.path")).said;
    let nowhere = asked(&dir, "modules", no_import_of("os.nowhere")).said;
    std::fs::remove_dir_all(&dir).unwrap();
    let findings = said["findings"].as_array().unwrap();
    let text = |finding: &Value, key: &str| finding[key].as_str().unwrap().to_owned();
    let cause = findings.iter().find(|f| f["line"] == 2).unwrap();
    let message = text(cause, "message");
    assert!(
        message.starts_with("what `import absentlib` imports is not known: ")
            && message.ends_with(", though the project's `.gen/absentlib.py` bears the name"),
        "{message}"
    );
    let fix = text(cause, "suggestion");
    assert!(
        fix.starts_with(
            "Install the package that provides it in this environment, correct the name, or, if the program runs with `.gen` on its path, add project(script_dirs=[\".gen\"])."
        ) && fix.ends_with(" No waiver applies to this."),
        "{fix}"
    );
    assert!(
        text(cause, "codeFrame").contains("\n  > 2 | import absentlib\n"),
        "{cause}"
    );
    // A finding of the rule itself is at no line, so it shows none.
    let findings = nowhere["findings"].as_array().unwrap();
    let target = findings.iter().find(|f| f["line"] != 2).unwrap();
    assert!(
        text(target, "message").contains("target modules_named(\"os.nowhere\") names"),
        "{target}"
    );
    assert_eq!(
        target.get("codeFrame").cloned().unwrap_or_default(),
        Value::Null
    );
}

/// What a run keeps of a reason is said in words, so a handle that two hosts ask keeps the runs of each for itself. Asked after
/// the files have settled, so that the read, and the runs with it, are kept.
#[test]
fn a_run_that_is_kept_says_no_other_hosts_words() {
    let dir = project("two-hosts");
    std::thread::sleep(std::time::Duration::from_millis(2200));
    let mut python = request("modules", no_import_of("os.path"));
    // A finder may serve what no folder holds: the folder it serves is an option of `project()`, each host's own.
    python["environment"]["meta_path_finders"] = json!(["EditableFinder"]);
    let mut typescript = python.clone();
    typescript.as_object_mut().unwrap().remove("host");
    let mut held = Held::default();
    let mut fix = |request: &Value| {
        let asked = request.as_object().unwrap();
        let said = rule_request_held(asked, false, &dir.to_string_lossy(), &mut held).unwrap();
        let findings = said.said["findings"].as_array().unwrap().clone();
        let cause = findings
            .iter()
            .find(|finding| finding["line"] == 2)
            .unwrap();
        cause["suggestion"].as_str().unwrap().to_owned()
    };
    let (theirs, ours) = (fix(&typescript), fix(&python));
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(theirs.contains("project({ scriptDirs })"), "{theirs}");
    assert!(ours.contains("project(script_dirs=…)"), "{ours}");
}

#[test]
fn a_comments_waiver_is_counted_as_its_language_writes_one() {
    let dir = project("waiver");
    let answer = asked(&dir, "calls", no_getenv());
    let (rule, collected, project) = answer.judged.unwrap();
    let cwd = dir.to_string_lossy().into_owned();
    let said = terminal_answer(
        &rule,
        collected,
        ("violations", &project, &[]),
        OutputFormat::Terminal,
        &cwd,
    );
    std::fs::remove_dir_all(&dir).unwrap();
    let said = said.unwrap();
    assert_eq!(said["suppressions"][0]["comment"], "#", "{said}");
    assert_eq!(said["result"]["violations"].as_array().unwrap().len(), 1);
}

/// The findings `eess check` makes of what a Python rule file threw (the reviews of tasks 97, 56 and 57; bug 0780), each
/// about the file and none to suppress, in Python's words: the kernel's (`eess_kernel::rule_file`; task 101), which says
/// eess-ts's of a TypeScript rule file. `{"error": <words>}`, the file did not load or did not give its rules; `{"config":
/// {"subject", "message"}}`, a rule or the file's `RULES` refused by name; `{"fault": {"subject", "message"}}`, the engine
/// faulted on one rule, which is eess's to fix and leaves the file's other rules judged; `{"rule": {"violations"}}`, what a
/// preset or a rule's `.check()` found as the file was loaded, each finding as it is and one more, that the file stopped
/// there. Each may say its `line` in the file.
#[test]
fn what_a_rule_file_threw_is_a_finding_of_the_file() {
    let held = |list: &Value| -> Result<Vec<Violation>, String> {
        Ok(list
            .as_array()
            .ok_or("no list")?
            .iter()
            .map(|file| Violation {
                file: file.as_str().unwrap_or_default().to_owned(),
                line: 5,
                ..Violation::default()
            })
            .collect())
    };
    let of = |file: &'static str, thrown: Value, total: f64| -> Result<Vec<Violation>, String> {
        let error = Thrown::from_host(&thrown, held)?;
        let met = Met {
            file,
            line: line_of(&thrown),
            rule_files: total,
        };
        Ok(EESS.load_threw(&met, &error, false, &Filters::default()))
    };
    let one = |thrown: Value, total: f64| of("tools/eess/arch_rules.py", thrown, total);
    let error = one(json!({ "error": "RULES holds no rule" }), 1.0).unwrap();
    assert_eq!(error.len(), 1);
    assert_eq!(error[0].rule, "eess: rule file");
    assert_eq!(error[0].element, "arch_rules.py");
    assert_eq!(error[0].file, "tools/eess/arch_rules.py");
    assert!(error[0].bypass_filters);
    assert_eq!(
        error[0].message,
        "This rule file could not be evaluated, so its rules enforced nothing in this run: RULES holds no rule."
    );
    assert_eq!(
        error[0].suggestion.as_deref(),
        Some(
            "Fix the error named above in this rule file: it is a fault of the rule file, not a finding about the code it checks."
        )
    );
    // Where Python says the line, an editor opens the file there; else at its first.
    let at = |line: Value| {
        let thrown = json!({ "error": "it raised", "line": line });
        one(thrown, 1.0).unwrap()[0].line
    };
    assert_eq!(error[0].line, 1);
    assert_eq!(at(7.into()), 7);
    assert_eq!(at((1_u64 << 40).into()), 1);
    // Of several files, the others are said to be checked; a sentence that ends is not ended twice.
    let error = one(json!({ "error": "it raised!" }), 2.0).unwrap();
    assert!(
        error[0]
            .message
            .ends_with("it raised! The other rule files in this run were still checked."),
        "{}",
        error[0].message
    );
    let refused = one(
        json!({ "config": { "subject": "db/one-driver", "message": "use expectMissing('x')" } }),
        1.0,
    )
    .unwrap();
    assert_eq!(refused[0].element, "db/one-driver");
    assert_eq!(
        refused[0].message,
        "db/one-driver is refused in this rule file, so it enforced nothing in this run: use expectMissing('x')."
    );
    assert!(
        refused[0]
            .suggestion
            .as_deref()
            .unwrap()
            .starts_with("Correct what the refusal names")
    );
    let fault = one(
        json!({ "fault": { "subject": "db/one-driver", "message": "boom" } }),
        1.0,
    )
    .unwrap();
    assert!(
        fault[0].message.contains("eess's engine faulted on it"),
        "{}",
        fault[0].message
    );
    assert!(
        fault[0]
            .suggestion
            .as_deref()
            .unwrap()
            .starts_with("This is a fault of eess's engine")
    );
    // What a preset or a `.check()` found as the file was loaded: each finding at its own place, one of no place
    // at the rule file, and that the file stopped, at the line of that call.
    let found = one(
        json!({ "rule": { "message": "m", "violations": ["adr/001.md", ""] }, "line": 9 }),
        2.0,
    )
    .unwrap();
    let places: Vec<(&str, u32)> = found.iter().map(|v| (v.file.as_str(), v.line)).collect();
    assert_eq!(
        places,
        [
            ("adr/001.md", 5),
            ("tools/eess/arch_rules.py", 1),
            ("tools/eess/arch_rules.py", 9)
        ]
    );
    let stopped = &found[2];
    assert_eq!(stopped.rule, "eess: rule file");
    assert_eq!(stopped.element, "arch_rules.py");
    assert!(stopped.bypass_filters);
    assert!(
        stopped
            .message
            .starts_with("This rule file stopped at what is found above:"),
        "{}",
        stopped.message
    );
    assert!(
        stopped
            .message
            .ends_with(" The other rule files in this run were still checked."),
        "{}",
        stopped.message
    );
    assert!(one(json!({ "rule": { "message": "m" } }), 1.0).is_err());
    // What is not text, and a throw that is none of the five kinds, are no finding.
    assert!(one(json!({ "error": 3 }), 1.0).is_err());
    assert!(one(json!({ "config": { "subject": 3, "message": "m" } }), 1.0).is_err());
    assert!(one(json!({ "fault": { "subject": "s", "message": null } }), 1.0).is_err());
    assert!(one(json!({ "other": "x" }), 1.0).is_err());
    // A file named by a folder's path ending in `/` is named by its last part.
    let folder = of("tools/", json!({ "error": "e" }), 1.0).unwrap();
    assert_eq!(folder[0].element, "tools");
}
