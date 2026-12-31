//! What the verdict of an eess-py rule rests on (plan 0686, task 42), said beside a green and beside a red: over an empty
//! environment, a project the walk read nothing of, or names no source tells of, a rule may pass, and must say so.
#![expect(
    clippy::unwrap_used,
    reason = "a case runner: it stops on what it cannot read"
)]

use std::path::{Path, PathBuf};

use eess_kernel::notes::Note;
use eess_kernel::report::OutputFormat;
use eess_py_native::judge::{Held, RuleAnswer, rule_request, rule_request_held, terminal_answer};
use eess_py_native::project::Bounds;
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
            "frozen_module_names": [], "frozen_package_names": [], "stdlib_module_names": ["os", "enum"], "compiled_classes": {},
            "extension_suffixes": [".so"], "meta_path_finders": [], "pth_import_lines": [],
            "builtin_names": ["print"], "named_stdlib_modules": { "os": ["environ"], "enum": ["Enum"] },
            "compiled_classes": {},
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

/// What `notes` say, each of its rule.
fn texts(notes: &[Note]) -> Vec<String> {
    let said = |note: &Note| note.for_host()["text"].as_str().unwrap().to_owned();
    notes.iter().map(said).collect()
}

/// The texts of `answer`'s notes.
fn notes(answer: &RuleAnswer) -> Vec<String> {
    texts(&answer.notes)
}

/// The rule's own entry, as a program reads it.
fn entry(answer: &RuleAnswer) -> Value {
    let mut notes = answer.notes.iter().map(Note::for_host);
    notes.find_map(|note| note.get("looked").cloned()).unwrap()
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
                "import os\nimport held\nimport absent.sub\nfrom gone import x\nfrom . import b\nprint(os)\n",
            ),
            ("app/b.py", "import app.a\nimport gone\n"),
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
                "read 2 Python files under `{}`; left out `.gen` (a hidden folder, 1 Python file)",
                dir.display()
            ),
            // `app` is the project's, `os` Python's own, and `held` installed.
            "imports resolved as Python 3.12 does, with the packages in `site/site-packages`: nothing holds 2 of the 5 modules the files import (`gone`, `absent`): run the rules where their packages are installed".to_owned(),
            // Where the project's own are looked up, and why there (bug 1080).
            "the project's modules are imported from 1 folder (its roots): `.` (the test's)".to_owned(),
            "`calls should not call 'os.environ.get', 'print'` looked at the only call, in 1 of the 2 Python files read".to_owned(),
            "not checked, so that a misspelling would pass: whether `os.environ` has a `get`".to_owned(),
        ]
    );
    // Nothing left out is said too, for a note that is not there says nothing.
    assert_eq!(
        notes(&none)[0],
        format!("read 2 Python files under `{}`", dir.join("app").display())
    );
    assert_eq!(notes(&none).len(), 4, "{:?}", notes(&none));
}

/// A relative import names no package: `near` is asked of no environment.
#[test]
fn an_environment_that_holds_all_the_files_import_says_so() {
    let dir = project(
        "whole",
        &[
            (
                "app/a.py",
                "import os\nimport app\nfrom .near import here\n",
            ),
            ("app/near.py", "here = 1\n"),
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
        "imports resolved as Python 3.12 does, with the packages in `site/site-packages`: every module the files import is found (2); the imports of 1 Python file that could not be read as Python are not counted"
    );
}

/// Each import is asked by its module's whole name, and what an install would not mend is counted apart.
#[test]
fn each_import_is_asked_by_its_modules_whole_name() {
    let dir = project(
        "names",
        &[
            (
                "app/a.py",
                "from typing import TYPE_CHECKING\nimport space.held\nimport space.other\nimport single.part\nimport assigns.sub\nimport app.made\nimport winreg\nif TYPE_CHECKING:\n    import types_only\n    import both\ntry:\n    import faster\nexcept ImportError:\n    faster = None\n",
            ),
            (
                "app/b.py",
                "import tools.run\nimport both\nimport both.sub\nimport generated\n",
            ),
            // `app.deep.both`, by its full name: `both` is somebody else's.
            ("app/deep/__init__.py", ""),
            ("app/deep/both.py", ""),
            ("scripts/tools/run.py", ""),
            // It means another of its own name, as no module imports itself.
            ("scripts/apart.py", "import apart\n"),
            (".gen/generated.py", ""),
            ("site/site-packages/space/held.py", ""),
            ("site/site-packages/single.py", ""),
            (
                "site/site-packages/assigns/__init__.py",
                "__path__ = __import__('pkgutil').extend_path(__path__, __name__)\n",
            ),
            ("site/pyvenv.cfg", ""),
            ("lib/json.py", ""),
            ("lib/typing.py", ""),
        ],
    );
    let request = |install: Option<&str>| {
        let steps = should("beFreeOfCycles", json!([]));
        let mut request = the_request(&dir, "modules", json!({ "root": "." }), steps);
        let path = json!(["lib", "site/site-packages"]);
        request["environment"]["sys_path"] = path;
        request["environment"]["stdlib_module_names"] = json!(["json", "typing", "winreg"]);
        if let Some(install) = install {
            request["install"] = json!(install);
        }
        notes(&rule_request(request.as_object().unwrap(), false, &dir.to_string_lossy()).unwrap())
    };
    let (said, of_a_workspace) = (request(None), request(Some("uv sync")));
    let mut no_text = the_request(&dir, "modules", json!({}), json!([]));
    no_text["install"] = json!(1);
    let no_text = rule_request(no_text.as_object().unwrap(), false, "/").err();
    assert_eq!(no_text.unwrap(), "`install` that is not a text");
    std::fs::remove_dir_all(&dir).unwrap();
    let (_, said) = said[1].split_once("site-packages`: ").unwrap();
    assert_eq!(
        said,
        "nothing holds 4 of the 14 modules the files import, under 3 names (`both`, `apart`, `space.other`): run the rules where their packages are installed; \
         it is not known whether the environment holds 2 of the 14 modules the files import (`assigns.sub`, `single.part`); \
         counted apart: 3 of the project's own (`app.made`, `generated`, `tools`), 1 for type checkers only (`types_only`), \
         1 in a `try` that catches `ImportError` (`faster`), 1 that this Python's standard library lacks (`winreg`)"
    );
    assert!(
        of_a_workspace[1].contains(
            "`space.other`): run the rules where their packages are installed (`uv sync`); it is not known"
        ),
        "{of_a_workspace:?}"
    );
}

/// "Every" is said where nothing at all is lacking; a file that imports nothing is no evidence of an environment.
#[test]
fn every_module_is_said_to_be_found_only_where_each_is() {
    let of = |name: &str, source: &str| {
        let dir = project(name, &[("app/a.py", source)]);
        let steps = should("beFreeOfCycles", json!([]));
        let answer = asked(&dir, "modules", json!({ "root": "." }), steps);
        std::fs::remove_dir_all(&dir).unwrap();
        notes(&answer)
    };
    let own = of("own", "import os\nimport app.made\n");
    assert!(
        own[1].ends_with(": 1 of the 2 modules the files import are found; counted apart: 1 of the project's own (`app.made`)"),
        "{own:?}"
    );
    let none = of("none", "from . import b\n");
    assert_eq!(
        none[1..],
        [
            "the project's modules are imported from 1 folder (its roots): `.` (the test's)",
            "`modules should be free of cycles` looked at the only Python file read"
        ]
    );
}

/// How much a rule looked at is what its filters keep, of all there is, and in how many of the files.
#[test]
fn a_rule_says_how_much_of_the_project_it_looked_at() {
    let files = [
        ("app/a.py", "print(1)\nprint(2)\n"),
        ("app/b.py", "print(3)\n"),
        ("lib/c.py", "print(4)\n"),
        ("lib/d.py", ""),
    ];
    let steps = |glob: &str| {
        json!([{ "name": "that", "args": [] }, { "name": "resideIn", "args": [glob] },
            { "name": "should", "args": [] }, { "name": "notCall", "args": ["os.abort"] },
            { "name": "rule", "args": [{ "id": "app/calls" }] }])
    };
    let said = |name: &str, glob: &str| {
        let (.., notes) = told(name, &files, ("calls", steps(glob)));
        notes.into_iter().find(|note| note.contains("looked at"))
    };
    assert_eq!(
        said("some", "app/**").unwrap(),
        "`app/calls` looked at 3 of the 4 calls, in 2 of the 4 Python files read"
    );
    assert_eq!(
        said("each", "**").unwrap(),
        "`app/calls` looked at all 4 calls, in 3 of the 4 Python files read"
    );
}

/// What the code itself spells is no name that may be misspelt: one that the rule found used, that its filter kept by, or that
/// the project imports.
#[test]
fn a_name_the_code_spells_is_not_said_to_be_unchecked() {
    let files = [(
        "app/a.py",
        "import os\nimport absent\n\n\n@os.environ.setdefault\ndef f(): ...\n\n\nos.environ.get('A')\n\n\nclass A(os.environ.Held): ...\n",
    )];
    let unchecked = |name: &str, rule: (&str, Value)| {
        let (.., notes) = told(name, &files, rule);
        let said: Vec<String> = notes
            .into_iter()
            .filter(|n| n.starts_with("not checked"))
            .collect();
        said.join("|")
    };
    let calls = (
        "calls",
        should("notCall", json!(["os.environ.get", "os.environ.gett"])),
    );
    assert_eq!(
        unchecked("used", calls),
        "not checked, so that a misspelling would pass: whether `os.environ` has a `gett`"
    );
    let hints = |names: Value| {
        (
            "functions",
            that(
                json!([["haveDecorator", names]]),
                "haveTypeHints",
                json!([]),
            ),
        )
    };
    assert_eq!(
        unchecked("filtered", hints(json!(["os.environ.setdefault"]))),
        ""
    );
    // A filter that keeps nothing proves nothing of its name.
    assert_eq!(
        unchecked("kept-none", hints(json!(["os.environ.b"]))),
        "not checked, so that a misspelling would pass: whether `os.environ` has a `b`"
    );
    // Of two names either may be the one that kept something.
    assert_eq!(
        unchecked(
            "filtered-by-two",
            hints(json!(["os.environ.setdefault", "os.environ.b"]))
        ),
        "not checked, so that a misspelling would pass: whether `os.environ` has a `setdefault`; whether `os.environ` has a `b`"
    );
    // A class that extends the name has it above it, and of two names either may be the one.
    let extends = |names: Value| ("classes", should("extend", names));
    assert_eq!(
        unchecked("extended", extends(json!(["os.environ.Held"]))),
        ""
    );
    assert_eq!(
        unchecked(
            "extended-by-one",
            extends(json!(["os.environ.Held", "os.environ.Hold"]))
        ),
        "not checked, so that a misspelling would pass: whether `os.environ` has a `Held`; whether `os.environ` has a `Hold`"
    );
    let mut imports = should(
        "notImport",
        json!([{ "chain": [{ "name": "modulesNamed", "args": ["absent"] }] }]),
    );
    let missing = json!({ "name": "expectMissing", "args": ["absent"] });
    imports.as_array_mut().unwrap().push(missing);
    assert_eq!(unchecked("imported", ("modules", imports)), "");
}

/// An environment whose own finder may find more than its folders hold answers for no package they lack.
/// A package that no folder holds is said to be so, with what to do, though something of the environment's own might serve it:
/// a line of a `.pth` file that starts a tool is in nearly every environment that develops, and serves nothing.
#[test]
fn a_package_another_finder_may_find_is_not_said_to_be_missing() {
    let dir = project("finder", &[("app/a.py", "import os\nimport absent\n")]);
    let request = |[finders, lines, files]: [Value; 3]| {
        let mut request = the_request(
            &dir,
            "modules",
            json!({ "root": "." }),
            should("beFreeOfCycles", json!([])),
        );
        request["install"] = json!("uv sync");
        request["environment"]["meta_path_finders"] = finders;
        request["environment"]["pth_import_lines"] = lines;
        request["environment"]["pth_import_files"] = files;
        let answer = rule_request(request.as_object().unwrap(), false, &dir.to_string_lossy());
        let said = notes(&answer.unwrap()).swap_remove(1);
        said.split_once("site-packages`: ").unwrap().1.to_owned()
    };
    let none = || json!([]);
    let said = [
        [none(), none(), none()],
        [
            none(),
            json!(["import sys; start()"]),
            json!(["a1_coverage.pth"]),
        ],
        [json!(["AnEditableFinder"]), none(), none()],
        [
            json!(["One", "Two"]),
            json!(["import a", "import b", "import c"]),
            json!(["a.pth", "b.pth"]),
        ],
        // A host that gives the lines alone.
        [none(), json!(["import a"]), none()],
    ]
    .map(request);
    std::fs::remove_dir_all(&dir).unwrap();
    let run = "run the rules where their packages are installed (`uv sync`)";
    let served = |by: &str| {
        format!(
            "no folder holds 1 of the 2 modules the files import (`absent`), and whether {by} serves it is not known: {run}"
        )
    };
    assert_eq!(
        said,
        [
            format!("nothing holds 1 of the 2 modules the files import (`absent`): {run}"),
            served("what `a1_coverage.pth` runs"),
            served("the import finder `AnEditableFinder`"),
            served("the import finder `One`, the import finder `Two`, what `a.pth` runs or 1 more"),
            served("what a `.pth` line runs"),
        ]
    );
}

/// What is counted apart is so where a line of a `.pth` file runs too: that line is no reason to think a name another's.
#[test]
fn a_start_up_line_leaves_what_is_counted_apart_so() {
    let dir = project(
        "startup",
        &[
            (
                "app/a.py",
                "from typing import TYPE_CHECKING\nimport app.made\nimport tools\nimport os.path\nif TYPE_CHECKING:\n    import types_only\ntry:\n    import faster\nexcept ImportError:\n    faster = None\n",
            ),
            ("scripts/tools.py", ""),
            ("lib/typing.py", ""),
        ],
    );
    let mut request = the_request(
        &dir,
        "modules",
        json!({ "root": "." }),
        should("beFreeOfCycles", json!([])),
    );
    let environment = &mut request["environment"];
    environment["sys_path"] = json!(["lib", "site/site-packages"]);
    environment["pth_import_lines"] = json!(["import sys; start()"]);
    environment["pth_import_files"] = json!(["a1_coverage.pth"]);
    let answer = rule_request(request.as_object().unwrap(), false, &dir.to_string_lossy());
    std::fs::remove_dir_all(&dir).unwrap();
    let said = notes(&answer.unwrap()).swap_remove(1);
    assert_eq!(
        said.split_once("site-packages`: ").unwrap().1,
        "2 of the 6 modules the files import are found; counted apart: 2 of the project's own (`app.made`, `tools`), \
         1 for type checkers only (`types_only`), 1 in a `try` that catches `ImportError` (`faster`)"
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
        notes(&answer)[3],
        "not checked, so that a misspelling would pass: whether `fast` has a `dumps`, which its source alone does not say"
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
        should(
            "notCall",
            json!(["print.nothing", "builtins.print.deep", "print"]),
        ),
    );
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(
        notes(&answer)[3],
        "not checked, so that a misspelling would pass: whether `print` has a `nothing`; whether `print` has a `deep`"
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
    let said = &notes(&answer)[1];
    assert!(
        said.contains("nothing holds 10 of the 10 modules the files import (`absent0`, ")
            && said.contains("`absent7`, and 2 more): run"),
        "{said}"
    );
}

/// A class that the rule names an enumeration, and that nothing here holds, is taken for one on the rule's word: how often, by which
/// name, is said beside the verdict and on the rule's entry. A base may be either of two; what a call gives counts where it gives a
/// member; one that no class is under is told of too; and one that is held is not on the rule's word.
#[test]
fn a_rule_says_which_class_it_takes_for_an_enumeration_on_its_word() {
    let source = "from gone import Choices, Numbers, Others\nimport enum\n\
        class A(Choices):\n    ONE = 1\n    TWO = 2\n\
        class B(Numbers):\n    ONE = 1\n\
        class C(Others):\n    ONE = enum.auto()\n\
        class D(enum.Enum):\n    ONE = 1\n\
        if A:\n    from enum import Enum as Either\nelse:\n    from gone import Choices as Either\n\
        class E(Either):\n    ONE = 1\n\
        if A:\n    from gone import Choices as Two\nelse:\n    from gone import Others as Two\n\
        class F(Two):\n    ONE = 1\n";
    let held = "import enum\nclass Kind(enum.Enum): ...\n";
    let files = [
        ("app/a.py", source),
        ("site/site-packages/held.py", held),
        ("site/pyvenv.cfg", ""),
    ];
    let dir = project("on-its-word", &files);
    let names = json!([
        "gone.Choices",
        "gone.Numbers",
        "gone.Others",
        "gone.Never",
        "held.Kind"
    ]);
    let steps = json!([
        { "name": "should", "args": [] }, { "name": "haveTypeHints", "args": [{ "enumerations": names }] },
        { "name": "rule", "args": [{ "id": "app/hints", "because": "read" }] },
    ]);
    let answer = asked(&dir, "variables", json!({ "root": "." }), steps);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(answer.said["findings"], json!([]), "{}", answer.said);
    assert_eq!(
        notes(&answer).last().map(String::as_str),
        Some(
            "`app/hints` takes a class for an enumeration on the rule's word, for nothing in this environment holds it, and asks its members no hint: `gone.Choices` (4), `gone.Never` (0), `gone.Numbers` (1), `gone.Others` (2)"
        )
    );
    let counts = json!({ "gone.Choices": 4, "gone.Never": 0, "gone.Numbers": 1, "gone.Others": 2 });
    assert_eq!(entry(&answer)["declaredMissing"], counts);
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
        notes(&answer)[3..],
        [
            "`app/hints` looked at all 4 variables, in the Python file read",
            "`app/hints` asks no hint of 3 of the 4 variables it examined: members of an enumeration, types a call declares, `_`, and names like `__all__`",
        ]
    );
}

/// A pass that rests on a declaration names it: each import that the rule passes because it declares the name missing is
/// counted beside the verdict, by the name declared (plan 0686, task 92). A rule that declares nothing says nothing of it.
#[test]
fn a_rule_says_which_imports_it_passed_as_declared_missing() {
    let dir = project(
        "declared",
        &[(
            "app/a.py",
            "import MySQLdb\nimport MySQLdb.cursors\nimport psycopg2\n",
        )],
    );
    let stdlib = json!({ "chain": [{ "name": "stdlib", "args": [] }] });
    let steps = |declared: Value| {
        let mut steps = vec![
            json!({ "name": "should", "args": [] }),
            json!({ "name": "notImport", "args": [stdlib.clone()] }),
        ];
        steps.extend(declared.as_array().unwrap().iter().cloned());
        steps.push(json!({ "name": "rule", "args": [{ "id": "app/no-stdlib" }] }));
        Value::from(steps)
    };
    let declared = json!([{ "name": "expectMissing", "args": ["MySQLdb", "psycopg2"] }]);
    let answer = asked(&dir, "modules", json!({ "root": "." }), steps(declared));
    assert_eq!(answer.said["findings"], json!([]), "{}", answer.said);
    let said = notes(&answer);
    let of_it = "`app/no-stdlib`: a condition let an import by 3 times on what the rule declares missing: `MySQLdb` (2), `psycopg2` (1)";
    assert!(said.iter().any(|note| note == of_it), "{said:?}");
    // The run's line of what is declared has what no import was let by on, and this rule has none.
    let line = "the rules declare missing";
    assert!(!said.iter().any(|note| note.contains(line)), "{said:?}");
    // A program reads it on the rule's own entry, and a rule that rests on no declaration has no such member.
    assert_eq!(
        entry(&answer)["declaredMissing"],
        json!({ "MySQLdb": 2, "psycopg2": 1 })
    );
    let undeclared = asked(&dir, "modules", json!({ "root": "." }), steps(json!([])));
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(undeclared.said["findings"].as_array().unwrap().len(), 3);
    assert!(entry(&undeclared).get("declaredMissing").is_none());
    let said = notes(&undeclared);
    assert!(
        !said.iter().any(|note| note.contains("declares missing")),
        "{said:?}"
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
    let last = said["writes"].as_array().unwrap().last().unwrap();
    // No file, so no import: what was read, where modules would be looked up, and that the rule looked at nothing.
    let read = format!(
        "  {}\n  {}\n  `modules should be free of cycles` looked at no Python files read\n",
        answer.notes[0].text, answer.notes[1].text
    );
    assert!(last[1].as_str().unwrap().ends_with(&read), "{said}");
    assert!(read.starts_with("  read 0 Python files under "), "{read}");
}

/// A project of one `.py` file and of what else is Python: each of these runs, or is compiled, and imports `socket` (bug 0931).
const NOT_PY: &[(&str, &str)] = &[
    ("app/a.py", "import run\n"),
    ("app/c.ipynb", "{}"),
    ("app/b.ipynb", "{}"),
    ("app/d.ipynb", "{}"),
    ("app/e.ipynb", "{}"),
    ("app/fast.pyx", "import socket\n"),
    ("app/gui.pyw", "import socket\n"),
    // Its first line is as long as a virtual environment writes it.
    (
        "app/run",
        "#!/home/somebody/work/shop/.venv/bin/python3\nimport socket\n",
    ),
    // No script of Python's: another program's, one that names Python below its first line, a text.
    ("app/start", "#!/bin/sh\nexec python3 -m app\n"),
    ("app/LICENSE", "python\n"),
    ("app/a.pyi", "VALUE: int\n"),
    ("app/run.txt", "#!/usr/bin/env python3\n"),
];

/// What holds Python and is no `.py` file is judged by no rule, so a green says that it was not read: each kind with its count
/// and the first three of its files, and in `leftOut` each file with why. What the project's `ignore`
/// names is said as its `.py` files are.
#[test]
fn a_green_says_what_is_python_and_was_not_read() {
    let dir = project("not-py", NOT_PY);
    let of = |options: Value| {
        let target = json!([{ "chain": [{ "name": "modulesNamed", "args": ["enum"] }] }]);
        asked(&dir, "modules", options, should("notImport", target))
    };
    let all = of(json!({ "root": "." }));
    let some = of(json!({ "root": ".", "ignore": ["**/*.ipynb", "app/run"] }));
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(all.said["findings"], json!([]), "{}", all.said);
    assert_eq!(
        notes(&all)[0],
        format!(
            "read 1 Python file under `{}`; not read, for eess-py reads only `.py` files: 4 notebooks (`app/b.ipynb`, `app/c.ipynb`, `app/d.ipynb`, and 1 more), 1 Cython source (`app/fast.pyx`), 1 `.pyw` file (`app/gui.pyw`), 1 script whose first line names Python (`app/run`)",
            dir.display()
        )
    );
    let only = "eess-py reads only `.py` files";
    assert_eq!(
        all.said["leftOut"].as_array().unwrap()[3..],
        [
            json!({ "path": "app/e.ipynb", "reason": format!("a notebook: {only}") }),
            json!({ "path": "app/fast.pyx", "reason": format!("a Cython source: {only}") }),
            json!({ "path": "app/gui.pyw", "reason": format!("a `.pyw` file: {only}") }),
            json!({ "path": "app/run", "reason": format!("a script whose first line names Python: {only}") }),
        ]
    );
    // A script is no module, so what imports its name asks for a package of somebody else's.
    for asked in [&all, &some] {
        let imports = &notes(asked)[1];
        assert!(
            imports.contains("nothing holds 1 of the 1 modules the files import (`run`)"),
            "{imports}"
        );
    }
    let some = &notes(&some)[0];
    let begins = "; left out `**/*.ipynb` (the project's ignore, 4 Python files), `app/run` (the project's ignore, 1 Python file); not read";
    let ends = "files: 1 Cython source (`app/fast.pyx`), 1 `.pyw` file (`app/gui.pyw`)";
    assert!(some.contains(begins) && some.ends_with(ends), "{some}");
}

/// A project of nothing else, and a rule of absence about nothing else: neither is a project, or a place, with no Python in it.
#[test]
fn a_rule_about_python_that_is_not_read_is_no_pass() {
    let (nothing, ..) = told(
        "only-not-py",
        &NOT_PY[1..],
        ("modules", should("beFreeOfCycles", json!([]))),
    );
    let [_, message] = one(&nothing);
    assert!(
        message.contains("No Python file lies under the project's root `.`; not read, for eess-py reads only `.py` files: 4 notebooks ("),
        "{message}"
    );
    let absent = |glob: &str, options: Value| {
        let steps = that(json!([["resideIn", [glob]]]), "notExist", json!([]));
        told_of("absent-not-py", NOT_PY, |_| (options, ("calls", steps))).0
    };
    let whole = || json!({ "root": "." });
    let script = absent("app/r*", whole());
    assert!(
        one(&script)[0].contains("it matches no `.py` file, and eess-py reads only those: it matches `app/run`, a script whose first line names Python, so nothing can be said of what is there"),
        "{script:?}"
    );
    let several = absent("app/{b.ipynb,gui.pyw,run}", whole());
    assert!(
        one(&several)[0].contains(
            "it matches `app/b.ipynb`, a notebook, and 2 more that are not read, so nothing"
        ),
        "{several:?}"
    );
    // What the project's `ignore` leaves out is there all the same, as a `.py` file it leaves out is.
    let left_out = absent("app/r*", json!({ "root": ".", "ignore": ["app/run"] }));
    assert!(
        one(&left_out)[0].contains("it matches 1 Python file the project's ignore leaves out"),
        "{left_out:?}"
    );
    // What it says to do clears it, and clears no other rule, so none is told it; and a script of another program is no
    // Python, so its absence holds.
    let ends = "a rule about `.py` files alone has a glob that ends in `.py`";
    assert!(one(&script)[0].contains(ends), "{script:?}");
    let forbidden = json!([{ "chain": [{ "name": "modulesNamed", "args": ["enum"] }] }]);
    let files = json!([{ "chain": [{ "name": "files", "args": ["app/r*"] }] }]);
    for steps in [
        that(
            json!([["doNotResideIn", ["app/r*"]]]),
            "notImport",
            forbidden.clone(),
        ),
        that(json!([["resideIn", ["app/r*"]]]), "notImport", forbidden),
        should("notImport", files),
    ] {
        let (found, ..) = told("other-not-py", NOT_PY, ("modules", steps));
        let message = found[0]["message"].as_str().unwrap();
        assert!(
            message.contains("it matches `app/run`, a script whose first line names Python"),
            "{message}"
        );
        assert!(!message.contains(ends), "{message}");
    }
    assert_eq!(absent("app/r*.py", whole()), Vec::<Value>::new());
    assert_eq!(absent("app/start", whole()), Vec::<Value>::new());
}

/// A file whose name has no suffix and that cannot be read may be a script of Python's, so it is said, and a rule of absence over
/// it is no pass. The superuser reads a file of any mode, so this says nothing where he runs it: `unread.rs` asks it of the bytes.
#[cfg(unix)]
#[test]
fn a_file_with_no_suffix_that_cannot_be_read_is_said() {
    use std::os::unix::fs::PermissionsExt;
    let files = [
        ("app/a.py", "VALUE = 1\n"),
        ("app/run", "#!/usr/bin/env python3\n"),
    ];
    let readable = std::cell::Cell::new(false);
    let closed = |dir: &Path| {
        let run = dir.join("app/run");
        std::fs::set_permissions(&run, std::fs::Permissions::from_mode(0o000)).unwrap();
        readable.set(std::fs::read(&run).is_ok());
        json!({ "root": "." })
    };
    let forbidden = json!([{ "chain": [{ "name": "modulesNamed", "args": ["enum"] }] }]);
    let steps = should("notImport", forbidden);
    let ((found, _, notes), left_out) = told_on(Held::default(), "closed", &files, |dir| {
        (closed(dir), ("modules", steps))
    });
    if readable.get() {
        eprintln!("skipped: a file no one may read, as a user other than root");
        return;
    }
    assert_eq!(found, Vec::<Value>::new());
    assert!(
        notes[0].ends_with("; not read, for eess-py reads only `.py` files: 1 file with no suffix that cannot be read (`app/run`)"),
        "{}",
        notes[0]
    );
    assert_eq!(
        left_out,
        json!([{ "path": "app/run", "reason": "a file with no suffix that cannot be read: eess-py reads only `.py` files" }])
    );
    let absent = that(json!([["resideIn", ["app/r*"]]]), "notExist", json!([]));
    let (found, ..) = told_of("closed", &files, |dir| (closed(dir), ("calls", absent)));
    assert!(
        one(&found)[0].contains("it matches `app/run`, a file with no suffix that cannot be read, so nothing can be said"),
        "{found:?}"
    );
}

/// A folder left out is said with how many `.py` files it holds, one that is passed through to a folder the rule names as any
/// other: a script beside the way is none of them.
#[test]
fn a_script_beside_the_way_is_no_python_file_of_the_folder() {
    let files = [
        ("app/a.py", "VALUE = 1\n"),
        (".tools/named/x.py", ""),
        (".tools/m.py", ""),
        (".tools/helper", "#!/usr/bin/env python3\n"),
    ];
    let dir = project("beside", &files);
    let options = json!({ "root": ".", "scriptDirs": [".tools/named"] });
    let steps = should("beFreeOfCycles", json!([]));
    let mut request = the_request(&dir, "modules", options, steps);
    let named = json!({ "path": ".tools/named", "reason": "the test's" });
    request["roots"].as_array_mut().unwrap().push(named);
    let at = dir.to_string_lossy();
    let answer = rule_request(request.as_object().unwrap(), false, &at).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let notes = notes(&answer);
    assert!(notes[0].starts_with("read 2 Python files"), "{}", notes[0]);
    assert!(
        notes[0]
            .ends_with("the walk enters it only toward a folder the rule names, 1 Python file)"),
        "{}",
        notes[0]
    );
}

/// A rule that only warns says what it rests on after what it found, as one that fails does; where it found nothing it writes
/// nothing at all.
#[test]
fn a_rule_that_warns_of_a_finding_says_what_it_rests_on() {
    let warned = |name: &str, source: &str| {
        let dir = project(name, &[("a.py", source)]);
        let target = json!([{ "chain": [{ "name": "modulesNamed", "args": ["os"] }] }]);
        let answer = asked(
            &dir,
            "modules",
            json!({ "root": "." }),
            should("notImport", target),
        );
        let (rule, collected, held) = answer.judged.unwrap();
        let (at, cwd) = (("warn", &*held, &*answer.notes), dir.to_string_lossy());
        let said = terminal_answer(&rule, collected, at, OutputFormat::Terminal, &cwd).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(said["threw"].is_null(), "{said}");
        let writes = said["writes"].as_array().unwrap().iter();
        writes
            .map(|w| w[1].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let [found] = &warned("warned", "import os\n")[..] else {
        panic!("a host warns of each write, so it is one")
    };
    let of = |text: &str| found.find(text).unwrap();
    assert!(
        of("`import os` imports `os`") < of("\n  read 1 Python file under "),
        "{found}"
    );
    assert_eq!(warned("warned-of-none", "import enum\n"), [""; 0]);
}

/// What a Python host's terminal `terminal` hands back of the rule of `subject` and `steps` over `files`: what it said
/// (`violations`: what is left; `check`: what it threw), what it wrote to stderr, and the texts of the run's notes.
fn told(
    name: &str,
    files: &[(&str, &str)],
    rule: (&str, Value),
) -> (Vec<Value>, String, Vec<String>) {
    told_of(name, files, |_| (json!({ "root": "." }), rule))
}

/// As [`told`], of the rule and the project's options that `rule` makes of the project's folder.
fn told_of<'r>(
    name: &str,
    files: &[(&str, &str)],
    rule: impl FnOnce(&Path) -> (Value, (&'r str, Value)),
) -> (Vec<Value>, String, Vec<String>) {
    told_on(Held::default(), name, files, rule).0
}

/// As [`told_of`], on the handle `held`, with the answer's `leftOut` beside what is told.
fn told_on<'r>(
    mut held: Held,
    name: &str,
    files: &[(&str, &str)],
    rule: impl FnOnce(&Path) -> (Value, (&'r str, Value)),
) -> ((Vec<Value>, String, Vec<String>), Value) {
    let dir = project(name, files);
    let (options, (subject, steps)) = rule(&dir);
    let mut request = the_request(&dir, subject, options, steps);
    request["host"] = json!({ "language": "python", "spelling": {
        "resideIn": "reside_in", "haveDecorator": "have_decorator", "catchBroadly": "catch_broadly", "arePublic": "are_public",
        "notCall": "not_call", "notImport": "not_import", "modulesNamed": "modules_named", "excluding": "excluding",
        "expectMissing": "expect_missing", "expectEmpty": "expect_empty", "beFreeOfCycles": "be_free_of_cycles",
        "notBeSilent": "not_be_silent", "haveTypeHints": "have_type_hints", "project": "project", "root": "root",
    } });
    let cwd = dir.to_string_lossy().into_owned();
    let answer = rule_request_held(request.as_object().unwrap(), false, &cwd, &mut held).unwrap();
    assert_eq!(answer.said["judged"], true, "{}", answer.said);
    let left_out = answer.said["leftOut"].clone();
    let (rule, collected, held) = answer.judged.unwrap();
    let at = ("violations", &*held, &*answer.notes);
    let said = terminal_answer(&rule, collected, at, OutputFormat::Terminal, &cwd).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let writes = said["writes"].as_array().unwrap().iter();
    let stderr = writes.filter(|w| w[0] == "stderr");
    let told = (
        said["result"]["violations"].as_array().unwrap().clone(),
        stderr.map(|w| w[1].as_str().unwrap()).collect(),
        texts(&answer.notes),
    );
    (told, left_out)
}

/// A handle that reads a folder its walk leaves out up to `counted` entries for the note's count, and up to `walked`
/// for what a dead glob matches there.
fn reading_up_to(counted: i64, walked: i64) -> Held {
    Held::default().reading_left_out_up_to(Bounds { counted, walked })
}

/// What a walk leaves out is another's and may be of any size, so it is read up to a bound (plan 0686, task 107; ADR-016).
/// Past the bound of the count, the note says that the folder holds more and was not counted, the answer names the bound
/// and no count, and nothing is red: no verdict rests on the count.
#[test]
fn a_folder_left_out_past_the_bound_is_not_counted_and_says_so() {
    let files = [
        ("app/a.py", "def f() -> None: ...\n"),
        (".gen/one.py", ""),
        (".gen/two.py", ""),
        (".gen/deep/three.py", ""),
        (".gen/notes.txt", ""),
    ];
    let rule = || ("functions", should("haveTypeHints", json!([])));
    let asked = |name: &str, counted: i64| {
        let held = reading_up_to(counted, Bounds::default().walked);
        told_on(held, name, &files, |_| (json!({ "root": "." }), rule()))
    };
    // Five entries: four in `.gen`, one in `.gen/deep`.
    let ((found, _, notes), left_out) = asked("bound-within", 5);
    assert!(found.is_empty(), "{found:?}");
    assert!(
        notes[0].ends_with("; left out `.gen` (a hidden folder, 3 Python files)"),
        "{notes:?}"
    );
    assert_eq!(
        left_out,
        json!([{ "path": ".gen", "reason": "a hidden folder", "files": 3 }])
    );
    let ((found, _, notes), left_out) = asked("bound-past", 4);
    assert!(found.is_empty(), "{found:?}");
    assert!(
        notes[0].ends_with("; left out `.gen` (a hidden folder, more than 4 entries, not counted)"),
        "{notes:?}"
    );
    assert_eq!(
        left_out,
        json!([{ "path": ".gen", "reason": "a hidden folder", "moreThan": 4 }])
    );
}

/// A rule of absence turns on what its dead glob matches in a folder the walk leaves out, so that walk may not run out
/// into a pass (ADR-016 clause 1; spike 1026). Every folder left out is walked for a dead glob, however the glob is
/// written (the gate that skipped a walk by the glob's text is out, bug 1055): within its bound the walk says what it
/// found, as before; past it the glob is at fault, for what it may match there was not read, and the rule is red.
#[test]
fn a_rule_of_absence_is_red_where_the_walk_of_a_folder_left_out_gives_up() {
    let files = [
        ("app/a.py", "def f() -> None: ...\n"),
        ("env/pyvenv.cfg", ""),
        ("env/lib/quiet.py", "x = 1\n"),
        ("env/lib/notes.txt", ""),
    ];
    let absent = |glob: &str| {
        let filters = json!([["resideIn", [glob]], ["catchBroadly", []]]);
        ("exceptHandlers", that(filters, "notExist", json!([])))
    };
    let asked = |name: &str, glob: &str, walked: i64| {
        let held = reading_up_to(Bounds::default().counted, walked);
        let (told, _) = told_on(held, name, &files, |_| {
            (json!({ "root": "." }), absent(glob))
        });
        told.0
    };
    // Four entries under `env`: two of its own and two in `env/lib`. Within the bound the walk says what is there.
    let found = asked("absence-within", "env/**", 4);
    let [message, _] = one(&found);
    assert!(
        message.contains("it matches 1 Python file in `env`, which the walk leaves out"),
        "{message}"
    );
    // Within it, a glob that matches nothing there names what is not there, which is what the rule asserts: green.
    assert!(asked("absence-read", "app/**/legacy.py", 4).is_empty());
    // Past it, the glob may match what was not read: the rule is red, and says what to do. So it is for every glob that
    // matches no file read, whatever folder it begins with: none is told from its text to match nothing there.
    for (name, glob) in [
        ("absence-past", "env/**"),
        ("absence-one-folder", "app/**/legacy.py"),
        ("absence-elsewhere", "gone/**"),
        ("absence-anywhere", "**/gone/**"),
        ("absence-bar", "gone/**|env/**"),
    ] {
        let found = asked(name, glob, 3);
        let [message, _] = one(&found);
        assert!(
            message.contains(
                "it may match files in `env`, which the walk leaves out (a venv: it holds pyvenv.cfg) and which holds more than 3 entries, so it was not read: a glob that matches no file eess-py reads is looked for in every folder the walk leaves out, however it is written, so where the rule is about what code does, select by a glob that matches files eess-py reads and narrow it by a filter that is no path; a rule about a path that must stay gone cannot be written beside such a folder yet, and is red for as long as `env` holds that many entries"
            ),
            "{glob}: {message}"
        );
        assert_eq!(found[0]["bypassFilters"], true, "{found:?}");
    }
    // What the finding says to do clears a rule about what code does: a glob that matches a file read is not looked for in
    // what is left out, however little of it may be read, and the rule of absence is green on what `catch_broadly` keeps.
    assert!(asked("absence-by-a-live-glob", "app/**", 0).is_empty());
    // And, as it says, it does not clear a rule about a path that must stay gone: narrowed by a second glob, that glob is
    // diagnosed on its own, and the rule is red by the same sentence.
    let two = json!([["resideIn", ["app/**"]], ["resideIn", ["app/**/legacy.py"]]]);
    let (told, _) = told_on(
        reading_up_to(Bounds::default().counted, 3),
        "absence-by-two-globs",
        &files,
        |_| {
            (
                json!({ "root": "." }),
                ("modules", that(two, "notExist", json!([]))),
            )
        },
    );
    let [message, _] = one(&told.0);
    assert!(
        message.contains("reside_in(\"app/**/legacy.py\")")
            && message.contains(
                "a rule about a path that must stay gone cannot be written beside such a folder yet"
            ),
        "{message}"
    );
}

/// The findings of a rule over the modules of a project of `files` whose one source root is `src`.
fn told_from_src(name: &str, files: &[(&str, &str)], steps: Value) -> Vec<Value> {
    let dir = project(name, files);
    let mut request = the_request(&dir, "modules", json!({ "root": "." }), steps);
    request["roots"] = json!([{ "path": "src", "reason": "the test's" }]);
    let cwd = dir.to_string_lossy().into_owned();
    let answer = rule_request(request.as_object().unwrap(), false, &cwd).unwrap();
    let (rule, collected, held) = answer.judged.unwrap();
    let at = ("violations", &*held, &*answer.notes);
    let said = terminal_answer(&rule, collected, at, OutputFormat::Terminal, &cwd).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    said["result"]["violations"].as_array().unwrap().clone()
}

/// A project whose code moved into `src` says that nothing is to be at the old place by the text that an import is written by, so a
/// rule of absence stands where its glob is written from a source root, as it did before targets were told of that (bug 1264).
#[test]
fn a_rule_of_absence_stands_where_the_code_has_moved_into_the_source_root() {
    let moved = ("src/shop/legacy/db.py", "x = 1\n");
    let absent = |name: &str, glob: &str, beside: &[(&str, &str)]| {
        let steps = that(json!([["resideIn", [glob]]]), "notExist", json!([]));
        told_from_src(name, &[&[moved], beside].concat(), steps)
    };
    for (name, glob) in [
        ("moved-whole", "shop/**"),
        ("moved-folder", "shop/legacy"),
        ("moved-module", "shop.legacy"),
        ("moved-braces", "{shop,lib}/**"),
    ] {
        assert!(absent(name, glob, &[]).is_empty(), "{glob}");
    }
    let half = absent(
        "moved-half",
        "{shop,lib}/legacy/**",
        &[("lib/legacy/a.py", "")],
    );
    let [message, _] = one(&half);
    assert_eq!(message, "`lib/legacy/a.py` should not exist");
    let text = [("shop/legacy/README.md", "gone\n")];
    assert!(absent("moved-text", "shop/legacy/**", &text).is_empty());
    // What is at the old place is found, and a module's name of it is no glob, whatever `src` has by that name.
    let again = [("shop/legacy/old.py", "")];
    let found = absent("moved-back", "shop/legacy/**", &again);
    assert_eq!(one(&found)[0], "`shop/legacy/old.py` should not exist");
    let found = absent("moved-name", "shop.legacy", &again);
    let [message, _] = one(&found);
    assert!(
        message.contains("it is a module's name, and a glob is a path from the project's root: write 'shop/legacy/**'"),
        "{message}"
    );
}

/// A target that is written from a source root is at fault, declared missing or not, and a text at the old place, which the glob
/// matches, makes it no name of what is not there.
#[test]
fn a_target_written_from_a_source_root_is_told_beside_a_text_at_the_old_place() {
    let moved = ("src/shop/legacy/db.py", "x = 1\n");
    let glob = "shop/legacy/**";
    let ban = json!([
        { "name": "should", "args": [] },
        { "name": "notImport", "args": [{ "chain": [{ "name": "files", "args": [glob] }] }] },
    ]);
    let mut declared = ban.as_array().unwrap().clone();
    declared.push(json!({ "name": "expectMissing", "args": [glob] }));
    for (name, beside) in [
        ("root-alone", None),
        ("root-text", Some(("shop/legacy/README.md", "gone\n"))),
    ] {
        let files: Vec<(&str, &str)> = [moved].into_iter().chain(beside).collect();
        for (of, steps) in [("ban", ban.clone()), ("declared", json!(declared))] {
            let found = told_from_src(&format!("{name}-{of}"), &files, steps);
            let [message, _] = one(&found);
            assert!(
                message.contains(
                    "not from `src`, which modules are imported from: write 'src/shop/legacy/**'"
                ),
                "{name} {of}: {message}"
            );
        }
    }
}

/// The folder's fault and the separator's are asked of what the walk left out as of what it kept (bug 1053): a folder left
/// out that is named without `/**`, or written with `\\` between its folders, is no name of what is not there, for the folder
/// holds Python, or the glob with its `\\` written as `/` matches Python there, by the files the bounded walk lists. A rule of absence over
/// it is red; its twin, written the same way of what is truly not there, is green; and past the bound the walk's own
/// uncertain answer comes first.
#[test]
fn a_folder_left_out_named_as_a_folder_or_with_backslashes_is_at_fault() {
    let broad = "try:\n    pass\nexcept Exception:\n    pass\n";
    let files = [
        ("app/a.py", "def f() -> None: ...\n"),
        ("env/pyvenv.cfg", ""),
        ("env/lib/site.py", broad),
        ("node_modules/p/y.py", broad),
        ("app/node_modules/q/z.py", broad),
    ];
    let asked = |name: &str, glob: &str, walked: i64| {
        let filters = json!([["resideIn", [glob]], ["catchBroadly", []]]);
        let rule = ("exceptHandlers", that(filters, "notExist", json!([])));
        let held = reading_up_to(Bounds::default().counted, walked);
        let (told, _) = told_on(held, name, &files, |_| (json!({ "root": "." }), rule));
        told.0
    };
    let enough = Bounds::default().walked;
    let venv = "which the walk leaves out: a venv: it holds pyvenv.cfg";
    let store = "which the walk leaves out: node_modules, which is not the project's source";
    // The folder's finding says the reason in brackets, and then what to do.
    let folder = |held: &str, why: &str| {
        format!(
            "it names a folder, and a glob matches files: the folder holds 1 Python file, in `{held}`, which the walk leaves out ({why}): the rule is about a folder that eess-py does not read, so nothing can be said of what it holds: write the rule about the project's own folders"
        )
    };
    let (a_venv, a_store) = (
        "a venv: it holds pyvenv.cfg",
        "node_modules, which is not the project's source",
    );
    for (name, glob, said) in [
        ("left-folder", "env", folder("env", a_venv)),
        ("left-folder-slash", "env/", folder("env", a_venv)),
        ("left-folder-inside", "env/lib", folder("env", a_venv)),
        (
            "left-folder-store",
            "node_modules",
            folder("node_modules", a_store),
        ),
        (
            "left-backslash",
            "env\\lib\\**",
            format!(
                "a `\\` is an escape in a glob, not a path separator: 'env/lib/**' matches 1 Python file in `env`, {venv}"
            ),
        ),
        (
            "left-backslash-all",
            "env\\**",
            format!(
                "a `\\` is an escape in a glob, not a path separator: 'env/**' matches 1 Python file in `env`, {venv}"
            ),
        ),
        (
            "left-backslash-file",
            "node_modules\\p\\y.py",
            format!(
                "a `\\` is an escape in a glob, not a path separator: 'node_modules/p/y.py' matches 1 Python file in `node_modules`, {store}"
            ),
        ),
    ] {
        let found = asked(name, glob, enough);
        let [message, _] = one(&found);
        assert!(message.contains(&said), "{glob}: {message}");
        assert_eq!(found[0]["bypassFilters"], true, "{found:?}");
    }
    // Written after `./`, which a glob's reader strips, the folder is the same folder; and a folder that is not there is not.
    for (name, glob) in [
        ("left-dot-slash", "./env"),
        ("left-dot-slash-slash", "./env/"),
    ] {
        let found = asked(name, glob, enough);
        assert!(
            one(&found)[0].contains(&folder("env", a_venv)),
            "{glob}: {found:?}"
        );
    }
    assert!(asked("left-dot-slash-twin", "./gone", enough).is_empty());
    // A folder that holds kept files is the kept files' to say, with what to write: the folder left out inside it is not
    // what its author named, and the sentence that clears the finding is said.
    for (name, glob) in [
        ("kept-over-left", "app"),
        ("kept-over-left-dot-slash", "./app/"),
    ] {
        let found = asked(name, glob, enough);
        let [message, _] = one(&found);
        assert!(
            message.contains("it names a folder, and a glob matches files: write 'app/**'")
                && !message.contains("node_modules"),
            "{glob}: {message}"
        );
    }
    // The twins: the same way of writing, of what is truly not there, is what the rule asserts.
    for (name, glob) in [
        ("left-twin-folder", "gone"),
        ("left-twin-slash", "gone/"),
        ("left-twin-inside", "env/gone"),
        ("left-twin-backslash", "gone\\lib\\**"),
        ("left-twin-backslash-inside", "env\\gone\\**"),
        ("left-twin-backslash-file", "node_modules\\p\\z.py"),
    ] {
        assert!(asked(name, glob, enough).is_empty(), "{glob}");
    }
    // Past the bound nothing of a folder was read, so neither fault can be said: the walk's own answer stands, of the
    // first folder left out that was not read.
    let found = asked("left-folder-past", "env", 1);
    assert!(
        one(&found)[0].contains("it may match files in `app/node_modules`"),
        "{found:?}"
    );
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
            "def registered(f): return f\ndef register(f): return f\nclass Base: ...\n",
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
                "calls",
                that(
                    json!([["call", ["app.b.register"]]]),
                    "notCall",
                    json!(["print"]),
                ),
            ),
            "none of the 2 calls in the 3 Python files read calls `app.b.register`",
            "correct the name",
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
                "classes",
                json!([
                    { "name": "that", "args": [] }, { "name": "extend", "args": ["app.b.Base"] }, { "name": "should", "args": [] },
                ]),
            ),
            "the only class in the 3 Python files read is not one that extends `app.b.Base`",
            "correct the name",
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

/// A function is no base, but a name that a module gives a value too may be a class, and is one that a rule can ask for.
#[test]
fn a_function_that_is_given_a_value_too_may_be_a_class() {
    let extended = |source: &str, name: &str| {
        let files = [("app/b.py", source)];
        let steps = that(json!([["extend", [name]]]), "notExist", json!([]));
        let (found, ..) = told("function-and-value", &files, ("classes", steps));
        let said = found.iter().map(|each| {
            ["message", "suggestion"].map(|key| each[key].as_str().unwrap().to_owned())
        });
        said.collect::<Vec<_>>()
    };
    let both = extended(
        "def Base(): ...\nBase = made()\nclass Of(Base): ...\n",
        "app.b.Base",
    );
    assert!(
        both.len() == 1 && both[0][0] == "`Of` should not exist",
        "{both:?}"
    );
    // So may one that is a class in one branch and a function in the other: where it is a base, it is the class.
    let branches =
        "if made:\n    class Base: ...\nelse:\n    def Base(): ...\nclass Of(Base): ...\n";
    let either = extended(branches, "app.b.Base");
    assert!(
        either.len() == 1 && either[0][0] == "`Of` should not exist",
        "{either:?}"
    );
    let function = extended("def Base(): ...\nclass Of(Base): ...\n", "app.b.Base");
    let is_none = "`app.b.Base` is a function, which no class extends";
    assert!(
        function.iter().any(|said| said[0].contains(is_none)),
        "{function:?}"
    );
    // What to name of a module is a class of it, whichever function stands above that.
    let module = extended("def made(): ...\nclass Base: ...\n", "app.b");
    let one_of_it = "Name what the module defines, such as `app.b.Base`.";
    assert!(
        module.iter().any(|said| said[1].contains(one_of_it)),
        "{module:?}"
    );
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

/// A dead glob whose text alone is why it matches nothing says that first, and what to write, as eess-md says it of a
/// corpus's (plan 0686, task 100): the kernel's `repo_relative_text_problem`. One written whole, under a root given
/// whole, is diagnosed as the path under the root that it is; a condition's target is told the same.
#[test]
fn a_dead_glob_whose_text_is_at_fault_says_what_to_write() {
    let rule = |glob: &str| {
        (
            "functions",
            that(json!([["resideIn", [glob]]]), "haveTypeHints", json!([])),
        )
    };
    let files = [("src/a.py", "def f(): ...\n"), ("x/b.txt", "")];
    let said = |found: &[Value], glob: &str, why: &str| {
        let [message, _] = one(found);
        let wanted =
            format!("this rule examined zero units — reside_in(\"{glob}\") matches no file: {why}");
        assert_eq!(message, wanted);
    };
    for (name, glob, why) in [
        (
            "anchored",
            "/src/**",
            "a leading `/` can never match a path relative to the project's root: write 'src/**'",
        ),
        (
            "parent",
            "../x/**",
            "a `../` segment can never match a path under the project's root: name a folder under it, or change the project's root",
        ),
        (
            "dot",
            "src/./a.py",
            "a `./` segment after the first can never match a path: write 'src/a.py'",
        ),
        // A glob whose text has no fault is diagnosed as before.
        (
            "others",
            "x/**",
            "it matches no Python file, only others (`x/b.txt`)",
        ),
    ] {
        let (found, ..) = told(&format!("text-{name}"), &files, rule(glob));
        said(&found, glob, why);
    }
    // A glob written whole, from a root given whole, is a path under the root: it is told what matches from
    // the root, or, where nothing does, that a segment is misspelt, never to drop its slash alone.
    for (name, rest, why) in [
        (
            "rooted",
            "src/**",
            "a glob is read from the project's root `<root>`: write 'src/**'",
        ),
        (
            "rooted-misspelt",
            "srcc/**",
            "no file under the project's root has such a path: a segment is misspelt, or names what is not there",
        ),
    ] {
        let mut written = String::new();
        let mut root = String::new();
        let (found, ..) = told_of(&format!("text-{name}"), &files, |dir| {
            root = dir.to_string_lossy().into_owned();
            written = format!("{root}/{rest}");
            (json!({ "root": root }), rule(&written))
        });
        said(&found, &written, &why.replace("<root>", &root));
    }
    // A condition's target of files is diagnosed the same.
    let target = json!([{ "chain": [{ "name": "files", "args": ["/src/**"] }] }]);
    let (found, ..) = told(
        "text-target",
        &files,
        ("modules", should("notImport", target)),
    );
    let [message, _] = one(&found);
    assert_eq!(
        message,
        "this rule's target files(\"/src/**\") names no file: a leading `/` can never match a path relative to the project's root: write 'src/**'"
    );
}

/// `.expect_missing()` of a module that is there has expired, whatever asks for the name; one of a name that its module does
/// not have holds, and the run says that it rests on it (bug 0857), and so does one that no class of it has (bug 0898).
#[test]
fn a_declaration_that_a_module_is_missing_expires_where_it_is_there() {
    let files = [
        ("app/a.py", "import app.b\n"),
        (
            "app/b.py",
            "def held(): ...\n\nclass Kept:\n    def go(self): ...\n",
        ),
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
    let of = [
        (calls("app.b.gone"), "app.b.gone", "app.b"),
        (calls("app.b.Kept.goo"), "app.b.Kept.goo", "app.b.Kept"),
        (imports("app.gone"), "app.gone", "app"),
    ];
    for (at, (rule, gone, from)) in of.into_iter().enumerate() {
        let (_, _, notes) = told(&format!("missing-{at}"), &files, rule);
        assert_eq!(
            notes[4],
            format!(
                "not checked, so that a misspelling would pass: `{gone}`, which the rule declares missing from `{from}`"
            )
        );
    }
    // What is installed may add a module to a namespace package that is not the project's, so nothing is missing from it.
    let open = ("site/site-packages/google/storage.py", "");
    let files = [files[0], files[1], open, ("site/pyvenv.cfg", "")];
    for (at, gone) in ["gone", "google.gone"].into_iter().enumerate() {
        let (_, _, notes) = told(&format!("missing-none-{at}"), &files, imports(gone));
        let of_all = format!("pass: `{gone}`, which the rule declares missing");
        assert!(notes[4].ends_with(&of_all), "{notes:?}");
    }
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

/// A decorated class as a function is: found at its first decorator, shown as far as its `class`, and waived there.
#[test]
fn a_decorated_class_is_shown_and_waived_at_its_class() {
    let rule = || {
        let steps = should("notExist", json!([]));
        ("classes", of_id(steps, "app/none"))
    };
    let ask = |name: &str, text: &str| told(name, &[("a.py", text)], rule());
    let (found, ..) = ask("class", "@print\n@print\nclass C: ...\n");
    assert_eq!((&found[0]["line"], found.len()), (&json!(1), 1));
    let frame = "  > 1 | @print\n    2 | @print\n    3 | class C: ...";
    assert_eq!(found[0]["codeFrame"], frame);
    let waived = "@print\n# eess-exclude app/none: read once\nclass C: ...\n";
    let (found, stderr, _) = ask("waived", waived);
    assert_eq!((found, stderr.as_str()), (vec![], ""));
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
    // Inside the function, or behind its `def`, it waives nothing of it.
    let inside = format!("    {waiver}    ...\n");
    for (name, text) in [
        ("inside", format!("def f(x):\n{inside}")),
        ("inside-decorated", format!("@print\ndef f(x):\n{inside}")),
        ("behind", format!("@print\ndef f(x):  {waiver}    ...\n")),
    ] {
        // The function's finding, and the comment's own: it waives nothing (ADR-028).
        let (found, stderr, _) = ask(name, &text);
        assert_eq!((found.len(), stderr.as_str()), (2, ""), "{name}");
        let said = found[1]["message"].as_str().unwrap();
        assert!(
            said.starts_with("This waiver waives nothing: 'app/hints'"),
            "{name}: {said}"
        );
    }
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
    ] {
        let (found, stderr, _) = ask(name, waiver);
        assert_eq!(found.len(), 1, "{name}: {found:?}");
        assert!(stderr.starts_with(says), "{name}: {stderr}");
        assert_eq!(stderr.matches("[eess]").count(), 1, "{name}: {stderr}");
    }
    // One line too far from its finding, it waives nothing and is a finding of that beside the import's (ADR-028),
    // which names the ways it comes about and what to do; the notice it was until then is said nowhere.
    let (found, stderr, _) = ask("too-far", "# eess-exclude app/os: once\n");
    assert_eq!((found.len(), stderr.as_str()), (2, ""), "{found:?}");
    let stale = &found[1];
    assert_eq!(
        (&stale["line"], &stale["bypassFilters"]),
        (&json!(2), &json!(true)),
        "{stale}"
    );
    let said = stale["message"].as_str().unwrap();
    assert!(
        said.starts_with(
            "This waiver waives nothing: 'app/os' has no finding on the line under it."
        ),
        "{said}"
    );
    let fix = stale["suggestion"].as_str().unwrap();
    assert!(
        fix.starts_with(
            "Remove the comment; or, if it is one line away from what it is to waive, move it."
        ),
        "{fix}"
    );
    // One of another rule is that rule's own, but over a finding that it could waive if it named this one.
    let bearer = (".gen/absentlib.py", "");
    for (name, below) in [
        ("elsewhere", "Y = 2\nimport os\n"),
        ("no-waiver-reaches", "import absentlib\n"),
    ] {
        let text = format!("# eess-exclude app/oss: once\n{below}");
        let (found, stderr, _) = told(name, &[("app/a.py", &text), bearer], rule());
        assert_eq!((found.len(), stderr.as_str()), (1, ""), "{name}: {found:?}");
    }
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
    let (found, stderr, _) = told(
        "unused",
        &[("a.py", "def f() -> None: ...\n")],
        ("functions", json!(steps)),
    );
    let [one] = found.as_slice() else {
        panic!("not the one finding of the exclusion: {found:?}");
    };
    assert_eq!(one["element"], "\"b.g\"", "{one}");
    let fix = one["suggestion"].as_str().unwrap();
    assert!(
        fix.starts_with(
            "First see whether what the entry is for is still in the code: where it is and the rule no longer looks at it, mend what the rule selects (its `.that()`,"
        ),
        "{fix}"
    );
    assert!(
        fix.contains("Else take it out of this rule's exclusions, or correct it;"),
        "{fix}"
    );
    assert!(
        fix.contains("silent(\"b.g\", \"<why it may match nothing here>\")"),
        "{fix}"
    );
    assert_eq!(stderr, "");
}

/// `request` judged in the runs of pytest from `folders`, each with its own `tests`, and those of `also` on the path too.
fn in_runs(dir: &Path, mut request: Value, folders: &[(&str, &[&str])]) -> RuleAnswer {
    let runs = folders.iter().map(|(folder, also)| {
        let own = format!("{folder}/tests");
        let roots = std::iter::once(own.as_str()).chain(also.iter().copied());
        let roots: Vec<Value> = roots
            .map(|path| json!({ "path": path, "reason": "the test's" }))
            .collect();
        json!({ "folder": folder, "reason": "the test's", "roots": roots })
    });
    let mut every = vec![json!({ "folder": ".", "reason": "the test's", "roots": [] })];
    every.extend(runs);
    request["runs"] = every.into();
    request["roots"] = json!([]);
    rule_request(request.as_object().unwrap(), false, &dir.to_string_lossy()).unwrap()
}

/// A function that only the outer of two runs selects is one the rule looked at, and one that a filter kept (bug 0960): `cache` is
/// `functools.cache` in the run that has `apps/a/tests` on its path, and in the plugin's own run nothing it can find, or another.
#[test]
fn what_only_an_outer_run_selects_is_looked_at_and_kept_by_a_filter() {
    let files = [
        ("apps/a/tests/marks_x.py", "from functools import cache\n"),
        (
            "apps/a/plugins/p/tests/test_p.py",
            "from marks_x import cache\n\n\n@cache\ndef outer(): ...\n\n\ndef plain(): ...\n",
        ),
        (
            "apps/a/plugins/p/lib/marks_x.py",
            "from enum import unique as cache\n",
        ),
    ];
    only_the_outer_run_selects("outer", &files[..2], &[]);
    only_the_outer_run_selects("outer-other", &files, &["apps/a/plugins/p/lib"]);
}

/// `its_own`: the roots that the plugin's own run has and the outer one has not.
fn only_the_outer_run_selects(name: &str, files: &[(&str, &str)], its_own: &[&str]) {
    let dir = project(name, files);
    let of = |filters: &[Value]| {
        let mut steps = vec![json!({ "name": "that", "args": [] })];
        steps.extend_from_slice(filters);
        steps.extend(
            should("haveTypeHints", json!([]))
                .as_array()
                .unwrap()
                .clone(),
        );
        let mut request = the_request(&dir, "functions", json!({ "root": "." }), json!(steps));
        request["environment"]["stdlib_module_names"] = json!(["os", "enum", "functools"]);
        request["environment"]["named_stdlib_modules"] = json!({ "functools": ["cache"] });
        let inner = "apps/a/plugins/p";
        let its = "apps/a/plugins/p/tests";
        in_runs(&dir, request, &[("apps/a", &[its]), (inner, its_own)])
    };
    let decorated = json!({ "name": "haveDecorator", "args": ["functools.cache"] });
    let selects = of(std::slice::from_ref(&decorated));
    let keeps = of(&[
        decorated,
        json!({ "name": "resideIn", "args": ["apps/a/tests/**"] }),
    ]);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(selects.said["examined"], 1, "{}", selects.said);
    let looked = notes(&selects);
    let of_all = format!(
        "looked at 1 of the 2 functions, in 1 of the {} Python files read",
        files.len()
    );
    assert!(
        looked.iter().any(|note| note.ends_with(&of_all)),
        "{looked:#?}"
    );
    assert_eq!(keeps.said["examined"], 0, "{}", keeps.said);
    let said = keeps.said["findings"].to_string();
    assert!(
        said.contains("the only function left by `haveDecorator('functools.cache')` is not one that passes `resideIn('apps/a/tests/**')`"),
        "{said}"
    );
}

/// A name is the rule's and no run's (bug 0915): where one run has it for certain nothing is left unchecked, and where none has, what
/// a run that passes it did not check is said, once.
#[test]
fn a_name_one_run_has_is_checked_and_one_that_no_run_can_tell_of_is_disclosed_once() {
    let (knows, cannot) = (Some("fast.py"), Some("fast.so"));
    for (a, b, disclosed) in [(knows, cannot, 0), (cannot, None, 1), (cannot, cannot, 1)] {
        let mut files = vec![
            ("apps/a/tests/test_a.py".to_owned(), "print('a')\n"),
            ("apps/b/tests/test_b.py".to_owned(), "print('b')\n"),
        ];
        for (member, file) in [("a", a), ("b", b)] {
            files.extend(file.map(|file| {
                let text = if file == "fast.py" {
                    "def dumps(): ...\n"
                } else {
                    ""
                };
                (format!("apps/{member}/tests/{file}"), text)
            }));
        }
        let files: Vec<(&str, &str)> = files.iter().map(|(file, text)| (&**file, *text)).collect();
        let dir = project("knows", &files);
        let steps = should("notCall", json!(["fast.dumps"]));
        let request = the_request(&dir, "calls", json!({ "root": "." }), steps);
        let answer = in_runs(&dir, request, &[("apps/a", &[]), ("apps/b", &[])]);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(answer.said["findings"], json!([]), "{a:?} {b:?}");
        let unchecked = notes(&answer)
            .join("\n")
            .matches("whether `fast` has a `dumps`")
            .count();
        assert_eq!(unchecked, disclosed, "{a:?} {b:?}: {:#?}", notes(&answer));
    }
}

/// A file that cannot be read as Python is none of those read: the count beside a filter that keeps nothing leaves it out.
#[test]
fn a_file_that_does_not_parse_is_not_among_those_a_filter_was_asked_of() {
    let dir = project(
        "broken",
        &[("app/a.py", "def f(): ...\n"), ("broken/b.py", "def (:\n")],
    );
    let mut steps = vec![
        json!({ "name": "that", "args": [] }),
        json!({ "name": "areAsync", "args": [] }),
        json!({ "name": "resideIn", "args": ["app/**"] }),
    ];
    steps.extend(
        should("haveTypeHints", json!([]))
            .as_array()
            .unwrap()
            .clone(),
    );
    let answer = asked(&dir, "functions", json!({ "root": "." }), json!(steps));
    std::fs::remove_dir_all(&dir).unwrap();
    let said = answer.said["findings"].to_string();
    assert!(
        said.contains(
            "the only function in the 1 Python file read is not one that passes `areAsync()`"
        ),
        "{said}"
    );
}

/// The project a second Python adopter met (bugs 1080 and 1081): a script folder that a bare pytest would collect from, so
/// that it is a root, beside a package of the name of one of its scripts. `name`: the test's own, for tests run side by side.
fn a_folder_pytest_collects_from(name: &str) -> (PathBuf, Value) {
    let dir = project(
        name,
        &[
            ("catalog/__init__.py", ""),
            (
                "catalog/titles.py",
                "def of(book):\n    return book.title()\n",
            ),
            ("jobs/catalog.py", "print('rebuilt')\n"),
            ("jobs/load_test.py", "print('fast')\n"),
            ("tests/test_titles.py", "from catalog import titles\n"),
        ],
    );
    let target = json!([{ "chain": [{ "name": "modulesNamed", "args": ["os"] }] }]);
    let steps = that(json!([["resideIn", ["tests/**"]]]), "notImport", target);
    let mut request = the_request(&dir, "modules", json!({ "root": "." }), steps);
    request["roots"] =
        json!([{ "path": ".", "reason": "the project folder: nothing installs it" }]);
    request["runs"] = json!([{ "folder": ".", "reason": "the project's tests", "roots": [
        { "path": "jobs", "reason": "pytest's prepend rule: the first folder up from `jobs/load_test.py`; pytest collects it" },
        { "path": "tests", "reason": "pytest's prepend rule: the first folder up from `tests/test_titles.py`" },
    ] }]);
    (dir, request)
}

/// A run says the folders the project's modules are imported from, each with why it is one, in the host's words: a folder that
/// nobody named may be one, and a green rests on them as a red does (ADR-026 clause 2; bug 1080).
#[test]
fn a_run_says_its_roots_and_why_each_is_one() {
    let (dir, mut request) = a_folder_pytest_collects_from("roots-said");
    let said = |request: &Value| {
        let answer =
            rule_request(request.as_object().unwrap(), false, &dir.to_string_lossy()).unwrap();
        assert_eq!(answer.said["judged"], true, "{}", answer.said);
        let notes = notes(&answer);
        let of: Vec<&String> = (notes.iter())
            .filter(|note| note.starts_with("the project's modules are imported from"))
            .collect();
        assert_eq!(of.len(), 1, "{notes:?}");
        of[0].clone()
    };
    let one_run = said(&request);
    // Two runs: what both have is said once, and what each adds apart.
    request["runs"] = json!([
        { "folder": "tests", "reason": "`tests`'s own", "roots": [{ "path": "tests", "reason": "its tests" }] },
        { "folder": "jobs", "reason": "`jobs`'s own", "roots": [{ "path": "jobs", "reason": "its tests" }] },
        { "folder": ".", "reason": "the rest", "roots": [] },
    ]);
    let three_runs = said(&request);
    // No root at all is said too: a project whose installation puts no folder on the path.
    request["roots"] = json!([]);
    request.as_object_mut().unwrap().remove("runs");
    let none = said(&request);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(
        one_run,
        "the project's modules are imported from 3 folders (its roots): `.` (the project folder), `jobs` (pytest's prepend rule), `tests` (pytest's prepend rule)"
    );
    assert_eq!(
        three_runs,
        "the project's modules are imported from 1 folder (its roots): `.` (the project folder); each run of pytest adds its own for the files it collects, 2 folders: `tests` (its tests), `jobs` (its tests)"
    );
    assert_eq!(
        none,
        "the project's modules are imported from no folder of its own: no root is given"
    );
}

/// An import that is one file or another by which root comes first names the two roots, each with why it is one, whole; a `; ` in
/// the host's words parts nothing of the cause. What to do is what is right however the code is run, and what would undo a root
/// is never said: to take away the folder of a script that is run would pass over what Python imports there (bugs 1081 and 1127).
#[test]
fn an_import_that_turns_on_the_roots_names_them_and_says_to_undo_none() {
    let (dir, request) = a_folder_pytest_collects_from("roots-named");
    let answer = rule_request(request.as_object().unwrap(), false, &dir.to_string_lossy()).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let found = answer.said["findings"].as_array().unwrap();
    assert_eq!(found.len(), 1, "{}", answer.said);
    assert_eq!(
        found[0]["message"],
        "what `from catalog import titles` imports is not known: it is `catalog/titles.py` or `jobs/catalog.py` (which binds no `titles`), by which root comes first: `.` (the project folder: nothing installs it) or `jobs` (pytest's prepend rule: the first folder up from `jobs/load_test.py`, pytest collects it)"
    );
    // The page has a space after it, so that no full stop is taken for the end of the link.
    let to_do = found[0]["suggestion"].as_str().unwrap();
    assert!(
        to_do.starts_with("Give the modules names of their own. https://github.com/NielsPeter/eess/blob/main/docs/python.md#which-folders-an-import-is-looked-up-in says what undoes a root, and when not to. "),
        "{to_do}"
    );
}

/// Too many roots to try every order of, and a file that no order of them loads, say what is right however the code is run, and
/// not to set the project to one of the folders: that judges another project, whose run was a green with the violation still there
/// (bug 1138).
#[test]
fn no_finding_about_the_roots_says_to_set_the_project_to_one_folder() {
    let to_do = |name: &str, files: &[(&str, &str)], roots: &[&str], glob: &str| {
        let dir = project(name, files);
        let target = json!([{ "chain": [{ "name": "modulesNamed", "args": ["os"] }] }]);
        let steps = that(json!([["resideIn", [glob]]]), "notImport", target);
        let mut request = the_request(&dir, "modules", json!({ "root": "." }), steps);
        let named = |root: &&str| json!({ "path": root, "reason": "named" });
        request["roots"] = json!(roots.iter().map(named).collect::<Vec<_>>());
        let answer =
            rule_request(request.as_object().unwrap(), false, &dir.to_string_lossy()).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        let found = answer.said["findings"].as_array().unwrap();
        assert_eq!(found.len(), 1, "{}", answer.said);
        ["message", "suggestion"].map(|key| found[0][key].as_str().unwrap().to_owned())
    };
    let many = to_do(
        "too-many-roots",
        &[
            ("r0/m0.py", "def f(): ...\n"),
            ("r1/m0.py", "from m1 import *\n"),
            ("r2/m1.py", "def f(): ...\n"),
            ("r3/m1.py", "from m2 import *\n"),
            ("r4/m2.py", "def f(): ...\n"),
            ("r5/m2.py", "import os as f\n"),
            ("r0/u.py", "from m0 import f\n"),
        ],
        &["r0", "r1", "r2", "r3", "r4", "r5"],
        "r0/u.py",
    );
    assert!(
        many[0].contains("too many roots hold modules of one name"),
        "{many:?}"
    );
    assert!(
        many[1].starts_with("Give the modules names of their own. "),
        "{many:?}"
    );
    let none = to_do(
        "no-order-loads",
        &[
            ("a/shade/x.py", "from . import y\n"),
            ("a/shade/y.py", ""),
            ("b/shade/__init__.py", ""),
        ],
        &["a", "b"],
        "a/shade/x.py",
    );
    assert!(
        none[0].contains("no order of the roots loads this file"),
        "{none:?}"
    );
    assert!(
        none[1].starts_with("Give its package a name of its own. "),
        "{none:?}"
    );
}

/// The root that is named is the one the import finds the file under, by the module's name there: a root further down that
/// holds the file too gives it another name, and is not what the import turns on.
#[test]
fn the_root_named_is_the_one_the_file_has_the_imports_name_under() {
    let dir = project(
        "root-by-name",
        &[
            ("app.py", "from pack.inner.k import one\n"),
            ("pack/__init__.py", ""),
            ("pack/inner/__init__.py", ""),
            ("pack/inner/k.py", "one = 1\n"),
            ("other/pack/__init__.py", ""),
            ("other/pack/inner/__init__.py", ""),
            ("other/pack/inner/k.py", ""),
        ],
    );
    let target = json!([{ "chain": [{ "name": "modulesNamed", "args": ["os"] }] }]);
    let steps = that(json!([["resideIn", ["app.py"]]]), "notImport", target);
    let mut request = the_request(&dir, "modules", json!({ "root": "." }), steps);
    request["roots"] = json!([
        { "path": ".", "reason": "the project's" },
        { "path": "pack/inner", "reason": "a folder of tests" },
        { "path": "other", "reason": "another" },
    ]);
    let answer = rule_request(request.as_object().unwrap(), false, &dir.to_string_lossy()).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let found = answer.said["findings"].as_array().unwrap();
    assert_eq!(found.len(), 1, "{}", answer.said);
    assert_eq!(
        found[0]["message"],
        "what `from pack.inner.k import one` imports is not known: it is `other/pack/inner/k.py` (which binds no `one`) or `pack/inner/k.py`, by which root comes first: `.` (the project's) or `other` (another)"
    );
}

/// A note is read beside every run, so the roots are bounded as its neighbours are: eight of what every run has and three of
/// what the runs add, the rest counted, each with its reason up to the first `: ` that no quoted name holds. A workspace of
/// twenty members is one line a reader can take in (the review of #504).
#[test]
fn the_note_of_the_roots_is_bounded_and_says_each_reason_in_short() {
    let members: Vec<String> = (10..30).map(|n| format!("m{n}")).collect();
    let files: Vec<(String, &str)> = members
        .iter()
        .flat_map(|m| {
            [
                (format!("{m}/src/a{m}.py"), ""),
                (format!("{m}/tests/test_{m}.py"), ""),
            ]
        })
        .collect();
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(file, text)| (file.as_str(), *text))
        .collect();
    let dir = project("roots-bounded", &files);
    let mut request = the_request(
        &dir,
        "modules",
        json!({ "root": "." }),
        should("beFreeOfCycles", json!([])),
    );
    let installed = |m: &String| json!({ "path": format!("{m}/src"), "reason": format!("`{m}/pyproject.toml`'s build backend, named `a: b`: it installs `src`") });
    request["roots"] = json!(members.iter().map(installed).collect::<Vec<_>>());
    request["runs"] = json!(members.iter().map(|m| json!({ "folder": m, "reason": "its own", "roots": [
        { "path": format!("{m}/tests"), "reason": format!("pytest's prepend rule, for `{m}/tests/test_{m}.py`: the first folder up from it") },
    ] })).collect::<Vec<_>>());
    let answer = rule_request(request.as_object().unwrap(), false, &dir.to_string_lossy()).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(answer.said["judged"], true, "{}", answer.said);
    let notes = notes(&answer);
    let said = notes
        .iter()
        .find(|note| note.starts_with("the project's modules"))
        .unwrap();
    let shared: Vec<String> = (10..18)
        .map(|n| format!("`m{n}/src` (`m{n}/pyproject.toml`'s build backend, named `a: b`)"))
        .collect();
    let added: Vec<String> = (10..13)
        .map(|n| format!("`m{n}/tests` (pytest's prepend rule, for `m{n}/tests/test_m{n}.py`)"))
        .collect();
    assert_eq!(
        *said,
        format!(
            "the project's modules are imported from 20 folders (its roots): {}, and 12 more; each run of pytest adds its own for the files it collects, 20 folders: {}, and 17 more",
            shared.join(", "),
            added.join(", ")
        )
    );
}

/// A project whose `app/ui` imports `app/infra`, and which has a folder that the walk leaves out.
const LAYERS: &[(&str, &str)] = &[
    ("app/ui/list.py", "from app.infra import db\n"),
    ("app/infra/db.py", ""),
    ("app/api/v2/a.py", ""),
    ("env/pyvenv.cfg", ""),
    ("env/legacy/a.py", ""),
];

/// The answer to a rule over every module that has `files(…globs)` in the condition `name` and declares `missing`.
fn declaring(dir: &Path, (name, globs): (&str, &[&str]), missing: Value) -> RuleAnswer {
    let files = json!({ "chain": [{ "name": "files", "args": globs }] });
    let mut steps = should(name, json!([files]));
    let steps = steps.as_array_mut().unwrap();
    steps.push(json!({ "name": "expectMissing", "args": missing }));
    steps.push(json!({ "name": "rule", "args": [{ "id": "app/layers" }] }));
    asked(dir, "modules", json!({ "root": "." }), json!(steps))
}

/// The messages of `answer`'s findings.
fn messages(answer: &RuleAnswer) -> Vec<String> {
    let found = answer.said["findings"].as_array().unwrap().iter();
    found
        .map(|v| v["message"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn a_glob_that_no_file_meets_is_declared_missing_and_the_run_says_so() {
    let dir = project("declared-glob", LAYERS);
    let quiet: [(&str, &[&str], Value); 8] = [
        ("notImport", &["app/old/**"], json!(["app/old/**"])),
        ("notImport", &["old-app.py"], json!(["old-app.py"])),
        (
            "notImport",
            &["app/old/**", "gone.py"],
            json!(["gone.py", "app/old/**"]),
        ),
        (
            "notImport",
            &["app/api/v1/**"],
            json!(["app/api/v1/**", { "not": "app/api/v2" }]),
        ),
        // A name that is not there is no answer to anything, and traps nobody.
        (
            "notImport",
            &["app/old/**"],
            json!(["app/old/**", { "not": ["app/odl"] }]),
        ),
        (
            "onlyImport",
            &["app/infra/**", "app/old/**"],
            json!(["app/old/**"]),
        ),
        // What a folder that the walk leaves out holds is on this disk and on another's not.
        ("notImport", &["**/legacy/**"], json!(["**/legacy/**"])),
        ("notImport", &["./app/old/**"], json!(["./app/old/**"])),
    ];
    for (name, globs, missing) in quiet {
        let answer = declaring(&dir, (name, globs), missing.clone());
        assert_eq!(messages(&answer), [] as [String; 0], "{missing}");
        let texts = missing.as_array().unwrap().iter().filter_map(Value::as_str);
        let listed: Vec<String> = texts.clone().map(|text| format!("`{text}`")).collect();
        let line = format!(
            "the rules declare missing: {} (`app/layers`)",
            listed.join(", ")
        );
        assert!(notes(&answer).contains(&line), "{:?}", notes(&answer));
        let looked = answer.notes.iter().map(Note::for_host);
        let looked = looked
            .filter_map(|note| note.get("looked").cloned())
            .next()
            .unwrap();
        let none: serde_json::Map<String, Value> =
            texts.map(|text| (text.to_owned(), json!(0))).collect();
        assert_eq!(looked["declaredMissing"], Value::Object(none));
    }
    // One text that the rule has as a file and as a module is declared as both.
    let both = json!([
        { "chain": [{ "name": "files", "args": ["gone.py"] }] },
        { "chain": [{ "name": "modulesNamed", "args": ["gone.py"] }] },
    ]);
    let mut steps = should("notImport", both);
    let steps = steps.as_array_mut().unwrap();
    steps.push(json!({ "name": "expectMissing", "args": ["gone.py"] }));
    let answer = asked(&dir, "modules", json!({ "root": "." }), json!(steps));
    assert_eq!(messages(&answer), [] as [String; 0]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_glob_that_is_declared_missing_and_is_not_so_is_a_finding_of_the_rule() {
    let dir = project("undeclared-glob", LAYERS);
    let red: [(&[&str], Value, &[&str]); 7] = [
        (
            &["app/old/**"],
            json!(["app/odl/**"]),
            &[
                "this rule's target files('app/old/**') names no file: ",
                "this rule's .expectMissing('app/odl/**') is stale: the rule names 'app/old/**', and not 'app/odl/**'",
            ],
        ),
        (
            &["app/infra/**"],
            json!(["app/infra/**"]),
            &[
                "`from app.infra import db` imports ",
                "this rule's .expectMissing('app/infra/**') has expired: app/infra/db.py is there",
            ],
        ),
        (
            &["app/infar/**"],
            json!(["app/infar/**"]),
            &[
                "this rule's .expectMissing('app/infar/**') has a near name: 'app/infra' is there (app/infra)",
            ],
        ),
        (
            &["./app/infar/**"],
            json!(["./app/infar/**"]),
            &[
                "this rule's .expectMissing('./app/infar/**') has a near name: 'app/infra' is there (app/infra)",
            ],
        ),
        (
            &["app/api/v1/**"],
            json!(["app/api/v1/**", { "not": "app/api/v3" }]),
            &[
                "this rule's .expectMissing('app/api/v1/**') has a near name: 'app/api/v2' is there (app/api/v2)",
            ],
        ),
        // It is there, and the glob is written so that it can meet none of it: no declaration answers that.
        (
            &["app/api"],
            json!(["app/api"]),
            &[
                "this rule's target files('app/api') names no file: it names a folder",
                "this rule's .expectMissing('app/api') has expired: the folder app/api is there",
            ],
        ),
        (
            &["app/infra/**"],
            json!(["app.old"]),
            &[
                "`from app.infra import db` imports ",
                "this rule's .expectMissing('app.old') is stale: no condition of the rule has `app.old`",
            ],
        ),
    ];
    // What the rule does not name is stale whatever the project holds, and over none nothing has expired.
    let empty = project("undeclared-glob-empty", &[("notes.txt", "")]);
    let (old, misspelt) = (json!(["app/old/**"]), json!(["app/odl/**"]));
    let of_none = |missing: &Value| {
        let answer = declaring(&empty, ("notImport", &["app/old/**"]), missing.clone());
        let found = messages(&answer).into_iter();
        let of_the_declaration = found.filter(|message| message.contains(".expectMissing("));
        of_the_declaration.collect::<Vec<String>>()
    };
    assert_eq!(of_none(&old), Vec::<String>::new());
    let stale = of_none(&misspelt);
    assert!(
        stale.len() == 1 && stale[0].contains(" is stale: "),
        "{stale:?}"
    );
    std::fs::remove_dir_all(&empty).unwrap();
    for (globs, missing, starts) in red {
        let answer = declaring(&dir, ("notImport", globs), missing.clone());
        let mut found = messages(&answer);
        found.sort_by_key(|message| message.starts_with("this rule's ."));
        assert_eq!(found.len(), starts.len(), "{missing}: {found:?}");
        for (message, start) in found.iter().zip(starts) {
            assert!(message.starts_with(start), "{missing}: {message}");
        }
        let own = answer.said["findings"].as_array().unwrap().iter();
        let own = own.filter(|v| v["message"].as_str().unwrap().starts_with("this rule's"));
        assert!(
            own.into_iter().all(|v| v["bypassFilters"] == json!(true)),
            "{}",
            answer.said
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
