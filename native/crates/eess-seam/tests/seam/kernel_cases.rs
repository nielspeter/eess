//! The kernel's recorded cases (`native/conformance/cases/kernel/`, schema `eess-kernel-cases/1`,
//! stock eess 8595143) replayed at the seam's door (finding 5954): each call a host makes as
//! `{"op":"call","function","args"}`, its arguments as the recorded call gave them, and the line the
//! seam answers read back into what stock returned or threw. The kernel's own runner
//! (`eess-kernel-native`'s `tests/kernel_cases.rs`) judges the kernel's functions; this one judges
//! the seam's reading of a host's arguments and its writing of the answer (a list of the caller's
//! own findings answered by their places, a receipt's gate as what it appended, a refusal as what
//! stock throws). A case that reads or writes the disk, or whose input is not data, is left to the
//! kernel's runner and counted, never judged here. Recorded answers are never edited: a case whose
//! answer is decided (`decided.json` beside the cases, SCHEMA.md "Decided answers") is held to the
//! decided one, which the kernel's runner pins and finds stale.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::support::request;
use eess_seam::Engine;
use serde_json::{Map, Value, json};

const TOKEN: &str = "<EESS>";

#[path = "../../../../conformance/replay/place.rs"]
mod place;

/// The functions a host calls through the seam's `call` that the recorded cases have, each with how
/// its answer is read back.
const FUNCTIONS: &[&str] = &[
    "severityFor",
    "subjectOf",
    "portableSubjectOf",
    "isEmitterFinding",
    "dedupeConfigFindings",
    "globTextFault",
    "repoRelativeCorrection",
    "viewsFor",
    "assertionAdviceFor",
    "undecidedViolations",
    "refuseUndecided",
    "mergeCollectResults",
    "noReceiptViolation",
    "toPortablePath",
    "normalizeIdentityText",
    "portableTokens",
    "generateCodeFrame",
    "isExcludedByComment",
    "parseExclusionComments",
    "formatViolations",
    "formatViolationsPlain",
    "formatViolationsJson",
    "formatViolationsGitHub",
    "withBaseline",
    "generateBaseline",
    "discoverIdentityRoot",
    "discoverNamedRepository",
    "detectFormat",
    "isCI",
    "readReportMode",
    "setCorrespondence",
];

/// The functions whose recorded cases read the disk, judged here over a folder made again as the
/// recording read it (`staged`).
const STAGED: &[&str] = &[
    "withBaseline",
    "generateBaseline",
    "discoverIdentityRoot",
    "discoverNamedRepository",
];

fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Where `<EESS>` is: the clone the cases were recorded from when it is here (a path the recorded
/// answers name is the same either way), else a folder of the test's own.
fn eess_root() -> PathBuf {
    std::env::var("EESS_ROOT")
        .map(PathBuf::from)
        .ok()
        .or_else(|| std::fs::canonicalize(here().join("../../../native/eess-stock")).ok())
        .unwrap_or_else(|| crate::support::scratch("kernel-cases-eess"))
}

/// The recorder's tagged JSON as the host hands it: `$undefined` dropped from objects (null
/// elsewhere), a receipt (`$array` with its evidence) as `{violations, evidence}`, an error as
/// `{name, message, …its own fields}`.
fn plain(v: &Value) -> Value {
    match v {
        Value::Array(items) => Value::Array(items.iter().map(plain).collect()),
        Value::Object(m) => {
            if m.contains_key("$undefined") || m.contains_key("$hole") {
                return Value::Null;
            }
            if let Some(items) = m.get("$array") {
                let props = m.get("props").map(plain).unwrap_or(Value::Null);
                return json!({ "violations": plain(items), "evidence": props });
            }
            if let Some(name) = m.get("$error") {
                let mut out = Map::new();
                out.insert("name".into(), name.clone());
                out.insert(
                    "message".into(),
                    m.get("message").cloned().unwrap_or_default(),
                );
                if let Some(Value::Object(props)) = m.get("props") {
                    for (k, x) in props {
                        out.insert(k.clone(), plain(x));
                    }
                }
                return Value::Object(out);
            }
            Value::Object(
                m.iter()
                    .filter(|(_, x)| !x.as_object().is_some_and(|o| o.contains_key("$undefined")))
                    .map(|(k, x)| (k.clone(), plain(x)))
                    .collect(),
            )
        }
        other => other.clone(),
    }
}

/// Key order, absent against `null` or `false`, and `3` against `3.0` are not differences.
fn canon(v: &Value) -> Value {
    match v {
        Value::Array(items) => Value::Array(items.iter().map(canon).collect()),
        Value::Object(m) => {
            let sorted: BTreeMap<_, _> = m
                .iter()
                .filter(|(_, x)| !x.is_null() && **x != Value::Bool(false))
                .map(|(k, x)| (k.clone(), canon(x)))
                .collect();
            Value::Object(sorted.into_iter().collect())
        }
        Value::Number(n) => match n.as_f64() {
            Some(f) if f.fract() == 0.0 && f.abs() < 9.0e15 => json!(f as i64),
            _ => v.clone(),
        },
        other => other.clone(),
    }
}

/// `<EESS>` written as the clone's place, everywhere in a recorded value.
fn located(v: &Value, root: &str) -> Value {
    match v {
        Value::String(s) => Value::String(s.replace(TOKEN, root)),
        Value::Array(items) => Value::Array(items.iter().map(|x| located(x, root)).collect()),
        Value::Object(m) => Value::Object(
            m.iter()
                .map(|(k, x)| (k.replace(TOKEN, root), located(x, root)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// A list of findings, or a receipt's: its findings.
fn findings(v: &Value) -> Vec<Value> {
    match v {
        Value::Array(items) => items.clone(),
        Value::Object(m) => m
            .get("violations")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// A receipt as the host hands it to the gate: `{violations, evidence}`, a bare list's evidence
/// `null`.
fn as_receipt(v: &Value) -> Value {
    match v {
        Value::Array(_) => json!({ "violations": v, "evidence": null }),
        other => other.clone(),
    }
}

/// What the gate answered (`{appended, evidence}`) after the findings it was handed: the receipt
/// stock returns, `{violations, evidence}`.
fn gated(given: Vec<Value>, said: &Value) -> Value {
    let mut all = given;
    all.extend(said["appended"].as_array().cloned().unwrap_or_default());
    json!({ "violations": all, "evidence": said["evidence"] })
}

/// A finding the kernel made, as the host writes it: its own keys in the order `keys` names them.
fn made(v: &Value) -> Value {
    match v {
        Value::Array(items) => Value::Array(items.iter().map(made).collect()),
        Value::Object(m) => match m.get("keys").and_then(Value::as_array) {
            Some(keys) => Value::Object(
                keys.iter()
                    .filter_map(Value::as_str)
                    .map(|k| (k.to_string(), made(&m[k])))
                    .collect(),
            ),
            None => Value::Object(m.iter().map(|(k, x)| (k.clone(), made(x))).collect()),
        },
        other => other.clone(),
    }
}

/// Every object's keys in their order, depth first, a key whose value is `null` or absent
/// (`undefined`) left out: stock's findings are written in this order.
fn key_orders(v: &Value, out: &mut Vec<Vec<String>>) {
    match v {
        Value::Array(items) => items.iter().for_each(|x| key_orders(x, out)),
        Value::Object(m) => {
            out.push(
                m.iter()
                    .filter(|(_, x)| !x.is_null())
                    .map(|(k, _)| k.clone())
                    .collect(),
            );
            m.values().for_each(|x| key_orders(x, out));
        }
        _ => {}
    }
}

/// The seam's answer line read back into what stock answers: `Ok(returned)` or `Err(thrown)`.
fn read_back(function: &str, args: &[Value], line: &Value) -> Result<Value, Value> {
    let value = &made(&line["value"]);
    Ok(match function {
        "dedupeConfigFindings" => {
            let given = findings(&args[0]);
            Value::Array(
                value
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|kept| {
                        let mut v =
                            given[usize::try_from(kept["at"].as_u64().unwrap()).unwrap()].clone();
                        if let Some(message) = kept.get("message") {
                            v["message"] = message.clone();
                            v["suggestion"] = kept["suggestion"].clone();
                        }
                        v
                    })
                    .collect(),
            )
        }
        "viewsFor" => Value::Array(
            value
                .as_array()
                .unwrap()
                .iter()
                .map(|name| args[0][name.as_str().unwrap()].clone())
                .collect(),
        ),
        "refuseUndecided" if !value.is_null() => {
            return Err(json!({
                "name": "ArchConfigError",
                "message": value["message"],
                "subject": value["subject"],
            }));
        }
        "mergeCollectResults" => gated(
            args[0]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(findings)
                .collect(),
            value,
        ),
        // A mode the caller did not declare is answered `{"error": {subject, message}}`, which the
        // host throws as `new ArchConfigError(subject, message)` (`kernelDecided`).
        "readReportMode" if value.get("error").is_some() => {
            return Err(json!({
                "name": "ArchConfigError",
                "message": value["error"]["message"],
                "subject": value["error"]["subject"],
            }));
        }
        // What reading the baseline threw is answered as `{"error"}`, which the host throws.
        "withBaseline" => match value.get("error") {
            Some(error) => return Err(error.clone()),
            None => value.clone(),
        },
        _ => value.clone(),
    })
}

/// The arguments as the host hands them: a receipt the gate reads as `{violations, evidence}`; the
/// environment the host read for `detectFormat()` and `isCI()` (`environmentVariables()`), which
/// the recording carries as the case's `env`; `readReportMode(mode)`'s absent list of extra modes.
fn host_args(function: &str, input: &[Value], env: Option<&Value>) -> Vec<Value> {
    if function == "detectFormat" || function == "isCI" {
        return vec![env.cloned().unwrap_or_else(|| json!({}))];
    }
    let mut args: Vec<Value> = input.iter().map(plain).collect();
    if function == "readReportMode" && args.len() < 2 {
        args.resize(2, Value::Null);
    }
    if function == "mergeCollectResults"
        && let Some(Value::Array(parts)) = args.first_mut()
    {
        for p in parts.iter_mut() {
            *p = as_receipt(p);
        }
    }
    args
}

/// Why a case is left to the kernel's runner, or `None` when this runner judges it.
fn left(function: &str, case: &Value) -> Option<&'static str> {
    if case.get("reads").is_some() || case.get("writes").is_some() {
        if !STAGED.contains(&function) || !disk(case).iter().all(|p| p.starts_with("/tmp/")) {
            return Some("reads or writes the disk");
        }
        // A baseline the seam holds is not stock's object: only what reading one threw is data.
        if function == "withBaseline" && case.get("threw").is_none() {
            return Some("answers a kernel object");
        }
    }
    if case.get("inputNotData").is_some() || case.get("outputNotData").is_some() {
        return Some("an input or answer that is not data");
    }
    if case.get("stateful") == Some(&Value::Bool(true)) || case.get("receiver").is_some() {
        return Some("module state or a receiver");
    }
    if case.get("stdout").is_some() || case.get("stderr").is_some() {
        return Some("writes a stream");
    }
    None
}

/// Every path a case read or wrote.
fn disk(case: &Value) -> Vec<&str> {
    ["reads", "writes"]
        .iter()
        .filter_map(|k| case.get(*k).and_then(Value::as_array))
        .flatten()
        .filter_map(|r| r["path"].as_str())
        .collect()
}

/// The folders under `/tmp` a case read, made again as the recording read them: a path found to
/// exist is a folder when another path is inside it (or it is a `.git`), else a file, with the text
/// read from it. `None` when such a folder is there already, or a path outside them was found
/// otherwise than the disk has it now (the case is then left to the kernel's runner).
fn staged(case: &Value) -> Option<Vec<PathBuf>> {
    let paths = disk(case);
    let mut roots: Vec<PathBuf> = paths
        .iter()
        .filter_map(|p| p.strip_prefix("/tmp/")?.split('/').next())
        .map(|top| Path::new("/tmp").join(top))
        .collect();
    roots.sort();
    roots.dedup();
    if roots.iter().any(|r| r.exists()) {
        return None;
    }
    let reads = case
        .get("reads")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let outside = |p: &str| !roots.iter().any(|r| Path::new(p).starts_with(r));
    if reads.iter().any(|r| {
        r["op"] == "existsSync"
            && outside(r["path"].as_str().unwrap_or_default())
            && Path::new(r["path"].as_str().unwrap_or_default()).exists() != (r["exists"] == true)
    }) {
        return None;
    }
    for r in &roots {
        std::fs::create_dir_all(r).unwrap();
    }
    for r in &reads {
        let path = r["path"].as_str().unwrap_or_default();
        if outside(path) {
            continue;
        }
        let inside = format!("{path}/");
        let file = Path::new(path);
        if r["op"] == "existsSync" && r["exists"] == true {
            if path.ends_with("/.git") || paths.iter().any(|q| q.starts_with(&inside)) {
                std::fs::create_dir_all(file).unwrap();
            } else if !file.exists() {
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                std::fs::write(file, "").unwrap();
            }
        } else if let (Some("readFileSync"), Some(text)) = (r["op"].as_str(), r["text"].as_str()) {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        } else if r["op"] == "readFileSync" {
            // What reading it threw: a folder where a file was read, or a file no one may read.
            match r["error"].as_str() {
                Some("EISDIR") => {
                    if file.is_file() {
                        std::fs::remove_file(file).unwrap();
                    }
                    std::fs::create_dir_all(file).unwrap();
                }
                Some("EACCES") => {
                    use std::os::unix::fs::PermissionsExt;
                    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                    std::fs::write(file, "").unwrap();
                    std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o000)).unwrap();
                }
                _ => {}
            }
        }
    }
    Some(roots)
}

/// One case asked at the seam's door: `None` when it answers as stock did, or as its decided answer
/// says where it has one, else the difference.
fn differs(
    engine: &Engine,
    root: &Path,
    function: &str,
    case: &Value,
    decided: Option<&Value>,
) -> Option<String> {
    let at = root.to_string_lossy();
    let case = located(case, &at);
    let input = case["input"].as_array().cloned().unwrap_or_default();
    let args = host_args(function, &input, case.get("env"));
    let cwd = case["cwd"]
        .as_str()
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| root.to_path_buf());
    let mut r = request(
        "eess",
        "call",
        Some(&cwd),
        json!({ "function": function, "args": args }),
    );
    if let Some(env) = case.get("env").filter(|e| e.is_object()) {
        r["env"] = env.clone();
    }
    let answer: Value = serde_json::from_str(&Engine::judge(engine, &r.to_string())).unwrap();
    let said: Value = match answer["stdout"].as_str().map(serde_json::from_str) {
        Some(Ok(line)) if answer["exit"] == 0 => line,
        _ => return Some(format!("not answered: {answer}")),
    };
    // A path that climbs from the working folder out of the clone to the root is compared as the
    // absolute path it names (finding 6132).
    let (mine, theirs) = (
        place::folders(&cwd.to_string_lossy()),
        place::recorded_depth(case["cwd"].as_str().unwrap_or_default(), &at),
    );
    let got = read_back(function, &args, &said)
        .map(|v| place::rooted_value(&v, mine))
        .map_err(|v| place::rooted_value(&v, mine));
    let want = match (decided, case.get("threw")) {
        (Some(pinned), _) => Ok(plain(&pinned["answer"]["value"])),
        (None, Some(t)) => Err(place::rooted_value(&plain(t), theirs)),
        (None, None) => Ok(place::rooted_value(&plain(&case["output"]), theirs)),
    };
    let orders = |v: &Value| {
        let mut out = Vec::new();
        key_orders(v, &mut out);
        out
    };
    let same = match (&got, &want) {
        // A decided answer is written in the kernel runner's order of keys, so its order is not asked.
        (Ok(a), Ok(b)) | (Err(a), Err(b)) => {
            canon(a) == canon(b) && (decided.is_some() || orders(a) == orders(b))
        }
        _ => false,
    };
    let shown = |r: &Result<Value, Value>| match r {
        Ok(v) => format!("returned {v}"),
        Err(v) => format!("threw {v}"),
    };
    let whose = if decided.is_some() {
        "decided"
    } else {
        "stock"
    };
    (!same).then(|| format!("seam {}\n{whose} {}", shown(&got), shown(&want)))
}

/// The staged folders are at their recorded `/tmp` paths, which every process on the machine
/// shares: a second run of these cases side by side (another `cargo test`, a mutation shard, the
/// kernel's own runner, which stages the same recorded folders) would find a folder this run staged
/// and leave the case out, or remove it mid-call. So one run at a time stages them: the kernel
/// runner's exclusive lock (`tests/kernel_cases.rs`' `stage_lock`), on the same file, held until the
/// returned file is dropped (and freed if the process dies).
fn stage_lock() -> std::fs::File {
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open("/tmp/eess-kernel-cases.lock")
        .unwrap();
    lock.lock().unwrap();
    lock
}

/// Every recorded case of the functions above that this runner judges answers at the seam's door
/// as stock answered it.
#[test]
fn the_kernels_recorded_calls_answer_at_the_seams_door_as_stock_did() {
    let _one_at_a_time = stage_lock();
    let engine = Engine::new();
    let root = eess_root();
    let dir = here().join("../../conformance/cases/kernel");
    let decided: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("decided.json")).unwrap()).unwrap();
    let mut judged = 0;
    let mut by_record = 0;
    let mut left_out: BTreeMap<&str, usize> = BTreeMap::new();
    let mut wrong = Vec::new();
    for function in FUNCTIONS {
        let file = dir.join(format!("{function}.json"));
        let doc: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(doc["schema"], "eess-kernel-cases/1");
        for case in doc["cases"].as_array().unwrap() {
            if let Some(why) = left(function, case) {
                *left_out.entry(why).or_default() += 1;
                continue;
            }
            let made = if STAGED.contains(function) {
                let Some(made) = staged(case) else {
                    *left_out.entry("a disk unlike the recording's").or_default() += 1;
                    continue;
                };
                made
            } else {
                Vec::new()
            };
            judged += 1;
            let pinned = decided["cases"].get(case["key"].as_str().unwrap());
            by_record += usize::from(pinned.is_some());
            let d = differs(&engine, &root, function, case, pinned);
            for folder in made {
                std::fs::remove_dir_all(folder).unwrap();
            }
            if let Some(d) = d {
                wrong.push(format!("{function} {}: {d}", case["key"]));
            }
        }
    }
    eprintln!(
        "{judged} judged, {by_record} of them by a decided answer; left to the kernel's runner: {left_out:?}"
    );
    assert!(judged >= 304, "only {judged} cases judged");
    assert!(
        wrong.is_empty(),
        "{} differ from stock:\n{}",
        wrong.len(),
        wrong.join("\n\n")
    );
}

/// What the seam answers a `call` whose arguments are not the data the function reads (a host's
/// fault, never a caller's verdict, finding 5954): declined by name, the function and why in the
/// detail, never an answer guessed. `host` answers each call made back on the host, when given.
/// `folder` is the calling test's own scratch folder: tests run in parallel in one process, and
/// one test's `scratch` removes the folder another is judging in.
fn refused(
    folder: &str,
    function: &str,
    args: Value,
    host: Option<&mut eess_seam::HostFn<'_>>,
) -> Value {
    let dir = crate::support::scratch(folder);
    let r = request(
        "eess",
        "call",
        Some(&dir),
        json!({ "function": function, "args": args }),
    );
    let engine = Engine::new();
    let text = match host {
        Some(host) => engine.judge_with(&r.to_string(), host),
        None => engine.judge(&r.to_string()),
    };
    serde_json::from_str(&text).unwrap()
}

/// Each argument a function of the kernel's `call` reads, given as something it is not, is refused
/// by name: the seam's own protocol, which stock does not have (its functions are typed), so these
/// are written here, not recorded.
#[test]
fn an_argument_that_is_not_the_data_a_call_reads_is_refused_by_name() {
    let v = json!({ "rule": "r", "element": "e", "file": "a.ts", "line": 1, "message": "m" });
    let undecided = json!([{ "file": "a.md", "line": 1, "element": "a", "message": "m" }]);
    for (function, args, why) in [
        (
            "toPortablePath",
            json!([1, "/r"]),
            "argument 0 is not a text",
        ),
        (
            "dedupeConfigFindings",
            json!(["x"]),
            "not a list of violations",
        ),
        ("severityFor", json!(["x", "error"]), "not a violation"),
        (
            "severityFor",
            json!([v, "fatal"]),
            "a fallback that is not a severity",
        ),
        ("diffAware", json!([5]), "a base branch that is not a text"),
        (
            "portableTokens",
            json!(["s", {}]),
            "a repository with no root or name",
        ),
        ("globTextFault", json!(["x", "y", 5]), "not a base"),
        ("globTextFault", json!(["x", "y", "nowhere"]), "not a base"),
        (
            "repoRelativeCorrection",
            json!(["x", "no-fault"]),
            "not a fault eess names",
        ),
        ("viewsFor", json!([{}, "no-kind", true]), "not a glob kind"),
        (
            "undecidedViolations",
            json!(["x", { "rule": "r" }]),
            "undecided that is not a list",
        ),
        (
            "undecidedViolations",
            json!([[{}], { "rule": "r" }]),
            "a cause with no file",
        ),
        (
            "undecidedViolations",
            json!([undecided, {}]),
            "a context with no rule",
        ),
        ("assertionAdviceFor", json!([{}]), "no misplaced list"),
        (
            "assertionAdviceFor",
            json!([{ "misplaced": [1] }]),
            "a misplaced name that is not a text",
        ),
        (
            "assertionAdviceFor",
            json!([{ "misplaced": [] }]),
            "no condition count",
        ),
        ("refuseUndecided", json!([undecided, 5]), "not a door"),
        (
            "mergeCollectResults",
            json!(["x"]),
            "parts that are not a list",
        ),
        ("mergeCollectResults", json!([[5]]), "not a receipt"),
        ("Baseline.filterNew", json!([{}, []]), "Baseline.filterNew"),
        (
            "noSuchFunction",
            json!([]),
            "not a function of the kernel's: noSuchFunction",
        ),
        (
            "formatViolations",
            json!([[v], null, { "cwd": 5 }]),
            "a cwd that is not a text",
        ),
        (
            "formatViolationsPlain",
            json!([[v], 5]),
            "argument 1 is not a text",
        ),
        (
            "generateCodeFrame",
            json!(["a", -1]),
            "a line that is not a whole number",
        ),
        (
            "generateCodeFrame",
            json!(["a", 1, { "contextLines": "x" }]),
            "a contextLines that is not a whole number",
        ),
        ("isExcludedByComment", json!(["x", []]), "not a violation"),
        (
            "isExcludedByComment",
            json!([v, "x"]),
            "comments that are not a list",
        ),
        (
            "isExcludedByComment",
            json!([v, [{}]]),
            "a comment with no ruleId",
        ),
        (
            "parseExclusionComments",
            json!(["a", "b.ts", { "mask": true }]),
            "no host to call it on",
        ),
        (
            "matchSelections",
            json!([{ "matchBy": true }, "x", []]),
            "a side with no ids",
        ),
        (
            "matchSelections",
            json!([{ "matchBy": true }, ["x"], []]),
            "not an id",
        ),
        (
            "matchSelections",
            json!([{ "matchBy": true }, [0], [1]]),
            "no host to call it on",
        ),
        (
            "setCorrespondence",
            json!([5, []]),
            "setCorrespondence: not a list",
        ),
        (
            "setCorrespondence",
            json!([[1], []]),
            "a list with a value that is not a text",
        ),
        (
            "readReportMode",
            json!([{ "typeof": "undefined" }, null]),
            "not a type a mode has",
        ),
        (
            "readReportMode",
            json!([5, null]),
            "a mode that is not as the host reads one",
        ),
        (
            "detectFormat",
            json!(["x"]),
            "an environment that is not a record",
        ),
        (
            "registerSourceText",
            json!(["/r", 5]),
            "files that are not a list",
        ),
        (
            "registerSourceText",
            json!(["/r", [[5, "t"]]]),
            "a key that is not a text",
        ),
        ("sourceLookup", json!(["a.md", 5]), "not a registry slot"),
        (
            "tsconfigNotFound",
            json!(["nowhere", []]),
            "not a door that loads a tsconfig",
        ),
    ] {
        let answer = refused("kernel-call-refusals-args", function, args, None);
        assert!(
            answer["declined"] == "operation-not-read"
                && answer["detail"].as_str().is_some_and(|d| d.contains(why)),
            "{function}: not refused by {why:?}: {answer}"
        );
    }
}

/// A host that answers a call made back on it with something the call does not read is refused by
/// name, never read as an answer: a mask that is not a text or that failed, a pairing's values of
/// the wrong count, kind or number.
#[test]
fn a_hosts_answer_that_is_not_what_the_call_asked_is_refused_by_name() {
    for (function, args, said, why) in [
        (
            "parseExclusionComments",
            json!(["// eess-exclude a/b: why\nx\n", "a.ts", { "mask": true }]),
            Ok(json!({ "value": 5 })),
            "the mask's answer is not a text",
        ),
        (
            "parseExclusionComments",
            json!(["// eess-exclude a/b: why\nx\n", "a.ts", { "mask": true }]),
            Err("the mask threw".to_string()),
            "the mask threw",
        ),
        (
            "matchSelections",
            json!([{ "matchBy": true }, [0], [1]]),
            Ok(json!({ "values": [] })),
            "the host answered 1 values with something else",
        ),
        (
            "matchSelections",
            json!([{ "matchBy": true }, [0], [1]]),
            Ok(json!({ "values": ["yes"] })),
            "a match that is not a boolean",
        ),
        (
            "matchSelections",
            json!([{ "leftKey": true, "rightKey": true }, [0], [1]]),
            Ok(json!({ "values": ["k"] })),
            "a key the host did not number",
        ),
    ] {
        let mut host = |_: String| said.clone().map(|v: Value| v.to_string());
        let answer = refused("kernel-call-refusals-host", function, args, Some(&mut host));
        assert!(
            answer["declined"] == "operation-not-read"
                && answer["detail"].as_str().is_some_and(|d| d.contains(why)),
            "{function}: not refused by {why:?}: {answer}"
        );
    }
}

/// A finding's member the host holds (`{"$member": {"held"}}`) is written by the host where a
/// report reads it; a host that answers the write with something the write does not read, or a
/// member held by no place, is refused by name. A function the seam does not answer is refused,
/// and a line given as a whole number written with a fraction (`2.0`, which a host other than Node
/// may write) reads as that number.
#[test]
fn a_held_members_write_that_is_not_what_was_asked_is_refused_by_name() {
    let held = json!({ "rule": "r", "element": { "$member": { "held": 0 } }, "file": "a.ts", "line": 1, "message": "m" });
    let by_no_place = json!({ "rule": "r", "element": { "$member": {} }, "file": "a.ts", "line": 1, "message": "m" });
    for (function, args, said, why) in [
        (
            "formatViolations",
            json!([[held]]),
            json!({}),
            "a member's write with no value",
        ),
        (
            "formatViolations",
            json!([[held]]),
            json!({ "values": [{ "x": 1 }] }),
            "a member's write with no text",
        ),
        (
            "formatViolationsJson",
            json!([[held]]),
            json!({ "values": [{ "x": 1 }] }),
            "a member's write with no JSON",
        ),
        (
            "formatViolations",
            json!([[by_no_place]]),
            json!({}),
            "the host holds, by no place",
        ),
        (
            "formatViolationsYaml",
            json!([[]]),
            json!({}),
            "not a function of the kernel's: formatViolationsYaml",
        ),
        (
            "noSuchFunction",
            json!([]),
            json!({}),
            "not a function of the kernel's: noSuchFunction",
        ),
        (
            "DiffFilter.filterToChanged",
            json!([5, []]),
            json!({}),
            "DiffFilter.filterToChanged: a diff with no baseBranch",
        ),
        (
            "generateCodeFrame",
            json!(["a\nb\nc\n", 99_999_999_999_u64, 1]),
            json!({}),
            "number too large",
        ),
    ] {
        let mut host = |_: String| Ok(said.to_string());
        let answer = refused("kernel-call-refusals-held", function, args, Some(&mut host));
        assert!(
            answer["declined"] == "operation-not-read"
                && answer["detail"].as_str().is_some_and(|d| d.contains(why)),
            "{function}: not refused by {why:?}: {answer}"
        );
    }
    let frame = |line: Value| {
        refused(
            "kernel-call-refusals-held",
            "generateCodeFrame",
            json!(["a\nb\nc\n", line, 1]),
            None,
        )
    };
    assert_eq!(frame(json!(2.0)), frame(json!(2)));
}
