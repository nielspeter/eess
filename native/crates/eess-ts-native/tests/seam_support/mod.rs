//! What the builder-query and element-function runners share: staging a case's project (as
//! `conformance.rs` stages a rule case's, see `native/conformance/SCHEMA.md`), loading it, comparing a
//! recorded value with the native one, and the report every runner writes.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use eess_ts_native::{project, reader, tsconfig};
use serde_json::{Value, json};

#[path = "../../../../conformance/replay/known.rs"]
mod known;

pub const TOKEN: &str = "<EESS>";
/// Where the clone "is" for a case that carries its own files.
pub const STAGED: &str = "/__eess__";

pub fn manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

pub fn eess_root() -> String {
    let eess = std::env::var("EESS_ROOT").map_or_else(
        |_| manifest().join("../../../native/eess-stock"),
        PathBuf::from,
    );
    eess.canonicalize()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default()
}

pub fn cases_dir(var: &str, default: &str) -> PathBuf {
    std::env::var(var).map_or_else(|_| manifest().join(default), PathBuf::from)
}

/// The case files of a directory, sorted, without `known-differences.json` and `decided.json`.
pub fn case_files(dir: &Path) -> Vec<PathBuf> {
    let mut names: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|d| d.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default();
    names.retain(|p| {
        p.extension().is_some_and(|e| e == "json")
            && p.file_name()
                .is_some_and(|n| n != "known-differences.json" && n != "decided.json")
    });
    names.sort();
    names
}

/// `{ "cases": { "<function>#<key>": "<cause>" } }` beside the cases.
pub fn known(dir: &Path) -> Vec<String> {
    std::fs::read_to_string(dir.join("known-differences.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v["cases"].as_object().map(|o| o.keys().cloned().collect()))
        .unwrap_or_default()
}

pub fn replace_in(value: &Value, from: &str, to: &str) -> Value {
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

/// A recorded value as compared: an `undefined` field is an absent one (the recorder writes
/// `{ "$undefined": true }`, a native value leaves it out or writes `null`).
pub fn normalized(value: &Value) -> Value {
    match value {
        Value::Object(o) if o.contains_key("$undefined") => Value::Null,
        Value::Array(a) => Value::Array(a.iter().map(normalized).collect()),
        Value::Object(o) => Value::Object(
            o.iter()
                .map(|(k, v)| (k.clone(), normalized(v)))
                .filter(|(_, v)| !v.is_null())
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

/// A case's projects staged under `root`: the prefix every staged path gets, and the top folders
/// of the staged files (a plan string that starts with one is a staged path).
pub struct Staged {
    pub root: PathBuf,
    pub prefix: String,
    pub roots: Vec<String>,
}

impl Drop for Staged {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn top_of(path: &str) -> String {
    match path.get(1..).and_then(|p| p.find('/')) {
        Some(i) => path[..i + 2].to_string(),
        None => path.to_string(),
    }
}

/// The `files` projects a case names (schema `eess-conformance/1`), written under `root`.
pub fn stage_carried(
    carried: &[&Value],
    projects: &Value,
    root: PathBuf,
) -> Result<Staged, String> {
    stage_carried_with(carried, projects, root, true)
}

/// As [`stage_carried`], and the disk only as the test had it: the tsconfig the recorder wrote for
/// a project held in memory is left out, so a folder that did not exist does not exist here.
pub fn stage_carried_as_on_disk(
    carried: &[&Value],
    projects: &Value,
    root: PathBuf,
) -> Result<Staged, String> {
    stage_carried_with(carried, projects, root, false)
}

fn stage_carried_with(
    carried: &[&Value],
    projects: &Value,
    root: PathBuf,
    memory_tsconfig: bool,
) -> Result<Staged, String> {
    let prefix = root.to_string_lossy().into_owned();
    let mut roots: Vec<String> = Vec::new();
    let mut written: HashMap<String, String> = HashMap::new();
    for reference in carried {
        let body = &projects[reference["id"].as_str().unwrap_or_default()];
        for path in body["files"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(p, _)| p.as_str())
            .chain(body["tsconfigPath"].as_str())
        {
            let top = top_of(&path.replace(TOKEN, STAGED));
            if !roots.contains(&top) {
                roots.push(top);
            }
        }
    }
    let staged = Staged {
        root,
        prefix,
        roots,
    };
    let root = &staged.root;
    let mut put = |path: &str, text: &str| -> Result<(), String> {
        let path = path.replace(TOKEN, STAGED);
        let text = text.replace(TOKEN, STAGED);
        if written.get(&path).is_some_and(|t| *t != text) {
            return Err(format!(
                "two projects of this case hold different texts for {path}"
            ));
        }
        write(root, &path, &text).map_err(|e| format!("{path}: {e}"))?;
        written.insert(path, text);
        Ok(())
    };
    for reference in carried {
        let body = &projects[reference["id"].as_str().unwrap_or_default()];
        for group in ["extra", "files"] {
            for (path, text) in body[group].as_object().into_iter().flatten() {
                put(path, text.as_str().unwrap_or_default())?;
            }
        }
        if !body["tsconfig"].is_null() && (memory_tsconfig || body["memory"] != true) {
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
    }
    Ok(staged)
}

/// A ts-morph project an element came from (`kind: "morph"`: its files and its compiler options),
/// written under `root` with a tsconfig that lists exactly those files. The tsconfig's path.
pub fn stage_morph(body: &Value, root: PathBuf) -> Result<(Staged, String), String> {
    let files = body["files"].as_object().ok_or("a project with no files")?;
    let paths: Vec<String> = files.keys().map(|p| p.replace(TOKEN, STAGED)).collect();
    let mut roots: Vec<String> = Vec::new();
    for p in &paths {
        let top = top_of(p);
        if !roots.contains(&top) {
            roots.push(top);
        }
    }
    let staged = Staged {
        prefix: root.to_string_lossy().into_owned(),
        root,
        roots,
    };
    for (path, text) in files {
        write(
            &staged.root,
            &path.replace(TOKEN, STAGED),
            &text.as_str().unwrap_or_default().replace(TOKEN, STAGED),
        )
        .map_err(|e| format!("{path}: {e}"))?;
    }
    // Where the recorder read the options relative to: the files' common folder.
    let common = common_dir(&paths);
    let mut config = format!("{common}/tsconfig.json").replace("//", "/");
    if paths.contains(&config) {
        config = format!("{common}/tsconfig.seam.json").replace("//", "/");
    }
    let listed: Vec<String> = paths
        .iter()
        .map(|p| {
            format!(
                "./{}",
                p.strip_prefix(&format!("{common}/"))
                    .unwrap_or(p)
                    .trim_start_matches('/')
            )
        })
        .collect();
    let tsconfig = json!({ "compilerOptions": body["compilerOptions"], "files": listed });
    write(
        &staged.root,
        &config,
        &serde_json::to_string_pretty(&tsconfig).unwrap_or_default(),
    )
    .map_err(|e| format!("{config}: {e}"))?;
    let at = format!("{}{config}", staged.prefix);
    Ok((staged, at))
}

fn common_dir(paths: &[String]) -> String {
    let mut parts: Vec<&str> = match paths.first() {
        Some(p) => p
            .rsplit_once('/')
            .map_or("", |(d, _)| d)
            .split('/')
            .collect(),
        None => return String::new(),
    };
    for p in &paths[1..] {
        let other: Vec<&str> = p
            .rsplit_once('/')
            .map_or("", |(d, _)| d)
            .split('/')
            .collect();
        let same = parts.iter().zip(&other).take_while(|(a, b)| a == b).count();
        parts.truncate(same);
    }
    parts.join("/")
}

/// Put `prefix` in front of the tsconfig paths of every `project()`/`workspace()` in a plan, and in
/// front of every other string that starts where the staged files are.
pub fn stage_plan(value: &Value, prefix: &str, roots: &[String]) -> Value {
    match value {
        Value::String(s) if roots.iter().any(|r| s.starts_with(r.as_str())) => {
            Value::String(format!("{prefix}{s}"))
        }
        Value::Array(a) => Value::Array(a.iter().map(|v| stage_plan(v, prefix, roots)).collect()),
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
                    .map(|(k, v)| (k.clone(), stage_plan(v, prefix, roots)))
                    .collect(),
            )
        }
        other => other.clone(),
    }
}

/// A project as `project(tsconfig)` or `workspace([tsconfigs])` loads it.
pub fn load(
    paths: &[String],
    workspace: bool,
    matchers: &reader::Matchers,
) -> Result<project::Project, String> {
    let mut paths = paths.to_vec();
    if workspace {
        paths.sort();
    }
    let configs: Vec<tsconfig::Config> = paths
        .iter()
        .map(|p| tsconfig::read(p).map_err(|e| format!("{p}: {e}")))
        .collect::<Result<_, _>>()?;
    project::load(&configs, workspace, matchers)
}

/// One case's outcome.
pub struct Outcome {
    pub status: &'static str,
    pub detail: Value,
}

impl Outcome {
    pub fn declined(reason: impl Into<String>) -> Self {
        Outcome {
            status: "declined",
            detail: Value::String(reason.into()),
        }
    }
    /// The recorded value against the native one, both normalized. A recorded value holding an
    /// object the recorder could only list the methods of (`{ "$methods": [...] }`, an `ArchCall` or
    /// a `JsxElement`) is declined: all that could be compared is how many there are (finding 2405).
    pub fn compare(recorded: &Value, native: &Value) -> Self {
        if holds_method_list(recorded) {
            return Outcome::declined(
                "the recorded answer holds objects written as their method lists ($methods): comparable by count only",
            );
        }
        let (a, b) = (normalized(recorded), normalized(native));
        if a == b {
            Outcome {
                status: "identical",
                detail: Value::Null,
            }
        } else {
            Outcome {
                status: "different",
                detail: json!({ "recorded": a, "native": b }),
            }
        }
    }
}

fn holds_method_list(value: &Value) -> bool {
    match value {
        Value::Object(map) => map.contains_key("$methods") || map.values().any(holds_method_list),
        Value::Array(items) => items.iter().any(holds_method_list),
        _ => false,
    }
}

/// The counts a runner prints and the report it writes (`CONFORMANCE_REPORT`): one row per case,
/// `{ function, key, status, detail }`, as the function-case runners write them. A judged case that
/// differs and is not listed fails the run, and so does an entry of the list that hides no
/// difference (finding 0014).
pub struct Tally {
    pub runner: &'static str,
    pub rows: Vec<Value>,
    pub known: Vec<String>,
    pub new_failures: Vec<String>,
    pub per_function: BTreeMap<String, [usize; 3]>,
    pub reasons: BTreeMap<String, usize>,
    pub used: known::KnownUse,
}

impl Tally {
    /// `known`, the keys of `dir`'s `known-differences.json` (`known(dir)`); its `decided.json` is
    /// read beside it.
    pub fn new(runner: &'static str, known: Vec<String>, dir: &Path) -> Self {
        Tally {
            runner,
            rows: Vec::new(),
            used: known::KnownUse::new(
                "known-differences.json `cases`",
                known.clone(),
                dir,
                &["cases"],
            ),
            known,
            new_failures: Vec::new(),
            per_function: BTreeMap::new(),
            reasons: BTreeMap::new(),
        }
    }

    pub fn add(&mut self, function: &str, key: &str, test: &Value, mut outcome: Outcome) {
        let id = format!("{function}#{key}");
        let counts = self.per_function.entry(function.to_string()).or_default();
        counts[0] += 1;
        self.used.saw(
            &id,
            match outcome.status {
                "identical" => Ok(false),
                "different" => Ok(true),
                other => Err(outcome.detail.as_str().unwrap_or(other)),
            },
            &|| outcome.detail["native"].clone(),
        );
        match outcome.status {
            "identical" => counts[1] += 1,
            "different" => {
                if self.used.is_decided(&id) {
                    outcome.detail = json!({ "decided": true, "difference": outcome.detail });
                } else if self.known.contains(&id) {
                    outcome.detail = json!({ "known": true, "difference": outcome.detail });
                } else {
                    self.new_failures.push(id.clone());
                }
            }
            _ => {
                counts[2] += 1;
                let reason = outcome.detail.as_str().unwrap_or_default().to_string();
                *self.reasons.entry(reason).or_default() += 1;
            }
        }
        self.rows.push(json!({ "function": function, "key": key, "test": test, "status": outcome.status, "detail": outcome.detail }));
    }

    pub fn finish(self, seconds: f64) {
        let total = self.rows.len();
        let count = |s: &str| self.rows.iter().filter(|r| r["status"] == s).count();
        let (identical, different, declined) =
            (count("identical"), count("different"), count("declined"));
        println!("{}: {total} cases, {seconds:.1} s", self.runner);
        println!(
            "  judged {}: identical {identical}, different {different} (new {})",
            identical + different,
            self.new_failures.len()
        );
        println!("  declined {declined}:");
        let mut reasons: Vec<(&String, &usize)> = self.reasons.iter().collect();
        reasons.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        for (reason, n) in reasons {
            println!("    {n:>5}  {reason}");
        }
        println!("  per function (cases, identical, declined):");
        for (f, [n, i, d]) in &self.per_function {
            println!("    {n:>5} {i:>5} {d:>5}  {f}");
        }
        for row in self
            .rows
            .iter()
            .filter(|r| r["status"] == "different")
            .take(5)
        {
            println!(
                "  differs: {}#{}: {}",
                row["function"].as_str().unwrap_or_default(),
                row["key"].as_str().unwrap_or_default(),
                serde_json::to_string(&row["detail"])
                    .unwrap_or_default()
                    .chars()
                    .take(1500)
                    .collect::<String>()
            );
        }
        if let Ok(path) = std::env::var("CONFORMANCE_REPORT") {
            let report = json!({ "runner": self.runner, "seconds": seconds, "total": total, "identical": identical, "different": different, "declined": declined, "rows": self.rows });
            std::fs::write(&path, serde_json::to_string(&report).unwrap_or_default())
                .unwrap_or_else(|e| panic!("cannot write {path}: {e}"));
        }
        assert!(
            self.new_failures.is_empty(),
            "{} case(s) differ from eess's recorded answer and are not listed in known-differences.json: {:?}",
            self.new_failures.len(),
            self.new_failures
        );
        self.used.check(true);
    }
}
