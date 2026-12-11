//! The eess-ts conformance suite, replayed with no JavaScript.
//!
//! Each case under `native/conformance/cases/eess-ts/` is one rule execution recorded from the
//! eess-ts test suite: the rule as data, the project it ran on, and what eess-ts found. This
//! replays every case through the engine in this crate and compares all fourteen report fields,
//! in order, the count of units examined where the case recorded one, and each finding's
//! `identity` (what a baseline knows it by; `identities`, finding 3702), and the keys of each
//! violation a terminal hands its caller, in order, as the host builds the object (`keys`, finding
//! 4496: what a test runner prints of a failing check). For a case identical in
//! its findings, each recorded terminal run (`runs`) is replayed through the native terminal and
//! what it wrote compared write by write (reported apart, in the row's `runs`). See
//! `native/conformance/SCHEMA.md`.
//!
//!   cargo test --profile quick -p eess-ts-native --test conformance -- --nocapture
//!
//! Environment:
//!   CONFORMANCE_CASES   the cases directory        (default: ../../conformance/cases/eess-ts)
//!   EESS_ROOT           the eess clone, for cases whose project is a tsconfig on disk
//!   CONFORMANCE_REPORT  write every case's outcome here as JSON (what `analyze.mjs` reads)
//!   CONFORMANCE_STRICT  =1: fail on any differing case, the known ones included
//!   CONFORMANCE_ONLY    a substring of the case file name
//!
//! It fails on a judged case that differs from its recorded answer and is not listed in
//! `known-differences.json` (`cases`), or whose terminal run wrote differently and is not listed
//! there under `outputs`. A declined case or run never fails: it is counted, by reason. A case
//! `../removed-api.json` lists (its rule uses eess-ts API the native release removed, finding 6072)
//! is retired: counted by that file's reason, not judged.
#![expect(
    clippy::expect_used,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::Instant;

use eess_kernel::report::OutputFormat;
use eess_ts_native::check::checker;
use eess_ts_native::{eval, held, project, reader, rest, tsconfig, unused};
use serde_json::{Value, json};

#[path = "../../../conformance/replay/case_fold.rs"]
mod case_fold;
#[path = "../../../conformance/replay/known.rs"]
mod known;
#[path = "../../../conformance/replay/place.rs"]
mod place;
#[path = "../../../conformance/replay/stage_root.rs"]
mod stage_root;

const FIELDS: [&str; 14] = [
    "rule",
    "ruleId",
    "severity",
    "element",
    "file",
    "line",
    "kind",
    "message",
    "because",
    "suggestion",
    "docs",
    "codeFrame",
    "measured",
    "relatedFiles",
];
const TOKEN: &str = "<EESS>";
/// Where the clone "is" for a case that carries its own files.
const STAGED: &str = "/__eess__";

fn load(key: &Value, matchers: &reader::Matchers) -> project::Project {
    let step = &key["chain"][0];
    let workspace = step["name"] == "workspace";
    let mut paths: Vec<String> = if workspace {
        step["args"][0]
            .as_array()
            .expect("workspace paths")
            .iter()
            .filter_map(|v| v.as_str())
            .map(str::to_string)
            .collect()
    } else {
        vec![step["args"][0].as_str().expect("tsconfig path").to_string()]
    };
    if workspace {
        paths.sort();
    }
    let configs: Vec<tsconfig::Config> = paths
        .iter()
        .map(|p| tsconfig::read(p).expect("a recorded tsconfig reads"))
        .collect();
    project::load(&configs, workspace, matchers).expect("a recorded project loads")
}

/// What one recorded terminal run wrote, natively: each write to stdout and to stderr, or why the
/// run is not judged.
type Written = Result<(Vec<String>, Vec<String>), String>;

/// The terminal and its format, from a recorded run (`check`/`warn` take `{ format }`; a baseline,
/// a diff or another option is not taken).
fn terminal_of(run: &Value) -> Result<(eval::Terminal, OutputFormat), String> {
    let terminal = match run["terminal"].as_str() {
        Some("check") => eval::Terminal::Check,
        Some("warn") => eval::Terminal::Warn,
        Some("violations") => eval::Terminal::Violations,
        other => {
            return Err(format!(
                "the terminal `{}` is not one of check, warn, violations",
                other.unwrap_or("?")
            ));
        }
    };
    let args = run["args"].as_array().cloned().unwrap_or_default();
    let mut format = OutputFormat::Terminal;
    match args.first() {
        None | Some(Value::Null) => {}
        Some(Value::Object(options)) => {
            for (key, value) in options {
                match (key.as_str(), value) {
                    (_, Value::Null) => {}
                    ("format", Value::String(f)) => {
                        format = OutputFormat::parse(f, &eess_kernel::Invocation::of_process())
                            .ok_or_else(|| {
                                format!("the terminal's format `{f}` is not one this engine writes")
                            })?;
                    }
                    (other, _) => {
                        return Err(format!(
                            "the terminal's option `{other}` is not taken natively (a baseline, a diff)"
                        ));
                    }
                }
            }
        }
        Some(_) => return Err("the terminal's argument is not an options object".to_string()),
    }
    if args.len() > 1 {
        return Err("the terminal was given more than one argument".to_string());
    }
    Ok((terminal, format))
}

/// The findings, the count examined, how many files the project loaded, and each run's writes.
/// The findings, their identities, the count examined, the files loaded, what each run wrote, and
/// the keys of what each terminal asked for hands its caller.
type Judged = (
    Vec<Value>,
    Vec<Value>,
    Option<i64>,
    usize,
    Vec<Written>,
    BTreeMap<String, Value>,
);

/// What a case says its answer was given beside its plan (finding 5775): a project built by hand and
/// held in memory, as the host sends it (`{"tsConfigPath", "options", "files", "also", "disk"}`,
/// `held.rs`), and the disk walk's budget its test set (`walkBudget`).
#[derive(Clone, Copy, Default)]
struct Given<'a> {
    held: Option<&'a Value>,
    walk_budget: Option<i64>,
}

/// The rule's project: the one held as the host sends it, else read from its tsconfig.
fn project_of(
    given: Given<'_>,
    key: &Value,
    matchers: &reader::Matchers,
) -> Result<project::Project, String> {
    match given.held {
        Some(sent) => held::load_with(sent, matchers),
        None => Ok(load(key, matchers)),
    }
}

/// The engine's answer for one plan, in the current directory: the findings and the count examined,
/// and what each recorded terminal run writes, or why not.
fn judge(
    id: &str,
    plan: &Value,
    runs: &[Value],
    keyed: &[String],
    given: Given<'_>,
    scratch: &Path,
) -> Result<Judged, String> {
    let sidecar: HashMap<String, usize> = HashMap::new();
    let mut registry = eval::Registry::new(0);
    // Every eess-ts user's rule has its host's TypeScript checker for the types it reads (the host
    // builds stock's own program, finding 5572): here `ts-checker.mjs`, over stock's ts-morph
    // project of the rule's tsconfig, or, for a project held in memory, over the texts and options
    // its host sent (findings 5801, 5806).
    let mut own = given.held.and_then(|sent| held_checker(sent, scratch));
    let mut shared = SHARED_CHECKER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut checker = match given.held {
        Some(_) => own.as_mut(),
        None => {
            if shared.is_none() {
                *shared = disk_checker();
            }
            let cwd = std::env::current_dir()
                .map(|d| d.to_string_lossy().into_owned())
                .unwrap_or_default();
            shared.as_mut().map(|c| c.named_from(&cwd))
        }
    };
    registry.functions.checker = checker.is_some();
    let rule = eval::rule_of(id, plan, &sidecar, &mut registry)?;
    let key = eval::project_key(&rule).to_string();
    let value: Value = serde_json::from_str(&key).map_err(|e| format!("project key: {e}"))?;
    let head = value["chain"][0]["name"].as_str().unwrap_or_default();
    // A rule that reads no project (`schemaFromSDL()`) is judged against none.
    let no_project = key == eess_ts_native::graphql::NO_PROJECT;
    if !no_project
        && (!["project", "workspace"].contains(&head)
            || value["chain"].as_array().is_none_or(|c| c.len() != 1))
    {
        return Err("the rule's project is not project() or workspace()".to_string());
    }
    let with_matchers = !registry.builtins.is_empty() || !registry.functions.list.is_empty();
    let mut matchers = reader::Matchers::builtins(registry.builtins);
    matchers.2 = registry.functions.list;
    let project = if no_project {
        eess_ts_native::graphql::no_project()
    } else {
        project_of(given, &value, &matchers)?
    };
    let judged = judge_over(&rule, &project, runs, keyed, given, checker.take());
    let _ = std::fs::remove_file(scratch.join(HELD_FOR_CHECKER));
    // A host judges a rule with a matcher over the project it shares, read again only for what the
    // matchers match (finding 4377): that answer is the whole read's, or the case fails.
    if with_matchers && !no_project {
        let over = project::with_matchers(
            &project_of(given, &value, &reader::Matchers::none())?,
            matchers,
        );
        OVER_SHARED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if judge_over(&rule, &over, runs, keyed, given, None) != judged {
            OVER_SHARED_DIFFERS
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(id.to_string());
        }
    }
    judged
}

/// How many cases were judged over the shared project too, and those whose answer there differs
/// from the whole read's.
static OVER_SHARED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static OVER_SHARED_DIFFERS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Where the project a checker is handed is written, in the case's scratch folder.
const HELD_FOR_CHECKER: &str = "held-for-checker.json";

/// The checker of the rules over a project on the disk: one `ts-checker.mjs` for the run, which
/// keeps the ts-morph project of each tsconfig it is asked of, as stock's `project()` keeps it for
/// the tests after the first (building one costs some 2 s); not started until a rule reads a type.
/// Dropped after a case that panicked (its answer may be half read).
static SHARED_CHECKER: std::sync::Mutex<Option<checker::Checker>> = std::sync::Mutex::new(None);

fn checker_script() -> Option<PathBuf> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/replay/ts-checker.mjs")
        .canonicalize()
        .ok()
}

/// `ts-checker.mjs` over stock's ts-morph project of the rule's tsconfig.
fn disk_checker() -> Option<checker::Checker> {
    let command = format!("node {}", checker_script()?.display());
    checker::Checker::of(Some(&command), "/")
}

/// The checker of a project held in memory: `ts-checker.mjs` handed it (`--held`), not started
/// until a rule reads a type. `None` when its file could not be written: a rule that reads a type
/// is then declined by that (`needs the type checker`), as with no checker.
fn held_checker(sent: &Value, scratch: &Path) -> Option<checker::Checker> {
    let script = checker_script()?;
    let file = scratch.join(HELD_FOR_CHECKER);
    std::fs::create_dir_all(scratch).ok()?;
    std::fs::write(&file, json!([sent]).to_string()).ok()?;
    let command = format!("node {} --held {}", script.display(), file.display());
    checker::Checker::of(Some(&command), "/")
}

/// [`judge`] over `project`, the rule's project read for its matchers; `checker` answers the
/// types it reads, where it has one.
fn judge_over(
    rule: &eval::Rule,
    project: &project::Project,
    runs: &[Value],
    keyed: &[String],
    given: Given<'_>,
    checker: Option<&mut checker::Checker>,
) -> Result<Judged, String> {
    let mut by_file: HashMap<String, Vec<(String, u32)>> = HashMap::new();
    if eval::needs_exports(rule) {
        for verdict in unused::analyze(project) {
            if verdict.used == Some(false) {
                by_file
                    .entry(verdict.file)
                    .or_default()
                    .push((verdict.name, verdict.line));
            }
        }
    }
    let mut world = rest::World::new(project);
    if let Some(budget) = given.walk_budget {
        world = world.with_walk_budget(budget);
    }
    // A `tsconfig()` rule over a project held by hand reads the options its host sent.
    world.held_options = given
        .held
        .and_then(|sent| sent["options"].as_object().cloned());
    if let Some(reason) = eval::cannot_judge(rule, project, &world) {
        return Err(reason);
    }
    if let Some(checker) = checker
        && eval::needs_host(rule)
    {
        checker.answer(rule, project, &world, &by_file)?;
    }
    let mut session = eess_kernel::Session::for_invocation(&eess_kernel::Invocation::of_process());
    let outcome = eval::evaluate(rule, project, &world, &by_file, &mut session);
    let examined = serde_json::to_value(&outcome.receipt.evidence)
        .ok()
        .and_then(|e| e.get("examined").and_then(Value::as_i64));
    // Each terminal run, on a session of its own: what the filters and the terminal write, with
    // colour off (the recording ran under a test runner, whose output is not a terminal).
    let written: Vec<Written> = runs
        .iter()
        .map(|run| {
            let (terminal, format) = terminal_of(run)?;
            // An `expression()` matcher warns on its first match attempt in the process: whether
            // each was asked before this run (by an earlier rule holding the same matcher) is
            // part of what the run started from.
            if eval::broad_count(rule) > 0 {
                let asked: Vec<bool> = run
                    .get("broadMatchersAsked")
                    .and_then(Value::as_array)
                    .ok_or("the recording does not say whether its expression() matchers were asked before the run")?
                    .iter()
                    .map(|v| v.as_bool().ok_or("broadMatchersAsked holds other than booleans"))
                    .collect::<Result<_, _>>()?;
                eval::broad_asked_before(rule, &asked)?;
            }
            let cwd = std::env::current_dir()
                .map(|d| d.to_string_lossy().into_owned())
                .unwrap_or_default();
            let mut io = eess_kernel::Session::new(cwd);
            let _ = eval::terminal(rule, project, &world, &by_file, &mut io, terminal, format);
            Ok((io.stdout_writes().to_vec(), io.stderr_writes().to_vec()))
        })
        .collect();
    // The keys of each violation a terminal hands its caller (finding 4496), as the host's object.
    let mut keys = BTreeMap::new();
    for name in keyed {
        let terminal = match name.as_str() {
            "check" => eval::Terminal::Check,
            "warn" => eval::Terminal::Warn,
            "violations" => eval::Terminal::Violations,
            _ => continue,
        };
        let options = eval::TerminalOptions {
            format: OutputFormat::Terminal,
            baseline: None,
            diff: None,
            aggregating: false,
        };
        let mut io = eess_kernel::Session::new(String::new());
        let done =
            eval::terminal_with(rule, project, &world, &by_file, &mut io, terminal, &options);
        let handed = match done.ended {
            Ok(receipt) => receipt.violations,
            Err(error) => error.violations,
        };
        let lists: Vec<Value> = handed
            .iter()
            .map(|v| match eess_kernel::violation::host_object(v) {
                Value::Object(o) => json!(o.keys().collect::<Vec<_>>()),
                other => other,
            })
            .collect();
        keys.insert(name.clone(), json!(lists));
    }
    Ok((
        outcome
            .receipt
            .violations
            .iter()
            .map(eess_kernel::format_json::json_violation)
            .collect(),
        outcome
            .receipt
            .violations
            .iter()
            .map(|v| v.identity.as_deref().map_or(Value::Null, |i| json!(i)))
            .collect(),
        examined,
        project.files.len(),
        written,
        keys,
    ))
}

/// Each recorded run's writes against the native ones: `{ terminal, tests, status, reason?, detail? }`.
fn runs_compared(
    runs: &[Value],
    written: &[Written],
    prefix: &str,
    staged: bool,
    home: &str,
    cwd: &str,
) -> Vec<Value> {
    // In a case judged where the clone is, a path that climbs from the working folder out of the
    // clone to the root is compared as the absolute path it names (finding 6132).
    let (mine_depth, their_depth) = if staged {
        (0, 0)
    } else {
        (place::folders(cwd), place::recorded_depth(cwd, home))
    };
    runs.iter()
        .zip(written)
        .map(|(run, native)| {
            let head = json!({ "terminal": run["terminal"], "tests": run["tests"] });
            let mut row = head;
            match native {
                Err(reason) => {
                    row["status"] = json!("declined");
                    row["reason"] = json!(reason);
                }
                Ok((out, err)) => {
                    // A staged copy sits deeper than the recorded working directory did: a path
                    // relative to it climbs a different number of folders, so in a staged case a
                    // run of `../` is compared as one.
                    let climb = |w: String| {
                        let mut w = w;
                        while staged && w.contains("../../") {
                            w = w.replace("../../", "../");
                        }
                        w
                    };
                    let back = |w: &String| climb(if staged { w.replace(prefix, "") } else { w.clone() });
                    let recorded = |key: &str| -> Vec<String> {
                        run.get(key)
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                            .map(|w| climb(w.as_str().unwrap_or_default().replace(TOKEN, home)))
                            .collect()
                    };
                    let mine = place::rooted_value(&json!({ "stdoutWrites": out.iter().map(back).collect::<Vec<_>>(), "stderrWrites": err.iter().map(back).collect::<Vec<_>>() }), mine_depth);
                    let theirs = place::rooted_value(&json!({ "stdoutWrites": recorded("stdoutWrites"), "stderrWrites": recorded("stderrWrites") }), their_depth);
                    if mine == theirs {
                        row["status"] = json!("identical");
                    } else {
                        row["status"] = json!("different");
                        row["detail"] = json!({ "native": mine, "recorded": theirs });
                    }
                }
            }
            row
        })
        .collect()
}

fn replace_in(value: &Value, from: &str, to: &str) -> Value {
    match value {
        Value::String(s) => Value::String(s.replace(from, to)),
        Value::Array(a) => Value::Array(a.iter().map(|v| replace_in(v, from, to)).collect()),
        Value::Object(o) => Value::Object(
            o.iter()
                .map(|(k, v)| (k.replace(from, to), replace_in(v, from, to)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// Put `prefix` in front of the tsconfig paths of every `project()`/`workspace()` in a plan, and
/// in front of every other string that starts where the staged files are (`roots`: a glob or a
/// path the rule wrote absolutely).
fn stage_projects(value: &Value, prefix: &str, roots: &[String]) -> Value {
    match value {
        Value::String(s) if roots.iter().any(|r| s.starts_with(r.as_str())) => {
            Value::String(format!("{prefix}{s}"))
        }
        Value::Array(a) => {
            Value::Array(a.iter().map(|v| stage_projects(v, prefix, roots)).collect())
        }
        Value::Object(o) => {
            let name = o.get("name").and_then(Value::as_str);
            if matches!(name, Some("project" | "workspace"))
                && o.get("from").and_then(Value::as_str) == Some("@nielspeter/eess-ts")
            {
                let mut staged = o.clone();
                let add = |v: &Value| match v {
                    Value::String(s) => Value::String(format!("{prefix}{s}")),
                    Value::Array(a) => Value::Array(
                        a.iter()
                            .map(|p| {
                                p.as_str()
                                    .map_or(p.clone(), |s| Value::String(format!("{prefix}{s}")))
                            })
                            .collect(),
                    ),
                    other => other.clone(),
                };
                if let Some(Value::Array(args)) = o.get("args") {
                    staged.insert(
                        "args".to_string(),
                        Value::Array(args.iter().map(add).collect()),
                    );
                }
                return Value::Object(staged);
            }
            Value::Object(
                o.iter()
                    .map(|(k, v)| (k.clone(), stage_projects(v, prefix, roots)))
                    .collect(),
            )
        }
        other => other.clone(),
    }
}

fn write(root: &Path, path: &str, text: &str) -> std::io::Result<()> {
    let target = root.join(path.trim_start_matches('/'));
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(target, text)
}

fn whole(v: &Value) -> String {
    serde_json::to_string(
        &FIELDS
            .iter()
            .map(|k| v.get(*k).cloned().unwrap_or(Value::Null))
            .collect::<Vec<_>>(),
    )
    .unwrap_or_default()
}

/// A carried project built by hand and held in memory (`held.disk` false, `record/setup.mjs`
/// `heldAsSent`): its body. `None` for any other project, which is staged.
fn held_body(body: &Value) -> Option<&Value> {
    (body.get("held")?["disk"] == false).then_some(body)
}

/// Whether a project held in memory names a temporary folder its test also made on the disk
/// (`held.onDisk`, its `dirs`, its `links`; finding 5801): the engine reads those from the disk.
fn beside_a_disk(body: &Value) -> bool {
    let some = |v: &Value| {
        v.as_array().is_some_and(|a| !a.is_empty()) || v.as_object().is_some_and(|o| !o.is_empty())
    };
    some(&body["held"]["onDisk"]) || some(&body["dirs"]) || some(&body["links"])
}

/// A project held in memory as its host sends it: its files in the order its `getSourceFiles()`
/// gave them, the others of its ts-morph project (`also`), its options and its `tsConfigPath`, with
/// `<EESS>` read as `home` and, beside a disk staged under `prefix`, each path under `roots` there.
fn held_in_memory(body: &Value, home: &str, prefix: &str, roots: &[String]) -> Value {
    let held = &body["held"];
    let at = |v: &Value| stage_projects(&replace_in(v, TOKEN, home), prefix, roots);
    let texts = |group: &Value| -> Vec<Value> {
        group
            .as_object()
            .into_iter()
            .flatten()
            .map(|(path, text)| json!({ "path": at(&json!(path)), "text": text }))
            .collect()
    };
    json!({
        "tsConfigPath": at(&held["tsConfigPath"]),
        "options": at(&held["options"]),
        "files": texts(&body["files"]),
        "also": texts(&held["also"]),
        "disk": false,
    })
}

/// Every path staging writes for the carried projects, as staged (`<EESS>` read as the stage's
/// home): what it writes below, in the same groups.
fn written_paths(carried: &[&Value], projects: &Value, beside: bool) -> Vec<String> {
    let mut paths: Vec<String> = Vec::new();
    for reference in carried {
        let body = &projects[reference["id"].as_str().unwrap_or_default()];
        let names = |group: &str| -> Vec<String> {
            body[group]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(path, _)| path.clone())
                .collect()
        };
        if beside {
            paths.extend(
                body["held"]["onDisk"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(str::to_string),
            );
        } else {
            paths.extend(names("extra"));
            paths.extend(names("files"));
            if !body["tsconfig"].is_null() {
                paths.extend(body["tsconfigPath"].as_str().map(str::to_string));
            }
        }
        paths.extend(
            body["dirs"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_string),
        );
        paths.extend(names("links"));
    }
    paths.iter().map(|p| p.replace(TOKEN, STAGED)).collect()
}

struct Replayed {
    status: &'static str,
    reason: String,
    detail: Value,
    /// Native's answer where it differs (its findings, examined, identities and keys): what a
    /// decided answer pins (finding 6127).
    answer: Value,
}

fn replay(
    case: &Value,
    projects: &Value,
    eess: &str,
    scratch: &Path,
    folds_case: bool,
    n: usize,
) -> Replayed {
    let decline = |status: &'static str, reason: &str| Replayed {
        status,
        reason: reason.to_string(),
        detail: Value::Null,
        answer: Value::Null,
    };
    // A builder whose class the test wrote (a subclass of an eess builder: its own `getElements`,
    // `collectViolations`, conditions or switches) is code, not data: by design, like a hand-written function.
    if let Some(classes) = case.get("handWritten").and_then(Value::as_array) {
        let named: Vec<String> = classes
            .iter()
            .map(|h| {
                let defines: Vec<&str> = h["defines"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect();
                format!(
                    "{} (extends {}; defines {})",
                    h["class"].as_str().unwrap_or("?"),
                    h["extends"].as_str().unwrap_or("?"),
                    defines.join(", ")
                )
            })
            .collect();
        return Replayed {
            status: "declined",
            reason: format!(
                "a hand-written builder: a class the test wrote: {}",
                named.join("; ")
            ),
            detail: Value::Null,
            answer: Value::Null,
        };
    }
    if case["findings"].is_null() {
        // ts-morph's own error, raised by the caller's project (a node it forgot): on the native
        // path the host reads the caller's nodes and throws it before the engine is asked (finding
        // 4780); a project sent as texts has no node to forget.
        if case["threwBy"] == "InvalidOperationError" {
            return decline(
                "declined",
                "the caller's ts-morph project threw before eess-ts judged (InvalidOperationError: a node it forgot), as the native host throws it (finding 4780)",
            );
        }
        return decline(
            "no-answer",
            "eess-ts gave no findings to compare with (the terminal threw before reporting)",
        );
    }
    if case["plan"].is_null() || case.get("unrecorded").is_some() {
        return decline(
            "not-recorded",
            "the rule was not recorded as data (its builder was made where the recorder does not reach)",
        );
    }
    let refs = case["projects"].as_array().cloned().unwrap_or_default();
    let carried: Vec<&Value> = refs.iter().filter(|p| p["kind"] == "files").collect();
    // A project built by hand and held in memory, recorded as the host sends it (finding 5775):
    // judged as the engine is given it in production, at its own paths, with no staged copy; one
    // whose test also made its folder on the disk, with that disk staged and its paths there
    // (finding 5801).
    let held = match carried.as_slice() {
        [only] if refs.len() == 1 => held_body(&projects[only["id"].as_str().unwrap_or_default()]),
        _ => None,
    };
    let beside = held.is_some_and(beside_a_disk);
    let staged = !carried.is_empty() && (held.is_none() || beside);
    if staged && carried.len() != refs.len() {
        return decline(
            "not-replayed",
            "the rule spans a project on disk and a project carried by the case",
        );
    }
    // On a file system that folds case, two paths of the project that differ only in case are one,
    // and the staged project is not the recorded one (finding 6200).
    if staged
        && folds_case
        && let Some((one, other)) = case_fold::case_variants(
            written_paths(&carried, projects, beside)
                .iter()
                .map(String::as_str),
        )
    {
        return Replayed {
            status: "not-replayed",
            reason: "the case's project holds two paths that differ only in case, and this file system folds case (finding 6200)".to_string(),
            detail: json!([one, other]),
            answer: Value::Null,
        };
    }
    let (root, home) = if staged {
        (scratch.join(format!("c{n}")), STAGED.to_string())
    } else {
        (PathBuf::new(), eess.to_string())
    };
    let prefix = root.to_string_lossy().into_owned();
    let mut roots: Vec<String> = Vec::new();
    if staged {
        let mut written: HashMap<String, String> = HashMap::new();
        let mut put = |path: &str, text: &str| -> Result<(), String> {
            let path = path.replace(TOKEN, STAGED);
            let text = text.replace(TOKEN, STAGED);
            if written.get(&path).is_some_and(|t| *t != text) {
                return Err(format!(
                    "two projects of this case hold different texts for {path}"
                ));
            }
            write(&root, &path, &text).map_err(|e| format!("{path}: {e}"))?;
            written.insert(path, text);
            Ok(())
        };
        for reference in &carried {
            let body = &projects[reference["id"].as_str().unwrap_or_default()];
            for path in body["files"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(p, _)| p.as_str())
                .chain(body["tsconfigPath"].as_str())
            {
                // The first folder of a staged path, or the path itself for a file at the root.
                let path = path.replace(TOKEN, STAGED);
                let top = match path[1..].find('/') {
                    Some(i) => path[..i + 2].to_string(),
                    None => path.clone(),
                };
                if !roots.contains(&top) {
                    roots.push(top);
                }
            }
        }
        for reference in &carried {
            let body = &projects[reference["id"].as_str().unwrap_or_default()];
            let result = (|| -> Result<(), String> {
                if beside {
                    // Held in memory: only what the test wrote on the disk is on one.
                    for path in body["held"]["onDisk"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                    {
                        let text = body["extra"][path].as_str().ok_or("onDisk names no text")?;
                        put(path, text)?;
                    }
                }
                let groups: &[&str] = if beside { &[] } else { &["extra", "files"] };
                for group in groups {
                    for (path, text) in body[*group].as_object().into_iter().flatten() {
                        put(path, text.as_str().unwrap_or_default())?;
                    }
                }
                // A tsconfig the recorder wrote; one the test wrote is among the files already.
                if !beside && !body["tsconfig"].is_null() {
                    put(
                        body["tsconfigPath"].as_str().ok_or("no tsconfigPath")?,
                        &serde_json::to_string_pretty(&body["tsconfig"]).unwrap_or_default(),
                    )?;
                }
                for dir in body["dirs"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                {
                    std::fs::create_dir_all(
                        root.join(dir.replace(TOKEN, STAGED).trim_start_matches('/')),
                    )
                    .map_err(|e| format!("{dir}: {e}"))?;
                }
                for (path, target) in body["links"].as_object().into_iter().flatten() {
                    let target = target.as_str().unwrap_or_default().replace(TOKEN, STAGED);
                    // A link that names an absolute path names it inside the staged copy.
                    let target = if target.starts_with('/') {
                        format!("{}{target}", root.display())
                    } else {
                        target
                    };
                    let at = root.join(path.replace(TOKEN, STAGED).trim_start_matches('/'));
                    if let Some(dir) = at.parent() {
                        std::fs::create_dir_all(dir).map_err(|e| format!("{path}: {e}"))?;
                    }
                    std::os::unix::fs::symlink(&target, &at).map_err(|e| format!("{path}: {e}"))?;
                }
                Ok(())
            })();
            if let Err(reason) = result {
                let _ = std::fs::remove_dir_all(&root);
                return Replayed {
                    status: "not-replayed",
                    reason: "the case's project could not be staged".to_string(),
                    detail: json!(reason),
                    answer: Value::Null,
                };
            }
        }
    }
    let sent = held.map(|body| held_in_memory(body, &home, &prefix, &roots));
    let given = Given {
        held: sent.as_ref(),
        walk_budget: case["walkBudget"].as_i64(),
    };
    let cwd = format!(
        "{prefix}{}",
        case["cwd"].as_str().unwrap_or("/").replace(TOKEN, &home)
    );
    let _ = std::fs::create_dir_all(&cwd);
    if std::env::set_current_dir(&cwd).is_err() {
        return decline(
            "not-replayed",
            "the case's working directory does not exist here",
        );
    }
    let mut plan = replace_in(&case["plan"], TOKEN, &home);
    if staged {
        plan = stage_projects(&plan, &prefix, &roots);
    }
    let id = case["id"].as_str().unwrap_or(eval::NO_ID).to_string();
    let runs: Vec<Value> = case["runs"].as_array().cloned().unwrap_or_default();
    let keyed: Vec<String> = case["keys"]
        .as_object()
        .map(|o| o.keys().cloned().collect())
        .unwrap_or_default();
    let answer = std::panic::catch_unwind(|| {
        judge(
            &id,
            &plan,
            &runs,
            &keyed,
            given,
            &scratch.join(format!("k{n}")),
        )
    });
    let _ = std::env::set_current_dir("/");
    if staged {
        let _ = std::fs::remove_dir_all(&root);
    }
    let (found, identities, examined, files, written, keys) = match answer {
        Err(_) => {
            *SHARED_CHECKER
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
            return decline("panicked", "the engine panicked");
        }
        Ok(Err(reason)) => {
            return Replayed {
                status: "declined",
                reason,
                detail: Value::Null,
                answer: Value::Null,
            };
        }
        Ok(Ok(found)) => found,
    };
    let recorded_files: i64 = refs.iter().filter_map(|p| p["sourceFiles"].as_i64()).sum();
    let files_same = refs.len() != 1 || recorded_files == files as i64;
    // What the engine says of the staged copy, said of the original.
    let mine: Vec<Value> = if staged {
        found.iter().map(|v| replace_in(v, &prefix, "")).collect()
    } else {
        found
    };
    let theirs: Vec<Value> = case["findings"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|v| replace_in(v, TOKEN, &home))
        .collect();
    let (a, b): (Vec<String>, Vec<String>) = (
        theirs.iter().map(whole).collect(),
        mine.iter().map(whole).collect(),
    );
    let native_identities: Vec<Value> = if staged {
        identities
            .iter()
            .map(|v| replace_in(v, &prefix, ""))
            .collect()
    } else {
        identities
    };
    let answer = json!({ "findings": mine, "examined": examined, "identities": native_identities, "keys": keys });
    let recorded_examined = case["examined"].as_i64();
    let examined_same =
        recorded_examined.is_none() || examined.is_none() || recorded_examined == examined;
    if a == b && !examined_same {
        // The findings agree and the receipt does not: how many units the rule examined.
        return Replayed {
            status: "different",
            reason: "examined".to_string(),
            detail: json!({ "recorded": a.len(), "native": b.len(), "at": a.len(), "fields": ["examined"], "examined": [recorded_examined, examined], "staged": staged, "filesSame": files_same, "files": [recorded_files, files] }),
            answer,
        };
    }
    // What a baseline knows each finding by: eess-ts's identity where it gave one, else none.
    let recorded_identities: Vec<Value> = match case.get("identities").and_then(Value::as_array) {
        Some(list) => list.iter().map(|v| replace_in(v, TOKEN, &home)).collect(),
        None => vec![Value::Null; theirs.len()],
    };
    if a == b && recorded_identities != native_identities {
        let at = recorded_identities
            .iter()
            .zip(&native_identities)
            .position(|(x, y)| x != y)
            .unwrap_or(0);
        return Replayed {
            status: "different",
            reason: "identity".to_string(),
            detail: json!({ "recorded": a.len(), "native": b.len(), "at": at, "fields": ["identity"], "recordedIdentity": recorded_identities.get(at), "nativeIdentity": native_identities.get(at), "recordedFirst": theirs.get(at), "staged": staged }),
            answer,
        };
    }
    // The keys of each violation a terminal hands its caller, in order (finding 4496).
    if a == b {
        for (terminal, recorded) in case["keys"].as_object().into_iter().flatten() {
            let native = keys.get(terminal).unwrap_or(&Value::Null);
            if recorded != native {
                let (r, n) = (
                    recorded.as_array().cloned().unwrap_or_default(),
                    native.as_array().cloned().unwrap_or_default(),
                );
                let at = r
                    .iter()
                    .zip(&n)
                    .position(|(x, y)| x != y)
                    .unwrap_or(r.len().min(n.len()));
                return Replayed {
                    status: "different",
                    reason: "keys".to_string(),
                    detail: json!({ "recorded": a.len(), "native": b.len(), "at": at, "fields": ["keys"], "terminal": terminal, "recordedKeys": r.get(at), "nativeKeys": n.get(at), "recordedFirst": theirs.get(at), "staged": staged }),
                    answer,
                };
            }
        }
    }
    if a == b {
        // What each terminal run wrote, judged apart from the findings (finding 3300): the case
        // stays identical in what it found; a run that differs is reported in `runs`.
        return Replayed {
            status: "identical",
            reason: String::new(),
            detail: json!({ "findings": a.len(), "examinedSame": examined_same, "examined": [recorded_examined, examined], "filesSame": files_same, "files": [recorded_files, files], "runs": runs_compared(&runs, &written, &prefix, staged, &home, &cwd) }),
            answer: Value::Null,
        };
    }
    let (mut sa, mut sb) = (a.clone(), b.clone());
    sa.sort();
    sb.sort();
    // The first pair that differs, and in which fields.
    let at = a
        .iter()
        .zip(&b)
        .position(|(x, y)| x != y)
        .unwrap_or(a.len().min(b.len()));
    let fields: Vec<&str> = match (theirs.get(at), mine.get(at)) {
        (Some(t), Some(m)) => FIELDS
            .iter()
            .copied()
            .filter(|k| t.get(*k).unwrap_or(&Value::Null) != m.get(*k).unwrap_or(&Value::Null))
            .collect(),
        _ => Vec::new(),
    };
    Replayed {
        status: "different",
        reason: if sa == sb {
            "order".to_string()
        } else if a.len() != b.len() {
            "count".to_string()
        } else {
            "fields".to_string()
        },
        detail: json!({ "recorded": a.len(), "native": b.len(), "at": at, "fields": fields, "recordedFirst": theirs.get(at), "nativeFirst": mine.get(at), "examined": [recorded_examined, examined], "staged": staged, "filesSame": files_same, "files": [recorded_files, files] }),
        answer,
    }
}

/// The first field a differing case differs in, recorded and native: what the failure message
/// names, so that a log alone says what differed (finding 6188).
fn first_field(reason: &str, detail: &Value) -> String {
    let at = &detail["at"];
    let pair = |field: &str, recorded: &Value, native: &Value| {
        format!("{reason}: `{field}` of finding {at}: recorded {recorded}, native {native}")
    };
    if let Some(field) = detail["fields"][0].as_str()
        && detail.get("recordedFirst").is_some()
        && detail.get("nativeFirst").is_some()
    {
        return pair(
            field,
            &detail["recordedFirst"][field],
            &detail["nativeFirst"][field],
        );
    }
    match reason {
        "count" => format!(
            "count: recorded {} finding(s), native {}",
            detail["recorded"], detail["native"]
        ),
        "examined" => pair("examined", &detail["examined"][0], &detail["examined"][1]),
        "identity" => pair(
            "identity",
            &detail["recordedIdentity"],
            &detail["nativeIdentity"],
        ),
        "keys" => pair("keys", &detail["recordedKeys"], &detail["nativeKeys"]),
        _ => reason.to_string(),
    }
}

/// The first write a terminal run differs in, recorded and native (finding 6188).
fn first_write(detail: &Value) -> String {
    for stream in ["stdoutWrites", "stderrWrites"] {
        let (recorded, native) = (
            detail["recorded"][stream]
                .as_array()
                .cloned()
                .unwrap_or_default(),
            detail["native"][stream]
                .as_array()
                .cloned()
                .unwrap_or_default(),
        );
        if recorded != native {
            let at = recorded
                .iter()
                .zip(&native)
                .position(|(r, n)| r != n)
                .unwrap_or(recorded.len().min(native.len()));
            return format!(
                "`{stream}` write {at}: recorded {}, native {}",
                recorded.get(at).unwrap_or(&Value::Null),
                native.get(at).unwrap_or(&Value::Null)
            );
        }
    }
    "no write differs".to_string()
}

#[test]
fn conformance() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let cases_dir = std::env::var("CONFORMANCE_CASES").map_or_else(
        |_| manifest.join("../../conformance/cases/eess-ts"),
        PathBuf::from,
    );
    let eess = std::env::var("EESS_ROOT").map_or_else(
        |_| manifest.join("../../../native/eess-stock"),
        PathBuf::from,
    );
    let eess = eess
        .canonicalize()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let only = std::env::var("CONFORMANCE_ONLY").ok();
    let scratch = stage_root::temp_dir().join(format!("eess-conformance-{}", std::process::id()));
    // Whether the stage folds case, as macOS's default file system does (finding 6200).
    let folds_case = case_fold::folds_case(&scratch).expect("probe the stage for case folding");
    let started = Instant::now();
    // A panic in the engine is one case's outcome, not the run's: keep its message off the screen.
    std::panic::set_hook(Box::new(|_| {}));

    let mut names: Vec<PathBuf> = std::fs::read_dir(&cases_dir)
        .map(|d| d.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default();
    names.retain(|p| {
        p.extension().is_some_and(|e| e == "json")
            && p.file_name()
                .is_some_and(|n| n != "known-differences.json" && n != "decided.json")
    });
    names.retain(|p| {
        only.as_ref()
            .is_none_or(|o| p.to_string_lossy().contains(o.as_str()))
    });
    names.sort();
    let known: Vec<String> = std::fs::read_to_string(cases_dir.join("known-differences.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v["cases"].as_object().map(|o| o.keys().cloned().collect()))
        .unwrap_or_default();
    let mut known_used = known::KnownUse::new(
        "known-differences.json `cases`",
        known.clone(),
        &cases_dir,
        &["cases"],
    );
    // Cases whose rule uses API the native release removed (finding 6072): retired, not judged.
    let removed: Value = std::fs::read_to_string(cases_dir.join("../removed-api.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null);
    let retired_reason = format!(
        "retired: {}",
        removed["reason"].as_str().unwrap_or_default()
    );

    // Runs whose writes this engine is known to answer differently, by case, with the cause.
    let known_outputs: Vec<String> =
        std::fs::read_to_string(cases_dir.join("known-differences.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| {
                v["outputs"]
                    .as_object()
                    .map(|o| o.keys().cloned().collect())
            })
            .unwrap_or_default();
    let mut outputs_used = known::KnownUse::new(
        "known-differences.json `outputs`",
        known_outputs.clone(),
        &cases_dir,
        &["outputs"],
    );
    let mut runs_tally: BTreeMap<String, usize> = BTreeMap::new();
    let mut tally: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
    let (mut total, mut new_failures, mut known_failures) = (0usize, Vec::new(), 0usize);
    let strict = std::env::var("CONFORMANCE_STRICT").as_deref() == Ok("1");
    // What the first failure the run counts differs in, for the failure message (finding 6188).
    let mut first_difference: Option<String> = None;
    let mut rows: Vec<Value> = Vec::new();
    for name in &names {
        let Ok(text) = std::fs::read_to_string(name) else {
            continue;
        };
        let Ok(doc) = serde_json::from_str::<Value>(&text) else {
            panic!("{} is not JSON", name.display())
        };
        let file = name
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        for case in doc["cases"].as_array().into_iter().flatten() {
            total += 1;
            let key = format!("{file}#{}", case["key"].as_str().unwrap_or_default());
            if removed["eess-ts"].get(&key).is_some() {
                *tally.entry("retired").or_default() += 1;
                *reasons.entry(retired_reason.clone()).or_default() += 1;
                rows.push(json!({ "key": key, "file": file, "test": case["tests"][0], "status": "retired", "reason": retired_reason }));
                continue;
            }
            let outcome = replay(case, &doc["projects"], &eess, &scratch, folds_case, total);
            *tally.entry(outcome.status).or_default() += 1;
            let compared = outcome.detail["runs"].as_array();
            for run in compared.into_iter().flatten() {
                let status = run["status"].as_str().unwrap_or_default();
                *runs_tally.entry(status.to_string()).or_default() += 1;
                outputs_used.saw(
                    &key,
                    match status {
                        "different" => Ok(true),
                        "identical" => Ok(false),
                        other => Err(other),
                    },
                    &|| run["detail"]["native"].clone(),
                );
                if status == "different"
                    && !known_outputs.contains(&key)
                    && !outputs_used.is_decided(&key)
                {
                    new_failures.push(format!("{key} (what a terminal wrote)"));
                    if !strict {
                        first_difference.get_or_insert_with(|| {
                            format!(
                                "{key}: what a terminal wrote: {}",
                                first_write(&run["detail"])
                            )
                        });
                    }
                }
            }
            if compared.is_none_or(Vec::is_empty) {
                outputs_used.saw(&key, Err("no terminal run of it is compared"), &|| {
                    Value::Null
                });
            }
            known_used.saw(
                &key,
                match outcome.status {
                    "identical" => Ok(false),
                    "different" | "panicked" => Ok(true),
                    _ => Err(&outcome.reason),
                },
                &|| outcome.answer.clone(),
            );
            match outcome.status {
                "identical" => {}
                "different" | "panicked" => {
                    let listed = known.contains(&key) || known_used.is_decided(&key);
                    if listed {
                        known_failures += 1;
                    } else {
                        new_failures.push(key.clone());
                    }
                    if strict || !listed {
                        first_difference.get_or_insert_with(|| {
                            format!("{key}: {}", first_field(&outcome.reason, &outcome.detail))
                        });
                    }
                }
                _ => {
                    *reasons
                        .entry(format!("{}: {}", outcome.status, outcome.reason))
                        .or_default() += 1
                }
            }
            rows.push(json!({ "key": key, "file": file, "test": case["tests"][0], "id": case["id"], "head": case["plan"]["chain"][0]["name"], "status": outcome.status, "reason": outcome.reason, "detail": outcome.detail }));
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    let _ = std::panic::take_hook();
    let seconds = started.elapsed().as_secs_f64();
    let count = |k: &str| tally.get(k).copied().unwrap_or(0);
    let judged = count("identical") + count("different") + count("panicked");
    println!(
        "eess-ts conformance: {} case files, {total} cases, {seconds:.1} s",
        names.len()
    );
    println!(
        "  judged {judged}: passed {} (identical in all {} fields, the identity and the keys, in order, and in the count examined), failed {} (known or decided {known_failures}, new {})",
        count("identical"),
        FIELDS.len(),
        count("different") + count("panicked"),
        new_failures.len()
    );
    println!(
        "  terminal runs, what they wrote (cases identical in their findings): {runs_tally:?}"
    );
    println!("  not judged {}:", total - judged);
    let mut by_count: Vec<(&String, &usize)> = reasons.iter().collect();
    by_count.sort_by(|a, b| b.1.cmp(a.1));
    for (reason, n) in by_count {
        println!("    {n:5}  {reason}");
    }
    let differs_over_shared = OVER_SHARED_DIFFERS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    println!(
        "  judged with matchers over the shared project too (finding 4377): {}, differing {}",
        OVER_SHARED.load(std::sync::atomic::Ordering::Relaxed),
        differs_over_shared.len()
    );
    if let Ok(path) = std::env::var("CONFORMANCE_REPORT") {
        std::fs::write(&path, serde_json::to_string(&json!({ "seconds": seconds, "cases": total, "tally": tally, "reasons": reasons, "rows": rows })).unwrap_or_default()).expect("report");
    }
    let failing = if strict {
        count("different") + count("panicked")
    } else {
        new_failures.len()
    };
    assert!(
        failing == 0,
        "{failing} judged case(s) differ from the recorded answer{}; first: {:?}\nthe first difference: {}",
        if strict {
            ""
        } else {
            " and are not in known-differences.json"
        },
        new_failures.iter().take(10).collect::<Vec<_>>(),
        first_difference.as_deref().unwrap_or("none")
    );
    known_used.check(only.is_none());
    outputs_used.check(only.is_none());
    assert!(
        differs_over_shared.is_empty(),
        "judged over the shared project, these cases answer otherwise than over a whole read: {:?}",
        differs_over_shared.iter().take(10).collect::<Vec<_>>()
    );
}
