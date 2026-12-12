//! What the dialect rule-execution runners share (`native/conformance/cases/rules/eess-<package>/`,
//! schema `eess-dialect-rule-cases/1`, recorded by `proto/conformance/record/dialect-rules-setup.mjs`):
//! reading the cases, staging the temporary folders a case carries, comparing the native answer with
//! the recorded one, and the report the scoreboard reads. Each dialect's `tests/rule_cases.rs` gives
//! the judge: the native engine's answer for one case, or the reason it declines. The gherkin crate
//! holds this file; the mermaid, crossvalidate and kernel runners include it by path. How a judge
//! writes a native receipt or error is `answer.rs` beside it, which only a judge that answers includes.
//!
//! A case is identical when the value returned or the error thrown (its name, message and the
//! violations it carries), everything written to stdout and to stderr (the whole text, and each write
//! where the case records them), and, for a terminal, the
//! receipt's evidence (`examined`, `sourceEmpty`, `declaredEmpty`) all equal the recorded ones. Values
//! are compared as data: key order, a field that is absent, `undefined`, `null` or `false`, and `3`
//! against `3.0` are not differences (the function runners' rule).
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use serde_json::{Map, Value, json};

#[path = "../../../../conformance/replay/known.rs"]
pub mod known;
#[path = "../../../../conformance/replay/stage_root.rs"]
pub mod stage_root;

pub const TOKEN: &str = "<EESS>";

/// The judge a dialect gives: the native answer for one case, or the reason it declines.
pub type Judge = dyn Fn(&Value, &Ctx) -> Result<Native, String> + std::panic::RefUnwindSafe;

/// What the native engine answered for one case.
pub struct Native {
    /// `{ "returned": … }` or `{ "threw": … }`, in the recorder's tagged JSON.
    pub answer: Value,
    pub stdout: String,
    pub stderr: String,
    /// Each write, in order (`Session::stdout_writes`, `stderr_writes`): compared with a case's
    /// `stdoutWrites`/`stderrWrites`.
    pub stdout_writes: Vec<String>,
    pub stderr_writes: Vec<String>,
    /// A terminal's receipt evidence, when the engine has one.
    pub evidence: Option<Value>,
}

/// Where a case runs: the eess clone, and the folder its temporary trees were staged under.
pub struct Ctx {
    pub eess: String,
    /// Put in front of every path under a staged temporary folder (empty when nothing was staged).
    pub prefix: String,
    /// The temporary folders the case carries, as recorded.
    pub tmp: Vec<String>,
}

impl Ctx {
    /// A recorded path or text, here: the clone's token replaced, a staged folder moved under the prefix.
    pub fn here(&self, text: &str) -> String {
        let out = text.replace(TOKEN, &self.eess);
        match self.tmp.iter().find(|dir| out.starts_with(dir.as_str())) {
            Some(_) => format!("{}{out}", self.prefix),
            None => out,
        }
    }
    /// A native text, said as the recording says it.
    pub fn back(&self, text: &str) -> String {
        let out = if self.prefix.is_empty() {
            text.to_string()
        } else {
            text.replace(&self.prefix, "")
        };
        out.replace(&self.eess, TOKEN)
    }
    pub fn back_value(&self, v: &Value) -> Value {
        match v {
            Value::String(s) => Value::String(self.back(s)),
            Value::Array(a) => Value::Array(a.iter().map(|x| self.back_value(x)).collect()),
            Value::Object(o) => Value::Object(
                o.iter()
                    .map(|(k, x)| (k.clone(), self.back_value(x)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }
}

/// The recorder's tagged JSON, made comparable: `$undefined` is null; an object drops its null and
/// false fields and sorts its keys; a whole number is an integer.
pub fn canon(v: &Value) -> Value {
    match v {
        Value::Array(items) => Value::Array(items.iter().map(canon).collect()),
        Value::Object(m) => {
            if m.contains_key("$undefined") {
                return Value::Null;
            }
            Value::Object(
                m.iter()
                    .map(|(k, x)| (k.clone(), canon(x)))
                    .filter(|(_, x)| !x.is_null() && *x != Value::Bool(false))
                    .collect::<BTreeMap<_, _>>()
                    .into_iter()
                    .collect(),
            )
        }
        Value::Number(n) => match n.as_f64() {
            Some(f) if f.fract() == 0.0 && f.abs() < 9.0e15 => json!(f as i64),
            _ => v.clone(),
        },
        other => other.clone(),
    }
}

/// The reasons a case is declined before any engine looks at it: what the recording says is not data.
pub fn not_data(case: &Value) -> Option<String> {
    let list = |k: &str| {
        case.get(k).and_then(Value::as_array).map(|a| {
            a.iter()
                .map(|x| x.as_str().map_or_else(|| x.to_string(), str::to_string))
                .collect::<Vec<_>>()
                .join(", ")
        })
    };
    if let Some(h) = case.get("handWritten").and_then(Value::as_array) {
        let names: Vec<&str> = h.iter().filter_map(|x| x["class"].as_str()).collect();
        return Some(format!(
            "a hand-written builder: a class the test wrote: {}",
            names.join(", ")
        ));
    }
    if let Some(what) = list("unrecorded") {
        return Some(format!(
            "the rule was not recorded as data (made where the recorder does not reach: {what})"
        ));
    }
    if let Some(what) = list("notData") {
        // A function the test wrote is by design (the scoreboard's `input not data: function`).
        return Some(format!("input not data: {what}"));
    }
    if let Some(what) = list("outputNotData") {
        return Some(format!("output not data: {what}"));
    }
    let env = &case["env"];
    if env["stdoutTTY"] == true || !env["FORCE_COLOR"].is_null() || !env["NO_COLOR"].is_null() {
        return Some("the recording ran with colour decided by its terminal or environment".into());
    }
    if env["GITHUB_ACTIONS"] == "true" {
        return Some("the recording ran under GITHUB_ACTIONS".into());
    }
    None
}

/// Write the case's temporary folders under `root` (each at its own path, below `root`).
fn stage(trees: &Value, ids: &[Value], root: &Path) -> Result<Vec<String>, String> {
    let carried = ids
        .iter()
        .map(|id| {
            id.as_str()
                .map(|id| trees[id].clone())
                .ok_or_else(|| "a tree id that is not text".to_string())
        })
        .collect::<Result<Vec<_>, _>>()?;
    stage_trees(&carried, root)
}

/// Write temporary folders as a recorder carried them (`{ root, files, dirs, links }`) under `root`,
/// each at its own path below it; the folders' own paths, as recorded.
pub fn stage_trees(trees: &[Value], root: &Path) -> Result<Vec<String>, String> {
    let mut dirs = Vec::new();
    for tree in trees {
        if tree.get("truncated").is_some() {
            return Err("a temporary folder the recorder could not carry whole".into());
        }
        let top = tree["root"].as_str().ok_or("a tree with no root")?;
        if dirs.iter().any(|d| d == top) {
            continue;
        }
        dirs.push(top.to_string());
        let at = |p: &str| root.join(p.trim_start_matches('/'));
        fs::create_dir_all(at(top)).map_err(|e| format!("{top}: {e}"))?;
        for (path, data) in tree["files"].as_object().into_iter().flatten() {
            let target = at(path);
            if let Some(dir) = target.parent() {
                fs::create_dir_all(dir).map_err(|e| format!("{path}: {e}"))?;
            }
            match data {
                Value::String(text) => {
                    fs::write(&target, text).map_err(|e| format!("{path}: {e}"))?
                }
                _ => return Err(format!("{path} is not UTF-8 text")),
            }
        }
        for dir in tree["dirs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            fs::create_dir_all(at(dir)).map_err(|e| format!("{dir}: {e}"))?;
        }
        for (path, target) in tree["links"].as_object().into_iter().flatten() {
            let target = target.as_str().unwrap_or_default();
            // A link that names an absolute path names it inside the staged copy.
            let target = if target.starts_with('/') {
                format!("{}{target}", root.display())
            } else {
                target.to_string()
            };
            let link = at(path);
            if let Some(dir) = link.parent() {
                fs::create_dir_all(dir).map_err(|e| format!("{path}: {e}"))?;
            }
            std::os::unix::fs::symlink(&target, &link).map_err(|e| format!("{path}: {e}"))?;
        }
    }
    Ok(dirs)
}

enum Outcome {
    Identical,
    Different(Value),
    Declined(String),
}

/// Native's side of each field that differs (`Outcome::Different`): what a decided answer pins.
fn native_of(differs: &Value) -> Value {
    Value::Object(
        differs
            .as_object()
            .into_iter()
            .flatten()
            .map(|(k, v)| {
                (
                    k.clone(),
                    v.get("native").cloned().unwrap_or_else(|| v.clone()),
                )
            })
            .collect(),
    )
}

fn judge_one(
    case: &Value,
    doc: &Value,
    eess: &str,
    scratch: &Path,
    n: usize,
    judge: &Judge,
) -> Outcome {
    if let Some(why) = not_data(case) {
        return Outcome::Declined(why);
    }
    let ids: Vec<Value> = case["trees"].as_array().cloned().unwrap_or_default();
    let root = scratch.join(format!("c{n}"));
    let (prefix, tmp) = if ids.is_empty() {
        (String::new(), Vec::new())
    } else {
        match stage(&doc["trees"], &ids, &root) {
            Ok(dirs) => (root.display().to_string(), dirs),
            Err(why) => {
                let _ = fs::remove_dir_all(&root);
                return Outcome::Declined(format!(
                    "the case's temporary folder could not be staged: {why}"
                ));
            }
        }
    };
    let ctx = Ctx {
        eess: eess.to_string(),
        prefix,
        tmp,
    };
    let cwd = ctx.here(case["cwd"].as_str().unwrap_or("/"));
    let moved = std::env::set_current_dir(&cwd).is_ok();
    let answer = if moved {
        std::panic::catch_unwind(|| judge(case, &ctx))
    } else {
        Ok(Err(
            "the case's working directory does not exist here".to_string()
        ))
    };
    let _ = std::env::set_current_dir("/");
    if !ctx.prefix.is_empty() {
        let _ = fs::remove_dir_all(&root);
    }
    let native = match answer {
        Err(_) => return Outcome::Different(json!({ "panicked": true })),
        Ok(Err(why)) => return Outcome::Declined(why),
        Ok(Ok(native)) => native,
    };
    // (A case of the element-function recorder says `output` where this one says `returned`.)
    let recorded_answer = match case.get("threw") {
        Some(t) => json!({ "threw": t }),
        None => json!({ "returned": case.get("returned").or(case.get("output")) }),
    };
    let mine = canon(&ctx.back_value(&native.answer));
    let theirs = canon(&recorded_answer);
    let (out, err) = (ctx.back(&native.stdout), ctx.back(&native.stderr));
    let mut differs = Map::new();
    if mine != theirs {
        differs.insert(
            "answer".into(),
            json!({ "native": mine, "recorded": theirs }),
        );
    }
    // The streams, where the recording holds them (the element-function recorder's cases do not).
    if case.get("stdout").is_some() && case["stdout"].as_str() != Some(out.as_str()) {
        differs.insert(
            "stdout".into(),
            json!({ "native": out, "recorded": case["stdout"] }),
        );
    }
    if case.get("stderr").is_some() && case["stderr"].as_str() != Some(err.as_str()) {
        differs.insert(
            "stderr".into(),
            json!({ "native": err, "recorded": case["stderr"] }),
        );
    }
    // Each write, where the recording holds them and its runs agreed on them (`writesVary` absent):
    // how many writes, and each one's text.
    if case.get("writesVary").is_none() {
        for (key, writes) in [
            ("stdoutWrites", &native.stdout_writes),
            ("stderrWrites", &native.stderr_writes),
        ] {
            if let Some(recorded) = case.get(key) {
                let mine: Vec<String> = writes.iter().map(|w| ctx.back(w)).collect();
                if json!(mine) != *recorded {
                    differs.insert(key.into(), json!({ "native": mine, "recorded": recorded }));
                }
            }
        }
    }
    if let (Some(e), Some(rec)) = (
        &native.evidence,
        case.get("evidence").filter(|e| !e.is_null()),
    ) {
        for k in ["examined", "sourceEmpty", "declaredEmpty"] {
            if canon(&json!({ "v": e[k] })) != canon(&json!({ "v": rec[k] })) {
                differs.insert(
                    format!("evidence.{k}"),
                    json!({ "native": e[k], "recorded": rec[k] }),
                );
            }
        }
    }
    if differs.is_empty() {
        Outcome::Identical
    } else {
        Outcome::Different(Value::Object(differs))
    }
}

/// Judge every case of the package under `cases/<seam>/<package>` (or the folder `env` names), print
/// the tally, write `CONFORMANCE_REPORT`, and fail on a judged case that differs and is not listed in
/// `known-differences.json`.
pub fn run(package: &str, seam: &str, env: &str, judge: &Judge) {
    let started = Instant::now();
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = std::env::var(env)
        .map(PathBuf::from)
        .unwrap_or_else(|_| here.join(format!("../../conformance/cases/{seam}/{package}")));
    let eess = std::env::var("EESS_ROOT").unwrap_or_else(|_| {
        fs::canonicalize(here.join("../../../native/eess-stock"))
            .map(|p| p.display().to_string())
            .unwrap_or_default()
    });
    let scratch = stage_root::temp_dir().join(format!("eess-rule-cases-{}", std::process::id()));
    let known: Map<String, Value> = fs::read_to_string(dir.join("known-differences.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v["cases"].as_object().cloned())
        .unwrap_or_default();
    let mut known_used = known::KnownUse::new(
        "known-differences.json `cases`",
        known.keys().cloned(),
        &dir,
        &["cases"],
    );
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .map(|d| d.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default();
    files.retain(|p| {
        p.extension().is_some_and(|e| e == "json")
            && p.file_name()
                .is_some_and(|n| n != "known-differences.json" && n != "decided.json")
    });
    files.sort();
    assert!(!files.is_empty(), "no cases under {}", dir.display());
    // A panic in the engine is one case's outcome, not the run's: keep its message off the screen.
    std::panic::set_hook(Box::new(|_| {}));
    let mut rows = Vec::new();
    let mut per: BTreeMap<String, [usize; 4]> = BTreeMap::new(); // judged, identical, differing, declined
    let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
    let mut unexplained = Vec::new();
    let mut n = 0;
    for file in &files {
        let doc: Value = serde_json::from_str(&fs::read_to_string(file).unwrap_or_default())
            .unwrap_or(Value::Null);
        assert!(doc.is_object(), "{} is not a case file", file.display());
        for case in doc["cases"].as_array().into_iter().flatten() {
            n += 1;
            let name = case["function"].as_str().unwrap_or_default().to_string();
            let key = case["key"].as_str().unwrap_or_default().to_string();
            let tally = per.entry(name.clone()).or_default();
            let (status, detail) = match judge_one(case, &doc, &eess, &scratch, n, judge) {
                Outcome::Declined(why) => {
                    tally[3] += 1;
                    *reasons
                        .entry(why.split(':').next().unwrap_or_default().to_string())
                        .or_default() += 1;
                    ("declined", json!(why))
                }
                Outcome::Identical => {
                    tally[0] += 1;
                    tally[1] += 1;
                    ("identical", Value::Null)
                }
                Outcome::Different(d) => {
                    tally[0] += 1;
                    tally[2] += 1;
                    if !known.contains_key(&key) && !known_used.is_decided(&key) {
                        unexplained.push(format!("{name}#{key}"));
                    }
                    (
                        "different",
                        json!({ "differs": d, "known": known.get(&key) }),
                    )
                }
            };
            known_used.saw(
                &key,
                match status {
                    "identical" => Ok(false),
                    "different" => Ok(true),
                    _ => Err(detail.as_str().unwrap_or(status)),
                },
                &|| native_of(&detail["differs"]),
            );
            rows.push(json!({ "function": name, "key": key, "status": status, "detail": detail, "test": case["tests"][0] }));
        }
    }
    let _ = fs::remove_dir_all(&scratch);
    let _ = std::panic::take_hook();
    let seconds = started.elapsed().as_secs_f64();
    println!("{package} {seam} cases");
    println!(
        "{:<32} {:>6} {:>6} {:>9} {:>9} {:>9}",
        "function or terminal", "cases", "judged", "identical", "differing", "declined"
    );
    for (name, [j, i, d, x]) in &per {
        println!("{name:<32} {:>6} {j:>6} {i:>9} {d:>9} {x:>9}", j + x);
    }
    let total = |k: usize| per.values().map(|t| t[k]).sum::<usize>();
    println!(
        "cases {}; judged {}; identical {}; differing {} (unexplained {}); declined {}; {seconds:.2} s",
        rows.len(),
        total(0),
        total(1),
        total(2),
        unexplained.len(),
        total(3)
    );
    println!("declined by reason: {reasons:?}");
    for r in rows.iter().filter(|r| r["status"] == "different") {
        println!(
            "  differs: {}#{} {}",
            r["function"].as_str().unwrap_or_default(),
            r["key"].as_str().unwrap_or_default(),
            r["detail"]
        );
    }
    if let Ok(out) = std::env::var("CONFORMANCE_REPORT") {
        let text = serde_json::to_string_pretty(&json!({ "seconds": seconds, "rows": rows }))
            .unwrap_or_default();
        assert!(
            fs::write(&out, text).is_ok(),
            "cannot write the report {out}"
        );
    }
    assert!(
        unexplained.is_empty(),
        "{} judged cases differ and are not in known-differences.json: {:?}",
        unexplained.len(),
        &unexplained[..unexplained.len().min(20)]
    );
    known_used.check(true);
}
