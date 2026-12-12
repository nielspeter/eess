//! The eess-ts tests that call a condition or a predicate on elements themselves, replayed with no
//! JavaScript.
//!
//! Each case under `native/conformance/cases/eess-ts-elements/` is one call a test made:
//! `condition.evaluate(elements, context)`, `predicate.test(element)` or `matcher.matches(node)`,
//! with the recipe that made the condition, the elements as data, their project and eess-ts's
//! answer. This replays every case through `eess_ts_native::elements_only` and compares: every
//! violation's thirteen fields (all of `check --format json` but `severity`), in order, or the
//! boolean. See `native/conformance/SCHEMA.md`, schema `eess-elements/1`.
//!
//!   cargo test --profile quick -p eess-ts-native --test element_cases -- --nocapture
//!
//! Environment:
//!   ELEMENT_CASES       the cases directory (default: ../../conformance/cases/eess-ts-elements)
//!   EESS_ROOT           the eess clone, for cases whose project is a tsconfig on disk
//!   CONFORMANCE_REPORT  write every case's outcome here as JSON (what the scoreboard reads)
//!   CONFORMANCE_STRICT  =1: fail on any differing case, the known ones included
//!   CONFORMANCE_ONLY    a substring of the case file name
//!
//! It fails on a judged case that differs from its recorded answer and is not listed in
//! `known-differences.json`. A declined case never fails: it is counted, by reason.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::Instant;

use eess_ts_native::check::checker;
use eess_ts_native::elements_only::{self, Answer, Call};
use serde_json::{Value, json};

#[path = "../../../conformance/replay/known.rs"]
mod known;
#[path = "../../../conformance/replay/stage_root.rs"]
mod stage_root;

const FIELDS: [&str; 13] = [
    "rule",
    "ruleId",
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

/// Put `prefix` in front of every string that starts where the staged files are (`roots`): a
/// project's tsconfig, an element's file, a glob or a path the recipe wrote absolutely.
fn stage(value: &Value, prefix: &str, roots: &[String]) -> Value {
    match value {
        Value::String(s) if roots.iter().any(|r| s.starts_with(r.as_str())) => {
            Value::String(format!("{prefix}{s}"))
        }
        Value::Array(a) => Value::Array(a.iter().map(|v| stage(v, prefix, roots)).collect()),
        Value::Object(o) => Value::Object(
            o.iter()
                .map(|(k, v)| (k.clone(), stage(v, prefix, roots)))
                .collect(),
        ),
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

/// Write a carried project under `root`, as `conformance.rs` stages one.
fn stage_project(root: &Path, body: &Value) -> Result<(), String> {
    let mut written: HashMap<String, String> = HashMap::new();
    let mut put = |path: &str, text: &str| -> Result<(), String> {
        let path = path.replace(TOKEN, STAGED);
        let text = text.replace(TOKEN, STAGED);
        if written.get(&path).is_some_and(|t| *t != text) {
            return Err(format!("two projects hold different texts for {path}"));
        }
        write(root, &path, &text).map_err(|e| format!("{path}: {e}"))?;
        written.insert(path, text);
        Ok(())
    };
    for group in ["extra", "files"] {
        for (path, text) in body[group].as_object().into_iter().flatten() {
            put(path, text.as_str().unwrap_or_default())?;
        }
    }
    if !body["tsconfig"].is_null() {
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
        std::fs::create_dir_all(root.join(dir.replace(TOKEN, STAGED).trim_start_matches('/')))
            .map_err(|e| format!("{dir}: {e}"))?;
    }
    for (path, target) in body["links"].as_object().into_iter().flatten() {
        let target = target.as_str().unwrap_or_default().replace(TOKEN, STAGED);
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

struct Replayed {
    status: &'static str,
    reason: String,
    detail: Value,
    /// Native's answer where it differs: what a decided answer pins (finding 6127).
    answer: Value,
}

fn declined(status: &'static str, reason: impl Into<String>) -> Replayed {
    Replayed {
        status,
        reason: reason.into(),
        detail: Value::Null,
        answer: Value::Null,
    }
}

/// What the method is called on, in a reason.
fn what(method: &str) -> &'static str {
    match method {
        "evaluate" => "condition",
        "matches" => "matcher",
        _ => "predicate",
    }
}

/// The checker of the calls: one `ts-checker.mjs` for the run, which keeps the ts-morph project of
/// each tsconfig it is asked of, as stock's `project()` keeps it for the tests after the first
/// (building one costs some 2 s); not started until a recipe reads a type. Dropped after a call
/// that panicked (its answer may be half read).
static SHARED_CHECKER: std::sync::Mutex<Option<checker::Checker>> = std::sync::Mutex::new(None);

/// `ts-checker.mjs` over stock's ts-morph project of the tsconfig a request names.
fn checker_of() -> Option<checker::Checker> {
    let script = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/replay/ts-checker.mjs")
        .canonicalize()
        .ok()?;
    checker::Checker::of(Some(&format!("node {}", script.display())), "/")
}

/// An elements call's type read (`{"call": "typeReads", "read", "elements": [index…]}`) as
/// `ts-checker.mjs` is handed one: the elements' project, and each element the caller gave by its
/// node's span and kind (`"given": "function"` for an `ArchFunction`, whose reads are its node's).
fn for_checker(
    request: &Value,
    elements: &[Value],
    tsconfig: &[String],
    workspace: bool,
) -> Result<Value, String> {
    let project = match tsconfig {
        [] => return Err("a type read of elements that name no project".to_string()),
        [one] if !workspace => json!({ "tsconfig": one }),
        many => json!({ "tsconfigs": many }),
    };
    let handed = request["elements"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|i| {
            let e = i
                .as_u64()
                .and_then(|i| elements.get(usize::try_from(i).ok()?))
                .ok_or("a type read of an element the caller did not give")?;
            let node = &e["node"];
            Ok(json!({
                "file": node["file"],
                "at": { "start": node["start"], "end": node["end"], "kinds": [node["kind"]] },
                "given": e["wrapper"],
            }))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let mut asked = request.clone();
    asked["project"] = project;
    asked["elements"] = json!(handed);
    Ok(asked)
}

fn replay(case: &Value, projects: &Value, eess: &str, scratch: &Path, n: usize) -> Replayed {
    let method = case["method"].as_str().unwrap_or_default();
    let answer = &case["answer"];
    if let Some(threw) = answer.get("threw") {
        return Replayed {
            status: "no-answer",
            reason: format!("eess-ts threw instead of answering ({method})"),
            detail: threw.clone(),
            answer: Value::Null,
        };
    }
    if answer.get("notData").is_some() {
        return declined(
            "no-answer",
            format!("{method}() returned something that is not data"),
        );
    }
    // A predicate made of the test's own functions, asked of a value that is no node either (`and(p,
    // q).test(4)`): the functions are what is tested.
    let hand_written = case["notData"].as_array().is_some_and(|what| {
        what.iter()
            .any(|w| w == "function" || w == "object with functions")
    }) && case["elements"]
        .as_array()
        .is_some_and(|e| e.iter().any(|e| e.get("opaque").is_some()));
    if case["plan"].is_null() || case.get("unrecorded").is_some() || hand_written {
        // The test wrote the condition or predicate itself: an object with its own functions.
        return declined(
            "declined",
            format!("a {} written as a function by the test", what(method)),
        );
    }
    if case.get("elementsNotAList").is_some() {
        return declined(
            "declined",
            "evaluate() was given something that is not a list",
        );
    }
    let elements: Vec<Value> = case["elements"].as_array().cloned().unwrap_or_default();
    let refs: Vec<Value> = case["projects"].as_array().cloned().unwrap_or_default();
    let recipe_refs: Vec<Value> = case["recipeProjects"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    if refs.len() > 1 {
        return declined("declined", "elements of more than one project");
    }
    let all: Vec<&Value> = refs.iter().chain(&recipe_refs).collect();
    let carried: Vec<&Value> = all
        .iter()
        .copied()
        .filter(|p| p["kind"] == "files")
        .collect();
    let staged = !carried.is_empty();
    if staged && carried.len() != all.len() {
        return declined(
            "declined",
            "a project on disk and a project carried by the case in one call",
        );
    }
    let (root, home) = if staged {
        (scratch.join(format!("c{n}")), STAGED.to_string())
    } else {
        (PathBuf::new(), eess.to_string())
    };
    let prefix = root.to_string_lossy().into_owned();
    let mut roots: Vec<String> = Vec::new();
    if staged {
        for reference in &carried {
            let body = &projects[reference["id"].as_str().unwrap_or_default()];
            for path in body["files"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(p, _)| p.as_str())
                .chain(body["tsconfigPath"].as_str())
            {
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
            if let Err(reason) = stage_project(&root, body) {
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
    let here = |v: &Value| {
        let v = replace_in(v, TOKEN, &home);
        if staged {
            stage(&v, &prefix, &roots)
        } else {
            v
        }
    };
    // The elements' project: its tsconfig(s), where this run has them.
    let (tsconfig, workspace): (Vec<String>, bool) = match refs.first() {
        None => (Vec::new(), false),
        // How the recorder would load it: `project(tsconfig)` or `workspace([tsconfigs])`.
        Some(r) if r["load"].is_object() => {
            let load = here(&r["load"]);
            let paths: Vec<String> = match &load["args"][0] {
                Value::String(s) => vec![s.clone()],
                Value::Array(a) => a
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect(),
                _ => Vec::new(),
            };
            (paths, load["name"] == "workspace")
        }
        Some(r) if r["kind"] == "disk" => (
            r["tsconfig"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(|p| p.replace(TOKEN, &home))
                .collect(),
            r["how"] == "workspace",
        ),
        Some(r) => {
            let body = &projects[r["id"].as_str().unwrap_or_default()];
            let path = body["tsconfigPath"].as_str().unwrap_or_default();
            (
                vec![here(&json!(path)).as_str().unwrap_or_default().to_string()],
                false,
            )
        }
    };
    let cwd = format!(
        "{prefix}{}",
        case["cwd"].as_str().unwrap_or("/").replace(TOKEN, &home)
    );
    let _ = std::fs::create_dir_all(&cwd);
    if std::env::set_current_dir(&cwd).is_err() {
        let _ = std::fs::remove_dir_all(&root);
        return declined(
            "not-replayed",
            "the case's working directory does not exist here",
        );
    }
    let plan = here(&case["plan"]);
    let staged_elements: Vec<Value> = elements.iter().map(here).collect();
    let context = case["context"].clone();
    let call = Call {
        method,
        plan: &plan,
        elements: &staged_elements,
        context: &context,
        tsconfig: &tsconfig,
        workspace,
        held: None,
        viewed: false,
    };
    // The caller's elements have their host's TypeScript checker for the types a recipe reads (the
    // host answers it of the caller's own nodes, finding 5206): here `ts-checker.mjs` over stock's
    // ts-morph project of the elements' tsconfig, each element handed by its span (finding 5806).
    let mut checker = SHARED_CHECKER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if checker.is_none() {
        *checker = checker_of();
    }
    let mut ask = |request: Value| -> Result<Value, String> {
        let checker = checker
            .as_mut()
            .ok_or("TypeScript's checker (ts-checker.mjs) is not found")?;
        checker.ask(&for_checker(
            &request,
            &staged_elements,
            &tsconfig,
            workspace,
        )?)
    };
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        elements_only::judge_with(&call, Some(&mut ask))
    }));
    if result.is_err() {
        // Its answer may be half read.
        *checker = None;
    }
    drop(checker);
    let _ = std::env::set_current_dir("/");
    if staged {
        let _ = std::fs::remove_dir_all(&root);
    }
    let mine = match result {
        Err(_) => return declined("panicked", "the engine panicked"),
        Ok(Err(reason)) => return declined("declined", reason),
        Ok(Ok(mine)) => mine,
    };
    match (mine, answer) {
        // A comment matcher's `matchedTriviaPositions(node)`, recorded as its value.
        (Answer::Positions(native), _) => {
            let native = json!(native);
            if answer["value"] == native {
                Replayed {
                    status: "identical",
                    reason: String::new(),
                    detail: json!({ "value": native }),
                    answer: Value::Null,
                }
            } else {
                Replayed {
                    status: "different",
                    reason: "value".to_string(),
                    detail: json!({ "recorded": answer["value"], "native": native }),
                    answer: native,
                }
            }
        }
        (Answer::Value(native), _) => {
            let recorded = answer["value"].as_bool();
            if recorded == Some(native) {
                Replayed {
                    status: "identical",
                    reason: String::new(),
                    detail: json!({ "value": native }),
                    answer: Value::Null,
                }
            } else {
                Replayed {
                    status: "different",
                    reason: "value".to_string(),
                    detail: json!({ "recorded": recorded, "native": native }),
                    answer: json!(native),
                }
            }
        }
        (Answer::Violations(found), _) => {
            let mine: Vec<Value> = if staged {
                found.iter().map(|v| replace_in(v, &prefix, "")).collect()
            } else {
                found
            };
            let theirs: Vec<Value> = answer["violations"]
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
            if a == b {
                return Replayed {
                    status: "identical",
                    reason: String::new(),
                    detail: json!({ "violations": a.len() }),
                    answer: Value::Null,
                };
            }
            let (mut sa, mut sb) = (a.clone(), b.clone());
            sa.sort();
            sb.sort();
            let at = a
                .iter()
                .zip(&b)
                .position(|(x, y)| x != y)
                .unwrap_or(a.len().min(b.len()));
            let fields: Vec<&str> = match (theirs.get(at), mine.get(at)) {
                (Some(t), Some(m)) => FIELDS
                    .iter()
                    .copied()
                    .filter(|k| {
                        t.get(*k).unwrap_or(&Value::Null) != m.get(*k).unwrap_or(&Value::Null)
                    })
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
                detail: json!({ "recorded": a.len(), "native": b.len(), "at": at, "fields": fields, "recordedFirst": theirs.get(at), "nativeFirst": mine.get(at), "staged": staged }),
                answer: json!(mine),
            }
        }
    }
}

#[test]
fn element_cases() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let cases_dir = std::env::var("ELEMENT_CASES").map_or_else(
        |_| manifest.join("../../conformance/cases/eess-ts-elements"),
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
    let scratch = stage_root::temp_dir().join(format!("eess-elements-{}", std::process::id()));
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
    assert!(
        !names.is_empty(),
        "no case file under {}",
        cases_dir.display()
    );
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

    let mut tally: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
    let (mut total, mut new_failures, mut known_failures) = (0usize, Vec::new(), 0usize);
    let mut rows: Vec<Value> = Vec::new();
    for name in &names {
        let text = std::fs::read_to_string(name).expect("a case file reads");
        let doc: Value = serde_json::from_str(&text).expect("a case file is JSON");
        assert_eq!(doc["schema"], "eess-elements/1", "{}", name.display());
        let file = name
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        for case in doc["cases"].as_array().into_iter().flatten() {
            total += 1;
            let key = format!("{file}#{}", case["key"].as_str().unwrap_or_default());
            let outcome = replay(case, &doc["projects"], &eess, &scratch, total);
            *tally.entry(outcome.status).or_default() += 1;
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
                    if known.contains(&key) || known_used.is_decided(&key) {
                        known_failures += 1;
                    } else {
                        new_failures.push(key.clone());
                    }
                }
                _ => {
                    *reasons
                        .entry(format!("{}: {}", outcome.status, outcome.reason))
                        .or_default() += 1
                }
            }
            rows.push(json!({ "key": key, "file": file, "test": case["tests"][0], "method": case["method"], "head": case["plan"]["chain"][0]["name"], "status": outcome.status, "reason": outcome.reason, "detail": outcome.detail }));
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    let _ = std::panic::take_hook();
    let seconds = started.elapsed().as_secs_f64();
    let count = |k: &str| tally.get(k).copied().unwrap_or(0);
    let judged = count("identical") + count("different") + count("panicked");
    println!(
        "eess-ts element cases: {} case files, {total} cases, {seconds:.1} s",
        names.len()
    );
    println!(
        "  judged {judged}: identical {}, differing {} (known or decided {known_failures}, new {})",
        count("identical"),
        count("different") + count("panicked"),
        new_failures.len()
    );
    println!("  not judged {}:", total - judged);
    let mut by_count: Vec<(&String, &usize)> = reasons.iter().collect();
    by_count.sort_by(|a, b| b.1.cmp(a.1));
    for (reason, n) in by_count {
        println!("    {n:5}  {reason}");
    }
    if let Ok(path) = std::env::var("CONFORMANCE_REPORT") {
        std::fs::write(&path, serde_json::to_string(&json!({ "seconds": seconds, "cases": total, "tally": tally, "reasons": reasons, "rows": rows })).unwrap_or_default()).expect("report");
    }
    let strict = std::env::var("CONFORMANCE_STRICT").as_deref() == Ok("1");
    let failing = if strict {
        count("different") + count("panicked")
    } else {
        new_failures.len()
    };
    assert!(
        failing == 0,
        "{failing} judged case(s) differ from the recorded answer{}; first: {:?}",
        if strict {
            ""
        } else {
            " and are not in known-differences.json"
        },
        new_failures.iter().take(10).collect::<Vec<_>>()
    );
    known_used.check(only.is_none());
}

/// The class conditions and the class predicate of finding 2101, hand-written in eess-ts
/// (`mustMatchName`, `mustNotEndWith`, `noAnyProperties`, `notHavePropertyNamed` on a class,
/// `haveMoreLinesThan`): each recorded call is judged, and identical. Before they were ported
/// each was declined (`… is not ported for classes()`).
#[test]
fn the_class_conditions_of_the_rule_modules_are_judged() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let cases_dir = manifest.join("../../conformance/cases/eess-ts-elements");
    // The clone `element_cases` reads (finding 6132).
    let eess = std::env::var("EESS_ROOT")
        .map_or_else(
            |_| manifest.join("../../../native/eess-stock"),
            PathBuf::from,
        )
        .canonicalize()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let scratch = stage_root::temp_dir().join(format!("eess-elements-2101-{}", std::process::id()));
    let wanted = [
        "mustMatchName",
        "mustNotEndWith",
        "noAnyProperties",
        "notHavePropertyNamed",
        "haveMoreLinesThan",
    ];
    let mut judged = Vec::new();
    let mut n = 0;
    for file in [
        "rules__naming",
        "rules__typescript",
        "conditions__members",
        "predicates__metrics",
    ] {
        let text = std::fs::read_to_string(cases_dir.join(format!("{file}.json")))
            .expect("a case file reads");
        let doc: Value = serde_json::from_str(&text).expect("a case file is JSON");
        for case in doc["cases"].as_array().into_iter().flatten() {
            let head = case["plan"]["chain"][0]["name"]
                .as_str()
                .unwrap_or_default();
            let on_a_class = case["elements"]
                .as_array()
                .is_some_and(|e| e.iter().all(|e| e["node"]["kind"] == "ClassDeclaration"));
            if !wanted.contains(&head) || !on_a_class {
                continue;
            }
            n += 1;
            let outcome = replay(case, &doc["projects"], &eess, &scratch, n);
            judged.push((
                format!("{file}#{}", case["key"].as_str().unwrap_or_default()),
                outcome.status,
                outcome.reason,
            ));
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    assert_eq!(
        judged.len(),
        9,
        "the nine recorded calls on a class: {judged:?}"
    );
    // `notHavePropertyNamed` reads `getType().getProperties()` through TypeScript's checker
    // (finding 4682), which the caller's host answers: here `ts-checker.mjs` (finding 5806). Every
    // call is judged.
    let not_identical: Vec<_> = judged
        .iter()
        .filter(|(_, s, _)| *s != "identical")
        .collect();
    assert!(not_identical.is_empty(), "{not_identical:?}");
}
