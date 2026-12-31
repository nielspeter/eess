//! The replay of the run cases (schema `eess-run-cases/1`, native/conformance/SCHEMA-runs.md), shared by
//! the crates' `tests/*_runs.rs` through `#[path]`. A case stages a directory (files as data, and
//! the eess repository at the pinned commit where the case says so); each of its runs is one call
//! of the crate's built binary there, compared with what the real eess answered: stdout, stderr and
//! exit code (`exact`, `blanked`), stdout alone (`trimEnd`, by text or by sha256), or stdout read as
//! JSON against a recorded answer whose large parts are kept as hashes (`json`). A difference fails
//! unless `known-differences.json` lists it with its cause; a case that cannot be staged fails. The
//! recorded answers are never edited.
//!
//! Environment: RUNS_BIN (another binary for every run, e.g. a mutant to prove a red), RUNS_STAGE
//! (the staging directory; by default in the runners' scratch folder, `scratch.rs`), RUNS_JOBS
//! (runs at a time, default the cores), RUNS_ONLY (case labels holding this text), RUNS_KEEP=1
//! (keep every staged case), RUNS_SHOW (differences printed, default 8), EESS_ROOT (the clone
//! holding the commit, for cases that stage it), CONFORMANCE_REPORT (write every comparison's key
//! and whether it was identical there, as JSON: what the scoreboard reads).
#![expect(
    dead_code,
    reason = "one module shared by four test crates through #[path]: each uses part of it, and no crate reads every field of Outcome"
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

/// What a replay never inherits: the variables an eess command line reads for its output (the
/// recorder cleared them for the real one too). A run's `env` sets its own.
const OUTPUT_ENV: [&str; 6] = [
    "CI",
    "GITHUB_ACTIONS",
    // Where the runner says its repository lies: a GitHub annotation names its file from there
    // (bug 1091), and stock's answers were recorded with none named.
    "GITHUB_WORKSPACE",
    "FORCE_COLOR",
    "NO_COLOR",
    "TERM",
];

/// The file's `blank` (stderr), `stdoutBlank` (stdout) and `fileBlank` (a file a run writes), applied by the crate's own
/// regular-expression engine (the crates do not share one): `(pattern, flags, replacement, text)`
/// -> the text with the first match of the JavaScript pattern replaced as `String.replace` does
/// (`$1`… are the groups).
pub type Blank = fn(&str, &str, &str, &str) -> String;

/// `String.replace`'s replacement text for one match: `$1`…`$9` are the groups, `$$` is `$`.
pub fn expand(replacement: &str, group: &dyn Fn(usize) -> Option<String>) -> String {
    let mut out = String::new();
    let mut chars = replacement.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, chars.peek().copied()) {
            ('$', Some('$')) => {
                chars.next();
                out.push('$');
            }
            ('$', Some(d)) if d.is_ascii_digit() && d != '0' => {
                chars.next();
                out.push_str(&group(d as usize - '0' as usize).unwrap_or_default());
            }
            _ => out.push(c),
        }
    }
    out
}

/// A blank as recorded: `{ pattern, flags, replacement }`.
struct BlankRule {
    pattern: String,
    flags: String,
    replacement: String,
    apply: Blank,
}
impl BlankRule {
    fn of(v: &Value, apply: Option<Blank>, what: &str) -> Option<BlankRule> {
        let b = v.as_object()?;
        Some(BlankRule {
            pattern: b["pattern"].as_str().unwrap().to_string(),
            flags: b
                .get("flags")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            replacement: b["replacement"].as_str().unwrap().to_string(),
            apply: apply.unwrap_or_else(|| {
                panic!("the file has a {what} and the test gives no engine for it")
            }),
        })
    }
    fn on(&self, text: &str) -> String {
        (self.apply)(&self.pattern, &self.flags, &self.replacement, text)
    }
}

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

// ---------- sha256 (FIPS 180-4), for the answers recorded as hashes ----------
const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];
pub fn sha256_hex(data: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for block in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[4 * i],
                block[4 * i + 1],
                block[4 * i + 2],
                block[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *x = x.wrapping_add(y);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

// ---------- staging ----------
fn text_of(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

pub fn base64_decode(s: &str) -> Vec<u8> {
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

/// The eess repository at the commit (the file's `eess.staged` paths, or every tracked file),
/// extracted once per stage directory and kept (a marker file says it is complete).
fn stage_eess(file: &Value, eess: &Path, stage: &Path) -> Result<PathBuf, String> {
    let commit = file["eess"]["commit"].as_str().ok_or("no eess.commit")?;
    let base = stage.join(format!("eess-{}", &commit[..12]));
    let marker = stage.join(format!("eess-{}.complete", &commit[..12]));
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
    fs::write(&marker, commit).map_err(|e| e.to_string())?;
    Ok(base)
}

/// A copy of `from` at `to` whose files are hard links.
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

/// The case's directory: the eess repository at `eessAt` (when set), then every file and folder.
fn stage_case(
    case: &Value,
    file: &Value,
    root: &Path,
    eess_base: Option<&Path>,
    eess: &Path,
    token: &str,
) -> Result<(), String> {
    let _ = fs::remove_dir_all(root);
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    if let Some(at) = case.get("eessAt").and_then(Value::as_str) {
        let base = eess_base.ok_or("the case stages eess, the file names no commit")?;
        link_tree(base, &root.join(at)).map_err(|e| format!("copy of eess: {e}"))?;
    }
    let root_text = root.display().to_string();
    // `trees: { "<at>": "<name>" }`: the file's shared tree `<name>` (its `files` and `dirs`)
    // staged under `<at>`, before the case's own files.
    let mut all: Vec<(String, &Value)> = Vec::new();
    let mut dirs: Vec<String> = Vec::new();
    if let Some(named) = case.get("trees").and_then(Value::as_object) {
        for (at, name) in named {
            let tree = &file["trees"][name.as_str().unwrap_or_default()];
            let files = tree["files"]
                .as_object()
                .ok_or_else(|| format!("no shared tree {name}"))?;
            all.extend(files.iter().map(|(rel, d)| (format!("{at}/{rel}"), d)));
            if let Some(d) = tree["dirs"].as_array() {
                dirs.extend(
                    d.iter()
                        .filter_map(Value::as_str)
                        .map(|d| format!("{at}/{d}")),
                );
            }
        }
    }
    if let Some(files) = case.get("files").and_then(Value::as_object) {
        all.extend(files.iter().map(|(rel, d)| (rel.clone(), d)));
    }
    if let Some(d) = case.get("dirs").and_then(Value::as_array) {
        dirs.extend(d.iter().filter_map(Value::as_str).map(String::from));
    }
    {
        for (rel, data) in all {
            let rel = rel.as_str();
            // `{ template, fill }`: the file's shared template with each placeholder filled
            if let Some(key) = data.get("template").and_then(Value::as_str) {
                let mut text = file["templates"][key]
                    .as_str()
                    .ok_or_else(|| format!("{rel}: no template {key}"))?
                    .to_string();
                if let Some(fill) = data.get("fill").and_then(Value::as_object) {
                    // A filled path into the clone may name it `<EESS>` (finding 6131).
                    let eess_text = eess.display().to_string();
                    for (k, v) in fill {
                        let v = v.as_str().unwrap_or_default().replace("<EESS>", &eess_text);
                        text = text.replace(k.as_str(), &v);
                    }
                }
                let at = root.join(rel);
                if let Some(parent) = at.parent() {
                    fs::create_dir_all(parent).map_err(|e| format!("{rel}: {e}"))?;
                }
                // A path under `eessAt` is a hard link into the shared extraction: unlinked first,
                // so the case's text never writes through to the other cases.
                let _ = fs::remove_file(&at);
                fs::write(&at, text).map_err(|e| format!("{rel}: {e}"))?;
                continue;
            }
            let bytes = match (
                data.get("text").and_then(Value::as_str),
                data.get("base64").and_then(Value::as_str),
            ) {
                (Some(t), _) if data["rooted"] == true => t.replace(token, &root_text).into_bytes(),
                (Some(t), _) => t.as_bytes().to_vec(),
                (None, Some(b)) => base64_decode(b),
                (None, None) => return Err(format!("{rel}: no text and no base64")),
            };
            let at = root.join(rel);
            if let Some(parent) = at.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("{rel}: {e}"))?;
            }
            // As above: never write through a hard link into the shared extraction.
            let _ = fs::remove_file(&at);
            fs::write(&at, bytes).map_err(|e| format!("{rel}: {e}"))?;
        }
    }
    for d in &dirs {
        fs::create_dir_all(root.join(d)).map_err(|e| format!("{d}: {e}"))?;
    }
    // `{ rel: target }`: `<EESS>` is the clone (its node_modules: what the projects resolve
    // their imports through, as in the recording), `<ROOT>` the case's directory.
    if let Some(links) = case.get("links").and_then(Value::as_object) {
        for (rel, target) in links {
            let target = target
                .as_str()
                .unwrap_or_default()
                .replace("<EESS>", &eess.display().to_string())
                .replace(token, &root_text);
            let at = root.join(rel);
            if let Some(parent) = at.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("{rel}: {e}"))?;
            }
            let _ = fs::remove_file(&at);
            std::os::unix::fs::symlink(&target, &at).map_err(|e| format!("{rel}: {e}"))?;
        }
    }
    Ok(())
}

// ---------- comparing ----------
fn first_difference(want: &str, got: &str) -> String {
    let (w, g): (Vec<&str>, Vec<&str>) = (want.split('\n').collect(), got.split('\n').collect());
    for i in 0..w.len().max(g.len()) {
        if w.get(i) != g.get(i) {
            let cut = |s: Option<&&str>| {
                s.map(|s| s.chars().take(300).collect::<String>())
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

fn json_text(v: &Value) -> String {
    serde_json::to_string(v).expect("a JSON value serialises")
}

/// `v` with every object's keys sorted (the text a comparison that ignores key order hashes).
fn sorted_keys(v: &Value) -> Value {
    match v {
        Value::Object(o) => {
            let mut keys: Vec<&String> = o.keys().collect();
            keys.sort();
            Value::Object(
                keys.into_iter()
                    .map(|k| (k.clone(), sorted_keys(&o[k])))
                    .collect(),
            )
        }
        Value::Array(a) => Value::Array(a.iter().map(sorted_keys).collect()),
        other => other.clone(),
    }
}

/// The first place where `got` is not the recorded `want` (whose large parts are hashes). With
/// `ordered`, an object's keys must come in the recorded order (JSON.stringify's comparison);
/// without, only the same keys (isDeepStrictEqual's).
/// `got` with each part the recorded `want` keeps as a hash (`{"$sha256", "bytes"}`, `sorted`)
/// hashed the same way: native's answer in the recorded answer's form, as a decided answer pins it.
fn hashed_like(got: &Value, want: &Value) -> Value {
    if want.get("$sha256").is_some()
        && want
            .as_object()
            .is_some_and(|o| o.len() <= 3 && o.contains_key("bytes"))
    {
        let text = if want["sorted"] == true {
            json_text(&sorted_keys(got))
        } else {
            json_text(got)
        };
        let mut hashed =
            serde_json::json!({ "$sha256": sha256_hex(text.as_bytes()), "bytes": text.len() });
        if want["sorted"] == true {
            hashed["sorted"] = Value::Bool(true);
        }
        return hashed;
    }
    match (got, want) {
        (Value::Object(g), Value::Object(w)) => Value::Object(
            g.iter()
                .map(|(k, gv)| {
                    (
                        k.clone(),
                        w.get(k)
                            .map_or_else(|| gv.clone(), |wv| hashed_like(gv, wv)),
                    )
                })
                .collect(),
        ),
        (Value::Array(g), Value::Array(w)) if g.len() == w.len() => Value::Array(
            g.iter()
                .zip(w)
                .map(|(gv, wv)| hashed_like(gv, wv))
                .collect(),
        ),
        _ => got.clone(),
    }
}

fn json_difference(got: &Value, want: &Value, at: &str, ordered: bool) -> Option<String> {
    if let Some(hash) = want.get("$sha256").and_then(Value::as_str)
        && want
            .as_object()
            .is_some_and(|o| o.len() <= 3 && o.contains_key("bytes"))
    {
        let text = if want["sorted"] == true {
            json_text(&sorted_keys(got))
        } else {
            json_text(got)
        };
        return (sha256_hex(text.as_bytes()) != hash).then(|| {
            format!(
                "{at}: js {} bytes (hashed), rs {} bytes: {}",
                want["bytes"],
                text.len(),
                text.chars().take(200).collect::<String>()
            )
        });
    }
    match (got, want) {
        (Value::Object(g), Value::Object(w)) => {
            let (mut gk, mut wk): (Vec<&String>, Vec<&String>) =
                (g.keys().collect(), w.keys().collect());
            if !ordered {
                gk.sort();
                wk.sort();
            }
            if gk != wk {
                return Some(format!("{at}: keys js {wk:?}, rs {gk:?}"));
            }
            w.iter()
                .find_map(|(k, wv)| json_difference(&g[k], wv, &format!("{at}.{k}"), ordered))
        }
        (Value::Array(g), Value::Array(w)) if g.len() == w.len() => g
            .iter()
            .zip(w)
            .enumerate()
            .find_map(|(i, (gv, wv))| json_difference(gv, wv, &format!("{at}[{i}]"), ordered)),
        _ => {
            let (gt, wt) = (json_text(got), json_text(want));
            (gt != wt).then(|| {
                format!(
                    "{at}: js {}, rs {}",
                    wt.chars().take(300).collect::<String>(),
                    gt.chars().take(300).collect::<String>()
                )
            })
        }
    }
}

/// A run's verdict.
struct Verdict {
    key: String,
    same: bool,
    why: String,
    /// Native's answer in the fields the comparison read (a decided answer pins it, finding 6127).
    answer: Value,
    ms: f64,
}

/// One comparison of a run: the key's suffix, whether it is identical, why not, and native's answer
/// as compared.
type Part = (String, bool, String, Value);

fn run_one(
    run: &Value,
    case_root: &Path,
    binary: &Path,
    token: &str,
    (blank, stdout_blank, file_blank): (Option<&BlankRule>, Option<&BlankRule>, Option<&BlankRule>),
    extra_env: &[(String, String)],
    eess: &Path,
) -> (Vec<Part>, f64) {
    let root_text = case_root.display().to_string();
    // A file of the eess clone is named as `EESS_TOKEN` on both sides of a text comparison, so an
    // answer naming one holds wherever the clone is (finding 6131); hashed and JSON answers stay as
    // recorded.
    let eess_text = eess.display().to_string();
    let tokenized = |s: &str| s.replace(&eess_text, decided::EESS_TOKEN);
    let args: Vec<String> = run["args"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(|s| s.replace(token, &root_text))
                .collect()
        })
        .unwrap_or_default();
    let mut command = Command::new(binary);
    command
        .args(&args)
        .current_dir(case_root.join(text_of(run, "cwd")))
        .stdin(Stdio::null());
    for k in OUTPUT_ENV {
        command.env_remove(k);
    }
    for (k, v) in extra_env {
        command.env(k, v);
    }
    if let Some(env) = run.get("env").and_then(Value::as_object) {
        for (k, v) in env {
            command.env(k, v.as_str().unwrap_or_default());
        }
    }
    let started = Instant::now();
    let got = match command.output() {
        Ok(o) => o,
        Err(e) => {
            return (
                vec![(
                    String::new(),
                    false,
                    format!("cannot run {}: {e}", binary.display()),
                    serde_json::json!({ "cannotRun": e.to_string() }),
                )],
                0.0,
            );
        }
    };
    let ms = started.elapsed().as_secs_f64() * 1000.0;
    let mut stdout = String::from_utf8_lossy(&got.stdout).replace(&root_text, token);
    let mut stderr = String::from_utf8_lossy(&got.stderr).replace(&root_text, token);
    let exit = got.status.code().map(i64::from);
    let mut why = Vec::new();
    let mut answer = serde_json::Map::new();
    let compare = text_of(run, "compare");
    if compare == "rules" {
        return (rules_verdicts(run, &stdout, exit, &stderr), ms);
    }
    let want_exit = if compare == "json" || compare == "value" {
        Some(0)
    } else {
        run["exit"].as_i64()
    };
    answer.insert("exit".into(), exit.into());
    if exit != want_exit {
        why.push(format!(
            "exit code: js {}, rs {}{}",
            want_exit.map(|c| c.to_string()).unwrap_or("none".into()),
            exit.map(|c| c.to_string())
                .unwrap_or_else(|| "a signal".into()),
            if stderr.is_empty() {
                String::new()
            } else {
                format!(" (stderr {})", stderr.chars().take(300).collect::<String>())
            }
        ));
    }
    match compare.as_str() {
        "exact" | "blanked" => {
            if compare == "blanked"
                && let Some(b) = blank
            {
                stderr = b.on(&stderr);
            }
            if compare == "blanked"
                && let Some(b) = stdout_blank
            {
                stdout = b.on(&stdout);
            }
            let (stdout, stderr) = (tokenized(&stdout), tokenized(&stderr));
            let (want_out, want_err) = (
                tokenized(&text_of(run, "stdout")),
                tokenized(&text_of(run, "stderr")),
            );
            answer.insert("stdout".into(), stdout.clone().into());
            answer.insert("stderr".into(), stderr.clone().into());
            if stdout != want_out {
                why.push(format!("stdout {}", first_difference(&want_out, &stdout)));
            }
            if stderr != want_err {
                why.push(format!("stderr {}", first_difference(&want_err, &stderr)));
            }
        }
        "trimEnd" => {
            let got = stdout.trim_end();
            if let Some(hash) = run.get("stdoutSha256").and_then(Value::as_str) {
                answer.insert("stdoutSha256".into(), sha256_hex(got.as_bytes()).into());
                answer.insert("stdoutBytes".into(), got.len().into());
                if sha256_hex(got.as_bytes()) != hash {
                    why.push(format!(
                        "stdout: js {} bytes (hashed), rs {} bytes",
                        run["stdoutBytes"],
                        got.len()
                    ));
                }
            } else {
                let got = tokenized(got);
                let want = tokenized(&text_of(run, "stdout"));
                if got != want {
                    why.push(format!("stdout {}", first_difference(&want, &got)));
                }
                answer.insert("stdout".into(), got.into());
            }
        }
        "json" | "value" => match serde_json::from_str::<Value>(&stdout) {
            Err(e) => {
                answer.insert("stdout".into(), stdout.clone().into());
                why.push(format!(
                    "stdout is not JSON ({e}): {}",
                    stdout.chars().take(300).collect::<String>()
                ))
            }
            Ok(mut got) => {
                without_looked(&mut got);
                answer.insert("answer".into(), hashed_like(&got, &run["answer"]));
                let want = &run["answer"];
                let ordered = compare == "json";
                let diff = match (&got, want) {
                    (Value::Array(g), Value::Array(w)) if g.len() == w.len() => {
                        let differing: Vec<String> = w
                            .iter()
                            .zip(g)
                            .enumerate()
                            .filter_map(|(i, (w, g))| {
                                let name = w
                                    .get("id")
                                    .or_else(|| w.get("relPath"))
                                    .and_then(Value::as_str)
                                    .map(|s| format!("[{i}] {s}"))
                                    .unwrap_or_else(|| format!("[{i}]"));
                                json_difference(g, w, &name, ordered)
                            })
                            .collect();
                        (!differing.is_empty()).then(|| {
                            format!(
                                "{} of {} answers differ; the first: {}",
                                differing.len(),
                                w.len(),
                                differing[0]
                            )
                        })
                    }
                    (Value::Array(g), Value::Array(w)) => {
                        Some(format!("{} answers recorded, {} given", w.len(), g.len()))
                    }
                    _ => json_difference(&got, want, "answer", ordered),
                };
                if let Some(d) = diff {
                    why.push(d);
                }
            }
        },
        other => why.push(format!("unknown compare {other:?}")),
    }
    // A file the run writes (`baseline --output`): its text, the file blank applied, or null when
    // the real command wrote none.
    if let Some(written) = run.get("file") {
        let rel = text_of(written, "path");
        let got = fs::read_to_string(case_root.join(&rel))
            .ok()
            .map(|t| t.replace(&root_text, token))
            .map(|t| file_blank.map_or(t.clone(), |b| b.on(&t)))
            .map(|t| tokenized(&t));
        let want = written["text"].as_str().map(tokenized);
        answer.insert(
            "file".into(),
            serde_json::json!({ "path": rel, "text": got }),
        );
        if got != want {
            why.push(format!(
                "file {rel} {}",
                first_difference(
                    want.as_deref().unwrap_or("(not written)"),
                    got.as_deref().unwrap_or("(not written)")
                )
            ));
        }
    }
    (
        vec![(
            String::new(),
            why.is_empty(),
            why.join("\n      "),
            Value::Object(answer),
        )],
        ms,
    )
}

/// The 14 fields of a finding (`--format json`), the harness's `whole`.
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

/// A number as JSON.stringify writes it: an integral float without its fraction.
fn js_numbers(v: &Value) -> Value {
    match v {
        Value::Number(n) if !n.is_i64() && !n.is_u64() => match n.as_f64() {
            Some(f) if f.fract() == 0.0 && f.abs() < 1e15 => Value::from(f as i64),
            _ => v.clone(),
        },
        Value::Array(a) => Value::Array(a.iter().map(js_numbers).collect()),
        Value::Object(o) => {
            Value::Object(o.iter().map(|(k, x)| (k.clone(), js_numbers(x))).collect())
        }
        other => other.clone(),
    }
}

/// `JSON.stringify(fields.map((k) => v[k] ?? null))`.
fn whole(v: &Value) -> String {
    json_text(&Value::Array(
        FIELDS
            .iter()
            .map(|k| match v.get(*k) {
                None | Some(Value::Null) => Value::Null,
                Some(x) => js_numbers(x),
            })
            .collect(),
    ))
}

/// JavaScript's `sort()` on strings: by UTF-16 code units.
fn js_sort(list: &mut [String]) {
    list.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
}

/// Compare `check`'s report (`{ judged, skipped, findings }`) with the recorded per-rule summary:
/// one verdict per rule id (` · <id>`), as the harness compares a rule's findings (a multiset of
/// their 14 fields). A rule declined when recorded may be declined again (counted); a rule declined
/// now that was judged then fails. The order of a rule's findings is noted, not compared (the
/// harness reports it beside). A rule id `cases/removed-api.json` lists under `ts-projects` (its
/// rule calls eess-ts API the native release removed, finding 6072) is retired: counted, not
/// compared.
/// Takes out of `answer` what each receipt in it says of how much its rule looked at (plan 1285), as `looked.mjs` takes it out of a
/// report: no oracle of a recorded answer said it, and the tests of each dialect hold what it says.
fn without_looked(answer: &mut Value) {
    match answer {
        Value::Object(members) => {
            if members.contains_key("examined") {
                members.retain(|member, _| member != "looked");
            }
            members.values_mut().for_each(without_looked);
        }
        Value::Array(items) => items.iter_mut().for_each(without_looked),
        _ => {}
    }
}

fn rules_verdicts(run: &Value, stdout: &str, exit: Option<i64>, stderr: &str) -> Vec<Part> {
    let got: Value = match serde_json::from_str(stdout) {
        Ok(v) if exit == Some(0) => v,
        Ok(_) | Err(_) => {
            return vec![(
                String::new(),
                false,
                format!(
                    "exit {exit:?}, stdout not a report: {} {}",
                    stdout.chars().take(200).collect::<String>(),
                    stderr.chars().take(300).collect::<String>()
                ),
                serde_json::json!({ "exit": exit, "stdout": stdout, "stderr": stderr }),
            )];
        }
    };
    let judged: std::collections::HashSet<&str> = got["judged"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let reason_now = |id: &str| -> String {
        got["skipped"]
            .as_array()
            .and_then(|a| a.iter().find(|s| s["id"] == id))
            .map(|s| text_of(s, "reason"))
            .unwrap_or_default()
    };
    let declined_then: std::collections::HashSet<&str> = run["declined"]
        .as_array()
        .map(|a| a.iter().filter_map(|d| d["id"].as_str()).collect())
        .unwrap_or_default();
    let mut by: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    if let Some(findings) = got["findings"].as_array() {
        for f in findings {
            by.entry(f["ruleId"].as_str().unwrap_or_default())
                .or_default()
                .push(whole(f));
        }
    }
    let mut out = Vec::new();
    let (mut declined, mut order, mut retired) = (0, 0, 0);
    let removed = removed_rules();
    let rules = run["rules"].as_object().cloned().unwrap_or_default();
    for (id, want) in &rules {
        if removed.contains(id) {
            retired += 1;
            continue;
        }
        let suffix = format!(" · {id}");
        if !judged.contains(id.as_str()) {
            if declined_then.contains(id.as_str()) {
                declined += 1;
            } else {
                out.push((
                    suffix,
                    false,
                    format!("declined now, judged when recorded: {}", reason_now(id)),
                    serde_json::json!({ "declined": reason_now(id) }),
                ));
            }
            continue;
        }
        let list = by.get(id.as_str()).cloned().unwrap_or_default();
        let in_order = sha256_hex(list.join("\n").as_bytes());
        let mut sorted = list.clone();
        js_sort(&mut sorted);
        let n = sorted.len() as u64;
        let digest = sha256_hex(sorted.join("\n").as_bytes());
        let same =
            want["count"].as_u64() == Some(n) && want["sha256"].as_str() == Some(digest.as_str());
        if same && want["orderSha256"].as_str() != Some(in_order.as_str()) {
            order += 1;
        }
        out.push((
            suffix,
            same,
            if same {
                String::new()
            } else {
                format!(
                    "js {} findings, rs {n}{}",
                    want["count"],
                    if want["count"].as_u64() == Some(n) {
                        " (the same count, other findings)"
                    } else {
                        ""
                    }
                )
            },
            serde_json::json!({ "count": n, "sha256": digest }),
        ));
    }
    for id in &judged {
        if !rules.contains_key(*id) && !removed.contains(*id) {
            let mut list = by.get(*id).cloned().unwrap_or_default();
            js_sort(&mut list);
            out.push((
                format!(" · {id}"),
                false,
                "judged, and not in the recording".into(),
                serde_json::json!({ "count": list.len(), "sha256": sha256_hex(list.join("\n").as_bytes()) }),
            ));
        }
    }
    if declined + order + retired > 0 {
        let _ = writeln!(
            std::io::stderr(),
            "    {}: {declined} rules declined as when recorded, {order} rules whose findings come in another order (not compared), {retired} rules retired (their API removed in the native release, finding 6072)",
            text_of(run, "name")
        );
    }
    out
}

/// The rule ids `cases/removed-api.json` retires (`ts-projects`): rules that call eess-ts API the
/// native release removed (finding 6072). None when the file is absent.
fn removed_rules() -> std::collections::BTreeSet<String> {
    fs::read_to_string(repo_root().join("native/conformance/cases/removed-api.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| {
            v["ts-projects"]
                .as_object()
                .map(|o| o.keys().cloned().collect())
        })
        .unwrap_or_default()
}

/// The stage of a case file whose runs ask git what changed (`--changed`, `--base main`) as a git
/// repository of its own, on a branch `main` whose one commit is empty: the runs get the empty
/// answer they got where they were recorded (in the lab, whose `main` was checked out), whatever
/// repository holds the stage (finding 6131: under eess's `native/`, in a checkout with no local
/// `main`, git refused and the run said so). Only those: what git tracks and ignores around a stage
/// is what the other runs were recorded with (its folder ignored by the repository holding it).
fn own_repository(stage: &Path) {
    if stage.join(".git").exists() {
        return;
    }
    let git = |args: &[&str]| {
        Command::new("git")
            .arg("-C")
            .arg(stage)
            .args(args)
            .output()
            .is_ok_and(|o| o.status.success())
    };
    let made = git(&["init", "-q", "-b", "main"])
        && git(&[
            "-c",
            "user.name=replay",
            "-c",
            "user.email=replay@localhost",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "the stage",
        ]);
    assert!(made, "cannot make {} a git repository", stage.display());
}

/// A project a case reads, as recorded (`pins`): there, at the commit and with the working tree as
/// recorded (`git`), or with the same files (`tree`). Err((adopter and absent, why)).
fn check_pin(pin: &Value, eess: &Path) -> Result<(), (bool, String)> {
    let name = text_of(pin, "name");
    // The clone itself may be named `<EESS>` (finding 6131).
    let path = PathBuf::from(text_of(pin, "path").replace("<EESS>", &eess.display().to_string()));
    if !path.exists() {
        return Err((
            pin["adopter"] == true,
            format!("{name}: {} is absent", path.display()),
        ));
    }
    let fail = |why: String| Err((false, format!("{name} ({}): {why}", path.display())));
    if let Some(g) = pin.get("git") {
        let git = |args: &[&str]| -> Vec<u8> {
            Command::new("git")
                .arg("-C")
                .arg(&path)
                .args(args)
                .output()
                .map(|o| o.stdout)
                .unwrap_or_default()
        };
        let commit = String::from_utf8_lossy(&git(&["rev-parse", "HEAD"]))
            .trim()
            .to_string();
        if commit != text_of(g, "commit") {
            return fail(format!("at {commit}, recorded at {}", text_of(g, "commit")));
        }
        let status = git(&["status", "--porcelain"]);
        let state = if status.is_empty() {
            "clean".to_string()
        } else {
            let mut bytes = status.clone();
            bytes.push(0);
            bytes.extend(git(&["diff", "HEAD", "--binary"]));
            bytes.push(0);
            let others = git(&["ls-files", "--others", "--exclude-standard", "-z"]);
            let mut names: Vec<String> = String::from_utf8_lossy(&others)
                .split('\0')
                .filter(|s| !s.is_empty())
                .map(String::from)
                .collect();
            js_sort(&mut names);
            for f in names {
                bytes.extend(f.as_bytes());
                bytes.push(0);
                bytes.extend(fs::read(path.join(&f)).unwrap_or_default());
                bytes.push(0);
            }
            sha256_hex(&bytes)
        };
        if state != text_of(g, "state") {
            return fail(format!(
                "its working tree is {}, recorded {}",
                if state == "clean" {
                    "clean"
                } else {
                    "dirty (another state)"
                },
                if text_of(g, "state") == "clean" {
                    "clean"
                } else {
                    "dirty"
                }
            ));
        }
    } else if let Some(t) = pin.get("tree").and_then(Value::as_str) {
        let mut bytes = Vec::new();
        tree_bytes(&path, "", &mut bytes);
        if sha256_hex(&bytes) != t {
            return fail("its files are not the recorded ones".into());
        }
    }
    Ok(())
}

/// The files under `dir` as the recorder hashes them: per folder, names sorted, node_modules and
/// .git and links left out, each file `<rel>\0<bytes>\0`.
fn tree_bytes(dir: &Path, rel: &str, out: &mut Vec<u8>) {
    let mut names: Vec<String> = fs::read_dir(dir)
        .map(|r| {
            r.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    js_sort(&mut names);
    for name in names {
        if name == "node_modules" || name == ".git" {
            continue;
        }
        let at = dir.join(&name);
        let r = if rel.is_empty() {
            name.clone()
        } else {
            format!("{rel}/{name}")
        };
        let Ok(meta) = fs::symlink_metadata(&at) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            tree_bytes(&at, &r, out);
        } else if meta.is_file() {
            out.extend(r.as_bytes());
            out.push(0);
            out.extend(fs::read(&at).unwrap_or_default());
            out.push(0);
        }
    }
}

/// What a replay of one case file found.
pub struct Outcome {
    /// The case file stayed in the eess-rust lab (`left-in-lab.json`): nothing to replay, said so.
    pub left_in_lab: bool,
    pub not_replayed: Vec<String>,
    pub cases: usize,
    pub runs: usize,
    pub identical: usize,
    pub decided: usize,
    pub known: usize,
    pub failures: Vec<String>,
    pub listed_but_identical: Vec<String>,
    pub summary: String,
}

/// Replay `native/conformance/cases/<dir>/<name>.json` with `default_binary` (or RUNS_BIN).
pub fn replay(dir: &str, name: &str, default_binary: &str, blank: Option<Blank>) -> Outcome {
    replay_with_env(dir, name, default_binary, blank, &[])
}

/// [`replay`], each run's binary given these variables too (a checker it calls back, finding 4682).
pub fn replay_with_env(
    dir: &str,
    name: &str,
    default_binary: &str,
    blank: Option<Blank>,
    env: &[(String, String)],
) -> Outcome {
    let started = Instant::now();
    let root = repo_root();
    let cases_dir = root.join("native/conformance/cases").join(dir);
    let path = cases_dir.join(format!("{name}.json"));
    if let Some(why) = left_in_lab(&root.join("native/conformance/cases"), dir, name, &path) {
        let note = format!("{dir}/{name}.json: left in the eess-rust lab ({why})");
        let _ = writeln!(std::io::stderr(), "  NOT REPLAYED {note}");
        return Outcome {
            left_in_lab: true,
            not_replayed: vec![note.clone()],
            cases: 0,
            runs: 0,
            identical: 0,
            decided: 0,
            known: 0,
            failures: Vec::new(),
            listed_but_identical: Vec::new(),
            summary: note,
        };
    }
    let file: Value = serde_json::from_str(
        &fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())),
    )
    .expect("the case file is JSON");
    replay_file(&file, &cases_dir, name, default_binary, blank, started, env)
}

/// Why the case file `<dir>/<name>.json` is not here: the case files that moved out of the lab
/// without it (finding 6131) list each one left behind, with why, in `left-in-lab.json` beside the
/// case folders. `None` where the file is here, or is absent and not listed (then reading it fails).
fn left_in_lab(cases: &Path, dir: &str, name: &str, path: &Path) -> Option<String> {
    if path.exists() {
        return None;
    }
    let list: Value =
        serde_json::from_str(&fs::read_to_string(cases.join("left-in-lab.json")).ok()?).ok()?;
    list["files"][format!("{dir}/{name}.json")]
        .as_str()
        .map(String::from)
}

/// Replay the case file at `path` (outside `native/conformance/cases`: an adopter's cases under
/// .harness-data, beside their known-differences.json). An absent file is not replayed, said so.
pub fn replay_path(
    path: &Path,
    default_binary: &str,
    blank: Option<Blank>,
    env: &[(String, String)],
) -> Outcome {
    let started = Instant::now();
    let Ok(text) = fs::read_to_string(path) else {
        let note = format!("{}: the case file is absent", path.display());
        let _ = writeln!(std::io::stderr(), "  NOT REPLAYED {note}");
        return Outcome {
            left_in_lab: false,
            not_replayed: vec![note.clone()],
            cases: 0,
            runs: 0,
            identical: 0,
            decided: 0,
            known: 0,
            failures: Vec::new(),
            listed_but_identical: Vec::new(),
            summary: note,
        };
    };
    let file: Value = serde_json::from_str(&text).expect("the case file is JSON");
    replay_file(
        &file,
        path.parent().unwrap(),
        &path.file_stem().unwrap_or_default().to_string_lossy(),
        default_binary,
        blank,
        started,
        env,
    )
}

/// Replay a case file already read (`cases_dir` holds its known-differences.json; `name`, the case
/// file's name without `.json`, picks its entries from a list two case files share).
pub fn replay_file(
    file: &Value,
    cases_dir: &Path,
    name: &str,
    default_binary: &str,
    blank: Option<Blank>,
    started: Instant,
    env: &[(String, String)],
) -> Outcome {
    let root = repo_root();
    let suite = text_of(file, "suite");
    let stage = env_path("RUNS_STAGE", scratch::scratch(&root).join("slices/replay")).join(&suite);
    let eess = env_path("EESS_ROOT", root.join("native/eess-stock"));
    let eess = fs::canonicalize(&eess).unwrap_or(eess);
    let binary = env_path("RUNS_BIN", PathBuf::from(default_binary));
    let jobs: usize = std::env::var("RUNS_JOBS")
        .ok()
        .and_then(|j| j.parse().ok())
        .unwrap_or_else(cores);
    let only = std::env::var("RUNS_ONLY").ok();
    let keep = std::env::var_os("RUNS_KEEP").is_some();
    let show: usize = std::env::var("RUNS_SHOW")
        .ok()
        .and_then(|j| j.parse().ok())
        .unwrap_or(8);
    let token = file["rootToken"].as_str().unwrap_or("<ROOT>").to_string();
    let blank_rule = BlankRule::of(&file["blank"], blank, "blank");
    let stdout_blank = BlankRule::of(&file["stdoutBlank"], blank, "stdoutBlank");
    let file_blank = BlankRule::of(&file["fileBlank"], blank, "fileBlank");
    // The list's entries for this file: `suites.<suite>`, or, in a list two case files of one suite
    // share, `files.<name>` (finding 0014), each `files` key naming a case file beside it.
    let list: Value = fs::read_to_string(cases_dir.join("known-differences.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .unwrap_or(Value::Null);
    let by_file = list.get("files").and_then(Value::as_object);
    // The decided answers beside it (finding 6127), under the same section.
    let section: [&str; 2] = if by_file.is_some() {
        ["files", name]
    } else {
        ["suites", suite.as_str()]
    };
    let mut decided = decided::Decided::load(cases_dir, &section);
    let known: BTreeMap<String, String> = by_file
        .map_or(&list["suites"][&suite], |files| {
            files.get(name).unwrap_or(&Value::Null)
        })
        .as_object()
        .cloned()
        .map(|m| {
            m.into_iter()
                .map(|(k, v)| (k, v.as_str().unwrap_or_default().to_string()))
                .collect()
        })
        .unwrap_or_default();
    let no_file: Vec<String> = by_file
        .into_iter()
        .flat_map(|files| files.keys())
        .filter(|f| !cases_dir.join(format!("{f}.json")).is_file())
        .map(|f| format!("  KNOWN FOR NO CASE FILE files.{f}\n      no {f}.json beside the list"))
        .collect();
    fs::create_dir_all(&stage).expect("the stage directory");
    // A staged project's files take their module format from the nearest `package.json` (nodenext):
    // the cases were recorded with none above the stage, so the stage gets one that sets nothing,
    // whatever repository holds it (finding 6131: eess's own says `"type": "module"`).
    let scope = stage.join("package.json");
    if !scope.exists() {
        fs::write(&scope, "{}\n").expect("the stage's package.json");
    }
    let asks_git = file["cases"].as_array().is_some_and(|cases| {
        cases.iter().any(|case| {
            case["runs"].as_array().is_some_and(|runs| {
                runs.iter().any(|run| {
                    run["args"]
                        .as_array()
                        .is_some_and(|args| args.iter().any(|a| a == "--changed" || a == "--base"))
                })
            })
        })
    });
    if asks_git {
        own_repository(&stage);
    }
    let needs_eess = file["cases"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c.get("eessAt").is_some());
    let eess_base = needs_eess.then(|| {
        stage_eess(file, &eess, stage.parent().unwrap()).unwrap_or_else(|e| panic!("{suite}: {e}"))
    });
    let staged = started.elapsed();

    let cases: Vec<(usize, &Value)> = file["cases"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .filter(|(_, c)| {
            only.as_ref()
                .is_none_or(|o| text_of(c, "label").contains(o.as_str()))
        })
        .collect();
    let next = AtomicUsize::new(0);
    let verdicts: Mutex<Vec<Verdict>> = Mutex::new(Vec::new());
    let not_replayed: Mutex<Vec<String>> = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..jobs.max(1) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some((index, case)) = cases.get(i) else {
                        break;
                    };
                    let label = text_of(case, "label");
                    let case_root = stage.join(index.to_string());
                    let runs = case["runs"].as_array().cloned().unwrap_or_default();
                    let key = |run: &Value| {
                        let name = run
                            .get("name")
                            .and_then(Value::as_str)
                            .map(String::from)
                            .unwrap_or_else(|| {
                                run["args"]
                                    .as_array()
                                    .map(|a| {
                                        a.iter()
                                            .filter_map(Value::as_str)
                                            .collect::<Vec<_>>()
                                            .join(" ")
                                    })
                                    .unwrap_or_default()
                            });
                        format!("{label} · {name}")
                    };
                    let mut mine = Vec::new();
                    // the projects the case reads, as recorded; an adopter's project that is absent
                    // is not replayed (counted, by name), anything else not as recorded fails
                    let pins = case["pins"].as_array().cloned().unwrap_or_default();
                    let pinned: Vec<(bool, String)> = pins
                        .iter()
                        .filter_map(|p| check_pin(p, &eess).err())
                        .collect();
                    if !pinned.is_empty() {
                        if pinned.iter().all(|(adopter_absent, _)| *adopter_absent) {
                            not_replayed.lock().unwrap().push(format!(
                                "{label}: adopter project absent ({})",
                                pinned
                                    .iter()
                                    .map(|p| p.1.as_str())
                                    .collect::<Vec<_>>()
                                    .join("; ")
                            ));
                        } else {
                            mine.push(Verdict {
                                key: format!("{label} · (all)"),
                                same: false,
                                why: format!(
                                    "a project is not as recorded: {}",
                                    pinned
                                        .iter()
                                        .map(|p| p.1.as_str())
                                        .collect::<Vec<_>>()
                                        .join("; ")
                                ),
                                answer: Value::Null,
                                ms: 0.0,
                            });
                        }
                        verdicts.lock().unwrap().extend(mine);
                        continue;
                    }
                    if let Err(e) =
                        stage_case(case, file, &case_root, eess_base.as_deref(), &eess, &token)
                    {
                        mine.push(Verdict {
                            key: format!("{label} · (all)"),
                            same: false,
                            why: format!("cannot stage: {e}"),
                            answer: Value::Null,
                            ms: 0.0,
                        });
                    } else {
                        for run in &runs {
                            let (parts, ms) = run_one(
                                run,
                                &case_root,
                                &binary,
                                &token,
                                (
                                    blank_rule.as_ref(),
                                    stdout_blank.as_ref(),
                                    file_blank.as_ref(),
                                ),
                                env,
                                &eess,
                            );
                            let share = ms / parts.len().max(1) as f64;
                            for (suffix, same, why, answer) in parts {
                                mine.push(Verdict {
                                    key: format!("{}{suffix}", key(run)),
                                    same,
                                    why,
                                    answer,
                                    ms: share,
                                });
                            }
                        }
                    }
                    let all_same = mine.iter().all(|v| v.same);
                    if all_same && !keep {
                        let _ = fs::remove_dir_all(&case_root);
                    } else if !all_same {
                        for v in mine.iter_mut().filter(|v| !v.same) {
                            v.why
                                .push_str(&format!("\n      kept: {}", case_root.display()));
                        }
                    }
                    verdicts.lock().unwrap().extend(mine);
                }
            });
        }
    });
    let verdicts = verdicts.into_inner().unwrap();
    let not_replayed = not_replayed.into_inner().unwrap();
    let wall = started.elapsed();
    let records = decided::records_near(cases_dir);
    let unrecorded: Vec<String> = known
        .iter()
        .filter_map(|(key, cause)| {
            record_problem(records.as_ref(), cause)
                .map(|why| format!("  KNOWN WITHOUT A LIVE RECORD {key}\n      {why}"))
        })
        .collect();
    // An entry no comparison of this file is keyed by hides nothing now, and whatever its key
    // comes to name next (finding 0014); judged only when every case was replayed.
    let complete = only.is_none() && not_replayed.is_empty();
    let unnamed: Vec<String> = known
        .keys()
        .filter(|key| complete && !verdicts.iter().any(|v| &v.key == *key))
        .map(|key| format!("  KNOWN NAMING NO COMPARISON {key}\n      no comparison of this case file is keyed so"))
        .collect();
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
    let both: Vec<String> = known
        .keys()
        .filter(|k| decided.contains(k))
        .map(|k| format!("  KNOWN AND DECIDED {k}\n      an intended change is pinned in decided.json, never known: remove the entry"))
        .collect();
    let native_ms: f64 = verdicts.iter().map(|v| v.ms).sum();
    let summary = format!(
        "{suite}: {} cases ({} not replayed: adopter project absent), {} comparisons by {} · identical {identical}, decided {decided_hit}, known differences {known_hit}, differing {}, known without a live record {} · {} · staged {:.1} s, wall {:.1} s with {jobs} at a time, native time summed {:.1} s, load {}",
        cases.len(),
        not_replayed.len(),
        verdicts.len(),
        binary.display(),
        failures.len(),
        unrecorded.len(),
        decided.summary(),
        staged.as_secs_f64(),
        wall.as_secs_f64(),
        native_ms / 1000.0,
        fs::read_to_string("/proc/loadavg")
            .unwrap_or_default()
            .split(' ')
            .take(3)
            .collect::<Vec<_>>()
            .join(" "),
    );
    failures.extend(unrecorded);
    failures.extend(unnamed);
    failures.extend(no_file);
    failures.extend(both);
    failures.extend(decided.finish(complete));
    let mut err = std::io::stderr();
    let _ = writeln!(err, "{summary}");
    for f in failures.iter().take(show) {
        let _ = writeln!(err, "{f}");
    }
    if failures.len() > show {
        let _ = writeln!(err, "  … and {} more (RUNS_SHOW=n)", failures.len() - show);
    }
    for k in &listed_but_identical {
        let _ = writeln!(
            err,
            "  listed in known-differences.json but identical now: {k}"
        );
    }
    for n in &not_replayed {
        let _ = writeln!(err, "  NOT REPLAYED {n}");
    }
    if let Some(report) = std::env::var_os("CONFORMANCE_REPORT") {
        let rows: Vec<Value> = verdicts
            .iter()
            .map(|v| serde_json::json!({ "key": v.key, "same": v.same, "known": known.contains_key(&v.key), "decided": decided.contains(&v.key) }))
            .collect();
        let text =
            serde_json::json!({ "suite": suite, "seconds": wall.as_secs_f64(), "rows": rows });
        fs::write(&report, text.to_string()).expect("the report");
    }
    Outcome {
        left_in_lab: false,
        not_replayed,
        cases: cases.len(),
        runs: verdicts.len(),
        identical,
        decided: decided_hit,
        known: known_hit,
        failures,
        listed_but_identical,
        summary,
    }
}

/// Why a known-difference entry's cause holds its difference on no live record, or `None` (finding
/// 5774): its first `finding NNNN` must name a record in `work/findings/` that is open, or one closed
/// as a decision (`wont-fix`, `filed`). A cause citing nothing, a number with no record, or a record
/// closed as `fixed` would hide whatever differs there now from every replay, as finding 1303's
/// entries hid 5755's 4,199 missing findings. `tools/check-findings.mjs` holds the repository's lists
/// to the same rule; this holds the list a replay reads, the adopter's local one included.
pub fn record_problem(records: Option<&decided::Records>, cause: &str) -> Option<String> {
    let lower = cause.to_ascii_lowercase();
    let cited = lower.match_indices("finding ").find_map(|(at, word)| {
        let rest = &lower[at + word.len()..];
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        (digits.len() == 4).then_some(digits)
    });
    let Some(number) = cited else {
        return Some("cites no finding (`finding NNNN`, first in the cause)".to_string());
    };
    let Some(records) = records else {
        return Some(format!(
            "cites finding {number}, and no records are above the case folder (work/findings or lab-records.json)"
        ));
    };
    let state = match records.state(&number) {
        Ok(state) => state,
        Err(_) => return Some(format!("cites finding {number}, which has no record")),
    };
    match state.as_str() {
        "open" | "wont-fix" | "filed" => None,
        "fixed" => Some(format!(
            "cites finding {number}, closed as fixed: open the finding that holds the difference now, or remove the entry if it is gone"
        )),
        other => Some(format!("cites finding {number}, whose state is {other}")),
    }
}

pub fn assert_clean(outcome: &Outcome) {
    if outcome.left_in_lab {
        return;
    }
    assert!(outcome.runs > 0, "no runs replayed: {}", outcome.summary);
    assert!(
        outcome.failures.is_empty() && outcome.listed_but_identical.is_empty(),
        "{}\n{}{}",
        outcome.summary,
        outcome.failures.join("\n"),
        outcome
            .listed_but_identical
            .iter()
            .map(|k| format!("\n  listed in known-differences.json but identical now: {k}"))
            .collect::<String>()
    );
}

#[test]
fn runs_sha256_replayed_on_known_texts() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let long = vec![b'a'; 1000];
    assert_eq!(
        sha256_hex(&long),
        "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3"
    );
}
