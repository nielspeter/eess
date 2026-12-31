//! A project's runs of pytest in one request (plan 0686, task 97): a request that names `runs` is
//! answered as its runs asked one by one, each alone with the roots it has, and combined by hand. Each
//! file is judged in the run whose folder is the longest that holds it, and too in each run one of whose
//! own roots holds it (a member nested in another, whose run collects it); each subject is examined where
//! any of them selects it, and counted once (bug 0960); what a run says is said once; a name of the rule's own is
//! asked of the runs whose files the rule's globs select, and is wrong only where each of them finds it so (bug 0915); no refusal turns on a run's roots (each is
//! the plan's or the project's, made in the first run as in any), so the first run's is the rule's;
//! and a name only another run's roots hold is said to be that run's, where alone it asks for a root.
//! Asked of every recorded rule case, with runs made of its roots (each root's folder a run of its own,
//! the project's folder the run of what no other holds) and of the folders under its project: the
//! engine alone answers, so this holds the merge to the runs, not to the reference evaluator, which the
//! rule cases do.
#![expect(
    clippy::unwrap_used,
    reason = "a case runner: it stops on what it cannot read"
)]

#[expect(
    dead_code,
    reason = "shared with the other runners; this one reads no inputs folder"
)]
mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use common::{Kind, STACK, json_file};
use eess_py_native::judge;
use serde_json::{Value, json};

const RULES: Kind = Kind {
    folder: "py-rules",
    recorder: "rules.py",
};

/// The interpreter whose recorded environment the law is asked in.
const PYTHON: &str = "3.12";

/// `path` with its `.` parts gone and its `..` parts applied, `/`-separated (`.` for none).
fn normal(path: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for part in Path::new(path).components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str().to_string_lossy().into_owned()),
        }
    }
    if out.is_empty() {
        ".".to_owned()
    } else {
        out.join("/")
    }
}

/// Whether the folder `folder` (normal) holds `path` (normal).
fn under(path: &str, folder: &str) -> bool {
    folder == "." || path == folder || path.starts_with(&format!("{folder}/"))
}

/// A rule request: `plan` with `environment`, the roots every run shares and, where given, `runs`.
fn request(plan: &Value, environment: &Value, shared: &[String], runs: Option<&[Run]>) -> Value {
    let root = |path: &String| json!({ "path": path, "reason": "the law's" });
    let mut request = json!({
        "plan": plan,
        "environment": environment,
        "roots": shared.iter().map(root).collect::<Vec<_>>(),
    });
    if let Some(runs) = runs {
        request["runs"] = runs
            .iter()
            .map(|run| {
                json!({ "folder": run.folder, "reason": "the law's", "roots": run.roots.iter().map(root).collect::<Vec<_>>() })
            })
            .collect();
    }
    request
}

/// What the engine answers `request` in `cwd`, on a thread of [`STACK`]: the answer line, and where it
/// judged, the receipt as collected, before the kernel's terminal reads it, as JSON.
fn said(request: Value, select: bool, cwd: &Path) -> (Value, Option<Value>) {
    let cwd = cwd.to_string_lossy().into_owned();
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            let answered = judge::rule_request(request.as_object().unwrap(), select, &cwd).unwrap();
            let collected = answered
                .judged
                .map(|(_, collected, _)| serde_json::to_value(collected).unwrap());
            (answered.said, collected)
        })
        .unwrap()
        .join()
        .unwrap()
}

/// One run: its folder from the working directory, and the roots it adds.
#[derive(Clone, Debug)]
struct Run {
    folder: String,
    roots: Vec<String>,
}

/// Whether a folder the walk leaves out by its marker lies on the way from `project` to `path`: a root
/// there makes the walk enter it, so a run's roots would change which files the project has.
fn behind_a_marker(fixture: &Path, project: &str, path: &str) -> bool {
    let mut at = fixture.join(project);
    let rest = if project == "." {
        path
    } else {
        path.strip_prefix(&format!("{project}/")).unwrap_or(path)
    };
    for part in rest.split('/').filter(|p| *p != ".") {
        at = at.join(part);
        let marked = part.starts_with('.')
            || part == "node_modules"
            || part == "__pycache__"
            || at.join("pyvenv.cfg").is_file()
            || at.join("conda-meta").is_dir();
        if marked {
            return true;
        }
    }
    false
}

/// The runs a case's roots make, or none where they make one: each root under the project's folder
/// whose folder is not the project's is a root of the run of that folder, which must hold Python;
/// every other root, and each folder the caller runs scripts from, is shared; the project's run holds
/// what no other does. `None` where a root lies behind a marker of the walk.
fn runs_of(case: &Value, fixture: &Path) -> Option<(String, Vec<String>, Vec<Run>)> {
    let call = &case["plan"]["chain"][0]["args"][0]["chain"][0]["args"][0];
    let project = call["root"].as_str().map_or_else(|| ".".to_owned(), normal);
    let scripts: Vec<String> = call["scriptDirs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|dir| normal(&format!("{project}/{dir}")))
        .collect();
    let roots: Vec<String> = case["roots"].as_array().map_or_else(
        || vec![".".to_owned()],
        |roots| {
            roots
                .iter()
                .map(|r| r.as_str().unwrap().to_owned())
                .collect()
        },
    );
    let mut shared = Vec::new();
    let mut runs = vec![Run {
        folder: project.clone(),
        roots: Vec::new(),
    }];
    for root in &roots {
        let path = normal(root);
        if behind_a_marker(fixture, &project, &path) {
            return None;
        }
        let parent = Path::new(&path)
            .parent()
            .map_or_else(|| ".".to_owned(), |p| normal(&p.to_string_lossy()));
        let own = path != project
            && under(&path, &project)
            && parent != project
            && under(&parent, &project)
            && holds_python(&fixture.join(&parent))
            && !scripts.contains(&path);
        if !own {
            shared.push(root.clone());
            continue;
        }
        match runs.iter_mut().find(|run| run.folder == parent) {
            Some(run) => run.roots.push(root.clone()),
            None => runs.push(Run {
                folder: parent,
                roots: vec![root.clone()],
            }),
        }
    }
    // Each folder of the project that holds Python is a run too, so that files are handed between
    // runs that add no root.
    let mut folders: Vec<String> = std::fs::read_dir(fixture.join(&project))
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter(|entry| entry.file_type().is_ok_and(|t| t.is_dir()))
                .map(|entry| {
                    normal(&format!(
                        "{project}/{}",
                        entry.file_name().to_string_lossy()
                    ))
                })
                .filter(|folder| !behind_a_marker(fixture, &project, folder))
                .filter(|folder| holds_python(&fixture.join(folder)))
                .collect()
        })
        .unwrap_or_default();
    folders.sort();
    for folder in folders {
        if !runs.iter().any(|run| run.folder == folder) {
            runs.push(Run {
                folder,
                roots: Vec::new(),
            });
        }
    }
    (runs.len() > 1).then_some((project, shared, runs))
}

/// A workspace made for the law: its name, its files, the steps of its rule after `project()`, how many
/// it examines, and its runs.
type Made = (
    &'static str,
    Vec<(&'static str, &'static str)>,
    (&'static str, Value),
    i64,
    Vec<Run>,
);

/// Three workspaces made for the law, where a run that collects another's files answers otherwise than the
/// run that owns them, so that judging a file in its own run alone is red here (the enforcement re-check
/// of tasks 97, 56 and 57): a member nested in another, whose test helper the outer run's path finds
/// first (B1); the same, where the outer run alone selects a function of it, so that counting what a run
/// selects of its own files alone is red (bug 0960); and a project whose root `tests/` is a package, so its
/// run has the project's folder on its path, and collects no member's file (N1).
fn made_workspaces() -> Vec<Made> {
    let run = |folder: &str, roots: &[&str]| Run {
        folder: folder.to_owned(),
        roots: roots.iter().map(|r| (*r).to_owned()).collect(),
    };
    // What the outer run's path finds first, the host's helpers: a finding where that run judges the file.
    let target = json!({ "chain": [{ "name": "files", "args": ["apps/a/tests/**"] }] });
    let imports = |judged: &str| {
        let steps = json!([
            { "name": "that", "args": [] }, { "name": "resideIn", "args": [judged] },
            { "name": "should", "args": [] }, { "name": "notImport", "args": [target] },
        ]);
        ("modules", steps)
    };
    let nested = [
        run(".", &[]),
        run("apps/a", &["apps/a/tests", "apps/a/zplugins/p/tests"]),
        run("apps/a/zplugins/p", &["apps/a/zplugins/p/tests"]),
    ];
    vec![
        (
            "a member nested in another",
            vec![
                ("apps/a/tests/helpers_x.py", "Y = 'a'\n"),
                ("apps/a/tests/test_a.py", "from helpers_x import Y\n"),
                ("apps/a/zplugins/p/tests/helpers_x.py", "Y = 'p'\n"),
                (
                    "apps/a/zplugins/p/tests/test_p.py",
                    "from helpers_x import Y\n",
                ),
            ],
            imports("apps/a/zplugins/**"),
            2,
            nested.to_vec(),
        ),
        (
            "a function the outer run alone selects",
            vec![
                ("apps/a/tests/marks_x.py", "from functools import cache\n"),
                (
                    "apps/a/zplugins/p/tests/test_p.py",
                    "import functools\nfrom marks_x import cache\n\n\n@cache\ndef outer(): ...\n\n\n@functools.cache\ndef both(): ...\n",
                ),
            ],
            (
                "functions",
                json!([
                    { "name": "that", "args": [] },
                    { "name": "haveDecorator", "args": ["functools.cache"] },
                    { "name": "should", "args": [] }, { "name": "haveTypeHints", "args": [] },
                ]),
            ),
            2,
            nested.to_vec(),
        ),
        (
            "the project's folder on its run's path",
            vec![
                ("tests/__init__.py", ""),
                ("tests/test_root.py", ""),
                ("apps/a/tests/conftest.py", "A = 1\n"),
                ("apps/b/tests/conftest.py", "B = 1\n"),
                ("apps/b/tests/test_b.py", "from conftest import *\n"),
            ],
            imports("apps/b/**"),
            2,
            vec![
                run(".", &["."]),
                run("apps/a", &["apps/a/tests"]),
                run("apps/b", &["apps/b/tests"]),
            ],
        ),
    ]
}

#[test]
fn the_law_holds_where_a_run_that_collects_answers_otherwise() {
    let doc = json_file(&RULES.set("imports").join("cases.json"));
    let environment = &doc["answers"][PYTHON]["environment"];
    let mut met = Met::default();
    for (name, files, (subject, steps), examines, runs) in made_workspaces() {
        let dir =
            std::env::temp_dir().join(format!("eess-py-law-{}-{}", std::process::id(), name.len()));
        let _ = std::fs::remove_dir_all(&dir);
        for (file, text) in &files {
            std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
            std::fs::write(dir.join(file), text).unwrap();
        }
        let fixture = dir.canonicalize().unwrap();
        let mut chain = vec![
            json!({ "name": subject, "args": [{ "chain": [{ "name": "project", "args": [{ "root": "." }] }] }] }),
        ];
        chain.extend(steps.as_array().unwrap().iter().cloned());
        let case = json!({ "name": name, "plan": { "chain": chain } });
        let differ = differs(&case, environment, &fixture, (".", &[], &runs), &mut met);
        let (_, said) = said(
            request(&case["plan"], environment, &[], Some(&runs)),
            false,
            &fixture,
        );
        let _ = std::fs::remove_dir_all(&dir);
        assert!(differ.is_empty(), "{name}: {}", differ.join("\n"));
        // Written down, so that the engine and the law are not wrong together.
        assert_eq!(said.unwrap()["evidence"]["examined"], examines, "{name}");
    }
    assert!(
        met.only_collected > 0,
        "no element is selected by a run that collects its file alone, so the law counts by hand what the runs' own files hold"
    );
}

/// What leaves classes of several runs not known is one finding, which counts the classes of each run that has some, and stands
/// where the statement that it is does; else at the first of those classes in the project, whichever run has it: the project's own
/// folder is the first run here, and holds the last file. What to do is what that class would do, whose base has a name of its own.
#[test]
fn one_cause_is_said_once_for_the_classes_of_every_run_that_wait_on_it() {
    let doc = json_file(&RULES.set("imports").join("cases.json"));
    let mut environment = doc["answers"][PYTHON]["environment"].clone();
    // No class here ends in one of Python's compiled ones.
    environment["compiled_classes"] = json!({});
    let runs = [".", "a", "b"].map(|folder| Run {
        folder: folder.to_owned(),
        roots: Vec::new(),
    });
    let step = |name: &str, args: Value| json!({ "name": name, "args": args });
    let extend = || step("extend", json!(["shop.db.Model"]));
    let any_name = json!([{ "regex": ".", "flags": "" }]);
    let selected = vec![
        step("that", json!([])),
        extend(),
        step("should", json!([])),
        step("notExist", json!([])),
    ];
    let asked = vec![
        step("should", json!([])),
        extend(),
        step("andShould", json!([])),
        step("haveNameMatching", any_name),
    ];
    let dir = std::env::temp_dir().join(format!("eess-py-one-cause-{}", std::process::id()));
    let first = "a/one.py";
    // A condition offers no name of the base's: it would pass whatever is under that.
    for (steps, module, file, line, mend) in [
        (
            &selected,
            "shop.db",
            "shop/db.py",
            4,
            "Name `shop.db.Base` too",
        ),
        (
            &selected,
            "shop.gone",
            first,
            2,
            "Generate or install the module",
        ),
        (
            &selected,
            "shop.either",
            first,
            2,
            "Name `shop.either.Base` too",
        ),
        (&asked, "shop.db", "shop/db.py", 4, "Leave the classes"),
        (
            &asked,
            "shop.gone",
            first,
            2,
            "Generate or install the module",
        ),
        (&asked, "shop.either", first, 2, "Leave the classes"),
    ] {
        let project = json!([{ "chain": [step("project", json!([{ "root": "." }]))] }]);
        let chain = [vec![step("classes", project)], steps.clone()].concat();
        let plan = json!({ "chain": chain });
        let _ = std::fs::remove_dir_all(&dir);
        let import = format!("from {module} import Base\n");
        let class = |name| format!("{import}class {name}(Base): ...\n");
        for (path, text) in [
            ("shop/__init__.py", String::new()),
            (
                "shop/db.py",
                "class Model: ...\nclass Under(Model): ...\nclass Beside: ...\nBase = made()\n"
                    .to_owned(),
            ),
            (
                "shop/either.py",
                "try:\n    from shop.db import Under as Base\nexcept ImportError:\n    from shop.db import Beside as Base\n"
                    .to_owned(),
            ),
            ("a/one.py", class("One")),
            ("b/two.py", class("Two") + &class("Three")),
            ("shop/again.py", import.clone()),
            (
                "z.py",
                "from shop.again import Base\nclass Last(Base): ...\n".to_owned(),
            ),
        ] {
            std::fs::create_dir_all(dir.join(path).parent().unwrap()).unwrap();
            std::fs::write(dir.join(path), text).unwrap();
        }
        let shared = [".".to_owned()];
        let (_, said) = said(
            request(&plan, &environment, &shared, Some(&runs)),
            false,
            &dir.canonicalize().unwrap(),
        );
        let _ = std::fs::remove_dir_all(&dir);
        let receipt = said.unwrap();
        let causes: Vec<&Value> = receipt["violations"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|found| found["bypassFilters"] == true)
            .collect();
        let [cause] = causes[..] else {
            panic!("{module}: {receipt:#}");
        };
        let message = cause["message"].as_str().unwrap();
        let waits = "(4 classes wait on it, among them `a.one.One` and `b.two.Two`)";
        assert!(message.ends_with(waits), "{message}");
        let at = cause["file"].as_str().unwrap();
        assert!(at.ends_with(file) && cause["line"] == line, "{cause:#}");
        let said = cause["suggestion"].as_str().unwrap();
        assert!(said.starts_with(mend), "{said}");
    }
}

/// A folder that the project's `ignore` leaves out is a run here, for it holds Python: the law writes no filter of it, which a
/// selection refuses as one that matches no file. A selection of each kind that a rule may be of, and the rule of it.
#[test]
fn the_law_holds_where_the_ignore_empties_a_run() {
    let doc = json_file(&RULES.set("imports").join("cases.json"));
    let environment = &doc["answers"][PYTHON]["environment"];
    let dir = std::env::temp_dir().join(format!("eess-py-law-{}-emptied", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (file, text) in [
        (
            "app/a.py",
            "class A:\n    def of(self):\n        print(1)\n",
        ),
        ("broken/half.py", "class Half(\n"),
        ("root.py", "def g():\n    print(2)\n"),
    ] {
        std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
        std::fs::write(dir.join(file), text).unwrap();
    }
    let fixture = dir.canonicalize().unwrap();
    for (subject, holds) in [
        ("modules", 2),
        ("functions", 2),
        ("calls", 2),
        ("classes", 1),
    ] {
        for select in [true, false] {
            let project =
                json!({ "chain": [{ "name": "project", "args": [{ "ignore": ["broken/**"] }] }] });
            let plan = json!({ "chain": [
                { "name": subject, "args": [project] }, { "name": "should", "args": [] },
            ] });
            let case = json!({ "name": subject, "plan": plan, "select": select });
            let (project, shared, runs) = runs_of(&case, &fixture).unwrap();
            assert_eq!(
                runs.len(),
                3,
                "the project's, and one of each folder: {runs:?}"
            );
            let of_runs = (&*project, &*shared, &*runs);
            let mut met = Met::default();
            let differ = differs(&case, environment, &fixture, of_runs, &mut met);
            assert!(differ.is_empty(), "{subject}: {}", differ.join("\n"));
            assert_eq!(met.emptied, 1, "the run of `broken`, and no other");
            let (said, judged) = said(
                request(&plan, environment, &shared, Some(&runs)),
                select,
                &fixture,
            );
            let count = if select {
                said["elements"].as_array().unwrap().len()
            } else {
                usize::try_from(judged.unwrap()["evidence"]["examined"].as_i64().unwrap()).unwrap()
            };
            assert_eq!(count, holds, "{subject}: {said}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A member nested in another, made of a case's root two folders or more below the project's: the inner
/// member is that root's folder, its run puts the root on the path; the outer member is the first folder
/// on the way, its run puts its own folder and the root on the path, so it collects what the inner run owns (the enforcement review of task 97, its B1). `None`
/// where the case has no such root.
fn nested_of(case: &Value, fixture: &Path) -> Option<(String, Vec<String>, Vec<Run>)> {
    let call = &case["plan"]["chain"][0]["args"][0]["chain"][0]["args"][0];
    let project = call["root"].as_str().map_or_else(|| ".".to_owned(), normal);
    let roots: Vec<String> = case["roots"]
        .as_array()?
        .iter()
        .map(|r| normal(r.as_str().unwrap()))
        .collect();
    if roots
        .iter()
        .any(|root| behind_a_marker(fixture, &project, root))
    {
        return None;
    }
    let below = |root: &str| -> Option<Vec<String>> {
        let rest = if project == "." {
            root
        } else {
            root.strip_prefix(&format!("{project}/"))?
        };
        let parts: Vec<String> = rest.split('/').map(str::to_owned).collect();
        (parts.len() >= 2).then_some(parts)
    };
    let (root, parts) = roots
        .iter()
        .find_map(|root| below(root).map(|parts| (root.clone(), parts)))?;
    let outer = normal(&format!("{project}/{}", parts[0]));
    let inner = root.clone();
    if outer == inner || !holds_python(&fixture.join(&inner)) {
        return None;
    }
    let shared = roots.iter().filter(|r| **r != root).cloned().collect();
    let runs = vec![
        Run {
            folder: project.clone(),
            roots: Vec::new(),
        },
        Run {
            folder: outer.clone(),
            roots: vec![outer, root.clone()],
        },
        Run {
            folder: inner,
            roots: vec![root],
        },
    ];
    Some((project, shared, runs))
}

fn holds_python(folder: &Path) -> bool {
    std::fs::read_dir(folder).is_ok_and(|entries| {
        entries.filter_map(Result::ok).any(|entry| {
            let path = entry.path();
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                holds_python(&path)
            } else {
                path.extension().is_some_and(|e| e == "py")
            }
        })
    })
}

/// A folder of the project as a glob of the rule's, which matches paths from the project's root.
fn glob_of(project: &str, folder: &str) -> Option<String> {
    if folder == project {
        return None;
    }
    let from = if project == "." {
        folder
    } else {
        folder
            .strip_prefix(&format!("{project}/"))
            .unwrap_or(folder)
    };
    Some(format!("{from}/**"))
}

/// The files run `at` of `runs` judges, as path filters over the project: first those it owns (its folder,
/// less the deeper runs' folders in it), then, for each of its own roots, those of each other run that the
/// root holds, which the run collects too (the enforcement review of task 97, its B1). Each piece is a list
/// of (filter, glob) and whether the run owns its files.
fn pieces(project: &str, runs: &[Run], at: usize) -> Vec<(Vec<(&'static str, String)>, bool)> {
    let inside = |outer: &str, inner: &str| inner != outer && under(inner, outer);
    let piece = |base: &str, owner: usize| -> Vec<(&'static str, String)> {
        let mut filters = Vec::new();
        filters.extend(glob_of(project, base).map(|glob| ("resideIn", glob)));
        for (other, run) in runs.iter().enumerate() {
            if other != owner
                && inside(&runs[owner].folder, &run.folder)
                && under(&run.folder, base)
            {
                filters.extend(glob_of(project, &run.folder).map(|glob| ("doNotResideIn", glob)));
            }
        }
        filters
    };
    let mut out = vec![(piece(&runs[at].folder, at), true)];
    for root in runs[at].roots.iter().map(|root| normal(root)) {
        for (owner, run) in runs.iter().enumerate() {
            if owner == at {
                continue;
            }
            let deeper = |base: &str| {
                runs.iter().enumerate().any(|(other, e)| {
                    other != owner && inside(&run.folder, &e.folder) && under(base, &e.folder)
                })
            };
            // A run collects another's files only through a root that lies in that run's folder: its files
            // there, less those a run deeper still owns. A root that holds the other run's folder, as the
            // project's folder does, collects none of them (the enforcement re-check of task 97, its N1).
            let found = (under(&root, &run.folder) && !deeper(&root)).then(|| piece(&root, owner));
            // Two roots that hold the same files collect them once.
            if let Some(filters) =
                found.filter(|filters| !out.iter().any(|(had, _)| had == filters))
            {
                out.push((filters, false));
            }
        }
    }
    out
}

/// `plan` restricted by `filters`, written before its own.
fn restricted(plan: &Value, filters: &[(&'static str, String)]) -> Value {
    let mut steps = vec![json!({ "name": "that", "args": [] })];
    steps.extend(
        filters
            .iter()
            .map(|(name, glob)| json!({ "name": name, "args": [glob] })),
    );
    let mut plan = plan.clone();
    let chain = plan["chain"].as_array_mut().unwrap();
    for (offset, step) in steps.into_iter().enumerate() {
        chain.insert(1 + offset, step);
    }
    plan
}

/// The files that the project of `plan` keeps, as whole paths: each is a finding of the rule that there be no module. None where the
/// project is refused. What the engine says of a filter is what the law is there to ask, so it is not what is read here.
fn kept(plan: &Value, ask: impl Fn(&Value) -> Option<Value>) -> Option<Vec<PathBuf>> {
    let mut of_files = plan["chain"][0].clone();
    of_files["name"] = json!("modules");
    let none = json!({ "chain": [of_files, { "name": "should", "args": [] }, { "name": "notExist", "args": [] }] });
    let receipt = ask(&none)?;
    let findings = receipt["violations"].as_array().unwrap().iter();
    let files = findings.filter_map(|finding| finding["file"].as_str());
    Some(files.map(PathBuf::from).collect())
}

/// The rule of the files that the globs of `plan` select: of its modules, by its filters of paths alone.
fn files_of(plan: &Value) -> Value {
    let mut plan = plan.clone();
    let chain = plan["chain"].as_array_mut().unwrap();
    chain[0]["name"] = json!("modules");
    chain.retain(|step| {
        ["modules", "that", "resideIn", "doNotResideIn"].contains(&step["name"].as_str().unwrap())
    });
    plan
}

/// What a cause that another run's roots answer says to do with the runs, and what it says alone.
const WITH_THE_RUNS: &str =
    "Import it from a module this run finds, or move it to a package every run has.";
const ALONE: &str =
    "Install the package that provides it in this environment, or correct the name.";
/// And where the project bears the name: the folder that holds it is one more, which the finding says and this law does not
/// compare ([`seen`]).
const ITS_FOLDER: (&str, &str) = (", or, if the program runs with `", "'] })");

/// The words a cause that another run's roots answer has alone, in its run, where no root holds the
/// name: the message the engine gives with the runs, and the one it gives alone.
fn as_alone(message: &str) -> String {
    let opening = "only another run of pytest finds `";
    // On a file, and of a name of the rule's that is asked where the rule selects a file (bug 0915).
    let closing = ["` here", "and this rule selects no file there"];
    let Some(start) = message.find(opening) else {
        return message.to_owned();
    };
    let name_starts = start + opening.len();
    let name_ends = name_starts + message[name_starts..].find('`').unwrap();
    let name = &message[name_starts..name_ends];
    let ends = closing.iter();
    let end = ends.filter_map(|closing| Some(message[start..].find(closing)? + closing.len()));
    let end = start + end.min().unwrap();
    format!(
        "{}`{name}` is neither a module of the project nor installed in this environment{}",
        &message[..start],
        &message[end..]
    )
}

/// The rule's sentence (`describeRule().rule`).
fn sentence(plan: &Value) -> String {
    eess_py_native::plan::describe_answer(plan)["described"]["rule"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_default()
}

/// A finding as the law compares it: as the rule `plan` would say it of its own sentence (`restricted`
/// says a restricted rule's), every field but that sentence, and the words a cause has alone.
fn seen(finding: &Value, restricted: &str, plan: &str) -> String {
    let mut finding = finding.clone();
    if let Some(object) = finding.as_object_mut() {
        object.remove("rule");
        if let Some(Value::String(message)) = object.get("message") {
            let alone = as_alone(message);
            object.insert("message".to_owned(), json!(alone));
        }
        if let Some(Value::String(fix)) = object.get("suggestion") {
            let mut alone = fix.replacen(WITH_THE_RUNS, ALONE, 1);
            let (from, to) = ITS_FOLDER;
            if let Some(start) = alone.find(from)
                && let Some(end) = alone[start..].find(to)
            {
                alone.replace_range(start..start + end + to.len(), "");
                alone = alone.replacen("environment, correct", "environment, or correct", 1);
            }
            object.insert("suggestion".to_owned(), json!(alone));
        }
    }
    let text = finding.to_string();
    if restricted.is_empty() {
        text
    } else {
        text.replace(restricted, plan)
    }
}

/// The name of the rule's own that a finding says no module, file or function is known to have; `None` for any other finding.
fn of_a_name(message: &str) -> Option<&str> {
    let (_, said) = [
        "this rule's target ",
        "whether the target ",
        "what the target ",
    ]
    .iter()
    .find_map(|opening| message.split_once(opening))?;
    let ends = [" names ", " passes over every object: "];
    let end = ends.iter().filter_map(|end| said.find(end)).min()?;
    Some(&said[..end])
}

/// Whether a finding is that a name the rule declares missing is there.
fn is_expired(message: &str) -> bool {
    message.starts_with("this rule's .expectMissing(") && message.contains(" has expired: ")
}

/// Whether a finding is that no import of the modules the rule selects is of a name it declares missing: so of the runs together
/// only where each says it alone, for the import may be of any run's files (plan 0686, task 92; spike 1048).
fn is_stale_by_the_imports(message: &str) -> bool {
    message.starts_with("this rule's .expectMissing(")
        && message.contains(" is stale: ")
        && message.contains(", and no import of the modules it selects is of a module ")
}

/// The declaration that a finding says the project bears the name of: so of the runs together only where each asking says
/// something of the declaration and none that it has expired, for a name whose first part another run holds is that run's,
/// and is declared for this one (the same task; the review of its second step).
fn borne_declaration(message: &str) -> Option<&str> {
    let (declared, _) = message.split_once(" declares a name that the project's ")?;
    declared.strip_prefix("this rule's ")
}

/// The declaration a finding of the rule itself is about, as the rule writes it.
fn declaration_of(message: &str) -> Option<&str> {
    let said = message.strip_prefix("this rule's .expectMissing(")?;
    let end = said.find("')")?;
    Some(&message["this rule's ".len()..message.len() - said.len() + end + 2])
}

/// Where what the runs say of the rule's own names (`told`) is not what each that has a say says alone (`by_run`), combined by hand:
/// a name that one run has nothing to say of is right; one that a run cannot say of is open, in that run's words; and of any other
/// one thing is said, one run's. What to do about that may be more than one run's, and this law does not read it.
fn names_differ(by_run: &[Vec<String>], told: &[String]) -> Vec<String> {
    let said = |findings: &[String]| -> BTreeMap<String, Vec<String>> {
        let mut said: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for finding in findings {
            let whole: Value = serde_json::from_str(finding).unwrap();
            let message = whole["message"].as_str().unwrap();
            assert_eq!(whole["bypassFilters"], true, "{finding}");
            let of_it = said.entry(of_a_name(message).unwrap().to_owned());
            let of_it = of_it.or_default();
            // A name that two targets hold is said of each, and is one name here.
            if !of_it.contains(&message.to_owned()) {
                of_it.push(message.to_owned());
            }
        }
        said
    };
    let (by_run, told): (Vec<_>, _) = (by_run.iter().map(|run| said(run)).collect(), said(told));
    let names: BTreeSet<&String> = by_run
        .iter()
        .flat_map(BTreeMap::keys)
        .chain(told.keys())
        .collect();
    let mut out = Vec::new();
    for name in names {
        let each: Vec<&Vec<String>> = by_run.iter().filter_map(|run| run.get(name)).collect();
        let all: BTreeSet<&String> = each.iter().copied().flatten().collect();
        let open = |message: &&&String| message.contains(" is not known: ");
        let opens: BTreeSet<&String> = all.iter().filter(open).copied().collect();
        let now: Vec<&String> = told.get(name).into_iter().flatten().collect();
        let right = if each.len() < by_run.len() {
            now.is_empty()
        } else if opens.is_empty() {
            // A name that only a run with no say finds is said to be that run's, and not what of the project's bears it.
            matches!(now[..], [now] if all.iter().any(|alone| alone.starts_with(now.as_str())))
        } else {
            now.iter().copied().collect::<BTreeSet<_>>() == opens
        };
        if !right {
            out.push(format!(
                "what is said of {name} differs, {} of {} runs saying anything of it alone:\n      runs    {now:?}\n      by hand {all:?}",
                each.len(),
                by_run.len()
            ));
        }
    }
    out
}

/// An element by its file, its line and its name: two of one name on one line are one here, as they are to the
/// kernel (bug 0961), and [`selects`] says that it cannot count them. A module's name is left out, for two runs may
/// name one module otherwise.
type Named = (String, String, Option<String>);

/// The elements a run selects, asked alone with `request`, where it examines `examined` of them: by `select()`. That
/// refuses where the run leaves another element undecided, and there each function is found by one of two opposite
/// conditions, for it has type hints or lacks one. Or why they cannot be named: a count between two bounds would let
/// a wrong one pass.
fn selects(request: &Value, examined: i64, fixture: &Path) -> Result<BTreeSet<Named>, String> {
    let chain = &request["plan"]["chain"];
    let subject = &chain[0]["name"];
    let named = |element: &Value| {
        let name = (subject != "modules").then(|| element["element"].to_string());
        // `select()` names a file as a finding does, whole (task 103): read as it is handed back, so that a
        // selection's file and a finding's of one module are compared as the same text.
        let file = element["file"].as_str().unwrap();
        (file.to_owned(), element["line"].to_string(), name)
    };
    let (selection, _) = said(request.clone(), true, fixture);
    let every: BTreeSet<Named> = if let Some(elements) = selection["elements"].as_array() {
        elements.iter().map(named).collect()
    } else if subject == "functions" {
        let last = chain.as_array().unwrap().len() - 1;
        let mut found = BTreeSet::new();
        for condition in ["haveTypeHints", "notHaveTypeHints"] {
            let mut request = request.clone();
            request["plan"]["chain"][last] = json!({ "name": condition, "args": [] });
            let (_, collected) = said(request, false, fixture);
            let collected = collected.ok_or("a rule of type hints is refused")?;
            // A cause is told of what is not known to be selected.
            let findings = collected["violations"].as_array().unwrap().iter();
            found.extend(findings.filter(|f| f["bypassFilters"] != true).map(&named));
        }
        found
    } else {
        return Err(format!("{}", selection["reason"]));
    };
    if usize::try_from(examined) == Ok(every.len()) {
        Ok(every)
    } else {
        Err(format!("it examines {examined}, and names {every:?}"))
    }
}

/// How many elements only a run that collects their file selects: what each run selects, `asked` alone of its own
/// files (`true`) or of those it collects, with how many it examines.
fn only_collected(asked: &[(bool, Value, i64)], fixture: &Path) -> Result<usize, String> {
    let (mut own, mut collects) = (BTreeSet::new(), BTreeSet::new());
    for (owned, request, examined) in asked {
        let every = if *owned { &mut own } else { &mut collects };
        every.extend(selects(request, *examined, fixture)?);
    }
    Ok(collects.difference(&own).count())
}

/// What the law met, so that it is seen to have met it: findings of a name only another run holds, rules with a run
/// that collects another's files, those of them where such a run examines something, elements that only it selects, and runs whose
/// every file the `ignore` leaves out.
#[derive(Default)]
struct Met {
    elsewhere: usize,
    collecting: usize,
    counted: usize,
    only_collected: usize,
    emptied: usize,
}

/// Where the answer of the runs differs from the runs asked alone, combined by hand.
fn differs(
    case: &Value,
    environment: &Value,
    fixture: &Path,
    (project, shared, runs): (&str, &[String], &[Run]),
    met: &mut Met,
) -> Vec<String> {
    let plan = &case["plan"];
    let select = case["select"] == true;
    let (whole, collected) = said(
        request(plan, environment, shared, Some(runs)),
        select,
        fixture,
    );
    let roots_of = |run: &Run| [shared, &run.roots[..]].concat();
    let mut out = Vec::new();
    let original = sentence(plan);
    // What each run says of the rule's own names, the rule asked whole.
    let mut names_of_runs: Vec<Vec<String>> = Vec::new();
    // A refusal in one run is the rule's: the first run's in the request's order, the rule asked whole.
    for run in runs {
        let (alone, receipt) = said(
            request(plan, environment, &roots_of(run), None),
            select,
            fixture,
        );
        if alone["judged"] != true && !select {
            if whole != alone {
                out.push(format!(
                    "a run refuses ({alone}), and the runs answer {whole}"
                ));
            }
            return out;
        }
        let findings = receipt.map(|receipt| receipt["violations"].as_array().unwrap().clone());
        let of_names = findings.iter().flatten().filter(|finding| {
            finding["file"].as_str().unwrap_or_default().is_empty()
                && of_a_name(finding["message"].as_str().unwrap_or_default()).is_some()
        });
        names_of_runs.push(of_names.map(|finding| seen(finding, "", "")).collect());
    }
    // Each run's own files, and those it collects of another's, asked alone with its roots.
    let mut alone: Vec<(usize, bool, Value, Option<Value>, String)> = Vec::new();
    let mut asked: Vec<(bool, Value, i64)> = Vec::new();
    // The runs that judge a file the rule's globs select.
    let mut reached: Vec<usize> = Vec::new();
    // A folder whose files the `ignore` leaves out is no filter of the law's: no file in it is a run's to judge, and none is taken
    // from another run.
    let kept = kept(plan, |plan| {
        said(request(plan, environment, shared, None), false, fixture).1
    });
    let is_empty = |glob: &str| {
        let folder = fixture
            .join(project)
            .join(glob.strip_suffix("/**").unwrap());
        kept.as_ref()
            .is_some_and(|kept| !kept.iter().any(|file| file.starts_with(&folder)))
    };
    for (at, run) in runs.iter().enumerate() {
        for (mut filters, owned) in pieces(project, runs, at) {
            if filters
                .iter()
                .any(|(name, glob)| *name == "resideIn" && is_empty(glob))
            {
                met.emptied += 1;
                continue;
            }
            filters.retain(|(_, glob)| !is_empty(glob));
            let restricted = restricted(plan, &filters);
            let of_files = request(&files_of(&restricted), environment, &roots_of(run), None);
            let (files, _) = said(of_files, true, fixture);
            if reached.last() != Some(&at) && files["elements"] != json!([]) {
                reached.push(at);
            }
            let request = request(&restricted, environment, &roots_of(run), None);
            let (said, collected) = said(request.clone(), select, fixture);
            let examined = collected
                .as_ref()
                .and_then(|receipt| receipt["evidence"]["examined"].as_i64());
            asked.push((owned, request, examined.unwrap_or_default()));
            alone.push((at, owned, said, collected, sentence(&restricted)));
        }
    }
    met.collecting += usize::from(alone.iter().any(|(_, owned, ..)| !owned));
    if select {
        // Refused where a run refuses; else each run's own elements, in the walk's order.
        let refused = alone.iter().any(|(_, _, said, ..)| said["judged"] != true);
        if refused != (whole["judged"] != true) {
            out.push(format!("a run refuses: {refused}; the runs answer {whole}"));
            return out;
        }
        if refused {
            return out;
        }
        let place = |e: &Value| e.to_string();
        // An element two runs select is one.
        let mut by_hand: Vec<Value> = Vec::new();
        for (_, _, said, ..) in &alone {
            for element in said["elements"].as_array().unwrap() {
                if !by_hand.contains(element) {
                    by_hand.push(element.clone());
                }
            }
        }
        let mut elements = whole["elements"].as_array().unwrap().clone();
        by_hand.sort_by_key(place);
        elements.sort_by_key(place);
        if elements != by_hand {
            out.push(format!(
                "the elements selected differ:\n      runs    {elements:?}\n      by hand {by_hand:?}"
            ));
        }
        return out;
    }
    let (Some(collected), true) = (collected, whole["judged"] == true) else {
        out.push(format!("no run refuses, and the runs answer {whole}"));
        return out;
    };
    // The runs whose files the rule's globs select have a say of its names; where they select none at all, each has.
    let mut has_a_say = reached;
    if has_a_say.is_empty() {
        has_a_say.extend(0..runs.len());
    }
    // Run by run, in the request's order: what an earlier run said is said once (a multiset otherwise).
    let mut by_hand: Vec<String> = Vec::new();
    let mut of_the_rule: BTreeSet<String> = BTreeSet::new();
    // A declaration that no import is of, and how many of the askings say so; and each that some run says has expired.
    let mut expired: BTreeSet<String> = BTreeSet::new();
    // How many findings of the rule itself the askings give of each declaration: one each at most.
    let mut spoken_of: BTreeMap<String, usize> = BTreeMap::new();
    let mut stale: BTreeMap<String, usize> = BTreeMap::new();
    let (mut examined, mut undecided) = (0, 0);
    let mut examined_too = 0;
    for at in 0..runs.len() {
        let before = by_hand.len();
        for (_, owned, said, receipt, restricted) in alone.iter().filter(|(run, ..)| *run == at) {
            let Some(receipt) = receipt else {
                out.push(format!("a run restricted to its files is refused: {said}"));
                return out;
            };
            for finding in receipt["violations"].as_array().unwrap() {
                let file = finding["file"].as_str().unwrap_or_default();
                let message = finding["message"].as_str().unwrap_or_default();
                // Asked of the rule whole, above.
                if file.is_empty() && of_a_name(message).is_some() {
                    continue;
                }
                if let Some(declared) = declaration_of(message).filter(|_| file.is_empty()) {
                    *spoken_of.entry(declared.to_owned()).or_default() += 1;
                }
                if file.is_empty() && is_expired(message) {
                    let (declared, _) = message.split_once(" has expired: ").unwrap();
                    expired.insert(declared.trim_start_matches("this rule's ").to_owned());
                    if !has_a_say.contains(&at) {
                        continue;
                    }
                }
                let seen = seen(finding, restricted, &original);
                if file.is_empty() && is_stale_by_the_imports(message) {
                    *stale.entry(seen).or_default() += 1;
                } else if file.is_empty() {
                    of_the_rule.insert(seen);
                } else if !by_hand[..before].contains(&seen) {
                    by_hand.push(seen);
                }
            }
            // Each subject counted undecided in the run that owns it, and examined there or in one that collects it.
            let examines = receipt["evidence"]["examined"].as_i64().unwrap();
            if *owned {
                examined += examines;
                undecided += receipt["evidence"]["undecided"].as_i64().unwrap_or(0);
            } else {
                examined_too += examines;
            }
        }
    }
    let everywhere = |said: &(String, usize)| said.1 == alone.len();
    of_the_rule.extend(stale.into_iter().filter(everywhere).map(|(seen, _)| seen));
    of_the_rule.retain(|seen| {
        let whole: Value = serde_json::from_str(seen).unwrap();
        let declared = borne_declaration(whole["message"].as_str().unwrap_or_default());
        declared.is_none_or(|declared| {
            !expired.contains(declared) && spoken_of.get(declared) == Some(&alone.len())
        })
    });
    if examined_too > 0 {
        match only_collected(&asked, fixture) {
            Ok(more) => {
                met.counted += 1;
                met.only_collected += more;
                examined += i64::try_from(more).unwrap();
            }
            Err(why) => out.push(format!(
                "what the runs select is not to be counted by hand: {why}"
            )),
        }
    }
    let findings = collected["violations"].as_array().unwrap();
    met.elsewhere += findings
        .iter()
        .filter(|f| {
            f["message"]
                .as_str()
                .is_some_and(|m| m.contains("only another run of pytest finds"))
        })
        .count();
    let on = |file: bool| -> Vec<String> {
        findings
            .iter()
            .filter(|f| f["file"].as_str().unwrap_or_default().is_empty() != file)
            .map(|f| seen(f, "", ""))
            .collect()
    };
    let (names, about_the_rule): (Vec<String>, Vec<String>) =
        on(false).into_iter().partition(|finding| {
            let finding: Value = serde_json::from_str(finding).unwrap();
            of_a_name(finding["message"].as_str().unwrap_or_default()).is_some()
        });
    let names_of_runs: Vec<Vec<String>> = has_a_say
        .iter()
        .map(|&at| names_of_runs[at].clone())
        .collect();
    out.extend(names_differ(&names_of_runs, &names));
    // One cause two runs give in their own words (alone, "no root holds `x`"; with the runs, "only another
    // run finds `x`") reads as one by hand; a finding said twice in the same words stays two.
    let mut on_files: Vec<String> = Vec::new();
    let mut raw: Vec<&Value> = Vec::new();
    for finding in findings
        .iter()
        .filter(|f| !f["file"].as_str().unwrap_or_default().is_empty())
    {
        let normal = seen(finding, "", "");
        let worded_otherwise = on_files
            .iter()
            .zip(&raw)
            .any(|(had, was)| *had == normal && *was != finding);
        if !worded_otherwise {
            on_files.push(normal);
            raw.push(finding);
        }
    }
    let about_set: BTreeSet<String> = about_the_rule.iter().cloned().collect();
    // Compared as lists, so a finding said twice is seen (the enforcement review's S16).
    on_files.sort();
    by_hand.sort();
    if on_files != by_hand {
        let runs_only: Vec<_> = on_files
            .iter()
            .filter(|f| !by_hand.contains(f))
            .take(3)
            .collect();
        let hand_only: Vec<_> = by_hand
            .iter()
            .filter(|f| !on_files.contains(f))
            .take(3)
            .collect();
        out.push(format!(
            "the findings on files differ ({} against {} by hand):\n      the runs' alone {runs_only:?}\n      by hand alone  {hand_only:?}",
            on_files.len(),
            by_hand.len()
        ));
    }
    if about_set != of_the_rule || about_the_rule.len() != about_set.len() {
        out.push(format!(
            "what is said of the rule itself differs, or is said twice:\n      runs    {about_the_rule:?}\n      by hand {of_the_rule:?}"
        ));
    }
    let evidence = &collected["evidence"];
    if evidence["examined"] != examined || evidence["undecided"].as_i64().unwrap_or(0) != undecided
    {
        out.push(format!(
            "examined {} and undecided {} where the runs asked alone examine {examined} and leave {undecided} undecided",
            evidence["examined"], evidence["undecided"]
        ));
    }
    // A glob that matches no file is why a rule examined nothing, whichever run it is said in.
    let (_, whole_alone) = said(
        request(plan, environment, &roots_of(&runs[0]), None),
        false,
        fixture,
    );
    let dead = whole_alone.map(|receipt| receipt["evidence"]["deadGlob"].clone());
    let wanted = if evidence["examined"] == 0 {
        dead.unwrap_or(Value::Null)
    } else {
        Value::Null
    };
    if evidence["deadGlob"] != wanted {
        out.push(format!(
            "deadGlob {} where {wanted} is wanted",
            evidence["deadGlob"]
        ));
    }
    out
}

/// One run of every file, named, answers as a request that names none, byte for byte; several runs
/// answer as they are asked one by one and combined by hand.
#[test]
fn one_request_equals_the_runs_asked_one_by_one() {
    // Every case, with its fixture and the recorded environment it is asked in.
    let mut cases: Vec<(String, Value, PathBuf, Value)> = Vec::new();
    for set in RULES.recorded_sets() {
        let dir = RULES.set(&set);
        let doc = json_file(&dir.join("cases.json"));
        let rules = json_file(&dir.join("rules.json"));
        let fixture: PathBuf = dir.join("fixture").canonicalize().unwrap();
        for case in rules["rules"].as_array().unwrap() {
            if case["pending"].is_string() {
                continue;
            }
            let mut environment = doc["answers"][PYTHON]["environment"].clone();
            for (key, value) in case["environment"].as_object().into_iter().flatten() {
                environment[key] = value.clone();
            }
            cases.push((set.clone(), case.clone(), fixture.clone(), environment));
        }
    }
    let next = AtomicUsize::new(0);
    let (asked, several, elsewhere, collecting, counted, emptied) = (
        AtomicUsize::new(0),
        AtomicUsize::new(0),
        AtomicUsize::new(0),
        AtomicUsize::new(0),
        AtomicUsize::new(0),
        AtomicUsize::new(0),
    );
    let failures = Mutex::new(Vec::new());
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some((set, case, fixture, environment)) =
                    cases.get(next.fetch_add(1, Ordering::Relaxed))
                {
                    let at = format!("{set} · {}", case["name"].as_str().unwrap());
                    let mut found = Vec::new();
                    let select = case["select"] == true;
                    let roots: Vec<String> = case["roots"].as_array().map_or_else(
                        || vec![".".to_owned()],
                        |roots| roots.iter().map(|r| r.as_str().unwrap().to_owned()).collect(),
                    );
                    let plan = &case["plan"];
                    // One run of every file is no run at all.
                    let (none, _) = said(request(plan, environment, &roots, None), select, fixture);
                    let project = normal(
                        plan["chain"][0]["args"][0]["chain"][0]["args"][0]["root"]
                            .as_str()
                            .unwrap_or("."),
                    );
                    let one = [Run {
                        folder: project,
                        roots: Vec::new(),
                    }];
                    let (named, _) =
                        said(request(plan, environment, &roots, Some(&one)), select, fixture);
                    asked.fetch_add(1, Ordering::Relaxed);
                    if named != none {
                        found.push(format!(
                            "{at}: one run of the project's folder answers otherwise than none:\n      one  {named}\n      none {none}"
                        ));
                    }
                    let made = [runs_of(case, fixture), nested_of(case, fixture)];
                    for (project, shared, runs) in made.into_iter().flatten() {
                        several.fetch_add(1, Ordering::Relaxed);
                        let mut met = Met::default();
                        let differ = differs(
                            case,
                            environment,
                            fixture,
                            (&project, &shared, &runs),
                            &mut met,
                        );
                        elsewhere.fetch_add(met.elsewhere, Ordering::Relaxed);
                        collecting.fetch_add(met.collecting, Ordering::Relaxed);
                        counted.fetch_add(met.counted, Ordering::Relaxed);
                        emptied.fetch_add(met.emptied, Ordering::Relaxed);
                        found.extend(differ.into_iter().map(|d| {
                            format!("{at} (runs {runs:?}, shared {shared:?}): {d}")
                        }));
                    }
                    failures.lock().unwrap().extend(found);
                }
            });
        }
    });
    let (asked, several, elsewhere, collecting, counted, emptied) = (
        asked.into_inner(),
        several.into_inner(),
        elsewhere.into_inner(),
        collecting.into_inner(),
        counted.into_inner(),
        emptied.into_inner(),
    );
    let failures = failures.into_inner().unwrap();
    eprintln!(
        "py-rules runs: {asked} rules asked as one run, {several} as several ({collecting} with a run that collects another's files, {counted} of them where it examines something, each counted by hand), {elsewhere} findings of a name only another run holds, {emptied} runs with no file that the project keeps"
    );
    assert!(
        failures.is_empty(),
        "{} rule cases differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
    assert!(
        several > 500,
        "too few cases asked as several runs: {several}"
    );
    assert!(elsewhere > 0, "no finding of a name only another run holds");
    // Such a run is asked nothing, so a law that takes each run for one would compare nothing.
    assert!(
        (1..several / 10).contains(&emptied),
        "{emptied} runs with no file that the project keeps, of the runs of {several} rules"
    );
    assert!(
        collecting > 50,
        "too few cases with a run that collects another's files: {collecting}"
    );
    assert!(
        counted > 40,
        "too few cases where such a run examines something: {counted}"
    );
}
