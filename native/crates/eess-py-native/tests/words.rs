//! What a finding says to the author of a Python rule, and what it shows of the code (plan 0686, task 43): said in the words of
//! the host that sent the rule, framed by the lines the project's read holds, a cause's advice first in its fix. The recorded
//! cases compare what is found and in TypeScript's words, for a request that names no host is TypeScript's; the words of every
//! recorded rule in Python's are the seam's to hold (`eess-seam`, `tests/seam/py.rs`).
#![expect(
    clippy::unwrap_used,
    reason = "a case runner: it stops on what it cannot read"
)]

use std::path::{Path, PathBuf};

use eess_kernel::report::OutputFormat;
use eess_py_native::judge::{Held, RuleAnswer, rule_request, rule_request_held, terminal_answer};
use serde_json::{Value, json};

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
            "excluding": "excluding", "scriptDirs": "script_dirs",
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
        ) && fix.contains(" This finding cannot be suppressed: not by .warn(), .excluding(), or a `# eess-exclude` comment."),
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
        ("violations", &project),
        OutputFormat::Terminal,
        &cwd,
    );
    std::fs::remove_dir_all(&dir).unwrap();
    let said = said.unwrap();
    assert_eq!(said["suppressions"][0]["comment"], "#", "{said}");
    assert_eq!(said["result"]["violations"].as_array().unwrap().len(), 1);
}
