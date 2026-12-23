//! What the verdict of an eess-py rule rests on (plan 0686, task 42), said beside a green and beside a red: over an empty
//! environment, a project the walk read nothing of, or names no source tells of, a rule may pass, and must say so.
#![expect(
    clippy::unwrap_used,
    reason = "a case runner: it stops on what it cannot read"
)]

use std::path::{Path, PathBuf};

use eess_kernel::report::OutputFormat;
use eess_py_native::judge::{RuleAnswer, rule_request, terminal_answer};
use serde_json::{Value, json};

/// A project of the test's own, each file with its text.
fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("eess-py-rests-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (file, text) in files {
        std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
        std::fs::write(dir.join(file), text).unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

/// The request of the rule of `subject` and `steps` over the project in `dir`, its environment's packages in `site`.
fn the_request(dir: &Path, subject: &str, options: Value, steps: Value) -> Value {
    let mut chain = vec![json!({ "name": subject, "args": [{ "chain": [
        { "name": "project", "args": [options] },
    ] }] })];
    chain.extend(steps.as_array().unwrap().iter().cloned());
    json!({
        "plan": { "chain": chain },
        "environment": {
            "version_info": [3, 12, 0], "sys_path": ["site/site-packages"], "builtin_module_names": ["os", "enum"],
            "frozen_module_names": [], "frozen_package_names": [], "stdlib_module_names": ["os", "enum"],
            "extension_suffixes": [".so"], "meta_path_finders": [], "pth_import_lines": [],
            "builtin_names": ["print"], "named_stdlib_modules": { "os": ["environ"], "enum": ["Enum"] },
        },
        "roots": [{ "path": ".", "reason": "the test's" }],
        "cwd": dir.to_string_lossy(),
    })
}

/// The answer to [`the_request`].
fn asked(dir: &Path, subject: &str, options: Value, steps: Value) -> RuleAnswer {
    let request = the_request(dir, subject, options, steps);
    rule_request(request.as_object().unwrap(), false, &dir.to_string_lossy()).unwrap()
}

/// The texts of `answer`'s notes.
fn notes(answer: &RuleAnswer) -> Vec<&str> {
    answer.notes.iter().map(|note| note.text.as_str()).collect()
}

/// `.should()` and the step `name` with `args`.
fn should(name: &str, args: Value) -> Value {
    json!([{ "name": "should", "args": [] }, { "name": name, "args": args }])
}

#[test]
fn a_green_says_what_was_read_and_in_which_environment() {
    let dir = project(
        "green",
        &[
            (
                "app/a.py",
                "import os\nimport held\nimport absent.sub\nfrom gone import x\nfrom . import b\n",
            ),
            ("app/b.py", "import app.a\n"),
            (".gen/made.py", ""),
            (".git/HEAD", ""),
            (".cache/x.txt", ""),
            ("site/site-packages/held.py", ""),
            ("site/pyvenv.cfg", ""),
        ],
    );
    let answer = asked(
        &dir,
        "calls",
        json!({ "root": "." }),
        should("notCall", json!(["os.environ.get", "print"])),
    );
    let none = asked(
        &dir,
        "calls",
        json!({ "root": "app" }),
        should("notCall", json!(["os.environ"])),
    );
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(answer.said["judged"], true, "{}", answer.said);
    assert!(answer.notes.iter().all(|note| !note.warns));
    assert_eq!(
        notes(&answer),
        [
            format!(
                "read 2 Python files under `{}`; left out `.gen` (a hidden folder, 1 Python file), `site` (a venv: it holds pyvenv.cfg, 1 Python file)",
                dir.display()
            ),
            // `app` is the project's, `os` Python's own, and `held` installed.
            "imports resolved as Python 3.12 does, with the packages in `site/site-packages`: nothing holds 2 of the 5 names the files import (`absent`, `gone`), and a rule needs an environment with every package of the workspace installed to judge what such an import is".to_owned(),
            "not checked of the names a rule asks for: what `os.environ.get` names past `os.environ`".to_owned(),
        ]
    );
    // Nothing left out and nothing missing is said too, for a note that is not there says nothing.
    assert_eq!(
        notes(&none)[0],
        format!("read 2 Python files under `{}`", dir.join("app").display())
    );
    assert_eq!(notes(&none).len(), 2, "{:?}", notes(&none));
}

#[test]
fn an_environment_that_holds_all_the_files_import_says_so() {
    let dir = project(
        "whole",
        &[
            ("app/a.py", "import os\nimport app\n"),
            ("other/b.py", "import (\n"),
        ],
    );
    let answer = asked(
        &dir,
        "modules",
        json!({ "root": "." }),
        should("beFreeOfCycles", json!([])),
    );
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(
        notes(&answer)[1],
        "imports resolved as Python 3.12 does, with the packages in `site/site-packages`: every name the files import is found (2); the imports of 1 Python file that could not be read as Python are not counted"
    );
}

/// An environment whose own finder may find more than its folders hold answers for no package they lack.
#[test]
fn a_package_another_finder_may_find_is_not_said_to_be_missing() {
    let dir = project("finder", &[("app/a.py", "import os\nimport absent\n")]);
    let request = |finders: Value| {
        let mut request = the_request(
            &dir,
            "modules",
            json!({ "root": "." }),
            should("beFreeOfCycles", json!([])),
        );
        request["environment"]["meta_path_finders"] = finders;
        rule_request(request.as_object().unwrap(), false, &dir.to_string_lossy()).unwrap()
    };
    let (own, none) = (request(json!(["AnEditableFinder"])), request(json!([])));
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(
        notes(&own)[1].ends_with(
            ": whether it holds 1 of the 2 names the files import is not known (`absent`)"
        ),
        "{:?}",
        notes(&own)
    );
    assert!(
        notes(&none)[1]
            .contains(": nothing holds 1 of the 2 names the files import (`absent`), and")
    );
}

#[test]
fn a_name_no_source_tells_of_is_disclosed_and_no_finding() {
    let dir = project(
        "compiled",
        &[("app/a.py", ""), ("site/site-packages/fast.so", "")],
    );
    let answer = asked(
        &dir,
        "references",
        json!({ "root": "." }),
        should("notRead", json!(["fast.dumps", "os.environ"])),
    );
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(
        notes(&answer)[2],
        "not checked of the names a rule asks for: whether `fast.dumps` is there, for no source says what `fast` holds"
    );
    // The rule examined no read, which is the kernel's to say; the name is no finding of its own.
    let findings = answer.said["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .all(|f| !f["message"].as_str().unwrap().contains("fast")),
        "{findings:?}"
    );
}

/// A builtin is known by its name alone: what is asked of it past that is no more checked than an attribute of `os.environ`.
#[test]
fn what_is_asked_past_a_builtins_name_is_disclosed() {
    let dir = project("builtin", &[("app/a.py", "print('a')\n")]);
    let answer = asked(
        &dir,
        "calls",
        json!({ "root": "." }),
        should("notCall", json!(["print.nothing", "print"])),
    );
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(
        notes(&answer)[2],
        "not checked of the names a rule asks for: what `print.nothing` names past `print`"
    );
}

/// A note is read beside every run, so it names eight of what it lists and counts the rest.
#[test]
fn a_long_list_is_counted_past_its_eighth() {
    let source: String = (0..10).map(|n| format!("import absent{n}\n")).collect();
    let dir = project("many", &[("app/a.py", &source)]);
    let steps = should("beFreeOfCycles", json!([]));
    let answer = asked(&dir, "modules", json!({ "root": "." }), steps);
    std::fs::remove_dir_all(&dir).unwrap();
    let said = notes(&answer)[1];
    assert!(
        said.contains("nothing holds 10 of the 10 names the files import (`absent0`, ")
            && said.contains("`absent7`, and 2 more), and"),
        "{said}"
    );
}

#[test]
fn a_rule_says_of_how_many_variables_it_asks_no_hint() {
    let dir = project(
        "hints",
        &[(
            "app/a.py",
            "import enum\n__all__ = []\nclass C(enum.Enum):\n    RED = 1\n    BLUE = 2\nplain: int = 3\n",
        )],
    );
    let steps = json!([
        { "name": "should", "args": [] }, { "name": "haveTypeHints", "args": [] },
        { "name": "rule", "args": [{ "id": "app/hints", "because": "read" }] },
    ]);
    let answer = asked(&dir, "variables", json!({ "root": "." }), steps);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(answer.said["findings"], json!([]), "{}", answer.said);
    assert_eq!(
        notes(&answer)[2],
        "`app/hints` asks no hint of 3 of the 4 variables it examined: members of an enumeration, types a call declares, `_`, and names like `__all__`"
    );
}

#[test]
fn a_source_that_loaded_nothing_says_what_the_walk_left_out() {
    let dir = project("nothing", &[(".src/a.py", ""), ("notes.md", "")]);
    let answer = asked(
        &dir,
        "modules",
        json!({ "root": "." }),
        should("beFreeOfCycles", json!([])),
    );
    let (rule, collected, held) = answer
        .judged
        .as_ref()
        .map(|(r, c, p)| (r, c.clone(), p))
        .unwrap();
    let cwd = dir.to_string_lossy().into_owned();
    let at = ("check", &**held, &*answer.notes);
    let said = terminal_answer(rule, collected, at, OutputFormat::Terminal, &cwd);
    std::fs::remove_dir_all(&dir).unwrap();
    let said = said.unwrap();
    let message = said["threw"]["violations"][0]["message"].as_str().unwrap();
    assert!(
        message.ends_with("not the rule. No Python file lies under the project's root `.` but in what the walk leaves out: `.src` (a hidden folder, 1 Python file)."),
        "{message}"
    );
    // A rule that fails says what it rests on after its report.
    let last = said["writes"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .take(2)
        .map(|w| w[1].clone());
    let expected: Vec<Value> = answer
        .notes
        .iter()
        .rev()
        .map(|n| json!(format!("  {}\n", n.text)))
        .collect();
    assert_eq!(last.collect::<Vec<_>>(), expected, "{said}");
}

/// What a Python host's terminal `terminal` hands back of the rule of `subject` and `steps` over `files`: what it said
/// (`violations`: what is left; `check`: what it threw), what it wrote to stderr, and the texts of the run's notes.
fn told(
    name: &str,
    files: &[(&str, &str)],
    (subject, steps): (&str, Value),
) -> (Vec<Value>, String, Vec<String>) {
    let dir = project(name, files);
    let mut request = the_request(&dir, subject, json!({ "root": "." }), steps);
    request["host"] = json!({ "language": "python", "spelling": {
        "resideIn": "reside_in", "haveDecorator": "have_decorator", "catchBroadly": "catch_broadly", "arePublic": "are_public",
        "notCall": "not_call", "notImport": "not_import", "modulesNamed": "modules_named", "excluding": "excluding",
        "expectMissing": "expect_missing", "expectEmpty": "expect_empty", "beFreeOfCycles": "be_free_of_cycles",
        "notBeSilent": "not_be_silent", "haveTypeHints": "have_type_hints", "project": "project", "root": "root",
    } });
    let cwd = dir.to_string_lossy().into_owned();
    let answer = rule_request(request.as_object().unwrap(), false, &cwd).unwrap();
    assert_eq!(answer.said["judged"], true, "{}", answer.said);
    let (rule, collected, held) = answer.judged.unwrap();
    let at = ("violations", &*held, &*answer.notes);
    let said = terminal_answer(&rule, collected, at, OutputFormat::Terminal, &cwd).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let writes = said["writes"].as_array().unwrap().iter();
    let stderr = writes.filter(|w| w[0] == "stderr");
    (
        said["result"]["violations"].as_array().unwrap().clone(),
        stderr.map(|w| w[1].as_str().unwrap()).collect(),
        answer.notes.into_iter().map(|note| note.text).collect(),
    )
}

/// The steps of a rule: its filters, and `.should()` and the condition `name` with `args`.
fn that(filters: Value, name: &str, args: Value) -> Value {
    let mut steps = vec![json!({ "name": "that", "args": [] })];
    let filters = filters.as_array().unwrap().iter();
    steps.extend(filters.map(|f| json!({ "name": f[0], "args": f[1] })));
    steps.extend(should(name, args).as_array().unwrap().iter().cloned());
    json!(steps)
}

/// `steps` of a rule with an id.
fn of_id(steps: Value, id: &str) -> Value {
    let mut steps = steps.as_array().unwrap().clone();
    steps.push(json!({ "name": "rule", "args": [{ "id": id }] }));
    json!(steps)
}

/// What is wrong, and what to do, of the one finding.
fn one(found: &[Value]) -> [&str; 2] {
    assert_eq!(found.len(), 1, "{found:?}");
    ["message", "suggestion"].map(|of| found[0][of].as_str().unwrap())
}

/// A rule that examined nothing says which of its filters kept nothing, of how much, and what to correct (bug 0858).
#[test]
fn a_filter_that_keeps_nothing_is_named() {
    let files = [
        (
            "app/a.py",
            "import app.b\n\n\n@app.b.registered\ndef _one(): ...\n\n\ntry:\n    _one()\nexcept ValueError:\n    pass\n",
        ),
        (
            "app/b.py",
            "def registered(f): return f\ndef register(f): return f\n",
        ),
        (
            "lib/c.py",
            "# eess-exclude app/other: a waiver is none of a rule's comments\nX = 1\n",
        ),
    ];
    let have = should("haveTypeHints", json!([]));
    let have = |filters: Value| that(filters, have[1]["name"].as_str().unwrap(), json!([]));
    let expected = [
        (
            (
                "functions",
                have(json!([["haveDecorator", ["app.b.register"]]])),
            ),
            "none of the 3 functions in the 3 Python files read is decorated with `app.b.register`",
            "correct the name",
        ),
        (
            (
                "functions",
                have(json!([["haveDecorator", ["app.b.register", "print"]]])),
            ),
            "none of the 3 functions in the 3 Python files read is decorated with `app.b.register` or `print`",
            "correct the names",
        ),
        (
            (
                "functions",
                have(json!([["resideIn", ["app/a.py"]], ["arePublic", []]])),
            ),
            "the only function left by `reside_in(\"app/a.py\")` is not one that passes `are_public()`",
            "correct the filter",
        ),
        (
            (
                "exceptHandlers",
                that(json!([["catchBroadly", []]]), "notBeSilent", json!([])),
            ),
            "the only except handler in the 3 Python files read is not one that passes `catch_broadly()`",
            "correct the filter",
        ),
        (
            (
                "exceptHandlers",
                that(json!([["resideIn", ["lib/**"]]]), "notBeSilent", json!([])),
            ),
            "the only except handler in the 3 Python files read is not one that passes `reside_in(\"lib/**\")`",
            "correct the filter",
        ),
        (
            (
                "comments",
                that(json!([["areTypeIgnores", []]]), "haveAReason", json!([])),
            ),
            "the 3 Python files read hold no `type: ignore` comment",
            "give project(root=…) the folder the rule is about",
        ),
    ];
    for (at, (rule, why, mend)) in expected.into_iter().enumerate() {
        let (found, ..) = told(&format!("none-{at}"), &files, rule);
        assert_eq!(
            one(&found),
            [
                format!("{why}, so this rule checked nothing").as_str(),
                format!("If that is how it should be, add .expect_empty(). If not, {mend}. No waiver applies to this.").as_str(),
            ]
        );
    }
}

/// What another thing says of a rule that examined nothing is said alone, and a filter is not blamed for it.
#[test]
fn a_filter_is_not_named_where_something_else_is_why() {
    let rule = |filters: Value| ("functions", that(filters, "haveTypeHints", json!([])));
    let files = [("a.py", "def f(): ...\n"), ("bad.py", "def (\n")];
    let says = |name: &str, filters: Value, begins: &str| {
        let (found, ..) = told(name, &files, rule(filters));
        let [message, _] = one(&found);
        assert!(message.starts_with(begins), "{name}: {message}");
    };
    says(
        "glob",
        json!([["resideIn", ["none/**"]]]),
        "this rule examined zero units — reside_in(\"none/**\") matches no file",
    );
    says(
        "open",
        json!([["haveDecorator", ["print"]]]),
        "`bad.py` cannot be parsed",
    );
}

/// `.expect_missing()` of a module that is there has expired, whatever asks for the name; one of a name that its module does
/// not have holds, and the run says that it rests on it (bug 0857).
#[test]
fn a_declaration_that_a_module_is_missing_expires_where_it_is_there() {
    let files = [
        ("app/a.py", "import app.b\n"),
        ("app/b.py", "def held(): ...\n"),
    ];
    let missing = |name: &str, args: Value, declared: &str| {
        let mut steps = should(name, args).as_array().unwrap().clone();
        steps.push(json!({ "name": "expectMissing", "args": [declared] }));
        json!(steps)
    };
    let calls = |name: &str| ("calls", missing("notCall", json!([name]), name));
    let imports = |name: &str| {
        let target = json!([{ "chain": [{ "name": "modulesNamed", "args": [name] }] }]);
        ("modules", missing("notImport", target, name))
    };
    let (found, ..) = told(
        "missing-module",
        &files,
        (
            "calls",
            json!([
                { "name": "that", "args": [] }, { "name": "resideIn", "args": ["**"] },
                { "name": "should", "args": [] }, { "name": "notCall", "args": ["app.b"] },
                { "name": "expectMissing", "args": ["app.b"] }, { "name": "expectEmpty", "args": [] },
            ]),
        ),
    );
    assert_eq!(
        one(&found),
        [
            "this rule's .expect_missing(\"app.b\") has expired: `app.b` is the module `app.b`.",
            "Remove the declaration. No waiver applies to this."
        ]
    );
    for (at, rule) in [calls("app.b.gone"), imports("app.gone")]
        .into_iter()
        .enumerate()
    {
        let gone = if at == 0 {
            ("app.b.gone", "app.b")
        } else {
            ("app.gone", "app")
        };
        let (_, _, notes) = told(&format!("missing-{at}"), &files, rule);
        assert_eq!(
            notes[2],
            format!(
                "not checked of the names a rule asks for: whether `{}` is meant, which the rule declares missing from `{}`",
                gone.0, gone.1
            )
        );
    }
    // Of what nothing holds the environment's note says enough.
    let (_, _, notes) = told("missing-none", &files, imports("gone"));
    assert_eq!(notes.len(), 2, "{notes:?}");
}

/// A module that a finder of the environment may serve is a module all the same: asked for as a call, it is never declared
/// missing, and what to do is to name what it defines (bug 0914).
#[test]
fn a_module_another_finder_may_serve_is_no_missing_name() {
    let dir = project(
        "served",
        &[("app/a.py", "import absent\n\nabsent.load()\n")],
    );
    let fault = |declared: bool| {
        let mut steps = should("notCall", json!(["absent"]));
        let missing = json!({ "name": "expectMissing", "args": ["absent"] });
        steps
            .as_array_mut()
            .unwrap()
            .extend(declared.then_some(missing));
        let mut request = the_request(&dir, "calls", json!({ "root": "." }), steps);
        request["environment"]["meta_path_finders"] = json!(["AnEditableFinder"]);
        let answer =
            rule_request(request.as_object().unwrap(), false, &dir.to_string_lossy()).unwrap();
        let found = answer.said["findings"].as_array().unwrap();
        assert_eq!(found.len(), 1, "{}", answer.said);
        ["message", "suggestion"].map(|key| found[0][key].as_str().unwrap().to_owned())
    };
    let (asked, declared) = (fault(false), fault(true));
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(
        asked[1].starts_with("Name what the module defines (`absent.…`)."),
        "{asked:?}"
    );
    assert!(!asked[1].contains("xpect"), "{asked:?}");
    assert!(
        declared[0].ends_with("has expired: `absent` is a module that the project imports."),
        "{declared:?}"
    );
}

/// A decorated function is found at its first decorator, shown as far as its `def`, and waived from the line above any line of
/// the two (bug 0859).
#[test]
fn a_decorated_function_is_shown_and_waived_at_its_def() {
    let head = "@print(\n    1,\n    2,\n)\n@print\n@print\n";
    let rule = || {
        (
            "functions",
            of_id(should("haveTypeHints", json!([])), "app/hints"),
        )
    };
    let ask = |name: &str, text: &str| told(name, &[("a.py", text)], rule());
    let (found, ..) = ask("def", &format!("{head}def f(x): ...\n"));
    assert_eq!((&found[0]["line"], found.len()), (&json!(1), 1));
    assert_eq!(
        found[0]["codeFrame"],
        "  > 1 | @print(\n    2 |     1,\n    3 |     2,\n    4 | )\n    5 | @print\n    6 | @print\n    7 | def f(x): ..."
    );
    // A head longer than a frame is shown as any finding is.
    let long = "@print\n".repeat(20);
    let (found, ..) = ask("long", &format!("{long}def f(x): ...\n"));
    assert_eq!(found[0]["codeFrame"].as_str().unwrap().lines().count(), 4);
    let waiver = "# eess-exclude app/hints: read once\n";
    let above = format!("{waiver}{head}def f(x): ...\n");
    let at_the_def = format!("{head}{waiver}def f(x): ...\n");
    let between = format!("@print\n{waiver}@print\ndef f(x): ...\n");
    for (name, text) in [
        ("above", above),
        ("at-the-def", at_the_def),
        ("between", between),
    ] {
        let (found, stderr, _) = ask(name, &text);
        assert_eq!((found, stderr.as_str()), (vec![], ""), "{name}");
    }
    // Inside the function it waives nothing of it.
    let (found, stderr, _) = ask("inside", &format!("def f(x):\n    {waiver}    ...\n"));
    assert_eq!(found.len(), 1);
    assert!(stderr.contains("suppressed nothing"), "{stderr}");
}

/// A waiver that waives nothing says why: it names no rule, another rule, or a reason nobody wrote; each by the path a report
/// names the file by.
#[test]
fn a_waiver_that_waives_nothing_says_why() {
    let rule = || {
        let target = json!([{ "chain": [{ "name": "modulesNamed", "args": ["os"] }] }]);
        ("modules", of_id(should("notImport", target), "app/os"))
    };
    let ask = |name: &str, waiver: &str| {
        told(
            name,
            &[("app/a.py", &format!("X = 1\n{waiver}\nimport os\n"))],
            rule(),
        )
    };
    for (name, waiver, says) in [
        (
            "no-id",
            "# eess-exclude",
            "[eess] The waiver at app/a.py:2 names no rule, so it waives nothing. Fix: write # eess-exclude <rule-id>: <why>, with the id of the rule it is to waive.",
        ),
        (
            "no-id-but-why",
            "# eess-exclude: once",
            "[eess] The waiver at app/a.py:2 names no rule",
        ),
        (
            "no-id-spaced",
            "# eess-exclude : once",
            "[eess] The waiver at app/a.py:2 names no rule",
        ),
        (
            "mistyped",
            "# eess-exclude app/oss, app/sys: once",
            "[eess] The waiver at app/a.py:2 waives nothing of 'app/os', which has a finding there: it names 'app/oss' and 'app/sys'.",
        ),
        (
            "no-colon",
            "# eess-exclude app/os only once",
            "[eess] The waiver at app/a.py:2 waives nothing of 'app/os', which has a finding there: it names 'app/os only once'.",
        ),
        (
            "too-far",
            "# eess-exclude app/os: once\n",
            "[eess] Exclusion comment for 'app/os' at app/a.py:2 suppressed nothing.",
        ),
    ] {
        let (found, stderr, _) = ask(name, waiver);
        assert_eq!(found.len(), 1, "{name}: {found:?}");
        assert!(stderr.starts_with(says), "{name}: {stderr}");
        assert_eq!(stderr.matches("[eess]").count(), 1, "{name}: {stderr}");
    }
    let (_, stderr, _) = ask("stale", "# eess-exclude app/os: once\n");
    assert!(
        stderr
            .trim_end()
            .ends_with("Remove it, or write it above the line it is to waive."),
        "{stderr}"
    );
    // What eess prints where the reason goes is no reason.
    let (found, ..) = ask("unwritten", "# eess-exclude app/os: <why>");
    let [message, _] = one(&found);
    assert!(
        message.starts_with("This exclusion states no reason"),
        "{message}"
    );
    let (found, stderr, _) = ask("waived", "# eess-exclude app/os: once");
    assert_eq!((found, stderr.as_str()), (vec![], ""));
}

/// A rule that declares it finds nothing and found something is told so once.
#[test]
fn an_expired_declaration_is_told_once() {
    let mut steps = should("haveTypeHints", json!([]))
        .as_array()
        .unwrap()
        .clone();
    steps.push(json!({ "name": "expectEmpty", "args": [] }));
    let dir = project("expired", &[("a.py", "def f() -> None: ...\n")]);
    let mut request = the_request(&dir, "functions", json!({ "root": "." }), json!(steps));
    request["host"] =
        json!({ "language": "python", "spelling": { "expectEmpty": "expect_empty" } });
    let cwd = dir.to_string_lossy().into_owned();
    let answer = rule_request(request.as_object().unwrap(), false, &cwd).unwrap();
    let (rule, collected, held) = answer.judged.unwrap();
    let at = ("check", &*held, &*answer.notes);
    let said = terminal_answer(&rule, collected, at, OutputFormat::Terminal, &cwd).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let threw = said["threw"]["violations"].as_array().unwrap();
    assert_eq!(threw.len(), 1, "{said}");
    assert!(
        threw[0]["message"]
            .as_str()
            .unwrap()
            .starts_with("this rule declared .expect_empty()")
    );
}

/// An exclusion that waives nothing says what to do about it.
#[test]
fn an_exclusion_that_waives_nothing_says_to_remove_it() {
    let mut steps = should("haveTypeHints", json!([]))
        .as_array()
        .unwrap()
        .clone();
    steps.push(json!({ "name": "excluding", "args": ["b.g"] }));
    let (_, stderr, _) = told(
        "unused",
        &[("a.py", "def f() -> None: ...\n")],
        ("functions", json!(steps)),
    );
    assert!(
        stderr
            .trim_end()
            .ends_with("it may be stale after a rename. Remove it, or correct it."),
        "{stderr}"
    );
}
