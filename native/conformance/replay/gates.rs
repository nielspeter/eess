//! The replay of the gate cases (schema `eess-gate-cases/1`, native/conformance/SCHEMA.md), shared by
//! `crates/eess-md-native/tests/gate_mutations.rs` and `crates/eess-crossvalidate-native/tests/gate_mutations.rs`
//! through `#[path]`. For each recorded mutation of the eess repository: stage the repository at the
//! pinned commit with the edit applied (one base per suite from `git archive`, cached; per case a
//! hard-link copy of it with the edit on top), run the native gate on it, and compare stdout, stderr
//! (the elapsed time blanked as the harness blanks it) and the exit code with the real JavaScript
//! gate's recorded answer. A difference fails unless `known-differences.json` lists it with its
//! cause; a case that cannot be staged fails, and so does an entry that hides no difference (finding
//! 0014). The recorded answers are never edited.
//!
//! Environment: GATE_CASES (the cases directory), EESS_ROOT (the clone holding the commit),
//! GATE_STAGE (the staging directory; by default in the runners' scratch folder, `scratch.rs`),
//! GATE_BIN (another native binary, e.g. to prove a red), GATE_JOBS (cases at a time; default half
//! the cores, and each gate RAYON_NUM_THREADS = cores / jobs unless set), GATE_ONLY (labels holding
//! this text), GATE_KEEP=1 (keep every copy), GATE_SHOW (how many differences to print, default 8).
#![expect(
    dead_code,
    reason = "one module shared by two test crates through #[path]: each asserts on Outcome's runs, failures and summary, and none reads its other counts"
)]

use std::collections::BTreeMap;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use serde_json::Value;

#[path = "decided.rs"]
mod decided;
#[path = "scratch.rs"]
pub mod scratch;

pub fn repo_root() -> PathBuf {
    fs::canonicalize(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.."))
        .expect("the repository root")
}
fn env_path(name: &str, default: PathBuf) -> PathBuf {
    std::env::var_os(name).map(PathBuf::from).unwrap_or(default)
}

fn cores() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
}
/// Cases at a time: GATE_JOBS, else half the cores (each gate runs threads of its own).
fn jobs() -> usize {
    std::env::var("GATE_JOBS")
        .ok()
        .and_then(|j| j.parse().ok())
        .unwrap_or_else(|| (cores() / 2).max(1))
}
/// Threads each gate gets (RAYON_NUM_THREADS, unless set): the cores shared among the cases at a time.
fn threads_per_gate() -> usize {
    (cores() / jobs().max(1)).max(1)
}

/// One run's verdict.
struct Verdict {
    key: String,
    same: bool,
    why: String,
    /// Native's exit code, stdout and stderr as compared (a decided answer pins it, finding 6127).
    answer: Value,
    ms: f64,
}

/// What a replay of one suite found.
pub struct Outcome {
    pub cases: usize,
    pub runs: usize,
    pub identical: usize,
    pub decided: usize,
    pub known: usize,
    pub failures: Vec<String>,
    pub listed_but_identical: Vec<String>,
    pub summary: String,
}

fn text_of(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn base64_decode(s: &str) -> Vec<u8> {
    let value = |c: u8| -> u32 {
        match c {
            b'A'..=b'Z' => (c - b'A') as u32,
            b'a'..=b'z' => (c - b'a' + 26) as u32,
            b'0'..=b'9' => (c - b'0' + 52) as u32,
            b'+' => 62,
            b'/' => 63,
            _ => panic!("not base64: {c}"),
        }
    };
    let bytes: Vec<u8> = s
        .bytes()
        .filter(|&c| c != b'=' && !c.is_ascii_whitespace())
        .collect();
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
    for chunk in bytes.chunks(4) {
        let mut n = 0u32;
        for (i, &c) in chunk.iter().enumerate() {
            n |= value(c) << (18 - 6 * i);
        }
        out.push((n >> 16) as u8);
        if chunk.len() > 2 {
            out.push((n >> 8) as u8);
        }
        if chunk.len() > 3 {
            out.push(n as u8);
        }
    }
    out
}
/// `{ <key> }` as text or `{ <key>Base64 }` as bytes.
fn bytes_of(op: &Value, key: &str) -> Vec<u8> {
    if let Some(t) = op.get(key).and_then(Value::as_str) {
        return t.as_bytes().to_vec();
    }
    if let Some(b) = op
        .get(format!("{key}Base64").as_str())
        .and_then(Value::as_str)
    {
        return base64_decode(b);
    }
    Vec::new()
}

/// The base of a suite: the tracked files at the commit (the suite's paths only, when it names
/// them), extracted once and kept (a marker file says it is complete).
fn stage_base(file: &Value, eess: &Path, stage: &Path) -> Result<PathBuf, String> {
    let commit = file["eess"]["commit"].as_str().ok_or("no eess.commit")?;
    let suite = file["suite"].as_str().ok_or("no suite")?;
    let dir = stage.join(format!("{suite}-{}", &commit[..12]));
    let base = dir.join("base");
    let marker = dir.join("base.complete");
    if marker.exists() {
        return Ok(base);
    }
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).map_err(|e| format!("{}: {e}", base.display()))?;
    let paths: Vec<String> = match &file["eess"]["staged"] {
        Value::Array(list) => list
            .iter()
            .filter_map(|p| p.as_str().map(String::from))
            .collect(),
        _ => Vec::new(),
    };
    let mut git = Command::new("git")
        .arg("-C")
        .arg(eess)
        .args(["archive", "--format=tar", commit, "--"])
        .args(&paths)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("git archive: {e}"))?;
    let tar = Command::new("tar")
        .arg("-x")
        .arg("-C")
        .arg(&base)
        .stdin(git.stdout.take().unwrap())
        .status()
        .map_err(|e| format!("tar: {e}"))?;
    let out = git
        .wait_with_output()
        .map_err(|e| format!("git archive: {e}"))?;
    if !out.status.success() || !tar.success() {
        return Err(format!(
            "cannot stage eess at {commit} from {}: git archive {}: {}",
            eess.display(),
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    if file["eess"]["nodeModules"].as_bool() == Some(true) {
        std::os::unix::fs::symlink(eess.join("node_modules"), base.join("node_modules"))
            .map_err(|e| format!("node_modules: {e}"))?;
    }
    fs::write(&marker, commit).map_err(|e| e.to_string())?;
    Ok(base)
}

/// A copy of `from` at `to` whose files are hard links (a file is replaced, never written in place).
fn link_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let target = to.join(entry.file_name());
        if kind.is_symlink() {
            std::os::unix::fs::symlink(fs::read_link(entry.path())?, &target)?;
        } else if kind.is_dir() {
            link_tree(&entry.path(), &target)?;
        } else {
            fs::hard_link(entry.path(), &target)?;
        }
    }
    Ok(())
}

fn put(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    if fs::symlink_metadata(path).is_ok() {
        fs::remove_file(path)?;
    }
    fs::write(path, bytes)
}

/// The recorded edit, applied to the copy; every patch checks the text it removes.
fn apply(edit: &[Value], base: &Path, clone: &Path) -> Result<(), String> {
    for op in edit {
        let rel = text_of(op, "path");
        let at = clone.join(&rel);
        let fail = |e: &dyn std::fmt::Display| format!("{} {rel}: {e}", text_of(op, "op"));
        match op["op"].as_str().unwrap_or_default() {
            "removeDir" => fs::remove_dir_all(&at).map_err(|e| fail(&e))?,
            "remove" => fs::remove_file(&at).map_err(|e| fail(&e))?,
            "mkdir" => fs::create_dir_all(&at).map_err(|e| fail(&e))?,
            "copy" => {
                let bytes = fs::read(base.join(text_of(op, "from"))).map_err(|e| fail(&e))?;
                put(&at, &bytes).map_err(|e| fail(&e))?
            }
            "symlink" => {
                let target = match op.get("targetInBase").and_then(Value::as_str) {
                    Some(t) => base.join(t),
                    None => PathBuf::from(text_of(op, "target")),
                };
                if let Some(parent) = at.parent() {
                    fs::create_dir_all(parent).map_err(|e| fail(&e))?;
                }
                std::os::unix::fs::symlink(target, &at).map_err(|e| fail(&e))?
            }
            "patch" => {
                let before = fs::read(base.join(&rel)).map_err(|e| fail(&e))?;
                let hunks = op["hunks"].as_array().ok_or_else(|| fail(&"no hunks"))?;
                let mut after = Vec::with_capacity(before.len());
                let mut kept = 0;
                for h in hunks {
                    let from = h["at"]
                        .as_u64()
                        .ok_or_else(|| fail(&"a hunk with no offset"))?
                        as usize;
                    let removed = bytes_of(h, "remove");
                    if from < kept || before.get(from..from + removed.len()) != Some(&removed[..]) {
                        return Err(fail(&format!(
                            "the base does not hold the removed text at byte {from}"
                        )));
                    }
                    after.extend_from_slice(&before[kept..from]);
                    after.extend_from_slice(&bytes_of(h, "insert"));
                    kept = from + removed.len();
                }
                after.extend_from_slice(&before[kept..]);
                put(&at, &after).map_err(|e| fail(&e))?
            }
            "write" => {
                let bytes = match (
                    op.get("text").and_then(Value::as_str),
                    op.get("base64").and_then(Value::as_str),
                ) {
                    (Some(t), _) => t.as_bytes().to_vec(),
                    (None, Some(b)) => base64_decode(b),
                    (None, None) => return Err(fail(&"no text and no base64")),
                };
                put(&at, &bytes).map_err(|e| fail(&e))?
            }
            other => return Err(format!("unknown operation {other:?}")),
        }
    }
    Ok(())
}

fn first_difference(want: &str, got: &str) -> String {
    let (w, g): (Vec<&str>, Vec<&str>) = (want.split('\n').collect(), got.split('\n').collect());
    for i in 0..w.len().max(g.len()) {
        if w.get(i) != g.get(i) {
            let cut = |s: Option<&&str>| {
                s.map(|s| s.chars().take(400).collect::<String>())
                    .unwrap_or_else(|| "(none)".into())
            };
            return format!(
                "line {} of {}/{}\n        js {}\n        rs {}",
                i + 1,
                w.len(),
                g.len(),
                cut(w.get(i)),
                cut(g.get(i))
            );
        }
    }
    String::new()
}

fn run_case(
    case: &Value,
    file: &Value,
    binary: &Path,
    base: &Path,
    clones: &Path,
    blank: Option<&regex::Regex>,
    replacement: &str,
    keep: bool,
) -> Vec<Verdict> {
    let label = text_of(case, "label");
    let key_of = |run: &Value| {
        let args: Vec<&str> = run["args"]
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        format!(
            "{label} · {}",
            if args.is_empty() {
                "text".to_string()
            } else {
                args.join(" ")
            }
        )
    };
    let runs = case["runs"].as_array().cloned().unwrap_or_default();
    let unstaged = |why: String| {
        let key = if runs.is_empty() {
            format!("{label} · (all)")
        } else {
            key_of(&runs[0])
        };
        vec![Verdict {
            key,
            same: false,
            why: format!("cannot stage: {why}"),
            answer: Value::Null,
            ms: 0.0,
        }]
    };
    if let Some(why) = case.get("unstaged").and_then(Value::as_str) {
        return unstaged(format!("the recorder could not apply the mutation: {why}"));
    }
    let clone = clones.join(
        case["index"]
            .as_i64()
            .map(|i| i.to_string())
            .unwrap_or_else(|| "baseline".into()),
    );
    let _ = fs::remove_dir_all(&clone);
    if let Err(e) = link_tree(base, &clone) {
        return unstaged(format!("copy of the base: {e}"));
    }
    if let Err(e) = apply(
        case["edit"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default(),
        base,
        &clone,
    ) {
        return unstaged(e);
    }
    let root = clone.display().to_string();
    let token = file["rootToken"].as_str().unwrap_or("<ROOT>");
    let native: Vec<String> = file["gate"]["native"]
        .as_array()
        .unwrap()
        .iter()
        .skip(1)
        .map(|a| a.as_str().unwrap().replace(token, &root))
        .collect();
    let mut out = Vec::new();
    let mut all_same = true;
    for run in &runs {
        let args: Vec<String> = run["args"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let mut command = Command::new(binary);
        command
            .args(&native)
            .args(&args)
            .current_dir(&clone)
            .stdin(Stdio::null());
        // Several gates at a time, each with rayon's whole-machine pool, oversubscribe the cores.
        if std::env::var_os("RAYON_NUM_THREADS").is_none() {
            command.env("RAYON_NUM_THREADS", threads_per_gate().to_string());
        }
        if let Some(env) = case.get("env").and_then(Value::as_object) {
            for (k, v) in env {
                command.env(k, v.as_str().unwrap_or_default());
            }
        }
        let started = Instant::now();
        let got = match command.output() {
            Ok(o) => o,
            Err(e) => {
                out.push(Verdict {
                    key: key_of(run),
                    same: false,
                    why: format!("cannot run {}: {e}", binary.display()),
                    answer: serde_json::json!({ "cannotRun": e.to_string() }),
                    ms: 0.0,
                });
                all_same = false;
                continue;
            }
        };
        let ms = started.elapsed().as_secs_f64() * 1000.0;
        let stdout = String::from_utf8_lossy(&got.stdout).replace(&root, token);
        let mut stderr = String::from_utf8_lossy(&got.stderr).replace(&root, token);
        if text_of(run, "compare") == "blanked"
            && let Some(re) = blank
        {
            stderr = re.replacen(&stderr, 1, replacement).into_owned();
        }
        let exit = got.status.code().map(i64::from);
        let mut why = Vec::new();
        if exit != run["exit"].as_i64() {
            why.push(format!(
                "exit code: js {}, rs {}",
                run["exit"],
                exit.map(|c| c.to_string())
                    .unwrap_or_else(|| "a signal".into())
            ));
        }
        let (want_out, want_err) = (text_of(run, "stdout"), text_of(run, "stderr"));
        if stdout != want_out {
            why.push(format!("stdout {}", first_difference(&want_out, &stdout)));
        }
        if stderr != want_err {
            why.push(format!("stderr {}", first_difference(&want_err, &stderr)));
        }
        all_same &= why.is_empty();
        out.push(Verdict {
            key: key_of(run),
            same: why.is_empty(),
            why: why.join("\n      "),
            answer: serde_json::json!({ "exit": exit, "stdout": stdout, "stderr": stderr }),
            ms,
        });
    }
    if all_same && !keep {
        let _ = fs::remove_dir_all(&clone);
    } else if !all_same {
        for v in out.iter_mut().filter(|v| !v.same) {
            v.why
                .push_str(&format!("\n      kept: {}", clone.display()));
        }
    }
    out
}

/// Replay one suite's cases with `default_binary` (or GATE_BIN).
pub fn replay(suite: &str, default_binary: &str) -> Outcome {
    let started = Instant::now();
    let root = repo_root();
    let cases_dir = env_path("GATE_CASES", root.join("native/conformance/cases/gates"));
    let eess = env_path("EESS_ROOT", root.join("native/eess-stock"));
    let stage = env_path(
        "GATE_STAGE",
        scratch::scratch(&root).join("harness-to-rust/replay"),
    );
    let binary = env_path("GATE_BIN", PathBuf::from(default_binary));
    let jobs = jobs();
    let only = std::env::var("GATE_ONLY").ok();
    let keep = std::env::var_os("GATE_KEEP").is_some();
    let show: usize = std::env::var("GATE_SHOW")
        .ok()
        .and_then(|j| j.parse().ok())
        .unwrap_or(8);

    let path = cases_dir.join(format!("{suite}.json"));
    let file: Value = serde_json::from_str(
        &fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())),
    )
    .expect("the case file is JSON");
    let known: BTreeMap<String, String> =
        fs::read_to_string(cases_dir.join("known-differences.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| v["suites"][suite].as_object().cloned())
            .map(|m| {
                m.into_iter()
                    .map(|(k, v)| (k, v.as_str().unwrap_or_default().to_string()))
                    .collect()
            })
            .unwrap_or_default();
    // The decided answers beside it (finding 6127), under the same section.
    let mut decided = decided::Decided::load(&cases_dir, &["suites", suite]);

    let base = match stage_base(&file, &eess, &stage) {
        Ok(b) => b,
        Err(e) => panic!("{suite}: {e}"),
    };
    let staged = started.elapsed();
    let clones = base.parent().unwrap().join("clones");
    let (blank, replacement) = match file["blank"].as_object() {
        Some(b) => (
            Some(regex::Regex::new(b["pattern"].as_str().unwrap()).expect("the blank pattern")),
            b["replacement"].as_str().unwrap().to_string(),
        ),
        None => (None, String::new()),
    };

    let mut todo: Vec<Value> = Vec::new();
    let mut baseline = serde_json::json!({ "label": "(the unmutated copy)", "edit": [], "runs": file["baseline"] });
    baseline.as_object_mut().unwrap().remove("index");
    todo.push(baseline);
    todo.extend(file["cases"].as_array().unwrap().iter().cloned());
    if let Some(o) = &only {
        todo.retain(|c| text_of(c, "label").contains(o.as_str()));
    }
    let next = AtomicUsize::new(0);
    let verdicts: Mutex<Vec<Verdict>> = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..jobs.max(1) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some(case) = todo.get(i) else { break };
                    let v = run_case(
                        case,
                        &file,
                        &binary,
                        &base,
                        &clones,
                        blank.as_ref(),
                        &replacement,
                        keep,
                    );
                    verdicts.lock().unwrap().extend(v);
                }
            });
        }
    });
    let verdicts = verdicts.into_inner().unwrap();
    let wall = started.elapsed();
    let mut failures = Vec::new();
    let mut known_hit = 0;
    let mut decided_hit = 0;
    let mut identical = 0;
    let mut listed_but_identical = Vec::new();
    for v in &verdicts {
        let listed = known.contains_key(&v.key);
        decided.judge(&v.key, Ok(!v.same), listed, &|| v.answer.clone());
        match (v.same, listed, decided.contains(&v.key)) {
            (true, false, _) => identical += 1,
            (true, true, _) => {
                identical += 1;
                listed_but_identical.push(v.key.clone())
            }
            (false, true, _) => known_hit += 1,
            (false, false, true) => decided_hit += 1,
            (false, false, false) => failures.push(format!("  DIFF {}\n      {}", v.key, v.why)),
        }
    }
    let native_ms: f64 = verdicts.iter().map(|v| v.ms).sum();
    let summary = format!(
        "{suite}: {} cases (with the unmutated copy), {} runs of {} · identical {identical}, decided {decided_hit}, known differences {known_hit}, differing {} · {} · staged base {:.1} s, wall {:.1} s with {jobs} at a time ({} threads each), native time summed {:.1} s, load {}",
        todo.len(),
        verdicts.len(),
        binary.display(),
        failures.len(),
        decided.summary(),
        staged.as_secs_f64(),
        wall.as_secs_f64(),
        std::env::var("RAYON_NUM_THREADS")
            .ok()
            .and_then(|t| t.parse().ok())
            .unwrap_or_else(threads_per_gate),
        native_ms / 1000.0,
        fs::read_to_string("/proc/loadavg")
            .unwrap_or_default()
            .split(' ')
            .take(3)
            .collect::<Vec<_>>()
            .join(" "),
    );
    // An entry that hides no difference fails the replay (finding 0014): one identical now, and,
    // when every case was replayed, one whose key names no run of this suite.
    failures.extend(listed_but_identical.iter().map(|k| {
        format!("  KNOWN BUT IDENTICAL NOW {k}\n      listed in known-differences.json: remove the entry")
    }));
    failures.extend(known.keys().filter(|k| decided.contains(k)).map(|k| {
        format!("  KNOWN AND DECIDED {k}\n      an intended change is pinned in decided.json, never known: remove the entry")
    }));
    failures.extend(decided.finish(only.is_none()));
    if only.is_none() {
        failures.extend(
            known
                .keys()
                .filter(|key| !verdicts.iter().any(|v| &v.key == *key))
                .map(|key| {
                    format!(
                        "  KNOWN NAMING NO COMPARISON {key}\n      no run of {suite} is keyed so"
                    )
                }),
        );
    }
    let mut err = std::io::stderr();
    let _ = writeln!(err, "{summary}");
    for f in failures.iter().take(show) {
        let _ = writeln!(err, "{f}");
    }
    if failures.len() > show {
        let _ = writeln!(err, "  … and {} more (GATE_SHOW=n)", failures.len() - show);
    }
    Outcome {
        cases: todo.len(),
        runs: verdicts.len(),
        identical,
        decided: decided_hit,
        known: known_hit,
        failures,
        listed_but_identical,
        summary,
    }
}
