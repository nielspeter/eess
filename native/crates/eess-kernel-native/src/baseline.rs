//! Baselines: the findings a project has accepted, so that only new ones fail.
//!
//! Twice in the family, as `applyFilters` is. [`Baseline`] is `packages/core/src/baseline.ts`.
//! [`dialect::Baseline`] is `packages/ts/src/helpers/baseline.ts`, the one `eess-ts check
//! --baseline` and `eess-ts baseline` run: it adds a format version, a recorded root, a subject
//! hash, and three findings of its own about a baseline that no longer matches.
use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::apply_fixes::FsError;
use crate::carried;
use crate::js;
use crate::json_parse::{JsString, JsonError, JsonValue, json_parse};
use crate::paths;
use crate::report::RuleError;
use crate::session::Session;
use crate::violation::{MemberWriter, Thrown, Violation, Writing, subject_of};
use crate::words::Language;

// ---- identity-root.ts ----

const WORKSPACE_MARKERS: [&str; 5] = [
    "pnpm-workspace.yaml",
    "pnpm-workspace.yml",
    "lerna.json",
    "rush.json",
    "nx.json",
];

fn exists(dir: &str, name: &str) -> bool {
    std::path::Path::new(dir).join(name).exists()
}

fn declares_workspaces(manifest: &std::path::Path) -> bool {
    std::fs::read_to_string(manifest)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .is_some_and(|v| v.get("workspaces").is_some())
}

/// What a Python project is known by where no repository holds it: the files its packaging reads.
/// They count as a package's, as `package.json` does, for a baseline `eess baseline` writes
/// ([`dialect::Identity::FileAndCount`], bug 1087); eess-ts's root never reads them.
const PYTHON_PROJECTS: [&str; 3] = ["pyproject.toml", "setup.py", "setup.cfg"];

/// An identity root, and the file or folder it was found by; none where nothing was found in the
/// folder the walk started in or above it, and the root is that folder.
struct Root {
    dir: String,
    by: Option<&'static str>,
}

/// `discoverIdentityRoot(startDir)`: the repository, the workspace, or the nearest package.
pub fn discover_identity_root(start_dir: &str) -> String {
    discover(start_dir, &[]).dir
}

/// [`discover_identity_root`], a folder that holds one of `projects` a package as one that holds a
/// `package.json` is: the nearest of them is the root where no repository or workspace is above.
fn discover(start_dir: &str, projects: &[&'static str]) -> Root {
    let mut nearest_package: Option<Root> = None;
    let mut current = start_dir.to_string();
    loop {
        if exists(&current, ".git") {
            let by = Some(".git");
            return Root { dir: current, by };
        }
        if let Some(marker) = WORKSPACE_MARKERS.iter().find(|m| exists(&current, m)) {
            let by = Some(*marker);
            return Root { dir: current, by };
        }
        let manifest = std::path::Path::new(&current).join("package.json");
        if manifest.exists() {
            let by = Some("package.json");
            if declares_workspaces(&manifest) {
                return Root { dir: current, by };
            }
            if nearest_package.is_none() {
                let dir = current.clone();
                nearest_package = Some(Root { dir, by });
            }
        }
        if nearest_package.is_none()
            && let Some(project) = projects.iter().find(|m| exists(&current, m))
        {
            let (dir, by) = (current.clone(), Some(*project));
            nearest_package = Some(Root { dir, by });
        }
        let parent = paths::dirname(&current).to_string();
        if parent == current {
            break;
        }
        current = parent;
    }
    let dir = start_dir.to_string();
    nearest_package.unwrap_or(Root { dir, by: None })
}

/// Whether a path as a baseline writes it ([`from_root`]) is one of this machine's: from the
/// disk's root or a drive's, or one that climbs out of where it starts (`..`), and so not from
/// the identity root.
fn of_this_machine(portable: &str) -> bool {
    let drive = portable.as_bytes().get(1) == Some(&b':')
        && portable.starts_with(|c: char| c.is_ascii_alphabetic());
    portable.starts_with('/') || drive || portable == ".." || portable.starts_with("../")
}

/// A finding's file from `root`, as a baseline that knows a finding by its file holds it
/// ([`to_portable_path`]): the folders it names read first (`a/../b` is `b`, `./a` is `a`), so that
/// a file is one text however it was spelled, and one that leaves the root is seen to (bug 1087).
fn from_root(file: &str, root: &str) -> String {
    if file.is_empty() {
        return String::new();
    }
    to_portable_path(&paths::normalize(&file.replace('\\', "/")), root)
}

/// `toPortablePath(filePath, root)`
pub fn to_portable_path(file_path: &str, root: &str) -> String {
    let root = root.replace('\\', "/");
    let path = file_path.replace('\\', "/");
    let prefix = if root.ends_with('/') {
        root
    } else {
        format!("{root}/")
    };
    path.strip_prefix(&prefix)
        .map_or(path.clone(), str::to_string)
}

/// `normalizeIdentityText(text, root)`: the root, wherever a text names it, as a token.
pub fn normalize_identity_text(text: &str, root: &str) -> String {
    const TOKEN: &str = "<root>";
    let posix = root.replace('\\', "/");
    if posix.is_empty() {
        return text.to_string();
    }
    let win32 = posix.replace('/', "\\");
    // A text that names neither form of the root, nor the token, is itself (finding 6204: a
    // baseline of 100,000 findings made four new texts of each).
    if !text.contains(&posix) && !text.contains(&win32) && !text.contains(TOKEN) {
        return text.to_string();
    }
    text.replace(&posix, TOKEN)
        .replace(&win32, TOKEN)
        .replace(&format!("{TOKEN}/"), TOKEN)
        .replace(&format!("{TOKEN}\\"), TOKEN)
}

/// `discoverNamedRepository(startDir)`: the first folder upward that is a repository or a
/// workspace, with the name its package.json gives it (`{ root, name }`); none when that folder has
/// no named package.json, or no folder upward is one.
pub fn discover_named_repository(start_dir: &str) -> Option<(String, String)> {
    let mut current = start_dir.to_string();
    loop {
        let manifest = std::path::Path::new(&current).join("package.json");
        let marked = exists(&current, ".git")
            || WORKSPACE_MARKERS.iter().any(|m| exists(&current, m))
            || (manifest.exists() && declares_workspaces(&manifest));
        if marked {
            let name = std::fs::read_to_string(&manifest)
                .ok()
                .and_then(|t| serde_json::from_str::<Value>(&t).ok())
                .and_then(|v| v.get("name")?.as_str().map(str::to_string))
                .filter(|n| !n.is_empty())?;
            return Some((current, name));
        }
        let parent = paths::dirname(&current).to_string();
        if parent == current {
            return None;
        }
        current = parent;
    }
}

/// `portableTokens(subject, { root, name })`: each `::` token of a subject that starts with the
/// repository's folder, said from the repository's name (`<root:name>/…`).
pub fn portable_tokens(subject: &str, root: &str, name: &str) -> String {
    let prefix = if root.ends_with('/') {
        root.to_string()
    } else {
        format!("{root}/")
    };
    subject
        .split("::")
        .map(|token| {
            token
                .strip_prefix(prefix.as_str())
                .map_or_else(|| token.to_string(), |rest| format!("<root:{name}>/{rest}"))
        })
        .collect::<Vec<_>>()
        .join("::")
}

/// `portableSubjectOf(violation, root?)`: the subject a baseline keys on, the identity root (when
/// given) said as a token.
pub fn portable_subject_of(violation: &Violation, root: Option<&str>) -> String {
    portable_subject(violation, root)
}

fn sha16(content: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let digest = Sha256::digest(content.as_bytes());
    // The first eight bytes in lower-case hex, written into one text (finding 6204: a baseline of
    // 100,000 findings made eight texts of each hash).
    let mut out = String::with_capacity(16);
    for b in digest.iter().take(8) {
        out.push(char::from(HEX[usize::from(b >> 4)]));
        out.push(char::from(HEX[usize::from(b & 0x0f)]));
    }
    out
}

fn portable_subject(violation: &Violation, root: Option<&str>) -> String {
    let subject = subject_of(violation);
    root.map_or(subject.clone(), |r| normalize_identity_text(&subject, r))
}

/// `hashViolation(violation, root)`: a finding's identity. No path's machine-specific part and no
/// line number is in it.
pub fn hash_violation(violation: &Violation, root: Option<&str>) -> String {
    let rule = root.map_or(violation.rule.clone(), |r| {
        normalize_identity_text(&violation.rule, r)
    });
    sha16(&format!("{rule}::{}", portable_subject(violation, root)))
}

/// `hashSubject`: the identity without the rule's description.
pub fn hash_subject(violation: &Violation, root: Option<&str>) -> String {
    sha16(&portable_subject(violation, root))
}

/// [`hash_violation`] under a root as JavaScript holds it. One with half of a surrogate pair alone
/// in it (a recorded root, finding 5360) is found in a text as `replaceAll` finds it, by code unit
/// (so inside an emoji too), and the text is hashed as Node's `update` writes it (each surrogate
/// alone as U+FFFD).
pub fn hash_violation_js(violation: &Violation, root: &JsString) -> String {
    match root {
        JsString::Text(root) => hash_violation(violation, Some(root)),
        JsString::Units(root) => {
            let units = |text: &str| normalize_identity_units(text.encode_utf16().collect(), root);
            let mut content = units(&violation.rule);
            content.extend("::".encode_utf16());
            content.extend(units(&subject_of(violation)));
            sha16(&String::from_utf16_lossy(&content))
        }
    }
}

/// [`hash_subject`] under a root as JavaScript holds it ([`hash_violation_js`]).
pub fn hash_subject_js(violation: &Violation, root: &JsString) -> String {
    match root {
        JsString::Text(root) => hash_subject(violation, Some(root)),
        JsString::Units(root) => sha16(&String::from_utf16_lossy(&normalize_identity_units(
            subject_of(violation).encode_utf16().collect(),
            root,
        ))),
    }
}

/// [`hash_violation`] of a finding whose texts carry half of a surrogate pair alone (a caller's
/// finding, [`crate::carried`], finding 5401), under a root as JavaScript holds it or none: by code
/// unit, each lone half hashed as Node's `update` writes it (U+FFFD).
pub fn hash_violation_carried(violation: &Violation, root: Option<&JsString>) -> String {
    let mut content = carried_identity(&violation.rule, root);
    content.extend("::".encode_utf16());
    content.extend(carried_identity(&subject_of(violation), root));
    sha16(&String::from_utf16_lossy(&content))
}

/// [`hash_subject`] of a finding whose texts carry half of a surrogate pair alone
/// ([`hash_violation_carried`]).
pub fn hash_subject_carried(violation: &Violation, root: Option<&JsString>) -> String {
    sha16(&String::from_utf16_lossy(&carried_identity(
        &subject_of(violation),
        root,
    )))
}

/// A carried text's code units, the root said as a token where it names it.
fn carried_identity(text: &str, root: Option<&JsString>) -> Vec<u16> {
    let text = carried::units(text);
    match root {
        None => text,
        Some(JsString::Text(root)) => normalize_identity_units(text, &carried::units(root)),
        Some(JsString::Units(root)) => normalize_identity_units(text, root),
    }
}

/// [`normalize_identity_text`] by UTF-16 code unit, for a root or a text that holds half of a
/// surrogate pair alone.
fn normalize_identity_units(text: Vec<u16>, root: &[u16]) -> Vec<u16> {
    let (slash, backslash) = (u16::from(b'/'), u16::from(b'\\'));
    let posix: Vec<u16> = root
        .iter()
        .map(|&u| if u == backslash { slash } else { u })
        .collect();
    if posix.is_empty() {
        return text;
    }
    let win32: Vec<u16> = posix
        .iter()
        .map(|&u| if u == slash { backslash } else { u })
        .collect();
    let token: Vec<u16> = "<root>".encode_utf16().collect();
    let followed = |by: u16| -> Vec<u16> { token.iter().copied().chain([by]).collect() };
    let text = replace_all_units(&text, &posix, &token);
    let text = replace_all_units(&text, &win32, &token);
    let text = replace_all_units(&text, &followed(slash), &token);
    replace_all_units(&text, &followed(backslash), &token)
}

/// `text.replaceAll(needle, with)` by code unit, for a needle that is not empty.
fn replace_all_units(text: &[u16], needle: &[u16], with: &[u16]) -> Vec<u16> {
    let mut out = Vec::with_capacity(text.len());
    let mut at = 0;
    while at < text.len() {
        if text[at..].starts_with(needle) {
            out.extend_from_slice(with);
            at += needle.len();
        } else {
            out.push(text[at]);
            at += 1;
        }
    }
    out
}

/// `path.resolve(dir, recorded)` of a recorded text as JavaScript holds it. Half of a surrogate pair
/// alone is a code unit like any other to `resolve`, which reads only `/` and `.`: each stands in as
/// a character of Plane 16's private use area (U+10D800 + its offset) for the resolving and is put
/// back after. `None` where `dir` or `recorded` holds such a character itself, which could not be
/// told from a stand-in.
fn resolve_js(dir: &str, recorded: &JsString) -> Option<JsString> {
    let units = match recorded {
        JsString::Text(text) => return Some(JsString::Text(paths::resolve(dir, text))),
        JsString::Units(units) => units,
    };
    let held = carried::text_of_units(units)?;
    if carried::holds_stand_in(dir) {
        return None;
    }
    Some(JsString::from_units(carried::units(&paths::resolve(
        dir, &held,
    ))))
}

#[derive(Clone, Debug, PartialEq)]
struct Accepted {
    value: f64,
    /// As JavaScript holds it: an accepted unit of eess-ts's file may hold half of a surrogate pair
    /// alone (finding 5360).
    unit: Option<JsString>,
}

const MEANING_NEVER_CHANGED: [&str; 5] = [
    "methods",
    "parameters",
    "properties",
    "named-exports",
    "complexity",
];

/// `stored === current`, or no stored unit and a current one whose meaning never changed. A stored
/// unit that holds half of a surrogate pair alone equals no finding's.
fn measurement_comparable(stored: Option<&JsString>, current: Option<&str>) -> bool {
    match stored {
        None => current.is_none_or(|c| MEANING_NEVER_CHANGED.contains(&c)),
        Some(stored) => stored.as_str().is_some() && stored.as_str() == current,
    }
}

/// `new Date().toISOString()`
pub fn iso_now() -> String {
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    iso_at(
        i64::try_from(since.as_secs()).unwrap_or(i64::MAX),
        since.subsec_millis(),
    )
}

/// `new Date(secs * 1000 + millis).toISOString()`, for a time at or after 1970.
fn iso_at(secs: i64, millis: u32) -> String {
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{millis:03}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

/// Why a baseline file was not read.
#[derive(Debug)]
pub enum ReadError {
    /// `readFileSync` of a path that exists failed (a folder, a file it may not read): Node's `fs`
    /// error, which eess lets through (finding 5340).
    Fs(FsError),
    /// `JSON.parse` threw this `SyntaxError` (findings 5292, 5322).
    Syntax(JsString),
    /// What this crate cannot answer as eess would, by its reason (finding 5341).
    Unanswerable(String),
}

impl From<JsonError> for ReadError {
    fn from(error: JsonError) -> Self {
        match error {
            JsonError::Syntax(message) => Self::Syntax(message),
        }
    }
}

impl std::fmt::Display for ReadError {
    /// The message, as Node writes it out (half of a surrogate pair alone as U+FFFD).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Fs(error) => error.fmt(f),
            Self::Syntax(message) => f.write_str(&message.to_string_lossy()),
            Self::Unanswerable(why) => f.write_str(why),
        }
    }
}

/// `fs.existsSync(resolved)`, then `JSON.parse(fs.readFileSync(resolved, 'utf-8'))`, as each
/// `withBaseline` reads its file: `None` where there is no file.
pub fn read_baseline_file(resolved: &str) -> Result<Option<JsonValue>, ReadError> {
    if !std::path::Path::new(resolved).exists() {
        return Ok(None);
    }
    let raw = crate::apply_fixes::read(resolved, std::path::Path::new(resolved))
        .map_err(ReadError::Fs)?;
    Ok(Some(json_parse(&raw)?))
}

/// The baseline file at `resolved` ([`read_baseline_file`]) when it is a baseline; one that is not
/// is said on stderr and is `None`, as no file is (`withBaseline` then reads it as empty).
fn baseline_file(session: &mut Session, resolved: &str) -> Result<Option<JsonValue>, ReadError> {
    let Some(parsed) = read_baseline_file(resolved)? else {
        return Ok(None);
    };
    Ok(entries_or_said(session, &parsed, resolved)
        .is_some()
        .then_some(parsed))
}

/// `parsed.violations` of a baseline file: `None` for a file that is no baseline (not an object, or
/// one with no `violations` array).
fn read_entries(parsed: &JsonValue) -> Option<&[JsonValue]> {
    if !parsed.is_object() {
        return None;
    }
    parsed.get("violations")?.as_array()
}

/// The entries of a baseline file; for a file that is not a baseline, `None`, said on stderr
/// (`withBaseline` then reads it as empty).
fn entries_or_said<'p>(
    session: &mut Session,
    parsed: &'p JsonValue,
    resolved: &str,
) -> Option<&'p [JsonValue]> {
    let entries = read_entries(parsed);
    if entries.is_none() {
        session.write_stderr(&format!(
            "[eess] Invalid baseline file format at {resolved} — treating as empty"
        ));
    }
    entries
}

/// `entry.<key>` of an entry that is an object, when it is a string.
fn entry_text<'e>(entry: &'e JsonValue, key: &str) -> Option<&'e JsString> {
    entry.get(key)?.as_js_string()
}

/// The hashes of a baseline's entries as a `Set<string>` holds them: each once, where it was first
/// given. A hash that holds half of a surrogate pair alone (finding 5341) is one no Rust string
/// holds and no hash eess computes (16 hex digits) equals: it is held by a stand-in, U+FFFD and its
/// code units in hex, distinct from every other hash of the file, so the set's size and what it has
/// are the `Set`'s.
fn hash_set<'a>(hashes: impl Iterator<Item = &'a JsString>) -> Vec<String> {
    let hashes: Vec<&JsString> = hashes.collect();
    let taken: HashSet<&str> = hashes.iter().filter_map(|h| h.as_str()).collect();
    let mut stand_ins: HashMap<&[u16], String> = HashMap::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut set = Vec::new();
    for hash in &hashes {
        let text = match hash {
            JsString::Text(text) => text.clone(),
            JsString::Units(units) => match stand_ins.get(units.as_slice()) {
                Some(stand_in) => stand_in.clone(),
                None => {
                    let mut stand_in: String = std::iter::once('\u{FFFD}'.to_string())
                        .chain(units.iter().map(|u| format!("{u:04x}")))
                        .collect();
                    while taken.contains(stand_in.as_str()) {
                        stand_in.push('\u{FFFD}');
                    }
                    stand_ins.insert(units, stand_in.clone());
                    stand_in
                }
            },
        };
        if seen.insert(text.clone()) {
            set.push(text);
        }
    }
    set
}

/// A baseline entry with its finding's measurement after the other fields: `measured` (bug 0012)
/// and `measuredUnit` (bug 0171), each only when the finding has it.
fn with_measurement(mut entry: Value, v: &Violation) -> Value {
    if let Some(measured) = v.measured {
        entry["measured"] = js::json_number(measured);
    }
    if let Some(unit) = &v.measured_unit {
        entry["measuredUnit"] = json!(unit);
    }
    entry
}

/// A baseline file's `hashVersion`: the number written (`Infinity` for `1e400`), or 1 for a file
/// written before it was recorded. Kept as written, a fraction too, as eess-ts reads it (finding
/// 5042).
fn hash_version_of(parsed: &JsonValue) -> f64 {
    parsed
        .get("hashVersion")
        .and_then(JsonValue::as_f64)
        .unwrap_or(1.0)
}

/// An entry's accepted measurement, `(hash, measured, measuredUnit)`, for an entry whose hash is a
/// string and whose `measured` is a number. An entry whose hash holds half of a surrogate pair is
/// left out: no hash eess computes equals it, so no finding is ever compared with it.
fn accepted_of(entry: &JsonValue) -> Option<(&str, f64, Option<&JsString>)> {
    let hash = entry_text(entry, "hash")?.as_str()?;
    let value = entry.get("measured")?.as_f64()?;
    Some((hash, value, entry_text(entry, "measuredUnit")))
}

/// A number as a host keeps it: JSON's, or `"Infinity"` and `"-Infinity"`, which JSON has not
/// (a `measured` or `hashVersion` of `1e400`, finding 5341), read back with `Number()`.
pub fn host_number(value: f64) -> Value {
    if value.is_finite() {
        js::json_number(value)
    } else {
        json!(js::number(value))
    }
}

/// A number a host handed back in the form [`host_number`] gives.
pub fn number_from_host(value: &Value) -> Option<f64> {
    value.as_f64().or_else(|| match value.as_str()? {
        "Infinity" => Some(f64::INFINITY),
        "-Infinity" => Some(f64::NEG_INFINITY),
        _ => None,
    })
}

/// Accepted measurements given as `(hash, value, unit)`, by hash.
fn accepted_by_hash(accepted: Vec<(String, f64, Option<JsString>)>) -> HashMap<String, Accepted> {
    accepted
        .into_iter()
        .map(|(hash, value, unit)| (hash, Accepted { value, unit }))
        .collect()
}

/// Each accepted measurement a host hands over: `[{"hash", "value", "unit"?}…]`, a unit in the form
/// [`JsString::to_host`] gives.
fn accepted_from_host(given: &Value) -> Result<Vec<(String, f64, Option<JsString>)>, String> {
    let Some(entries) = given.as_array() else {
        return Ok(Vec::new());
    };
    entries
        .iter()
        .map(|e| {
            let hash = e["hash"]
                .as_str()
                .ok_or("an accepted measurement with no hash")?;
            let value =
                number_from_host(&e["value"]).ok_or("an accepted measurement with no value")?;
            let unit = match &e["unit"] {
                Value::Null => None,
                unit => {
                    Some(JsString::from_host(unit).ok_or("an accepted unit that is not a text")?)
                }
            };
            Ok((hash.to_string(), value, unit))
        })
        .collect()
}

/// The known hashes a host hands over: `["<hash>"…]`.
fn known_from_host(given: &Value) -> Result<HashSet<String>, String> {
    given
        .as_array()
        .ok_or("a baseline with no known list")?
        .iter()
        .map(|h| h.as_str().map(str::to_string))
        .collect::<Option<HashSet<String>>>()
        .ok_or_else(|| "a baseline whose known hashes are not all text".to_string())
}

/// `Baseline` of `packages/core/src/baseline.ts`.
pub struct Baseline {
    known: HashSet<String>,
    root: Option<String>,
    accepted: HashMap<String, Accepted>,
}

impl Baseline {
    /// `withBaseline(baselinePath)`. `Err` is what the read threw: Node's `fs` error for a path that
    /// exists and cannot be read (finding 5340), or `JSON.parse`'s for a file that is not JSON
    /// (findings 5292, 5322).
    pub fn load(session: &mut Session, baseline_path: &str) -> Result<Self, ReadError> {
        let resolved = paths::resolve(&session.cwd, baseline_path);
        let root = Some(discover_identity_root(paths::dirname(&resolved)));
        let empty = |root| Self {
            known: HashSet::new(),
            root,
            accepted: HashMap::new(),
        };
        let Some(parsed) = baseline_file(session, &resolved)? else {
            return Ok(empty(root));
        };
        let entries = read_entries(&parsed).unwrap_or_default();
        let known = hash_set(entries.iter().filter_map(|e| entry_text(e, "hash")))
            .into_iter()
            .collect();
        // A `Map`'s `set`: the last entry of a hash is its accepted measurement. A unit that holds
        // half of a surrogate pair equals no finding's unit, and is a unit (not `undefined`): no
        // finding of its hash is comparable with it, which is what no accepted measurement answers.
        let mut last: HashMap<&str, (f64, Option<&JsString>)> = HashMap::new();
        for (hash, value, unit) in entries.iter().filter_map(accepted_of) {
            last.insert(hash, (value, unit));
        }
        let accepted = last
            .into_iter()
            .filter_map(|(hash, (value, unit))| {
                if unit.is_some_and(|u| u.as_str().is_none()) {
                    return None;
                }
                let unit = unit.cloned();
                Some((hash.to_string(), Accepted { value, unit }))
            })
            .collect();
        Ok(Self {
            known,
            root,
            accepted,
        })
    }

    /// A `Baseline` a host already read (`new Baseline(knownHashes, baselineDir, root, accepted)`):
    /// its known hashes, its identity root, and each accepted measurement as `(hash, value, unit)`.
    pub fn of(
        known: HashSet<String>,
        root: Option<String>,
        accepted: Vec<(String, f64, Option<String>)>,
    ) -> Self {
        Self {
            known,
            root,
            accepted: accepted_by_hash(
                accepted
                    .into_iter()
                    .map(|(hash, value, unit)| (hash, value, unit.map(JsString::Text)))
                    .collect(),
            ),
        }
    }

    /// A `Baseline` a host read, as it hands it over:
    /// `{"known": [<hash>…], "root": "<dir>" | null, "accepted": [{"hash", "value", "unit"?}…]}`.
    /// Either given whole or held (`{"$held": <id>}`, [`crate::held`]).
    pub fn from_host(given: &Value) -> Result<Self, String> {
        crate::held::reading(given, Self::from_data)?
    }

    fn from_data(given: &Value) -> Result<Self, String> {
        Ok(Self {
            known: known_from_host(&given["known"])?,
            root: given["root"].as_str().map(str::to_string),
            accepted: accepted_by_hash(accepted_from_host(&given["accepted"])?),
        })
    }

    /// What the baseline holds, as a host keeps it between calls ([`Baseline::from_host`] reads it
    /// back): `{"known": [<hash>…], "root", "accepted": [{"hash", "value", "unit"?}…]}`, each list in
    /// the order of its hashes.
    pub fn to_host(&self) -> Value {
        let mut known: Vec<&String> = self.known.iter().collect();
        known.sort();
        let mut accepted: Vec<(&String, &Accepted)> = self.accepted.iter().collect();
        accepted.sort_by(|a, b| a.0.cmp(b.0));
        json!({
            "known": known,
            "root": self.root,
            "accepted": accepted
                .into_iter()
                .map(|(hash, a)| {
                    let mut entry = json!({ "hash": hash, "value": host_number(a.value) });
                    if let Some(unit) = &a.unit {
                        entry["unit"] = unit.to_host();
                    }
                    entry
                })
                .collect::<Vec<_>>(),
        })
    }

    /// `isKnown`: a measured finding is known only at or under the measurement that was accepted.
    pub fn is_known(&self, violation: &Violation) -> bool {
        self.known_by(&hash_violation(violation, self.root.as_deref()), violation)
    }

    /// Whether the finding of `hash` is known: its measurement at or under the accepted one.
    fn known_by(&self, hash: &str, violation: &Violation) -> bool {
        self.known_measured(hash, violation.measured, violation.measured_unit.as_deref())
    }

    /// [`Baseline::known_by`] of a finding's measurement and its unit.
    fn known_measured(&self, hash: &str, measured: Option<f64>, unit: Option<&str>) -> bool {
        let Some(measured) = measured else {
            return self.known.contains(hash);
        };
        let Some(accepted) = self.accepted.get(hash) else {
            return false;
        };
        measurement_comparable(accepted.unit.as_ref(), unit) && measured <= accepted.value
    }

    /// [`Baseline::is_known_with`] of a finding read where it lies (finding 6184): a receipt's row
    /// holds no member the host holds, and is hashed from its columns as `hashViolation` hashes
    /// its object.
    pub fn is_known_shown(
        &self,
        shown: crate::rows::Shown<'_>,
        writer: Option<&dyn MemberWriter>,
    ) -> Result<bool, Thrown> {
        if let Some(found) = shown.found() {
            return self.is_known_with(found, writer);
        }
        let subject = shown.identity().map_or_else(
            || format!("{}::{}", shown.element(), shown.message()),
            str::to_string,
        );
        let content = match self.root.as_deref() {
            Some(r) => format!(
                "{}::{}",
                normalize_identity_text(shown.rule(), r),
                normalize_identity_text(&subject, r)
            ),
            None => format!("{}::{subject}", shown.rule()),
        };
        Ok(self.known_measured(&sha16(&content), shown.measured(), shown.measured_unit()))
    }

    /// `filterNew`
    pub fn filter_new(&self, violations: Vec<Violation>) -> Vec<Violation> {
        violations
            .into_iter()
            .filter(|v| v.bypass_filters || !self.is_known(v))
            .collect()
    }

    /// [`Baseline::filter_new`], a finding's `element` and `message` the host holds written by
    /// `writer` where `hashViolation` reads them (`${v.element}::${v.message}`, finding 5873), or
    /// what writing one threw, which ends it there.
    pub fn filter_new_with(
        &self,
        violations: Vec<Violation>,
        writer: Option<&dyn MemberWriter>,
    ) -> Result<Vec<Violation>, Thrown> {
        let mut kept = Vec::with_capacity(violations.len());
        for v in violations {
            if v.bypass_filters || !self.is_known_with(&v, writer)? {
                kept.push(v);
            }
        }
        Ok(kept)
    }

    /// [`Baseline::is_known`] of a finding whose `element` or `message` the host may hold.
    fn is_known_with(
        &self,
        violation: &Violation,
        writer: Option<&dyn MemberWriter>,
    ) -> Result<bool, Thrown> {
        let holds = violation.held("element").is_some() || violation.held("message").is_some();
        if violation.identity.is_some() || !holds {
            return Ok(self.is_known(violation));
        }
        let element =
            violation.text_of("element", &violation.element, Writing::Template, writer)?;
        let message =
            violation.text_of("message", &violation.message, Writing::Template, writer)?;
        // `${scrub(v.rule)}::${portableSubjectOf(v, root)}`, the subject as the host wrote it.
        let content = format!("{}::{element}::{message}", violation.rule);
        let content = match self.root.as_deref() {
            Some(r) => format!(
                "{}::{}",
                normalize_identity_text(&violation.rule, r),
                normalize_identity_text(&format!("{element}::{message}"), r)
            ),
            None => content,
        };
        Ok(self.known_by(&sha16(&content), violation))
    }

    pub fn size(&self) -> usize {
        self.known.len()
    }
}

/// `generateBaseline(violations, outputPath)` of the kernel: writes the file, then refuses the
/// configuration findings it left out.
pub fn generate_baseline(
    session: &mut Session,
    violations: &[Violation],
    output_path: &str,
) -> Result<(), RuleError> {
    let resolved = paths::resolve(&session.cwd, output_path);
    let dir = paths::dirname(&resolved).to_string();
    let root = discover_identity_root(&dir);
    let entries: Vec<Value> = violations
        .iter()
        .filter(|v| !v.bypass_filters)
        .map(|v| {
            with_measurement(
                json!({ "rule": v.rule, "file": paths::relative(&session.cwd, &dir, &v.file), "line": v.line, "hash": hash_violation(v, Some(&root)) }),
                v,
            )
        })
        .collect();
    let file = json!({ "generatedAt": iso_now(), "count": entries.len(), "violations": entries });
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(&resolved, format!("{}\n", js::json_pretty(&file)));
    let refused = say_refused(session, violations);
    if refused.is_empty() {
        return Ok(());
    }
    let reason = format!(
        "{} configuration finding(s) not baselined: each reports that a rule's instrument is broken, which no baseline can accept. The baseline was written for the rest",
        refused.len()
    );
    Err(RuleError {
        violations: refused.into_iter().cloned().collect(),
        reason: Some(reason),
        evidence: None,
    })
}

/// The configuration findings among `violations`, which no baseline accepts, each printed to stderr:
/// what a `generateBaseline` left out, once its file is written, the kernel's (bug 0595) and
/// eess-ts's (bug 0638).
pub fn say_refused<'v>(session: &mut Session, violations: &'v [Violation]) -> Vec<&'v Violation> {
    let refused: Vec<&Violation> = violations.iter().filter(|v| v.bypass_filters).collect();
    for v in &refused {
        let at = if v.file.is_empty() {
            "(no file)".to_string()
        } else {
            format!("{}:{}", v.file, v.line)
        };
        let fix = v
            .suggestion
            .as_ref()
            .map_or(String::new(), |s| format!("\n  Fix: {s}"));
        session.write_stderr(&format!(
            "not baselined, {at} [{}]: {}{fix}\n",
            v.rule_id.as_deref().unwrap_or(&v.rule),
            v.message
        ));
    }
    refused
}

/// `packages/ts/src/helpers/baseline.ts` and `baseline-diagnostics.ts`. `tool` is the dialect's
/// name in its own findings (`eess-ts`).
pub mod dialect {
    use super::*;

    pub const HASH_VERSION: i32 = 5;

    /// What a dialect's `withBaseline(baselinePath, { root })` reads: what its `Baseline` holds,
    /// each list in the order eess-ts's `Set` and `Map`s keep it. The three texts that may hold half
    /// of a surrogate pair alone and that eess's answer carries (the root, a recorded rule, an
    /// accepted unit) are held as JavaScript holds them (finding 5360).
    pub struct Read {
        pub known: Vec<String>,
        pub root: JsString,
        pub hash_version: f64,
        pub source_path: Option<String>,
        /// Subject hash -> the rule description it was accepted under.
        pub subjects: Vec<(String, JsString)>,
        /// Hash -> the measurement accepted and its unit.
        pub accepted: Vec<(String, f64, Option<JsString>)>,
        /// What the file says its entries are known by (`"identity"`), where it says so: a file
        /// `eess baseline` wrote says [`FILE_AND_COUNT`]; eess-ts's says nothing.
        pub identity: Option<String>,
        /// How many entries the file holds of each hash.
        pub counts: HashMap<String, usize>,
    }

    /// The `"identity"` of a baseline whose entries are known by their file too, each as many
    /// times as the file holds it (plan 1063): what `eess baseline` writes for rules written in
    /// Python, whose findings name an element by its text (`# type: ignore`), so that a hash of the
    /// rule and the text alone is one for every such comment of a project.
    pub const FILE_AND_COUNT: &str = "file-and-count";

    /// The name `eess baseline` refuses by where its root does not hold a finding's file.
    pub const OUTSIDE: &str = "baseline-root-holds-not-every-file";

    /// What a baseline's entries are known by.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub enum Identity {
        /// The rule and the subject (eess-ts's, `hashViolation`): known once, however many.
        #[default]
        Subject,
        /// The rule, the file from the identity root and the subject, counted ([`FILE_AND_COUNT`]).
        FileAndCount,
    }

    impl Identity {
        /// What a file of this identity says in its `"identity"`.
        fn marker(self) -> Option<&'static str> {
            match self {
                Self::Subject => None,
                Self::FileAndCount => Some(FILE_AND_COUNT),
            }
        }

        /// The identity root of a baseline written in `dir` with none given: eess-ts's
        /// ([`discover_identity_root`]), and for a baseline that knows a finding by its file one
        /// that a Python project's own file marks too (bug 1087).
        pub(super) fn root_above(self, dir: &str) -> Root {
            match self {
                Self::Subject => discover(dir, &[]),
                Self::FileAndCount => discover(dir, &PYTHON_PROJECTS),
            }
        }

        /// The first finding a baseline of this identity cannot hold under `root`, as what refuses
        /// it says: one whose file does not lie under the root, where the file is in the identity.
        /// It would be written as this machine has it, and match nowhere else (bug 1087).
        fn outside(self, violations: &[Violation], root: &Root) -> Option<String> {
            if self == Self::Subject {
                return None;
            }
            let file = violations
                .iter()
                .filter(|v| !v.bypass_filters)
                .map(|v| from_root(&v.file, &root.dir))
                .find(|file| of_this_machine(file))?;
            let dir = &root.dir;
            let taken = match root.by {
                Some(by) => format!(
                    "the root is {dir}, the nearest folder at or above the baseline's that holds a `{by}`"
                ),
                None => format!(
                    "the root is the baseline's own folder, {dir}: neither it nor a folder above it holds a `.git` or a `{}`",
                    PYTHON_PROJECTS.join("`, `")
                ),
            };
            Some(format!(
                "{OUTSIDE}: a baseline knows a finding by its file, written from the baseline's root, and {file} does not lie under it ({taken}). It would be written as this machine has it and match in no other folder, so nothing was written. Write the baseline into the folder that holds every file the rules read, or one above it: `eess baseline <your-rule-files> --output <that folder>/arch-baseline.json`."
            ))
        }

        /// The hashes of a baseline's entries as its delta tells entries apart ([`Delta`]). eess-ts's
        /// knows a finding once, however many entries hold its hash, so each hash is one, as
        /// stock counts it. A baseline that knows a finding as many times as it holds it counts
        /// each entry: the second of a hash is another than the first, so that one more finding of
        /// a text the file already held is a `+1`, and one mended a `−1` (bug 1097).
        pub(super) fn told_apart(self, hashes: Vec<String>) -> Vec<String> {
            let mut seen: HashMap<String, usize> = HashMap::new();
            let mut apart = Vec::with_capacity(hashes.len());
            for hash in hashes {
                let nth = seen.entry(hash.clone()).or_default();
                *nth += 1;
                match (self, *nth) {
                    (_, 1) => apart.push(hash),
                    (Self::Subject, _) => {}
                    (Self::FileAndCount, nth) => apart.push(format!("{hash}#{nth}")),
                }
            }
            apart
        }

        /// The hashes a prior file's entries hold, as [`Identity::told_apart`] tells them apart:
        /// eess-ts's as a `Set` holds them ([`hash_set`]), and each entry's where they are counted.
        fn prior<'a>(self, hashes: impl Iterator<Item = &'a JsString>) -> HashSet<String> {
            match self {
                Self::Subject => hash_set(hashes).into_iter().collect(),
                Self::FileAndCount => {
                    let each = hashes.map(JsString::to_string_lossy).collect();
                    self.told_apart(each).into_iter().collect()
                }
            }
        }

        /// A finding's file as the baseline's entry names it: eess-ts's as it always was
        /// ([`to_portable_path`]), and the one the identity holds where it holds one
        /// ([`from_root`]).
        fn file(self, v: &Violation, root: &str) -> String {
            match self {
                Self::Subject => to_portable_path(&v.file, root),
                Self::FileAndCount => from_root(&v.file, root),
            }
        }

        /// A finding's hash: [`hash_violation`], with its file from `root` where the identity
        /// holds it.
        pub(super) fn hash(self, v: &Violation, root: &str) -> String {
            match self {
                Self::Subject => hash_violation(v, Some(root)),
                Self::FileAndCount => sha16(&format!(
                    "{}::{}::{}",
                    normalize_identity_text(&v.rule, root),
                    from_root(&v.file, root),
                    portable_subject(v, Some(root))
                )),
            }
        }

        /// A finding's subject hash: [`hash_subject`], likewise.
        pub(super) fn subject(self, v: &Violation, root: &str) -> String {
            match self {
                Self::Subject => hash_subject(v, Some(root)),
                Self::FileAndCount => sha16(&format!(
                    "{}::{}",
                    from_root(&v.file, root),
                    portable_subject(v, Some(root))
                )),
            }
        }
    }

    /// A `Map`'s `set` over a list of pairs: a key set again keeps its place and takes the value.
    fn set<'k, V>(map: &mut Vec<(&'k str, V)>, key: &'k str, value: V) {
        match map.iter_mut().find(|(k, _)| *k == key) {
            Some(pair) => pair.1 = value,
            None => map.push((key, value)),
        }
    }

    /// `withBaseline(baselinePath, { root })` of `packages/ts/src/helpers/baseline.ts`: the file
    /// read, `Err` what the read threw (Node's `fs` error, `JSON.parse`'s `SyntaxError`), and a file
    /// that is no baseline said on stderr and read as empty.
    ///
    /// Half of a surrogate pair alone in a string (finding 5341) is held where eess's answer carries
    /// it: the recorded root (resolved by code unit, [`resolve_js`]), the rule recorded for a
    /// subject and an accepted unit (finding 5360). A hash that holds one is held by a stand-in
    /// ([`hash_set`]), a subject or an accepted hash left out (no hash eess computes equals it).
    pub fn read(
        session: &mut Session,
        baseline_path: &str,
        option_root: Option<&str>,
    ) -> Result<Read, ReadError> {
        let resolved = paths::resolve(&session.cwd, baseline_path);
        let dir = paths::dirname(&resolved).to_string();
        let given = option_root.map(|r| paths::resolve(&session.cwd, r));
        let root = match &given {
            Some(root) => root.clone(),
            None => discover_identity_root(&dir),
        };
        let empty = |root: String| Read {
            known: Vec::new(),
            root: JsString::Text(root),
            hash_version: f64::from(HASH_VERSION),
            source_path: None,
            identity: None,
            counts: HashMap::new(),
            subjects: Vec::new(),
            accepted: Vec::new(),
        };
        let Some(parsed) = baseline_file(session, &resolved)? else {
            return Ok(empty(root));
        };
        let entries = read_entries(&parsed).unwrap_or_default();
        // An explicit option wins over the recorded root, which wins over discovery.
        let root = match (given, parsed.get("root").and_then(JsonValue::as_js_string)) {
            (Some(root), _) => JsString::Text(root),
            (None, Some(recorded)) => resolve_js(&dir, recorded).ok_or_else(|| {
                ReadError::Unanswerable(format!(
                    "eess-native cannot resolve the recorded root of the baseline at {resolved}: it holds half of a surrogate pair alone and a character of U+10D800 to U+10DFFF, which stand in for such halves while a path is resolved (finding 5360)"
                ))
            })?,
            (None, None) => JsString::Text(root),
        };
        let (mut subjects, mut accepted) = (Vec::new(), Vec::new());
        for entry in entries {
            if let (Some(subject), Some(rule)) =
                (entry_text(entry, "subject"), entry_text(entry, "rule"))
                && let Some(subject) = subject.as_str()
            {
                set(&mut subjects, subject, rule);
            }
            if let Some((hash, value, unit)) = accepted_of(entry) {
                set(&mut accepted, hash, (value, unit));
            }
        }
        let mut counts: HashMap<String, usize> = HashMap::new();
        for hash in entries
            .iter()
            .filter_map(|e| entry_text(e, "hash")?.as_str())
        {
            *counts.entry(hash.to_string()).or_default() += 1;
        }
        Ok(Read {
            identity: parsed.get("identity").map(|said| {
                said.as_js_string()
                    .map_or_else(|| "(not a text)".to_string(), JsString::to_string_lossy)
            }),
            counts,
            known: hash_set(entries.iter().filter_map(|e| entry_text(e, "hash"))),
            root,
            hash_version: hash_version_of(&parsed),
            source_path: Some(resolved.clone()),
            subjects: subjects
                .into_iter()
                .map(|(subject, rule)| (subject.to_string(), rule.clone()))
                .collect(),
            accepted: accepted
                .into_iter()
                .map(|(hash, (value, unit))| (hash.to_string(), value, unit.cloned()))
                .collect(),
        })
    }

    pub struct Baseline {
        tool: String,
        known: HashSet<String>,
        root: JsString,
        hash_version: f64,
        source_path: Option<String>,
        /// Subject hash -> the rule description it was accepted under, in the file's order.
        subjects: Vec<(String, JsString)>,
        accepted: HashMap<String, Accepted>,
        /// The findings it is handed carry half of a surrogate pair alone ([`Baseline::carrying`]).
        carrying: bool,
        /// The language its rules are written in ([`Baseline::said_in`]): what it says of itself
        /// names that host's command.
        language: Language,
        /// What its reader knows a finding by ([`Baseline::known_by_file`]).
        identity: Identity,
        /// What the file read says its entries are known by, where a file was read and says so.
        written_as: Option<String>,
        /// How many entries the file holds of each hash: what a counted identity accepts.
        counts: HashMap<String, usize>,
    }

    /// A finding a baseline makes about itself, with its message as JavaScript holds it: it may
    /// quote a text of the file that holds half of a surrogate pair alone (finding 5360), which
    /// `finding.message` holds as Node writes it out (each such half as U+FFFD).
    pub struct Said {
        pub finding: Violation,
        pub message: JsString,
    }

    /// A text built as JavaScript concatenates strings, of Rust strings (carried ones, each lone
    /// half as its stand-in, where `carrying`) and JavaScript strings.
    struct Concat {
        units: Vec<u16>,
        carrying: bool,
    }

    impl Concat {
        fn text(mut self, text: &str) -> Self {
            if self.carrying {
                self.units.extend(carried::units(text));
            } else {
                self.units.extend(text.encode_utf16());
            }
            self
        }

        fn js(mut self, text: &JsString) -> Self {
            self.units.extend(text.units());
            self
        }

        fn done(self) -> JsString {
            JsString::from_units(self.units)
        }
    }

    /// The keys of the object each of eess-ts's baseline findings is written as
    /// (`unmatchedBaselineFinding`, `descriptionChangeFinding`, `staleMeasurementFinding`), in
    /// order: `stampSeverity`'s `severity` comes after `bypassFilters` (finding 5411).
    const BASELINE_FINDING: [&str; 8] = [
        "rule",
        "element",
        "file",
        "line",
        "message",
        "because",
        "suggestion",
        "bypassFilters",
    ];

    impl Baseline {
        /// `withBaseline(baselinePath)`
        pub fn load(
            session: &mut Session,
            tool: &str,
            baseline_path: &str,
        ) -> Result<Self, ReadError> {
            Self::load_with_root(session, tool, baseline_path, None)
        }

        /// `withBaseline(baselinePath, { root })`: the option, resolved against the working
        /// directory, is the identity root, over a root the file records and with no walk up the
        /// disk; with none, as `load`. `Err` is what the read threw ([`read`]).
        pub fn load_with_root(
            session: &mut Session,
            tool: &str,
            baseline_path: &str,
            option_root: Option<&str>,
        ) -> Result<Self, ReadError> {
            let held = read(session, baseline_path, option_root)?;
            Ok(Self {
                tool: tool.to_string(),
                known: held.known.into_iter().collect(),
                root: held.root,
                hash_version: held.hash_version,
                source_path: held.source_path,
                subjects: held.subjects,
                accepted: accepted_by_hash(held.accepted),
                carrying: false,
                language: Language::TypeScript,
                identity: Identity::Subject,
                written_as: held.identity,
                counts: held.counts,
            })
        }

        /// A `Baseline` a host already read (`new Baseline(knownHashes, root, hashVersion,
        /// sourcePath, knownSubjects, acceptedMeasurements)`): `subjects` in the map's order, each
        /// accepted measurement as `(hash, value, unit)`.
        pub fn of(
            tool: &str,
            known: HashSet<String>,
            root: JsString,
            hash_version: f64,
            source_path: Option<String>,
            subjects: Vec<(String, JsString)>,
            accepted: Vec<(String, f64, Option<JsString>)>,
        ) -> Self {
            Self {
                tool: tool.to_string(),
                known,
                root,
                hash_version,
                source_path,
                subjects,
                accepted: accepted_by_hash(accepted),
                carrying: false,
                language: Language::TypeScript,
                identity: Identity::Subject,
                written_as: None,
                counts: HashMap::new(),
            }
        }

        /// The baseline asked of findings whose texts carry half of a surrogate pair alone
        /// ([`crate::carried`]; a caller's, finding 5401): each is hashed, compared and quoted by
        /// code unit, as JavaScript holds it.
        #[must_use]
        pub fn carrying(self) -> Self {
            Self {
                carrying: true,
                ..self
            }
        }

        /// The baseline of rules written in `language` (plan 1063): what it says of itself tells
        /// that host's author what to run, `eess baseline` for Python where TypeScript's says
        /// `npx eess-ts baseline`, and names no function of another host's.
        #[must_use]
        pub fn said_in(self, language: Language) -> Self {
            Self { language, ..self }
        }

        /// The baseline read as one whose entries are known by their file too, each as many times
        /// as the file holds it ([`Identity::FileAndCount`], plan 1063): `eess check --baseline`'s.
        /// A file that does not say it was written so is not read ([`Baseline::filter_new_said`]).
        #[must_use]
        pub fn known_by_file(self) -> Self {
            Self {
                identity: Identity::FileAndCount,
                ..self
            }
        }

        /// The command that writes this baseline again, as its host's author types it.
        fn regenerate(&self) -> String {
            let (tool, place) = (&self.tool, self.place());
            match self.language {
                Language::TypeScript => {
                    format!("npx {tool} baseline <your-rule-files> --output {place}")
                }
                Language::Python => format!("{tool} baseline <your-rule-files> --output {place}"),
            }
        }

        fn hash(&self, violation: &Violation) -> String {
            if self.identity == Identity::FileAndCount {
                return self.identity.hash(violation, &self.root.to_string_lossy());
            }
            if self.carrying {
                hash_violation_carried(violation, Some(&self.root))
            } else {
                hash_violation_js(violation, &self.root)
            }
        }

        fn subject_hash(&self, violation: &Violation) -> String {
            if self.identity == Identity::FileAndCount {
                return self
                    .identity
                    .subject(violation, &self.root.to_string_lossy());
            }
            if self.carrying {
                hash_subject_carried(violation, Some(&self.root))
            } else {
                hash_subject_js(violation, &self.root)
            }
        }

        /// [`measurement_comparable`], a carried unit compared by code unit.
        fn comparable(&self, stored: Option<&JsString>, current: Option<&str>) -> bool {
            match (stored, current) {
                (Some(stored), Some(current)) if self.carrying => {
                    stored.units() == carried::units(current)
                }
                _ => measurement_comparable(stored, current),
            }
        }

        fn concat(&self) -> Concat {
            Concat {
                units: Vec::new(),
                carrying: self.carrying,
            }
        }

        /// A dialect's `Baseline` a host read, as it hands it over: `{"known", "root",
        /// "hashVersion", "sourcePath"?, "subjects": [[<subject hash>, <rule>]…], "accepted"}`, the
        /// root, a rule and a unit in the form [`JsString::to_host`] gives.
        /// Either given whole or held (`{"$held": <id>}`, [`crate::held`]).
        pub fn from_host(tool: &str, given: &Value) -> Result<Self, String> {
            crate::held::reading(given, |given| Self::from_data(tool, given))?
        }

        fn from_data(tool: &str, given: &Value) -> Result<Self, String> {
            let subjects = given["subjects"]
                .as_array()
                .map(|pairs| {
                    pairs
                        .iter()
                        .map(|p| Some((p[0].as_str()?.to_string(), JsString::from_host(&p[1])?)))
                        .collect::<Option<Vec<_>>>()
                })
                .unwrap_or(Some(Vec::new()))
                .ok_or("a baseline whose subjects are not pairs of text")?;
            Ok(Self::of(
                tool,
                known_from_host(&given["known"])?,
                JsString::from_host(&given["root"]).ok_or("a baseline with no root")?,
                number_from_host(&given["hashVersion"]).unwrap_or(f64::from(HASH_VERSION)),
                given["sourcePath"].as_str().map(str::to_string),
                subjects,
                accepted_from_host(&given["accepted"])?,
            ))
        }

        pub fn has_entry(&self, violation: &Violation) -> bool {
            self.known.contains(&self.hash(violation))
        }

        /// `isKnown`: an entry, and no measurement that has grown past what was accepted.
        pub fn is_known(&self, violation: &Violation) -> bool {
            let hash = self.hash(violation);
            if !self.known.contains(&hash) {
                return false;
            }
            let (Some(measured), Some(accepted)) = (violation.measured, self.accepted.get(&hash))
            else {
                return true;
            };
            self.comparable(accepted.unit.as_ref(), violation.measured_unit.as_deref())
                && measured <= accepted.value
        }

        fn place(&self) -> &str {
            self.source_path.as_deref().unwrap_or("the baseline file")
        }

        fn finding(&self, message: JsString, because: &str, suggestion: String) -> Said {
            Said {
                finding: Violation {
                    rule: format!("{}: baseline", self.tool),
                    element: "baseline".to_string(),
                    message: message.to_string_lossy(),
                    because: Some(because.to_string()),
                    suggestion: Some(suggestion),
                    bypass_filters: true,
                    keys: Some(BASELINE_FINDING.to_vec()),
                    ..Violation::default()
                },
                message,
            }
        }

        /// `filterNew`: what the baseline does not know, behind what it has to say about itself.
        /// Each message as Node writes it out; [`Baseline::filter_new_said`] has them as JavaScript
        /// holds them.
        pub fn filter_new(&self, violations: Vec<Violation>) -> Vec<Violation> {
            let (said, kept) = self.filter_new_said(violations);
            said.into_iter().map(|s| s.finding).chain(kept).collect()
        }

        /// `filterNew`, as what the baseline has to say about itself, then what it does not know.
        pub fn filter_new_said(&self, violations: Vec<Violation>) -> (Vec<Said>, Vec<Violation>) {
            // A file written for another identity is said and not read: its hashes are of other
            // texts, and none of them is a finding of this run's.
            if let Some(said) = self.other_identity_finding() {
                return (vec![said], violations);
            }
            let (mut matched, mut matchable) = (0usize, 0usize);
            for v in violations.iter().filter(|v| !v.bypass_filters) {
                matchable += 1;
                if self.has_entry(v) {
                    matched += 1;
                }
            }
            let mut said: Vec<Said> = Vec::new();
            said.extend(self.stale_measurement_finding(&violations));
            said.extend(
                self.description_change_finding(&violations)
                    .or_else(|| self.unmatched_finding(matched, matchable)),
            );
            if self.identity == Identity::FileAndCount {
                let (grown, kept) = self.counted(violations);
                said.extend(grown);
                return (said, kept);
            }
            let kept = violations
                .into_iter()
                .filter(|v| v.bypass_filters || !self.is_known(v))
                .collect();
            (said, kept)
        }

        /// What a counted baseline does not know ([`Identity::FileAndCount`]): a finding of no
        /// entry, and every finding of a hash the run finds more of than the file holds, with what
        /// grew said once for each (the file, the count accepted and the count found). Which of
        /// findings that say the same in one file is the new one cannot be told, so they are all
        /// shown, and no other file's.
        fn counted(&self, violations: Vec<Violation>) -> (Vec<Said>, Vec<Violation>) {
            let hashes: Vec<Option<String>> = violations
                .iter()
                .map(|v| (!v.bypass_filters && self.is_known(v)).then(|| self.hash(v)))
                .collect();
            let mut found: HashMap<&str, usize> = HashMap::new();
            for hash in hashes.iter().flatten() {
                *found.entry(hash).or_default() += 1;
            }
            let accepted = |hash: &str| self.counts.get(hash).copied().unwrap_or(0);
            let mut told: HashSet<&str> = HashSet::new();
            let mut said = Vec::new();
            let mut kept = Vec::new();
            for (v, hash) in violations.into_iter().zip(&hashes) {
                let Some(hash) = hash.as_deref() else {
                    kept.push(v);
                    continue;
                };
                let (was, now) = (accepted(hash), found.get(hash).copied().unwrap_or(0));
                if now <= was {
                    continue;
                }
                if told.insert(hash) {
                    said.push(self.grown_finding(&v, was, now));
                }
                kept.push(v);
            }
            (said, kept)
        }

        /// A file's findings of one text that the run finds more of than the baseline holds.
        fn grown_finding(&self, v: &Violation, was: usize, now: usize) -> Said {
            let place = self.place();
            let file = from_root(&v.file, &self.root.to_string_lossy());
            let new = now - was;
            let mut said = self.finding(
                JsString::Text(format!(
                    "Baseline at {place} accepted {was} of \"{}\" in {file}, and this run finds {now}: {new} of them {} new. They say the same, so which cannot be told: all {now} of that file are reported, and no other file's.",
                    v.message,
                    if new == 1 { "is" } else { "are" }
                )),
                "A baseline knows a finding by its rule, its file and its text, as many times as it held it when it was written. One more is a new violation, wherever in the file it is.",
                format!("Mend {new} of them. Only if the new one is to be accepted too, write the baseline again: `{}`.", self.regenerate()),
            );
            said.finding.file.clone_from(&v.file);
            said
        }

        /// The finding of a file that was written for another identity than its reader's: `eess
        /// baseline`'s file read by another command, or another's read by `eess check`.
        fn other_identity_finding(&self) -> Option<Said> {
            self.source_path.as_ref()?;
            let written = self.written_as.as_deref();
            if written == self.identity.marker() {
                return None;
            }
            let place = self.place();
            let entries = self.known.len();
            let tool = &self.tool;
            let what = match (written, self.identity) {
                (None, _) => format!(
                    "Baseline at {place} was not written by `{tool} baseline`: it does not say `\"identity\": \"{FILE_AND_COUNT}\"`, so its entries know a finding by its rule and its text alone, and not by its file."
                ),
                (Some(FILE_AND_COUNT), _) => format!(
                    "Baseline at {place} was written by `eess baseline`, for rules written in Python (`\"identity\": \"{FILE_AND_COUNT}\"`: a finding is known by its file too, as many times as the file holds it), which {tool} does not read."
                ),
                (Some(other), _) => format!(
                    "Baseline at {place} says `\"identity\": \"{other}\"`, which this version of {tool} does not read."
                ),
            };
            Some(self.finding(
                JsString::Text(format!(
                    "{what} None of its {entries} {} is read, and every finding of this run is reported.",
                    if entries == 1 { "entry" } else { "entries" }
                )),
                "A baseline read by another identity than it was written in matches by accident or not at all: it would hold back findings nobody accepted, or report everything with no word of why.",
                format!("Write this command's own: `{}`.", self.regenerate()),
            ))
        }

        fn stale_measurement_finding(&self, violations: &[Violation]) -> Option<Said> {
            let mut stale: Vec<(JsString, Vec<String>)> = Vec::new();
            let unrecorded = JsString::Text("(unrecorded)".to_string());
            for v in violations {
                let Some(measured) = v.measured.filter(|_| !v.bypass_filters) else {
                    continue;
                };
                let Some(accepted) = self.accepted.get(&self.hash(v)) else {
                    continue;
                };
                if self.comparable(accepted.unit.as_ref(), v.measured_unit.as_deref()) {
                    continue;
                }
                let key = self
                    .concat()
                    .js(accepted.unit.as_ref().unwrap_or(&unrecorded))
                    .text(" -> ")
                    .text(v.measured_unit.as_deref().unwrap_or("(none)"))
                    .done();
                let named = format!(
                    "{} (accepted {}, now {})",
                    v.element,
                    js::number(accepted.value),
                    js::number(measured)
                );
                match stale.iter_mut().find(|(k, _)| *k == key) {
                    Some((_, names)) => names.push(named),
                    None => stale.push((key, vec![named])),
                }
            }
            if stale.is_empty() {
                return None;
            }
            let place = self.place();
            let total: usize = stale.iter().map(|(_, names)| names.len()).sum();
            let head = format!(
                "Baseline at {place} accepted {total} metric {} under a measurement this version no longer produces, so {} being reported rather than silently re-accepted. This is not new rot in your code — the metric changed what it counts:",
                if total == 1 { "finding" } else { "findings" },
                if total == 1 { "it is" } else { "they are" }
            );
            let message = stale
                .iter()
                .fold(self.concat().text(&head), |text, (units, names)| {
                    let names: String = names.iter().map(|n| format!("\n    {n}")).collect();
                    text.text("\n  ").js(units).text(":").text(&names)
                })
                .done();
            Some(self.finding(
                message,
                "An accepted ceiling is a number in a unit. Comparing this run against a ceiling recorded in a different unit does not measure a regression — it moves the bar, and the build stays green while the code gets worse.",
                format!("Check that each element above is genuinely acceptable at its NEW number, then regenerate: `{}`. Re-accepting without reading it re-baselines whatever drift the old unit was hiding.", self.regenerate()),
            ))
        }

        /// `descriptionChangeFinding`: an accepted subject now reported under another description.
        fn description_change_finding(&self, violations: &[Violation]) -> Option<Said> {
            if self.subjects.is_empty() {
                return None;
            }
            let mut changed: Vec<(&JsString, &str)> = Vec::new();
            for v in violations {
                if v.bypass_filters || self.is_known(v) || self.has_entry(v) {
                    continue;
                }
                let subject = self.subject_hash(v);
                let Some((_, recorded)) = self.subjects.iter().find(|(s, _)| *s == subject) else {
                    continue;
                };
                match changed.iter_mut().find(|(was, _)| *was == recorded) {
                    Some(pair) => pair.1 = &v.rule,
                    None => changed.push((recorded, &v.rule)),
                }
            }
            if changed.is_empty() {
                return None;
            }
            let place = self.place();
            let one = changed.len() == 1;
            // What changed a description without an edit is a release of eess-ts's; no Python rule met it.
            let how = match self.language {
                Language::TypeScript => {
                    "the rule was edited, or its conditions accumulated (v0.23.0)"
                }
                Language::Python => "the rule was edited",
            };
            let head = format!(
                "Baseline at {place} no longer matches {} {} whose description changed, so already-accepted violations of {} are being reported as new. This is not new rot in your code — {how}:",
                changed.len(),
                if one { "rule" } else { "rules" },
                if one { "it" } else { "them" }
            );
            let message = changed
                .iter()
                .fold(self.concat().text(&head), |text, (was, now)| {
                    text.text("\n  was: ").js(was).text("\n  now: ").text(now)
                })
                .done();
            Some(self.finding(
                message,
                "A violation's identity includes the rule description, so editing a rule re-reports every violation it had already accepted — indistinguishable from a regression unless it is named.",
                format!("Regenerate the baseline: `{}`. Review the diff: the entries that vanish are the ones listed above, and their replacements should be the same violations under the new description.", self.regenerate()),
            ))
        }

        /// `unmatchedBaselineFinding`: a baseline that matched nothing at all.
        fn unmatched_finding(&self, matched: usize, matchable: usize) -> Option<Said> {
            if self.known.is_empty() || matchable == 0 || matched > 0 {
                return None;
            }
            let place = self.place();
            let entries = self.known.len();
            let (tool, version) = (&self.tool, self.hash_version);
            let newer = version > f64::from(HASH_VERSION);
            let cause = if version < f64::from(HASH_VERSION) {
                let version = js::number(version);
                format!(
                    "It was written in identity format v{version} and this version reads v{HASH_VERSION}, which is the likely cause."
                )
            } else if newer {
                let version = js::number(version);
                format!(
                    "It was written in identity format v{version}, which is newer than this version reads (v{HASH_VERSION}) — upgrade {tool} rather than regenerating."
                )
            } else {
                "The identity format is unchanged, so one of its INPUTS moved.\n  This code cannot tell which. In order of likelihood:\n    1. you upgraded, and a shipped rule description or default pattern changed —\n       check the CHANGELOG entry for the version you moved to, which says so when\n       it happens. If this is it, regenerating is correct and expected.\n    2. you upgraded, and a metric changed WHAT IT COUNTS (bug 0171). Those entries\n       normally still match and report themselves — but a rule edited in the same\n       release moves the identity too, and then they land here instead.\n    3. the baseline was generated against a different repository root — see the\n       `root` option on withBaseline()/generateBaseline().\n    4. the rules themselves were edited.".to_string()
            };
            // The third cause names two functions of TypeScript's; Python's is the file's own `root`.
            let cause = match self.language {
                Language::TypeScript => cause,
                Language::Python => cause.replace(
                    "see the\n       `root` option on withBaseline()/generateBaseline().",
                    "the\n       file records it as `root`, from its own folder.",
                ),
            };
            // A baseline that knows a finding by its file has one cause more.
            let last = "4. the rules themselves were edited.";
            let cause = if self.identity == Identity::FileAndCount && cause.ends_with(last) {
                format!(
                    "{cause}\n    5. the files were moved or renamed: this baseline knows a finding by its file."
                )
            } else {
                cause
            };
            Some(self.finding(
                JsString::Text(format!("Baseline at {place} matched 0 of its {entries} {} against {matchable} finding(s) in this run, so every one of them is being reported as new. {cause}", if entries == 1 { "entry" } else { "entries" })),
                "A baseline that matches nothing is indistinguishable from a mass regression, and silently reporting the whole set as new hides which of the two happened (bug 0010).",
                if newer {
                    format!("Upgrade {tool} to a version that reads this format.")
                } else {
                    let implied = match self.language {
                        Language::TypeScript => format!(" (rule files are implied if an {tool} config lists them)"),
                        Language::Python => String::new(),
                    };
                    format!("Regenerate it: `{}`{implied}. Review the diff first — entries that vanish were never matching here.", self.regenerate())
                },
            ))
        }
    }

    /// `BaselineDelta`
    pub struct Delta {
        pub before: Option<usize>,
        pub after: usize,
        pub added: usize,
        pub removed: usize,
        pub prior_hash_version: Option<f64>,
        pub prior_unreadable: bool,
    }

    /// Why `generateBaseline` wrote nothing: the call that failed to make the folder or write the
    /// file, as Node's `fs` throws it (finding 5044).
    #[derive(Debug)]
    pub enum GenerateError {
        Fs(FsError),
        /// A finding's file does not lie under the baseline's root, in a baseline that knows a
        /// finding by its file: the refusal's words, its name first ([`OUTSIDE`], bug 1087).
        Outside(String),
    }

    impl std::fmt::Display for GenerateError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                Self::Fs(error) => error.fmt(f),
                Self::Outside(said) => f.write_str(said),
            }
        }
    }

    /// `generateBaseline(violations, outputPath, { root })`: the identity root is the option,
    /// resolved against the working directory, or else the one discovered above the output file.
    /// The configuration findings it leaves out are its caller's to say: the exported function
    /// prints them ([`super::say_refused`]), and the command lists each with its rule file.
    pub fn generate_baseline(
        session: &Session,
        violations: &[Violation],
        output_path: &str,
        option_root: Option<&str>,
    ) -> Result<Delta, GenerateError> {
        generate_baseline_as(
            session,
            violations,
            output_path,
            option_root,
            Identity::Subject,
        )
    }

    /// [`generate_baseline`] of a baseline whose entries are known by `identity`: the file says
    /// which, where it is not eess-ts's own, whose file is as it always was. One that knows a
    /// finding by its file holds no path of this machine: a finding whose file its root does not
    /// hold is refused before anything is written ([`GenerateError::Outside`]).
    pub fn generate_baseline_as(
        session: &Session,
        violations: &[Violation],
        output_path: &str,
        option_root: Option<&str>,
        identity: Identity,
    ) -> Result<Delta, GenerateError> {
        draft(session, violations, output_path, option_root, identity)?.write()
    }

    /// A baseline as it would be written, and what it would change ([`generate_baseline_as`]).
    pub struct Draft {
        /// Of this file against the one it would replace.
        pub delta: Delta,
        path: String,
        dir: String,
        file: Value,
    }

    impl Draft {
        /// How many entries of the file it would replace it does not hold, where that file's entries still
        /// name findings: one of another identity format names none, whatever is written over it.
        pub fn loses(&self) -> usize {
            match self.delta.prior_hash_version {
                Some(version) if version == f64::from(HASH_VERSION) => self.delta.removed,
                _ => 0,
            }
        }

        pub fn write(self) -> Result<Delta, GenerateError> {
            std::fs::create_dir_all(&self.dir).map_err(|error| {
                GenerateError::Fs(FsError {
                    error,
                    syscall: "mkdir",
                    path: Some(self.dir.clone()),
                })
            })?;
            std::fs::write(&self.path, format!("{}\n", js::json_pretty(&self.file))).map_err(
                |error| {
                    GenerateError::Fs(FsError {
                        error,
                        syscall: "open",
                        path: Some(self.path.clone()),
                    })
                },
            )?;
            Ok(self.delta)
        }
    }

    /// What [`generate_baseline_as`] writes, not written yet.
    pub fn draft(
        session: &Session,
        violations: &[Violation],
        output_path: &str,
        option_root: Option<&str>,
        identity: Identity,
    ) -> Result<Draft, GenerateError> {
        let resolved = paths::resolve(&session.cwd, output_path);
        let dir = paths::dirname(&resolved).to_string();
        let root = match option_root {
            Some(root) => {
                let (dir, by) = (paths::resolve(&session.cwd, root), None);
                Root { dir, by }
            }
            None => identity.root_above(&dir),
        };
        if let Some(said) = identity.outside(violations, &root) {
            return Err(GenerateError::Outside(said));
        }
        let root = root.dir;
        let mut hashes: Vec<String> = Vec::new();
        let entries: Vec<Value> = violations
            .iter()
            .filter(|v| !v.bypass_filters)
            .map(|v| {
                let hash = identity.hash(v, &root);
                hashes.push(hash.clone());
                let file = identity.file(v, &root);
                with_measurement(
                    json!({ "rule": v.rule, "file": file, "line": v.line, "hash": hash, "subject": identity.subject(v, &root) }),
                    v,
                )
            })
            .collect();
        // What the file held before, read before it is replaced (`readPriorHashes`): a file that
        // cannot be read, that `JSON.parse` refuses, or that is no baseline, is unreadable.
        let prior: Option<(HashSet<String>, usize, Option<f64>, bool)> =
            match read_baseline_file(&resolved) {
                Ok(None) => None,
                Ok(Some(parsed)) => Some(match read_entries(&parsed) {
                    None => (HashSet::new(), 0, None, true),
                    Some(entries) => (
                        identity.prior(entries.iter().filter_map(|e| entry_text(e, "hash"))),
                        entries.len(),
                        Some(hash_version_of(&parsed)),
                        false,
                    ),
                }),
                Err(_) => Some((HashSet::new(), 0, None, true)),
            };
        let relative_root = paths::relative(&session.cwd, &dir, &root);
        let mut file = json!({ "generatedAt": iso_now(), "hashVersion": HASH_VERSION });
        if let Some(marker) = identity.marker() {
            file["identity"] = json!(marker);
        }
        file["root"] = json!(if relative_root.is_empty() {
            ".".to_string()
        } else {
            relative_root
        });
        file["count"] = json!(entries.len());
        file["violations"] = json!(entries);
        let after = entries.len();
        let written = identity.told_apart(hashes);
        let delta = match prior {
            None => Delta {
                before: None,
                after,
                added: after,
                removed: 0,
                prior_hash_version: None,
                prior_unreadable: false,
            },
            Some((hashes, count, version, unreadable)) => Delta {
                before: Some(count),
                after,
                added: written.iter().filter(|h| !hashes.contains(*h)).count(),
                removed: hashes.iter().filter(|h| !written.contains(h)).count(),
                prior_hash_version: version,
                prior_unreadable: unreadable,
            },
        };
        Ok(Draft {
            delta,
            path: resolved,
            dir,
            file,
        })
    }

    /// `formatBaselineDelta`
    pub fn format_baseline_delta(delta: &Delta) -> String {
        let plural = |n: usize| if n == 1 { "entry" } else { "entries" };
        let after = delta.after;
        if delta.prior_unreadable {
            return format!(
                "Baseline replaced: {after} {} written. The previous file could not be read as a baseline, so this is not a delta — whatever it accepted is no longer accepted. Check it in git history if that matters.",
                plural(after)
            );
        }
        let Some(before) = delta.before else {
            return format!(
                "Baseline created: {after} {} accepted (no previous baseline).",
                plural(after)
            );
        };
        let line = format!(
            "Baseline updated: {before} → {after} {} (+{}, −{}).",
            plural(after),
            delta.added,
            delta.removed
        );
        if before > 0 && delta.added == after && delta.removed == before {
            let cause = match delta.prior_hash_version {
                Some(version) if version != f64::from(HASH_VERSION) => format!(
                    " The identity format changed (v{} → v{HASH_VERSION}), which is the usual cause.",
                    js::number(version)
                ),
                _ => String::new(),
            };
            return format!(
                "{line} No entry survived: every prior identity is gone and every entry written is new, so this delta does not tell you what changed in your code.{cause}"
            );
        }
        if delta.added > 0 {
            return format!(
                "{line} The +{} are findings this file now accepts that it did not before.",
                delta.added
            );
        }
        line
    }
}

#[cfg(test)]
mod tests {
    use super::dialect::Baseline;
    use super::*;

    /// `withBaseline(path, { root })`: the option is the identity root, over the root the file
    /// records (eess-ts `helpers/baseline.ts`, "An explicit `options.root` still wins over both").
    #[test]
    fn a_root_option_wins_over_the_recorded_root() {
        let dir =
            std::env::temp_dir().join(format!("eess-kernel-baseline-root-{}", std::process::id()));
        let written = dir.join("written");
        let other = dir.join("other");
        std::fs::create_dir_all(&written).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        let other = other.to_string_lossy().into_owned();
        let finding = Violation {
            rule: "classes should not contain call to parseInt".to_string(),
            element: "OrderService.total".to_string(),
            file: format!("{other}/a.ts"),
            line: 12,
            // The identity normalizes the root out of the text: a path in the message is read
            // relative to the root it is hashed under.
            message: format!("reads {other}/a.ts"),
            ..Violation::default()
        };
        // Accepted under `other` as the root; the file records its own folder (".").
        let hash = hash_violation(&finding, Some(&other));
        let file = written.join("baseline.json");
        let text = json!({ "hashVersion": dialect::HASH_VERSION, "root": ".", "violations": [{ "rule": finding.rule, "hash": hash }] });
        std::fs::write(&file, text.to_string()).unwrap();
        let path = file.to_string_lossy().into_owned();
        let mut session = Session::new(dir.to_string_lossy().into_owned());

        let recorded = Baseline::load(&mut session, "eess-ts", &path).unwrap();
        assert!(
            !recorded.is_known(&finding),
            "the recorded root is not where it was accepted"
        );
        let given = Baseline::load_with_root(&mut session, "eess-ts", &path, Some(&other)).unwrap();
        assert!(
            given.is_known(&finding),
            "the option is the root it was accepted under"
        );
        // A relative option is resolved against the working directory.
        let relative =
            Baseline::load_with_root(&mut session, "eess-ts", &path, Some("other")).unwrap();
        assert!(relative.is_known(&finding));

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// What `JSON.parse` reads and no Rust string holds (finding 5341), each as the `Set` and `Map`s
    /// of eess's `withBaseline` hold it (stock's answers: `.harness-data/fu-json/probes`): hashes
    /// with half of a surrogate pair alone are counted, each once, and known to no finding; a
    /// well-formed hash equal to a stand-in's text keeps them apart; a subject that holds one is
    /// left out; a rule a finding would quote, an accepted unit or a recorded root that holds one is
    /// held whole (finding 5360), the root resolved as `path.resolve` resolves it (Node:
    /// `path.resolve('/d/e', '\ud83d/../x\udc00/./y')` is `'/d/e/x\udc00/y'`); a number past `f64`
    /// is `Infinity`.
    #[test]
    fn half_a_surrogate_pair_and_numbers_past_f64_as_eess_holds_them() {
        let dir =
            std::env::temp_dir().join(format!("eess-kernel-baseline-lone-{}", std::process::id()));
        std::fs::create_dir_all(dir.join(".git")).unwrap();
        let mut session = Session::new(dir.to_string_lossy().into_owned());
        let file = dir.join("b.json").to_string_lossy().into_owned();
        let write = |text: &str| std::fs::write(&file, text).unwrap();
        write(
            r#"{"violations": [{"hash": "\uD800"}, {"hash": "\uD801"}, {"hash": "\uD800"}, {"hash": "�d800"}, {"hash": "a"}, {"hash": "x", "subject": "\uD800", "rule": "\uDC00"}]}"#,
        );
        assert_eq!(
            super::Baseline::load(&mut session, &file).unwrap().size(),
            5
        );
        let read = dialect::read(&mut session, &file, None).unwrap();
        assert_eq!(read.known.len(), 5);
        assert!(read.subjects.is_empty());
        // The three texts eess's answer carries are held whole (finding 5360).
        let lone = |units: &[u16]| JsString::Units(units.to_vec());
        write(r#"{"violations": [{"hash": "x", "subject": "s", "rule": "\uD800 old"}]}"#);
        assert_eq!(
            dialect::read(&mut session, &file, None).unwrap().subjects,
            vec![("s".to_string(), lone(&[0xD800, 0x20, 0x6F, 0x6C, 0x64]))]
        );
        write(r#"{"violations": [{"hash": "x", "measured": 1, "measuredUnit": "\uD800"}]}"#);
        assert_eq!(
            dialect::read(&mut session, &file, None).unwrap().accepted,
            vec![("x".to_string(), 1.0, Some(lone(&[0xD800])))]
        );
        write(r#"{"root": "\uD83D/../x\uDC00/./y", "violations": []}"#);
        let root = dialect::read(&mut session, &file, None).unwrap().root;
        let mut expected: Vec<u16> = format!("{}/x", dir.display()).encode_utf16().collect();
        expected.extend([0xDC00, u16::from(b'/'), u16::from(b'y')]);
        assert_eq!(root, lone(&expected));
        // A later entry of the subject gives it a rule a string holds.
        write(
            r#"{"violations": [{"subject": "s", "rule": "\uD800"}, {"subject": "s", "rule": "r"}]}"#,
        );
        assert_eq!(
            dialect::read(&mut session, &file, None).unwrap().subjects,
            vec![("s".to_string(), JsString::Text("r".to_string()))]
        );
        write(r#"{"hashVersion": 1e400, "violations": [{"hash": "x", "measured": -1e400}]}"#);
        let read = dialect::read(&mut session, &file, None).unwrap();
        assert_eq!(read.hash_version, f64::INFINITY);
        assert_eq!(
            read.accepted,
            vec![("x".to_string(), f64::NEG_INFINITY, None)]
        );
        assert_eq!(host_number(read.hash_version), json!("Infinity"));
        assert_eq!(
            number_from_host(&json!("-Infinity")),
            Some(f64::NEG_INFINITY)
        );
        assert_eq!(number_from_host(&json!("Infinity")), Some(f64::INFINITY));
        assert_eq!(number_from_host(&json!("NaN")), None);
        // A prior file's hashes: the two alone are gone from what is written.
        write(r#"{"violations": [{"hash": "\uD800"}, {"hash": "\uDBFF"}, {"hash": "\uD800"}]}"#);
        let delta = dialect::generate_baseline(&session, &[], &file, None).unwrap();
        assert_eq!((delta.before, delta.removed), (Some(3), 2));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A root that holds half of a surrogate pair alone (a recorded root, finding 5360) is found in
    /// a text by code unit, inside an emoji too, as `replaceAll` finds it, and the text hashed as
    /// Node writes it out. Stock 8595143's `hashViolation` and `hashSubject` of this finding under
    /// each root.
    #[test]
    fn a_root_with_half_of_a_surrogate_pair_hashes_as_eess_hashes() {
        let v = Violation {
            rule: "no console in /d/\u{1F600}".to_string(),
            element: "g".to_string(),
            file: "/d/src/a.ts".to_string(),
            line: 3,
            message: "reads /d/\u{1F600}/x.ts and \\d\\\u{1F600}".to_string(),
            ..Violation::default()
        };
        let slash = u16::from(b'/');
        let back = u16::from(b'\\');
        let d = u16::from(b'd');
        for (root, hash, subject) in [
            (
                vec![slash, d, slash, 0xD83D],
                "0776b0367a49b6b4",
                "543560710015fbb5",
            ),
            (
                vec![back, d, back, 0xD83D],
                "0776b0367a49b6b4",
                "543560710015fbb5",
            ),
            (
                vec![slash, d, slash, 0xDE00],
                "f69129a3f8ac9a4c",
                "c17d8024913fe9d4",
            ),
        ] {
            let root = JsString::from_units(root);
            assert_eq!(hash_violation_js(&v, &root), hash, "{root:?}");
            assert_eq!(hash_subject_js(&v, &root), subject, "{root:?}");
        }
        assert_eq!(
            hash_violation_js(&v, &JsString::Text("/d".to_string())),
            hash_violation(&v, Some("/d"))
        );
    }

    /// A caller's finding whose texts hold half of a surrogate pair alone (finding 5401), carried
    /// as stand-ins, is hashed as Node writes the halves out. Stock 8595143's `hashViolation` and
    /// `hashSubject` of these findings (the probe `.harness-data/fu-json/probes/lone-halves.mjs`).
    #[test]
    fn a_caller_s_finding_with_half_of_a_surrogate_pair_hashes_as_eess_hashes() {
        let carried = |units: &[u16]| crate::carried::text_of_units(units).unwrap();
        let m = carried(&[u16::from(b'm'), u16::from(b' '), 0xD800]);
        let v = Violation {
            rule: "r".to_string(),
            element: "e".to_string(),
            file: "/a.ts".to_string(),
            line: 1,
            message: m,
            ..Violation::default()
        };
        let slash = JsString::Text("/".to_string());
        assert_eq!(hash_violation_carried(&v, Some(&slash)), "8f51f18aae58c28d");
        assert_eq!(hash_violation_carried(&v, None), "8f51f18aae58c28d");
        assert_eq!(hash_subject_carried(&v, Some(&slash)), "0b171b3295afa303");
        let w = Violation {
            rule: carried(&[u16::from(b'x'), u16::from(b' '), 0xDFFF]),
            element: carried(&[0xD83D]),
            message: "m".to_string(),
            ..v
        };
        let dir = JsString::Text("/tmp/eess-5400-calls".to_string());
        assert_eq!(hash_violation_carried(&w, Some(&dir)), "4549bd3404b66a2c");
        // A finding with none hashes as it always did.
        let plain = Violation {
            rule: "x /tmp/eess-5400-calls/y".to_string(),
            element: "e".to_string(),
            ..w
        };
        assert_eq!(
            hash_violation_carried(&plain, Some(&dir)),
            hash_violation(&plain, Some("/tmp/eess-5400-calls"))
        );
    }

    /// The findings eess-ts's baseline makes about itself quote the rule recorded for a subject and
    /// an accepted unit as JavaScript holds them (finding 5360): the message as Node writes it out
    /// on the finding, and whole beside it.
    #[test]
    fn a_baseline_finding_quotes_half_of_a_surrogate_pair_whole() {
        let lone = |units: &[u16]| JsString::from_units(units.to_vec());
        let plain = Violation {
            rule: "no console".to_string(),
            element: "g".to_string(),
            file: "/p/src/a.ts".to_string(),
            line: 3,
            message: "g breaks no console".to_string(),
            ..Violation::default()
        };
        let root = JsString::Text("/p".to_string());
        let subject = hash_subject_js(&plain, &root);
        let measured = measured_finding();
        let hash = hash_violation_js(&measured, &root);
        let baseline = dialect::Baseline::of(
            "eess-ts",
            HashSet::from([hash.clone()]),
            root,
            5.0,
            Some("/p/b.json".to_string()),
            vec![(subject, lone(&[0xD800, u16::from(b'x')]))],
            vec![(hash, 40.0, Some(lone(&[0xDBFF])))],
        );
        let (said, kept) = baseline.filter_new_said(vec![plain, measured]);
        assert_eq!(kept.len(), 2);
        let text = |text: &str| -> Vec<u16> { text.encode_utf16().collect() };
        let mut unit = text("\n  ");
        unit.push(0xDBFF);
        unit.extend(text(" -> lines:\n    Order.total (accepted 40, now 30)"));
        assert!(said[0].message.units().ends_with(&unit));
        let mut rule = text("\n  was: ");
        rule.extend([0xD800, u16::from(b'x')]);
        rule.extend(text("\n  now: no console"));
        assert!(said[1].message.units().ends_with(&rule));
        assert!(said.iter().all(|s| s.message.ill_formed().is_some()));
        assert!(
            said[0]
                .finding
                .message
                .ends_with("\n  \u{FFFD} -> lines:\n    Order.total (accepted 40, now 30)")
        );
        assert!(
            said[1]
                .finding
                .message
                .ends_with("was: \u{FFFD}x\n  now: no console")
        );
    }

    /// A finding of 30 lines whose message names a file under `/p`, so its identity depends on
    /// the root it is hashed under.
    fn measured_finding() -> Violation {
        Violation {
            rule: "methods should be short".to_string(),
            element: "Order.total".to_string(),
            file: "/p/src/a.ts".to_string(),
            line: 3,
            message: "reads /p/src/a.ts".to_string(),
            measured: Some(30.0),
            measured_unit: Some("lines".to_string()),
            ..Violation::default()
        }
    }

    /// The kernel's `Baseline` a host read and hands over (finding 4358): each field is where
    /// `Baseline::load` would have put it; a host that leaves out the root or the measurements
    /// hands over a baseline of bare hashes.
    #[test]
    fn a_host_baseline_carries_its_hashes_root_and_measurements() {
        let given = json!({ "known": ["aa", "bb"], "root": "/p", "accepted": [
            { "hash": "aa", "value": 12, "unit": "lines" },
            { "hash": "bb", "value": 3.5 },
        ] });
        let baseline = super::Baseline::from_host(&given).unwrap();
        assert_eq!(
            baseline.known,
            HashSet::from(["aa".to_string(), "bb".to_string()])
        );
        assert_eq!(baseline.size(), 2);
        assert_eq!(baseline.root.as_deref(), Some("/p"));
        assert_eq!(
            baseline.accepted,
            HashMap::from([
                (
                    "aa".to_string(),
                    Accepted {
                        value: 12.0,
                        unit: Some(JsString::Text("lines".to_string()))
                    }
                ),
                (
                    "bb".to_string(),
                    Accepted {
                        value: 3.5,
                        unit: None
                    }
                ),
            ])
        );
        let bare = super::Baseline::from_host(&json!({ "known": ["aa"], "root": null })).unwrap();
        assert_eq!((bare.size(), bare.root, bare.accepted.len()), (1, None, 0));
    }

    /// eess-ts's `Baseline` a host read and hands over: the identity root, the known hashes and
    /// the accepted measurement decide `isKnown`; the tool, the source path and the known subjects
    /// name the finding a changed description makes; the hash version explains a baseline that
    /// matches nothing. Left out, the version is this one's and the place is "the baseline file".
    #[test]
    fn a_host_dialect_baseline_carries_every_field() {
        let finding = measured_finding();
        let hash = hash_violation(&finding, Some("/p"));
        let given = json!({ "known": [hash], "root": "/p", "hashVersion": dialect::HASH_VERSION,
            "sourcePath": "/p/baseline.json", "subjects": [],
            "accepted": [{ "hash": hash, "value": 30, "unit": "lines" }] });
        let baseline = Baseline::from_host("eess-ts", &given).unwrap();
        assert!(
            baseline.is_known(&finding),
            "known at its accepted measurement"
        );
        let grown = Violation {
            measured: Some(31.0),
            ..finding.clone()
        };
        assert!(!baseline.is_known(&grown), "the accepted measurement");
        let elsewhere =
            Baseline::from_host("eess-ts", &json!({ "known": [hash], "root": "/q" })).unwrap();
        assert!(!elsewhere.is_known(&finding), "the identity root");

        // Accepted under another description of the same subject.
        let subject = hash_subject(&finding, Some("/p"));
        let edited = Baseline::from_host(
            "eess-ts",
            &json!({ "known": ["0000000000000000"], "root": "/p", "sourcePath": "/p/baseline.json",
                "subjects": [[subject, "methods should be shorter"]] }),
        )
        .unwrap();
        let said = edited.filter_new(vec![finding.clone()]);
        assert_eq!(said.len(), 2, "the description change, then the finding");
        assert_eq!(said[0].rule, "eess-ts: baseline");
        // The baseline's own finding: on the baseline, said why and what to do, and never
        // filtered away by the baseline it is about.
        assert_eq!(said[0].element, "baseline");
        assert!(
            said[0]
                .because
                .as_deref()
                .is_some_and(|b| b.starts_with("A violation's identity"))
        );
        assert!(
            said[0]
                .suggestion
                .as_deref()
                .is_some_and(|s| s.starts_with("Regenerate the baseline"))
        );
        assert!(said[0].bypass_filters);
        assert!(
            said[0]
                .message
                .starts_with("Baseline at /p/baseline.json no longer matches 1 rule")
                && said[0]
                    .message
                    .contains("\n  was: methods should be shorter\n  now: methods should be short"),
            "{}",
            said[0].message
        );

        // Matching nothing: the version it was written in, or this one's when none is given.
        let unmatched = |given: Value| {
            Baseline::from_host("eess-ts", &given)
                .unwrap()
                .filter_new(vec![finding.clone()])[0]
                .message
                .clone()
        };
        let old = unmatched(json!({ "known": ["00"], "root": "/p", "hashVersion": 3 }));
        assert!(
            old.starts_with("Baseline at the baseline file matched 0 of its 1 entry")
                && old.contains("It was written in identity format v3 and this version reads v5"),
            "{old}"
        );
        let current = unmatched(json!({ "known": ["00"], "root": "/p" }));
        assert!(
            current.contains("The identity format is unchanged"),
            "{current}"
        );
    }

    /// What a baseline says of itself tells the author of its rules what to run, in the host they
    /// are written in (plan 1063): Python's names `eess baseline`, no `npx`, no function of
    /// TypeScript's and no release of eess-ts's; TypeScript's sentences are as they were.
    #[test]
    fn a_baseline_of_python_rules_says_what_a_python_author_runs() {
        let finding = measured_finding();
        let hash = hash_violation(&finding, Some("/p"));
        let subject = hash_subject(&finding, Some("/p"));
        let of = |given: Value, language: Language| -> Violation {
            let baseline = Baseline::from_host("eess", &given).unwrap();
            baseline
                .said_in(language)
                .filter_new(vec![finding.clone()])
                .remove(0)
        };
        let unmatched = json!({ "known": ["00"], "root": "/p", "sourcePath": "/p/b.json" });
        let edited = json!({ "known": ["00"], "root": "/p", "sourcePath": "/p/b.json",
            "subjects": [[subject, "methods should be shorter"]] });
        let unit = json!({ "known": [hash], "root": "/p", "sourcePath": "/p/b.json",
            "accepted": [{ "hash": hash, "value": 40, "unit": "statements" }] });
        let command = "`eess baseline <your-rule-files> --output /p/b.json`";
        for given in [&unmatched, &edited, &unit] {
            let python = of(given.clone(), Language::Python);
            let said = format!(
                "{}\n{}",
                python.message,
                python.suggestion.as_deref().unwrap()
            );
            assert_eq!(python.rule, "eess: baseline");
            assert!(python.bypass_filters);
            assert!(said.contains(command), "{said}");
            for another in [
                "npx",
                "withBaseline",
                "generateBaseline",
                "config",
                "v0.23.0",
            ] {
                assert!(!said.contains(another), "{another}: {said}");
            }
            let typescript = of(given.clone(), Language::TypeScript);
            assert!(
                typescript
                    .suggestion
                    .as_deref()
                    .unwrap()
                    .contains("`npx eess baseline <your-rule-files> --output /p/b.json`"),
                "{typescript:?}"
            );
        }
        let python = of(unmatched.clone(), Language::Python).message;
        assert!(
            python.contains("the\n       file records it as `root`, from its own folder."),
            "{python}"
        );
        let typescript = of(unmatched, Language::TypeScript);
        assert!(
            typescript
                .message
                .contains("`root` option on withBaseline()/generateBaseline()")
                && typescript
                    .suggestion
                    .as_deref()
                    .unwrap()
                    .contains("(rule files are implied if an eess config lists them)")
        );
        assert!(
            of(edited, Language::TypeScript)
                .message
                .contains("or its conditions accumulated (v0.23.0):")
        );
    }

    /// eess-py's finding of a bare `# type: ignore` in `file` under `cwd`, at `line`: every such
    /// comment is the one element with the one message, and only its file and line tell two apart.
    fn bare_comment(cwd: &str, file: &str, line: u32) -> Violation {
        Violation {
            rule: "comments should have a reason".to_string(),
            element: "# type: ignore".to_string(),
            file: format!("{cwd}/{file}"),
            line,
            message: "`# type: ignore` gives no reason".to_string(),
            ..Violation::default()
        }
    }

    /// A baseline known by the file too, and counted (plan 1063), written and read back: a finding
    /// of a text the file holds is known as many times as it holds it there, wherever its line; one
    /// more in that file is said with the count that grew, and that file's are kept, no other's;
    /// one in a file that held none is new; one mended and one added in a file are the count held.
    #[test]
    fn a_counted_baseline_knows_a_finding_by_its_file_as_often_as_it_holds_it() {
        use dialect::{FILE_AND_COUNT, Identity, generate_baseline_as};
        let dir =
            std::env::temp_dir().join(format!("eess-kernel-baseline-count-{}", std::process::id()));
        std::fs::create_dir_all(dir.join(".git")).unwrap();
        let cwd = std::fs::canonicalize(&dir).unwrap().display().to_string();
        let comment = |file: &str, line: u32| bare_comment(&cwd, file, line);
        let mut session = Session::new(cwd.as_str());
        let accepted = [
            comment("app/m.py", 1),
            comment("app/m.py", 2),
            comment("lib/o.py", 1),
        ];
        let counted = Identity::FileAndCount;
        let delta = generate_baseline_as(&session, &accepted, "b.json", None, counted).unwrap();
        assert_eq!((delta.after, delta.added), (3, 3), "an entry for each");
        let written: Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("b.json")).unwrap()).unwrap();
        let keys: Vec<&String> = written.as_object().unwrap().keys().collect();
        assert_eq!(
            keys,
            [
                "generatedAt",
                "hashVersion",
                "identity",
                "root",
                "count",
                "violations"
            ]
        );
        assert_eq!(written["identity"], FILE_AND_COUNT);
        let entries = written["violations"].as_array().unwrap();
        assert_eq!(
            entries[0]["hash"], entries[1]["hash"],
            "the same file and text"
        );
        assert_ne!(entries[0]["hash"], entries[2]["hash"], "another file");
        assert_ne!(entries[0]["subject"], entries[2]["subject"]);
        assert_eq!(entries[0]["hash"], counted.hash(&accepted[0], &cwd));
        assert_ne!(
            entries[0]["hash"],
            Identity::Subject.hash(&accepted[0], &cwd)
        );
        assert_eq!(
            Identity::Subject.hash(&accepted[0], &cwd),
            hash_violation(&accepted[0], Some(&cwd))
        );
        assert_eq!(
            Identity::Subject.subject(&accepted[0], &cwd),
            hash_subject(&accepted[0], Some(&cwd))
        );

        let load = |session: &mut Session| {
            Baseline::load(session, "eess", "b.json")
                .unwrap()
                .said_in(Language::Python)
                .known_by_file()
        };
        let baseline = load(&mut session);
        let lines = |kept: &[Violation]| -> Vec<(String, u32)> {
            let named = kept.iter().filter(|v| !v.bypass_filters);
            named
                .map(|v| (v.file.replace(&format!("{cwd}/"), ""), v.line))
                .collect()
        };
        // What it accepted, each moved: known.
        let moved = vec![
            comment("app/m.py", 40),
            comment("app/m.py", 41),
            comment("lib/o.py", 7),
        ];
        assert!(baseline.filter_new(moved).is_empty());
        // Fewer than it holds: known. One mended and one added in the file: the count it holds.
        assert!(baseline.filter_new(vec![comment("app/m.py", 9)]).is_empty());
        // One more in a file that holds two: said once, and that file's three kept.
        let grown = vec![
            comment("app/m.py", 1),
            comment("lib/o.py", 1),
            comment("app/m.py", 2),
            comment("app/m.py", 3),
        ];
        let (said, kept) = baseline.filter_new_said(grown);
        assert_eq!(
            lines(&kept),
            [
                ("app/m.py".to_string(), 1),
                ("app/m.py".to_string(), 2),
                ("app/m.py".to_string(), 3)
            ]
        );
        assert_eq!(said.len(), 1);
        let own = &said[0].finding;
        assert!(
            own.bypass_filters
                && own.rule == "eess: baseline"
                && own.file == format!("{cwd}/app/m.py")
        );
        assert_eq!(
            own.message,
            format!(
                "Baseline at {cwd}/b.json accepted 2 of \"`# type: ignore` gives no reason\" in app/m.py, and this run finds 3: 1 of them is new. They say the same, so which cannot be told: all 3 of that file are reported, and no other file's."
            )
        );
        assert!(
            own.suggestion
                .as_deref()
                .unwrap()
                .contains("`eess baseline <your-rule-files> --output ")
        );
        // Two more: "are new". One in a file that held none, and one of another text: new, with nothing said.
        let two_more: Vec<Violation> = (1..=4).map(|line| comment("app/m.py", line)).collect();
        assert!(
            baseline.filter_new_said(two_more).0[0]
                .finding
                .message
                .contains("finds 4: 2 of them are new")
        );
        let other_text = Violation {
            message: "another".to_string(),
            ..comment("app/m.py", 5)
        };
        let (said, kept) = baseline.filter_new_said(vec![
            comment("new/n.py", 1),
            other_text,
            comment("lib/o.py", 2),
        ]);
        assert!(said.is_empty(), "nothing grew");
        assert_eq!(
            lines(&kept),
            [("new/n.py".to_string(), 1), ("app/m.py".to_string(), 5)]
        );
        // What may not be filtered is kept, whatever the file holds.
        let cause = Violation {
            bypass_filters: true,
            ..comment("app/m.py", 1)
        };
        assert_eq!(baseline.filter_new(vec![cause]).len(), 1);
        // The rule edited: the file's subject is known under the description it was accepted by.
        let edited = Violation {
            rule: "comments should give a reason".to_string(),
            ..comment("lib/o.py", 1)
        };
        let said = baseline.filter_new(vec![edited]);
        assert!(
            said[0].message.contains(
                "was: comments should have a reason\n  now: comments should give a reason"
            ),
            "{}",
            said[0].message
        );

        // Read by a command that knows a finding by its rule and text alone: said, and not read.
        let plain = Baseline::load(&mut session, "eess-ts", "b.json").unwrap();
        let (said, kept) = plain.filter_new_said(vec![comment("app/m.py", 1)]);
        assert_eq!(kept.len(), 1, "nothing is held back");
        assert!(said[0].finding.bypass_filters);
        assert_eq!(
            said[0].finding.message,
            format!(
                "Baseline at {cwd}/b.json was written by `eess baseline`, for rules written in Python (`\"identity\": \"file-and-count\"`: a finding is known by its file too, as many times as the file holds it), which eess-ts does not read. None of its 2 entries is read, and every finding of this run is reported."
            )
        );
        assert!(
            said[0]
                .finding
                .suggestion
                .as_deref()
                .unwrap()
                .contains("`npx eess-ts baseline <your-rule-files> --output ")
        );
        // eess-ts's own file, read by `eess check`: said, and not read, though its text would match by accident.
        dialect::generate_baseline(&session, &accepted, "b.json", None).unwrap();
        let theirs: Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("b.json")).unwrap()).unwrap();
        assert!(
            theirs.get("identity").is_none(),
            "eess-ts's file is as it was"
        );
        let (said, kept) = load(&mut session).filter_new_said(vec![comment("app/m.py", 1)]);
        assert_eq!(kept.len(), 1);
        assert_eq!(
            said[0].finding.message,
            format!(
                "Baseline at {cwd}/b.json was not written by `eess baseline`: it does not say `\"identity\": \"file-and-count\"`, so its entries know a finding by its rule and its text alone, and not by its file. None of its 1 entry is read, and every finding of this run is reported."
            )
        );
        // An identity no version of this reads, and one that is no text: each said, by either reader.
        for (identity, named) in [(json!("by-line"), "by-line"), (json!(7), "(not a text)")] {
            let mut file = theirs.clone();
            file["identity"] = identity;
            std::fs::write(dir.join("b.json"), file.to_string()).unwrap();
            let said = load(&mut session).filter_new(vec![comment("app/m.py", 1)]);
            assert!(
                said[0].message.contains(&format!(
                    "says `\"identity\": \"{named}\"`, which this version of eess does not read"
                )),
                "{}",
                said[0].message
            );
            let said = Baseline::load(&mut session, "eess-ts", "b.json")
                .unwrap()
                .filter_new(Vec::new());
            assert!(
                said[0]
                    .message
                    .contains("which this version of eess-ts does not read")
            );
        }
        // Every file moved: nothing matches, and a counted baseline names that cause too; eess-ts's does not.
        generate_baseline_as(&session, &accepted, "b.json", None, counted).unwrap();
        let said = load(&mut session).filter_new(vec![comment("moved/m.py", 1)]);
        assert!(
            said[0].message.contains("matched 0 of its 2 entries")
                && said[0].message.ends_with("\n    5. the files were moved or renamed: this baseline knows a finding by its file."),
            "{}",
            said[0].message
        );
        dialect::generate_baseline(&session, &accepted, "b.json", None).unwrap();
        let theirs = Baseline::load(&mut session, "eess-ts", "b.json").unwrap();
        let other = Violation {
            element: "another".to_string(),
            ..comment("app/m.py", 1)
        };
        assert!(
            theirs.filter_new(vec![other])[0]
                .message
                .ends_with("4. the rules themselves were edited.")
        );
        // No file: an empty baseline, of either identity, with nothing to say.
        std::fs::remove_file(dir.join("b.json")).unwrap();
        assert_eq!(
            load(&mut session)
                .filter_new(vec![comment("app/m.py", 1)])
                .len(),
            1
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Bug 1087: a baseline that knows a finding by its file is rooted where a Python project's own
    /// file lies, when no repository or workspace is above it, so a baseline kept in a subfolder
    /// writes every file from the project; a repository above still wins, as it did, and so does a
    /// nearer `package.json`. Where the root does not hold a finding's file, nothing is written and
    /// the refusal names the root, why it was taken and what to do. eess-ts's root reads no Python
    /// file, and its baseline is written as it always was.
    #[test]
    fn a_counted_baseline_is_rooted_at_a_python_project_and_holds_no_path_of_this_machine() {
        use dialect::{GenerateError, Identity, OUTSIDE, generate_baseline_as};
        let dir =
            std::env::temp_dir().join(format!("eess-kernel-baseline-1087-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let top = std::fs::canonicalize(&dir).unwrap().display().to_string();
        let counted = Identity::FileAndCount;
        let finding = |file: &str| Violation {
            rule: "comments should have a reason".to_string(),
            element: "# type: ignore".to_string(),
            file: file.to_string(),
            line: 1,
            message: "`# type: ignore` gives no reason".to_string(),
            ..Violation::default()
        };
        let read = |file: &str| -> Value {
            serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap()
        };
        for marker in PYTHON_PROJECTS {
            let project = format!("{top}/{}", marker.replace('.', "-"));
            let tools = format!("{project}/tools");
            std::fs::create_dir_all(&tools).unwrap();
            std::fs::write(format!("{project}/{marker}"), "").unwrap();
            let root = counted.root_above(&tools);
            assert_eq!(
                (root.dir.as_str(), root.by),
                (project.as_str(), Some(marker))
            );
            // eess-ts's root is the folder it started in: it reads no file of Python's.
            let theirs = Identity::Subject.root_above(&tools);
            assert_eq!((theirs.dir.as_str(), theirs.by), (tools.as_str(), None));
            assert_eq!(discover_identity_root(&tools), tools);

            let session = Session::new(project.as_str());
            let found = [finding(&format!("{project}/app/m.py"))];
            let delta =
                generate_baseline_as(&session, &found, "tools/b.json", None, counted).unwrap();
            assert_eq!(delta.after, 1);
            let written = read(&format!("{tools}/b.json"));
            assert_eq!(written["root"], "..");
            assert_eq!(written["violations"][0]["file"], "app/m.py");
            // Beside the project's file, and with a repository made of the folder: the same entry.
            generate_baseline_as(&session, &found, "b.json", None, counted).unwrap();
            assert_eq!(
                read(&format!("{project}/b.json"))["violations"],
                written["violations"]
            );
            std::fs::create_dir_all(format!("{project}/.git")).unwrap();
            let again =
                generate_baseline_as(&session, &found, "tools/b.json", None, counted).unwrap();
            assert_eq!((again.added, again.removed), (0, 0));
            assert_eq!(counted.root_above(&tools).by, Some(".git"));
        }

        // A repository or a workspace above a project is the root, as it was; so is a nearer
        // `package.json`, and one that declares workspaces above a project.
        let held = format!("{top}/held");
        let inner = format!("{held}/service/tools");
        std::fs::create_dir_all(&inner).unwrap();
        std::fs::write(format!("{held}/service/pyproject.toml"), "").unwrap();
        let by = |dir: &str| {
            let root = counted.root_above(dir);
            (root.dir.replace(&held, ""), root.by)
        };
        assert_eq!(by(&inner), ("/service".to_string(), Some("pyproject.toml")));
        // A plain `package.json` further up does not outrank the project's own, nearer file.
        std::fs::write(format!("{held}/package.json"), "{}").unwrap();
        assert_eq!(by(&inner), ("/service".to_string(), Some("pyproject.toml")));
        std::fs::write(format!("{inner}/package.json"), "{}").unwrap();
        assert_eq!(
            by(&inner),
            ("/service/tools".to_string(), Some("package.json"))
        );
        std::fs::write(format!("{held}/package.json"), r#"{"workspaces": []}"#).unwrap();
        assert_eq!(by(&inner), (String::new(), Some("package.json")));
        std::fs::write(format!("{held}/service/nx.json"), "{}").unwrap();
        assert_eq!(by(&inner), ("/service".to_string(), Some("nx.json")));
        std::fs::create_dir_all(format!("{inner}/.git")).unwrap();
        assert_eq!(by(&inner), ("/service/tools".to_string(), Some(".git")));

        // Nothing above the baseline but folders: its own folder is the root, and a finding outside
        // it is refused, the file that was there left as it was.
        let bare = format!("{top}/bare");
        std::fs::create_dir_all(format!("{bare}/tools")).unwrap();
        std::fs::write(format!("{bare}/tools/b.json"), "kept").unwrap();
        let session = Session::new(bare.as_str());
        let found = [
            finding(&format!("{bare}/tools/in.py")),
            finding(&format!("{bare}/app/m.py")),
        ];
        let refused = generate_baseline_as(&session, &found, "tools/b.json", None, counted);
        let Err(GenerateError::Outside(said)) = refused else {
            panic!("written: {}", refused.is_ok());
        };
        assert_eq!(
            said,
            format!(
                "{OUTSIDE}: a baseline knows a finding by its file, written from the baseline's root, and {bare}/app/m.py does not lie under it (the root is the baseline's own folder, {bare}/tools: neither it nor a folder above it holds a `.git` or a `pyproject.toml`, `setup.py`, `setup.cfg`). It would be written as this machine has it and match in no other folder, so nothing was written. Write the baseline into the folder that holds every file the rules read, or one above it: `eess baseline <your-rule-files> --output <that folder>/arch-baseline.json`."
            )
        );
        assert_eq!(GenerateError::Outside(said.clone()).to_string(), said);
        assert_eq!(
            std::fs::read_to_string(format!("{bare}/tools/b.json")).unwrap(),
            "kept"
        );
        // A root that was found says what it was found by.
        std::fs::create_dir_all(format!("{bare}/tools/.git")).unwrap();
        let refused = generate_baseline_as(&session, &found, "tools/b.json", None, counted);
        assert!(
            matches!(&refused, Err(GenerateError::Outside(said)) if said.contains(&format!(
                "(the root is {bare}/tools, the nearest folder at or above the baseline's that holds a `.git`)"
            ))),
            "{:?}",
            refused.err()
        );
        // What no baseline holds (a cause) is no file of it, and one finding with no file is none of this machine's.
        let cause = Violation {
            bypass_filters: true,
            ..finding(&format!("{bare}/app/m.py"))
        };
        let nowhere = [cause, finding(""), finding("rules.py")];
        assert!(generate_baseline_as(&session, &nowhere, "tools/b.json", None, counted).is_ok());
        // eess-ts's baseline knows no finding by its file, and is written as it always was.
        std::fs::remove_dir_all(format!("{bare}/tools/.git")).unwrap();
        dialect::generate_baseline(&session, &found, "tools/b.json", None).unwrap();
        assert_eq!(
            read(&format!("{bare}/tools/b.json"))["violations"][1]["file"],
            format!("{bare}/app/m.py")
        );
        // A file spelled through another folder is the file it names: one that leaves the root
        // that way is refused, and one that stays is written and known as itself.
        let climbing = [finding(&format!("{bare}/tools/../app/m.py"))];
        let refused = generate_baseline_as(&session, &climbing, "tools/b.json", None, counted);
        assert!(
            matches!(&refused, Err(GenerateError::Outside(said)) if said.contains(&format!("and {bare}/app/m.py does not lie under it"))),
            "{:?}",
            refused.err()
        );
        let around = [finding(&format!("{bare}/tools/x/.././in.py"))];
        generate_baseline_as(&session, &around, "tools/b.json", None, counted).unwrap();
        let written = read(&format!("{bare}/tools/b.json"));
        assert_eq!(written["violations"][0]["file"], "in.py");
        let plain = finding(&format!("{bare}/tools/in.py"));
        assert_eq!(
            written["violations"][0]["hash"],
            counted.hash(&plain, &format!("{bare}/tools"))
        );
        assert_eq!(
            counted.subject(&around[0], &format!("{bare}/tools")),
            counted.subject(&plain, &format!("{bare}/tools"))
        );
        // What eess-py 1.0.0 as released wrote for this finding (`eess baseline` of a project with
        // `lending/loans.py`, read from the file it wrote): a file spelled plainly is hashed and
        // known as it was, wherever the project lies, so no baseline of 1.0.0's moves.
        let released = |root: &str| {
            Violation {
            rule: "references that reside in 'lending/**' and do not reside in 'lending/desk.py' should not read 'os.environ', 'os.getenv'".to_string(),
            element: "os.getenv".to_string(),
            file: format!("{root}/lending/loans.py"),
            line: 3,
            message: "`os.getenv` is used here, which the rule forbids".to_string(),
            ..Violation::default()
        }
        };
        for root in ["/p", "/home/a/one", bare.as_str()] {
            assert_eq!(
                counted.hash(&released(root), root),
                "6230eaf552e90c06",
                "{root}"
            );
            assert_eq!(
                counted.subject(&released(root), root),
                "cceb08ba8c7cecd7",
                "{root}"
            );
        }
        // A file named from nowhere that climbs is no file of the root's either.
        let relative = [finding("../app/m.py")];
        assert!(generate_baseline_as(&session, &relative, "tools/b.json", None, counted).is_err());
        // A path from a drive is this machine's, as one from the disk's root is.
        for (path, machine) in [
            ("..", true),
            ("../a.py", true),
            ("..a.py", false),
            ("a/../b.py", false),
            ("/p/a.py", true),
            ("C:/p/a.py", true),
            ("app/a.py", false),
            ("a:b.py", true),
            ("", false),
            ("1:/a.py", false),
        ] {
            assert_eq!(of_this_machine(path), machine, "{path}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Bug 1097: the delta of a baseline that counts its entries counts entries, as the numbers
    /// around its arrow do. One more finding of a text the file already held is `+1` and is said
    /// as a finding the file now accepts, where it was `+0`; two of three mended are `−2`, where
    /// they were `−0`. eess-ts's baseline knows a finding once however many entries hold its hash,
    /// and its delta counts each hash once, as stock's does.
    #[test]
    fn a_counted_baseline_s_delta_counts_entries() {
        use dialect::{Identity, format_baseline_delta, generate_baseline_as};
        let dir =
            std::env::temp_dir().join(format!("eess-kernel-baseline-1097-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(".git")).unwrap();
        let cwd = std::fs::canonicalize(&dir).unwrap().display().to_string();
        let comment = |file: &str, line: u32| bare_comment(&cwd, file, line);
        let session = Session::new(cwd.as_str());
        let of = |identity: Identity, m: u32, n: u32| {
            let found: Vec<Violation> = (1..=m)
                .map(|line| comment("app/m.py", line))
                .chain((1..=n).map(|line| comment("app/n.py", line)))
                .collect();
            let delta = generate_baseline_as(&session, &found, "b.json", None, identity).unwrap();
            format_baseline_delta(&delta)
        };
        let counted = |m, n| of(Identity::FileAndCount, m, n);
        assert_eq!(
            counted(3, 1),
            "Baseline created: 4 entries accepted (no previous baseline)."
        );
        // Two of one file's three mended: two entries fewer, where it said `(+0, −0)`.
        assert_eq!(counted(1, 1), "Baseline updated: 4 → 2 entries (+0, −2).");
        assert_eq!(counted(0, 1), "Baseline updated: 2 → 1 entry (+0, −1).");
        // One more of a text the file holds: a finding it now accepts, where it said `(+0, −0)`.
        assert_eq!(
            counted(0, 2),
            "Baseline updated: 1 → 2 entries (+1, −0). The +1 are findings this file now accepts that it did not before."
        );
        // One mended in a file and one added in another: both said.
        assert_eq!(
            counted(1, 1),
            "Baseline updated: 2 → 2 entries (+1, −1). The +1 are findings this file now accepts that it did not before."
        );
        assert_eq!(counted(1, 1), "Baseline updated: 2 → 2 entries (+0, −0).");
        // The limit: the count is what the baseline knows, and not which lines. As many of a text
        // in a file as before, each on another line, is nothing added and nothing mended, so a
        // finding added where another of its text in that file was mended is no `+`.
        let moved = [comment("app/m.py", 40), comment("app/n.py", 41)];
        let delta =
            generate_baseline_as(&session, &moved, "b.json", None, Identity::FileAndCount).unwrap();
        assert_eq!(
            format_baseline_delta(&delta),
            "Baseline updated: 2 → 2 entries (+0, −0)."
        );
        // Every entry gone and every one new: no entry survived.
        std::fs::write(
            dir.join("b.json"),
            r#"{"hashVersion": 5, "identity": "file-and-count", "violations": [{"hash": "aa"}, {"hash": "aa"}]}"#,
        )
        .unwrap();
        assert!(
            counted(1, 1)
                .starts_with("Baseline updated: 2 → 2 entries (+2, −2). No entry survived")
        );
        // eess-ts's own: two findings of one hash are one identity, known once, and counted once.
        std::fs::remove_file(dir.join("b.json")).unwrap();
        let theirs = |m, n| of(Identity::Subject, m, n);
        assert_eq!(
            theirs(3, 1),
            "Baseline created: 4 entries accepted (no previous baseline)."
        );
        assert_eq!(theirs(1, 2), "Baseline updated: 4 → 3 entries (+0, −0).");
        assert_eq!(
            Identity::Subject.told_apart(vec!["a".into(), "b".into(), "a".into()]),
            ["a", "b"]
        );
        assert_eq!(
            Identity::FileAndCount.told_apart(vec!["a".into(), "b".into(), "a".into(), "a".into()]),
            ["a", "b", "a#2", "a#3"]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A `hashVersion` is read as the number written, never cut to an integer (finding 5042):
    /// eess-ts, over a baseline file written in `4.5` that matches nothing, names "identity format
    /// v4.5 and this version reads v5"; one written in `5.5` is newer than this version reads.
    #[test]
    fn a_hash_version_is_read_as_the_number_written() {
        let dir =
            std::env::temp_dir().join(format!("eess-kernel-hash-version-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("baseline.json");
        let path = file.to_string_lossy().into_owned();
        let finding = measured_finding();
        let mut session = Session::new(dir.to_string_lossy().into_owned());
        for (version, said) in [
            (
                json!(4.5),
                "It was written in identity format v4.5 and this version reads v5, which is the likely cause.",
            ),
            (
                json!(5.5),
                "It was written in identity format v5.5, which is newer than this version reads (v5)",
            ),
        ] {
            let text = json!({ "hashVersion": version, "root": ".", "violations": [{ "rule": "r", "hash": "deadbeefdeadbeef" }] });
            std::fs::write(&file, text.to_string()).unwrap();
            let loaded = Baseline::load(&mut session, "eess-ts", &path).unwrap();
            let message = &loaded.filter_new(vec![finding.clone()])[0].message;
            assert!(message.contains(said), "{message}");
            let given = json!({ "known": ["00"], "root": "/p", "hashVersion": version });
            let message = &Baseline::from_host("eess-ts", &given)
                .unwrap()
                .filter_new(vec![finding.clone()])[0]
                .message;
            assert!(message.contains(said), "{message}");
        }
        // The file a new baseline replaces, written in 4.5: its version as written.
        let delta =
            dialect::generate_baseline(&session, std::slice::from_ref(&finding), &path, None)
                .unwrap();
        assert_eq!(
            dialect::format_baseline_delta(&delta),
            "Baseline updated: 1 → 1 entry (+1, −1). No entry survived: every prior identity is gone and every entry written is new, so this delta does not tell you what changed in your code. The identity format changed (v5.5 → v5), which is the usual cause."
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// What a host hands over that is not a baseline is refused by a named reason, never read as
    /// an empty one.
    #[test]
    fn a_host_baseline_that_is_not_one_is_refused_by_name() {
        let shared = [
            (json!({ "root": "/p" }), "a baseline with no known list"),
            (
                json!({ "known": ["aa", 1], "root": "/p" }),
                "a baseline whose known hashes are not all text",
            ),
            (
                json!({ "known": [], "root": "/p", "accepted": [{ "value": 1 }] }),
                "an accepted measurement with no hash",
            ),
            (
                json!({ "known": [], "root": "/p", "accepted": [{ "hash": "aa", "value": "12" }] }),
                "an accepted measurement with no value",
            ),
        ];
        for (given, reason) in &shared {
            assert_eq!(
                super::Baseline::from_host(given).err().as_deref(),
                Some(*reason),
                "{given}"
            );
            assert_eq!(
                Baseline::from_host("eess-ts", given).err().as_deref(),
                Some(*reason),
                "{given}"
            );
        }
        for (given, reason) in [
            (json!({ "known": [] }), "a baseline with no root"),
            (json!({ "known": [], "root": 1 }), "a baseline with no root"),
            (
                json!({ "known": [], "root": "/p", "subjects": [["s"]] }),
                "a baseline whose subjects are not pairs of text",
            ),
            (
                json!({ "known": [], "root": "/p", "subjects": [["s", 2]] }),
                "a baseline whose subjects are not pairs of text",
            ),
        ] {
            assert_eq!(
                Baseline::from_host("eess-ts", &given).err().as_deref(),
                Some(reason),
                "{given}"
            );
        }
    }

    /// `new Date(t).toISOString()` across leap days, year ends, centuries and the epoch (the
    /// expected texts from Python's `datetime.fromtimestamp(t, UTC)`).
    #[test]
    fn a_time_is_written_as_javascript_writes_it() {
        for (secs, millis, iso) in [
            (0, 74, "1970-01-01T00:00:00.074Z"),
            (951_782_400, 840, "2000-02-29T00:00:00.840Z"),
            (1_709_251_199, 548, "2024-02-29T23:59:59.548Z"),
            (1_709_251_200, 96, "2024-03-01T00:00:00.096Z"),
            (1_735_689_599, 374, "2024-12-31T23:59:59.374Z"),
            (4_102_444_800, 596, "2100-01-01T00:00:00.596Z"),
            (1_700_000_000, 59, "2023-11-14T22:13:20.059Z"),
            (1_583_020_800, 931, "2020-03-01T00:00:00.931Z"),
            (1_609_459_200, 519, "2021-01-01T00:00:00.519Z"),
            (253_402_300_799, 219, "9999-12-31T23:59:59.219Z"),
            (68_169_600, 38, "1972-02-29T00:00:00.038Z"),
            (946_684_799, 88, "1999-12-31T23:59:59.088Z"),
            (1_390_851_128, 444, "2014-01-27T19:32:08.444Z"),
            (4_071_050_724, 428, "2099-01-02T15:25:24.428Z"),
            (647_892_279, 71, "1990-07-13T18:04:39.071Z"),
            (1_695_753_998, 246, "2023-09-26T18:46:38.246Z"),
            (2_795_742_288, 92, "2058-08-05T03:04:48.092Z"),
            (207_388_624, 564, "1976-07-28T07:57:04.564Z"),
            // The first day of a 400-year era, and the last day of its first century.
            (951_868_800, 0, "2000-03-01T00:00:00.000Z"),
            (4_107_542_399, 999, "2100-02-28T23:59:59.999Z"),
            (4_107_542_400, 1, "2100-03-01T00:00:00.001Z"),
        ] {
            assert_eq!(iso_at(secs, millis), iso, "{secs}");
        }
        let now = iso_now();
        assert!(
            now.len() == 24 && now.ends_with('Z') && now.as_str() > "2026",
            "{now}"
        );
    }

    /// `packages/core/src/baseline.ts` `isKnown` and `filterNew`: a plain finding is known by its
    /// hash; a measured one only at or under its accepted measurement, in a unit it can be compared
    /// in; a finding that bypasses the filters is always new.
    #[test]
    fn the_core_baseline_knows_what_it_accepted_and_no_more() {
        let plain = Violation {
            rule: "classes should not call parseInt".to_string(),
            element: "Order.total".to_string(),
            file: "/p/src/a.ts".to_string(),
            ..Violation::default()
        };
        let measured = measured_finding();
        let known = HashSet::from([hash_violation(&plain, Some("/p"))]);
        let accepted = vec![(
            hash_violation(&measured, Some("/p")),
            30.0,
            Some("lines".to_string()),
        )];
        let baseline = super::Baseline::of(known, Some("/p".to_string()), accepted);
        let other = Violation {
            element: "Order.other".to_string(),
            ..plain.clone()
        };
        assert!(baseline.is_known(&plain));
        assert!(!baseline.is_known(&other));
        assert!(baseline.is_known(&measured), "at its accepted measurement");
        let smaller = Violation {
            measured: Some(29.0),
            ..measured.clone()
        };
        let grown = Violation {
            measured: Some(31.0),
            ..measured.clone()
        };
        assert!(baseline.is_known(&smaller) && !baseline.is_known(&grown));
        let other_unit = Violation {
            measured_unit: Some("statements".to_string()),
            ..measured.clone()
        };
        assert!(!baseline.is_known(&other_unit));
        let never_accepted = Violation {
            element: "Order.other".to_string(),
            ..measured.clone()
        };
        assert!(!baseline.is_known(&never_accepted));

        let bypassing = Violation {
            bypass_filters: true,
            ..plain.clone()
        };
        let kept = baseline.filter_new(vec![plain, other.clone(), grown.clone(), bypassing]);
        let kept: Vec<(&str, bool)> = kept
            .iter()
            .map(|v| (v.element.as_str(), v.bypass_filters))
            .collect();
        assert_eq!(
            kept,
            [
                ("Order.other", false),
                ("Order.total", false),
                ("Order.total", true)
            ]
        );
    }

    /// `generateBaseline` over a baseline it wrote before: what it adds is what the old file did
    /// not hold, what it removes what the new one does not.
    #[test]
    fn a_regenerated_baseline_counts_what_it_added_and_removed() {
        // Outside the repository, whose corpus gate indexes every file in it (finding 6132).
        let dir =
            std::env::temp_dir().join(format!("eess-kernel-baseline-delta-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cwd = dir.to_string_lossy().into_owned();
        let finding = |element: &str| Violation {
            rule: "classes should be named".to_string(),
            element: element.to_string(),
            file: format!("{cwd}/a.ts"),
            ..Violation::default()
        };
        let session = Session::new(cwd.as_str());
        let first = dialect::generate_baseline(
            &session,
            &[finding("A"), finding("B"), finding("F")],
            "b.json",
            None,
        )
        .unwrap();
        assert_eq!((first.before, first.after, first.added), (None, 3, 3));
        let second = dialect::generate_baseline(
            &session,
            &[finding("A"), finding("C"), finding("D"), finding("E")],
            "b.json",
            None,
        )
        .unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            (second.before, second.after, second.added, second.removed),
            (Some(3), 4, 3, 2)
        );
        assert_eq!(
            second.prior_hash_version,
            Some(f64::from(dialect::HASH_VERSION))
        );
    }

    /// `formatBaselineDelta` (eess-ts `helpers/baseline.ts`): created, replaced, a delta that
    /// added, one that only removed, and one where no entry survived, with the version as its
    /// likely cause only when it changed.
    #[test]
    fn a_baseline_delta_is_said_as_eess_ts_says_it() {
        let delta = |before, after, added, removed, version| dialect::Delta {
            before,
            after,
            added,
            removed,
            prior_hash_version: version,
            prior_unreadable: false,
        };
        let said = |d: &dialect::Delta| dialect::format_baseline_delta(d);
        assert_eq!(
            said(&delta(None, 1, 1, 0, None)),
            "Baseline created: 1 entry accepted (no previous baseline)."
        );
        assert_eq!(
            said(&dialect::Delta {
                prior_unreadable: true,
                ..delta(Some(0), 2, 2, 0, None)
            }),
            "Baseline replaced: 2 entries written. The previous file could not be read as a baseline, so this is not a delta — whatever it accepted is no longer accepted. Check it in git history if that matters."
        );
        // Nothing before, nothing now: no entry survived only of a baseline that had entries.
        assert_eq!(
            said(&delta(Some(0), 0, 0, 0, Some(5.0))),
            "Baseline updated: 0 → 0 entries (+0, −0)."
        );
        assert_eq!(
            said(&delta(Some(2), 1, 0, 1, Some(5.0))),
            "Baseline updated: 2 → 1 entry (+0, −1)."
        );
        let grew = "Baseline updated: 2 → 3 entries (+1, −0). The +1 are findings this file now accepts that it did not before.";
        assert_eq!(said(&delta(Some(2), 3, 1, 0, Some(5.0))), grew);
        // Every entry new but one survived: not a full replacement.
        assert_eq!(
            said(&delta(Some(2), 3, 3, 1, Some(5.0))),
            "Baseline updated: 2 → 3 entries (+3, −1). The +3 are findings this file now accepts that it did not before."
        );
        let none_survived = "Baseline updated: 2 → 2 entries (+2, −2). No entry survived: every prior identity is gone and every entry written is new, so this delta does not tell you what changed in your code.";
        assert_eq!(said(&delta(Some(2), 2, 2, 2, Some(5.0))), none_survived);
        assert_eq!(said(&delta(Some(2), 2, 2, 2, None)), none_survived);
        assert_eq!(
            said(&delta(Some(2), 2, 2, 2, Some(3.0))),
            format!(
                "{none_survived} The identity format changed (v3 → v5), which is the usual cause."
            )
        );
    }

    /// eess-ts's own baseline findings, recorded from eess-main (`tests/eess_pool/record.mjs`,
    /// `baseline.json`): each baseline written by eess's `generateBaseline`, read back, and
    /// `filterNew` over a run it matches nothing of, one whose rule's description changed, and one
    /// whose accepted measurement is in another unit. The baseline's finding is eess-ts's object, its
    /// keys in their order; then `stampSeverity`'s `{ ...v, severity }` puts `severity` after
    /// `bypassFilters` (finding 5411: it came before). The run's own findings come back as given.
    #[test]
    fn the_baselines_own_findings_are_eess_ts_objects_in_their_key_order() {
        let doc: Value =
            serde_json::from_str(include_str!("../tests/eess_pool/baseline.json")).unwrap();
        assert_eq!(doc["schema"], "eess-pool-answers/1");
        let said = doc["said"].as_array().unwrap();
        assert_eq!(said.len(), 3);
        for (n, case) in said.iter().enumerate() {
            let dir = std::env::temp_dir().join(format!(
                "eess-kernel-baseline-keys-{}-{n}",
                std::process::id()
            ));
            std::fs::create_dir_all(&dir).unwrap();
            let real = std::fs::canonicalize(&dir).unwrap().display().to_string();
            let file = format!("{real}/baseline.json");
            let text = case["text"].as_str().unwrap().replace("<DIR>", &real);
            std::fs::write(&file, text).unwrap();
            let mut session = Session::new(real.clone());
            let baseline = Baseline::load(&mut session, "eess-ts", &file).unwrap();
            let run: Vec<Violation> = serde_json::from_value(case["run"].clone()).unwrap();
            let mut filtered = baseline.filter_new(run.clone());
            let recorded = case["filtered"].as_array().unwrap();
            assert_eq!(filtered.len(), recorded.len(), "{}", case["name"]);
            let (own, kept): (Vec<_>, Vec<_>) = filtered
                .iter()
                .zip(recorded)
                .partition(|(v, _)| v.bypass_filters);
            assert_eq!(own.len(), 1, "{}", case["name"]);
            for (v, answer) in own {
                let answer = serde_json::to_string(answer)
                    .unwrap()
                    .replace("<DIR>", &real);
                assert_eq!(
                    crate::violation::host_entries(v),
                    serde_json::from_str::<Value>(&answer).unwrap(),
                    "{}",
                    case["name"]
                );
            }
            let kept: Vec<Violation> = kept.into_iter().map(|(v, _)| v.clone()).collect();
            assert!(run.ends_with(&kept), "{}", case["name"]);
            crate::violation::stamp_severity(&mut filtered, crate::violation::Severity::Error);
            let keys = crate::violation::host_object(&filtered[0])
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect::<Vec<_>>();
            assert_eq!(
                keys,
                [
                    "rule",
                    "element",
                    "file",
                    "line",
                    "message",
                    "because",
                    "suggestion",
                    "bypassFilters",
                    "severity"
                ],
                "{}",
                case["name"]
            );
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }
}
