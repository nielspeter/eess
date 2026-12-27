//! The eess-md pure-function cases (`native/conformance/cases/functions/eess-md/`, schema
//! `eess-function-cases/1`): every call a test of the package's `pure function (dialect)` seam made
//! to one of its exported functions, as `{ function, input, output | threw }`, replayed against the
//! Rust function of the same contract. A case is judged, or declined with a reason (no Rust
//! counterpart, an input that is not data, module state, the disk). A judged case that differs fails
//! the test unless `known-differences.json` names it with its cause. Recorded answers are never edited.
//!
//!   cargo test -p eess-md-native --test function_cases -- --nocapture
//!   FUNCTION_CASES=<dir>, EESS_ROOT=<clone>, CONFORMANCE_REPORT=<file> (every case's verdict as JSON).

const PACKAGE: &str = "eess-md";

#[path = "function_cases/fields.rs"]
mod fields;
#[path = "function_cases/html.rs"]
mod html;

/// The functions with a Rust counterpart, by eess-md's JavaScript name.
const MAPPED: &[(&str, &str)] = &[
    ("parseUncached", "parse::parse"),
    ("isOnlyComment", "handoff::html::is_only_comment"),
    ("corpus", "corpus_load::corpus"),
    ("corpusFromText", "corpus_load::corpus_from_text"),
    ("findState", "ledger::StateReader::states_in"),
    ("readHtmlNode", "links::read_html_node"),
    ("tokenizeHtml", "html::tokenize_html"),
    ("attributeOf", "html::attribute_of"),
    ("isLinkStart", "html::is_link_start"),
    ("inlineTagStarts", "html::inline_tag_starts"),
    ("inlineKind", "html::inline_kind"),
    ("decodeReferences", "html::decode_references"),
    (
        "resolveFieldValue",
        "field_reading::resolve_field_value (docs::FieldSpec::verdict)",
    ),
    ("cleanValue", "fields::Grammar::clean_value"),
    (
        "collectTaskItems",
        "queries::collect_task_items (ledger_preset::validate_marks first)",
    ),
    ("proseText", "prose::prose_lines over prose::facts"),
    ("collectMentions", "calls (handoff::mentions::scan)"),
    ("presentExternalRoots", "pointers::present_external_roots"),
];

/// `presentExternalRoots(roots)` stats each root (`reads`). Replayed on this disk when every recorded
/// stat still holds here (the clone's fixtures); otherwise the disk has changed and it is declined.
fn present_external_roots(case: &Value) -> Verdict {
    for r in case["reads"].as_array().into_iter().flatten() {
        let path = r["path"].as_str().unwrap_or_default();
        let was = r["stat"]["dir"] == true;
        let now = fs::metadata(path).is_ok_and(|m| m.is_dir());
        if r["op"] != "statSync" || was != now {
            return Verdict::Declined("a root the call stat()ed has changed on this disk".into());
        }
    }
    let Some(roots) = arg(case["input"].as_array().map_or(&[][..], Vec::as_slice), 0)
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect::<Vec<_>>()
        })
    else {
        return Verdict::Declined("roots that are not an array of text".into());
    };
    Verdict::Judged {
        native: json!({ "value": eess_md_native::pointers::present_external_roots(&roots) }),
        recorded: json!({ "value": case.get("output").map(plain).unwrap_or(Value::Null) }),
    }
}

/// `corpus(options)` and `corpusFromText(files, options)`: whether each loads or refuses, and with
/// what message. A corpus is no data (it holds functions), so a load is compared as `returned`. The
/// disk `corpus()` walks is the one the call read (`reads`: its `readdirSync` listings, in Node's
/// order), wherever it was, so a temporary folder long gone is replayed too.
fn corpus_call(name: &str, case: &Value) -> Result<Value, String> {
    use eess_md_native::corpus_load::{self, Options, Refused};
    let input: Vec<Value> = case["input"].as_array().cloned().unwrap_or_default();
    let options_at = |i: usize| -> Result<Options, String> {
        let o = arg(&input, i);
        let list = |k: &str| -> Result<Option<Vec<String>>, String> {
            match &o[k] {
                Value::Null => Ok(None),
                Value::Array(a) => a
                    .iter()
                    .map(|x| {
                        x.as_str()
                            .map(str::to_string)
                            .ok_or_else(|| format!("`{k}` holds a value that is not a string"))
                    })
                    .collect::<Result<Vec<_>, _>>()
                    .map(Some),
                _ => Err(format!("`{k}` is not an array of strings")),
            }
        };
        if let Some(k) = o.as_object().and_then(|m| {
            m.keys().find(|k| {
                ![
                    "roots",
                    "frozen",
                    "ignore",
                    "expectEmptyRoots",
                    "expectEmptyFrozen",
                    "cwd",
                    "root",
                ]
                .contains(&k.as_str())
            })
        }) {
            return Err(format!("an option the loader does not read: `{k}`"));
        }
        Ok(Options {
            words: eess_kernel::words::Words::default(),
            roots: list("roots")?,
            frozen: list("frozen")?,
            ignore: list("ignore")?.unwrap_or_default(),
            expect_empty_roots: list("expectEmptyRoots")?.unwrap_or_default(),
            expect_empty_frozen: list("expectEmptyFrozen")?.unwrap_or_default(),
        })
    };
    let loaded = if name == "corpus" {
        let options = options_at(0)?;
        let cwd = arg(&input, 0)["cwd"]
            .as_str()
            .map(str::to_string)
            .ok_or("no `cwd`: process.cwd() is not replayed")?;
        let listings: std::collections::HashMap<&str, &Vec<Value>> = case["reads"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|r| r["op"] == "readdirSync")
            .filter_map(|r| Some((r["path"].as_str()?, r["entries"].as_array()?)))
            .collect();
        if case["reads"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|r| r["op"] != "readdirSync" && r["op"] != "readFileSync")
        {
            return Err("reads the disk other than by listing and reading files".into());
        }
        // `walkFiles`, over the listings: a folder not listed was not readable, and is skipped.
        fn walk(
            dir: &str,
            root: &str,
            listings: &std::collections::HashMap<&str, &Vec<Value>>,
            acc: &mut Vec<String>,
        ) {
            for e in listings.get(dir).into_iter().flat_map(|v| v.iter()) {
                let name = e["name"].as_str().unwrap_or_default();
                let path = format!("{dir}/{name}");
                if e["dir"] == true {
                    if ![
                        "node_modules",
                        ".git",
                        "dist",
                        "coverage",
                        ".output",
                        ".nuxt",
                        ".vercel",
                    ]
                    .contains(&name)
                    {
                        walk(&path, root, listings, acc);
                    }
                } else if e["file"] == true {
                    acc.push(path[root.len() + 1..].to_string());
                }
            }
        }
        let mut paths = Vec::new();
        walk(&cwd, &cwd, &listings, &mut paths);
        let texts: std::collections::HashMap<&str, &str> = case["reads"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|r| r["op"] == "readFileSync")
            .filter_map(|r| Some((r["path"].as_str()?, r["text"].as_str()?)))
            .collect();
        let read = |rel: &str| {
            texts
                .get(format!("{cwd}/{rel}").as_str())
                .map(|t| t.to_string())
                .unwrap_or_default()
        };
        let roots = options.roots.clone().unwrap_or_default();
        corpus_load::assemble(&cwd, paths, &read, &roots, &options)
    } else {
        let Value::Object(map) = arg(&input, 0) else {
            return Err("the file map is not an object".into());
        };
        let files: Vec<(String, String)> = map
            .iter()
            .map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string()))
            .collect();
        let root = arg(&input, 1)["root"].as_str().map(str::to_string);
        let loaded = corpus_load::corpus_from_text(&files, root.as_deref(), &options_at(1)?);
        // What `register` refuses is the kernel's source-text registry (ADR-024), not ported here.
        if loaded.is_ok() && root.is_some() {
            return Err("a caller-set root: registerSourceText's refusals (the kernel's registry) are not ported".into());
        }
        loaded
    };
    Ok(match loaded {
        // A text corpus's root (named by its content) and index are the engine's (finding 5302).
        Ok(c) if name == "corpusFromText" => {
            json!({ "returned": { "root": c.root, "fileIndex": &*c.file_index } })
        }
        Ok(_) => json!({ "returned": "a corpus" }),
        Err(Refused::Config(message)) => {
            json!({ "threw": { "name": "ArchConfigError", "message": message } })
        }
        Err(Refused::Unreadable(why)) => return Err(why),
    })
}

/// A call answered by the engine's `call` operation (`eess_md_native::calls`, finding 5209), as a
/// host asks it: a tree passed is named by the text it is the parse of (`{"tree": {"text"}}`), as
/// the host names a tree the engine read; every other argument as recorded.
fn engine_call(name: &str, args: Vec<Value>) -> Result<Value, String> {
    use eess_md_native::judge::Judgement;
    let step = json!({ "name": name, "args": args });
    match eess_md_native::calls::call(
        &step,
        &std::collections::HashMap::new(),
        &eess_kernel::words::TYPESCRIPT,
    ) {
        Judgement::Output(v) => Ok(json!({ "value": v["value"] })),
        Judgement::Refused(m) => {
            Ok(json!({ "threw": { "name": "ArchConfigError", "message": m } }))
        }
        Judgement::Declined(why) => Err(why),
        Judgement::Judged { .. } => Err("a call answered as a rule".into()),
    }
}

/// The text a recorded call's tree is the parse of, as the host names it.
fn tree_of_text(text: &str) -> Value {
    json!({ "tree": { "text": text } })
}

fn call(name: &str, input: &[Value]) -> Result<Value, String> {
    let plain_input: Vec<Value> = input.iter().map(plain).collect();
    // The functions a caller calls outside a rule, answered by the engine's own `call` operation.
    match name {
        "proseText" | "cleanValue" => {
            return engine_call(name, plain_input);
        }
        // The recorder writes a pattern `{ $regex, flags }`; a plan, `{ regex, flags }`.
        "collectMentions" => {
            let args = plain_input
                .into_iter()
                .map(|a| match a.get("$regex") {
                    Some(source) => json!({ "regex": source, "flags": a["flags"] }),
                    None => a,
                })
                .collect();
            return engine_call(name, args);
        }
        // `findState(text, vocabulary, root?, labels)`: a root passed is the text's parse.
        "findState" => {
            let mut args = plain_input;
            let text = args
                .first()
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            if args.get(2).is_some_and(|r| !r.is_null()) {
                args[2] = tree_of_text(&text);
            }
            return engine_call(name, args);
        }
        // `collectTaskItems(root, { marks, source })`: the root is the parse of `source`.
        "collectTaskItems" => {
            if let Some(answer) = fields::undefined_mark(input) {
                return answer;
            }
            let mut args = plain_input;
            let source = args
                .get(1)
                .and_then(|o| o["source"].as_str())
                .unwrap_or_default()
                .to_string();
            if let Some(root) = args.get_mut(0) {
                *root = tree_of_text(&source);
            }
            return engine_call(name, args);
        }
        _ => {}
    }
    if let Some(answer) = html::call(name, &plain_input) {
        return answer;
    }
    if let Some(answer) = fields::call(name, &plain_input) {
        return answer;
    }
    match name {
        "parseUncached" => {
            Ok(json!({ "value": eess_md_native::parse::parse(&text_arg(input, 0)?) }))
        }
        // `findState(text, vocabulary, root?, labels = ['State'])`: the first state line of the header,
        // read off the prose the document's own parse gives (a `root` passed is that parse).
        "findState" => {
            let text = text_arg(input, 0)?;
            let strings = |v: Value| -> Result<Vec<String>, String> {
                v.as_array()
                    .ok_or("not an array")?
                    .iter()
                    .map(|x| {
                        x.as_str()
                            .map(str::to_string)
                            .ok_or_else(|| "not a string".to_string())
                    })
                    .collect()
            };
            let vocabulary = strings(arg(input, 1))?;
            let labels = match arg(input, 3) {
                Value::Null => vec!["State".to_string()],
                v => strings(v)?,
            };
            let labels: Vec<&str> = if labels.is_empty() {
                vec!["State"]
            } else {
                labels.iter().map(String::as_str).collect()
            };
            let doc = eess_md_native::ledger::Doc::load("", String::new(), text);
            let found = eess_md_native::ledger::StateReader::new(&vocabulary, &labels)
                .states_in(&eess_md_native::ledger::Grammar::new(), &doc.prose())
                .into_iter()
                .next();
            Ok(
                json!({ "value": found.map(|f| json!({ "state": f.state, "raw": f.raw, "line": f.line })) }),
            )
        }
        "isOnlyComment" => {
            let units: Vec<u16> = text_arg(input, 0)?.encode_utf16().collect();
            Ok(json!({ "value": eess_md_native::handoff::html::is_only_comment(&units) }))
        }
        _ => Err("no Rust counterpart".into()),
    }
}

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use serde_json::{Map, Value, json};

#[path = "../../../conformance/replay/known.rs"]
mod known;

const TOKEN: &str = "<EESS>";

fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}
fn cases_dir() -> PathBuf {
    std::env::var("FUNCTION_CASES")
        .map(PathBuf::from)
        .unwrap_or_else(|_| here().join(format!("../../conformance/cases/functions/{PACKAGE}")))
}
fn eess_root() -> String {
    std::env::var("EESS_ROOT").unwrap_or_else(|_| {
        fs::canonicalize(here().join("../../../native/eess-stock"))
            .map(|p| p.display().to_string())
            .unwrap_or_default()
    })
}

/// The recorder's tagged JSON as plain JSON (as the kernel runner reads it): `$undefined` dropped
/// from objects (null elsewhere), a Set as its array, an error as `{ name, message, ...its fields }`.
fn plain(v: &Value) -> Value {
    match v {
        Value::Array(items) => Value::Array(items.iter().map(plain).collect()),
        Value::Object(m) => {
            if m.contains_key("$undefined") || m.contains_key("$hole") {
                return Value::Null;
            }
            if let Some(items) = m.get("$array") {
                return plain(items);
            }
            if let Some(items) = m.get("$set") {
                return plain(items);
            }
            if let Some(name) = m.get("$error") {
                let mut out = Map::new();
                out.insert("name".into(), name.clone());
                out.insert(
                    "message".into(),
                    m.get("message").cloned().unwrap_or(Value::Null),
                );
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

/// Key order, absent-or-null-or-false and `3` against `3.0` are not differences.
fn canon(v: &Value) -> Value {
    match v {
        Value::Array(items) => Value::Array(items.iter().map(canon).collect()),
        Value::Object(m) => Value::Object(
            m.iter()
                .filter(|(_, x)| !x.is_null() && **x != Value::Bool(false))
                .map(|(k, x)| (k.clone(), canon(x)))
                .collect::<BTreeMap<_, _>>()
                .into_iter()
                .collect(),
        ),
        Value::Number(n) => match n.as_f64() {
            Some(f) if f.fract() == 0.0 && f.abs() < 9.0e15 => json!(f as i64),
            _ => v.clone(),
        },
        other => other.clone(),
    }
}

fn arg(input: &[Value], i: usize) -> Value {
    input.get(i).map(plain).unwrap_or(Value::Null)
}
fn text_arg(input: &[Value], i: usize) -> Result<String, String> {
    arg(input, i)
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("argument {i} is not a string"))
}

enum Verdict {
    Judged { native: Value, recorded: Value },
    Declined(String),
}

fn run(case: &Value) -> Verdict {
    let name = case["function"].as_str().unwrap_or_default();
    if case.get("tooLarge").is_some() || case.get("recorderError").is_some() {
        return Verdict::Declined(
            "the recording is incomplete (too large, or the recorder failed)".into(),
        );
    }
    if name == "corpus" || name == "corpusFromText" {
        if case.get("inputNotData").is_some()
            || case.get("stateful").is_some()
            || case.get("writes").is_some()
        {
            return Verdict::Declined("input not data, module state, or writes".into());
        }
        let recorded = match case.get("threw") {
            Some(t) => {
                json!({ "threw": { "name": plain(t)["name"], "message": plain(t)["message"] } })
            }
            None if name == "corpusFromText" => json!({ "returned": {
                "root": case["output"]["root"], "fileIndex": case["output"]["fileIndex"]["$set"] } }),
            None => json!({ "returned": "a corpus" }),
        };
        return match corpus_call(name, case) {
            Ok(native) => Verdict::Judged { native, recorded },
            Err(why) => Verdict::Declined(why),
        };
    }
    if let Some(kinds) = case.get("inputNotData").or(case.get("outputNotData")) {
        let side = if case.get("inputNotData").is_some() {
            "input"
        } else {
            "output"
        };
        return Verdict::Declined(format!(
            "{side} not data: {}",
            kinds
                .as_array()
                .map(|k| k
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", "))
                .unwrap_or_default()
        ));
    }
    if !MAPPED.iter().any(|(n, _)| *n == name) {
        return Verdict::Declined("no Rust counterpart".into());
    }
    if case.get("stateful").is_some() {
        return Verdict::Declined("module state: the answer depends on earlier calls".into());
    }
    if case.get("writes").is_some() {
        return Verdict::Declined("writes files".into());
    }
    if name == "presentExternalRoots" {
        return present_external_roots(case);
    }
    if case.get("reads").is_some() {
        return Verdict::Declined("reads the disk".into());
    }
    let input: Vec<Value> = case["input"].as_array().cloned().unwrap_or_default();
    let recorded = match case.get("threw") {
        Some(t) => json!({ "threw": { "name": plain(t)["name"], "message": plain(t)["message"] } }),
        None => json!({ "value": case.get("output").map(plain).unwrap_or(Value::Null) }),
    };
    match call(name, &input) {
        Ok(native) => Verdict::Judged { native, recorded },
        Err(why) => Verdict::Declined(why),
    }
}

#[test]
fn function_cases() {
    let started = Instant::now();
    let dir = cases_dir();
    let root = eess_root();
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
    let mut rows = Vec::new();
    let mut per: BTreeMap<String, [usize; 4]> = BTreeMap::new(); // judged, identical, differing, declined
    let mut unexplained = Vec::new();
    for file in &files {
        let doc: Value = serde_json::from_str(
            &fs::read_to_string(file)
                .expect("case file")
                .replace(TOKEN, &root),
        )
        .expect("case json");
        for case in doc["cases"].as_array().into_iter().flatten() {
            let name = case["function"].as_str().unwrap_or_default().to_string();
            let key = case["key"].as_str().unwrap_or_default().to_string();
            let tally = per.entry(name.clone()).or_default();
            let (status, detail) = match run(case) {
                Verdict::Declined(why) => {
                    known_used.saw(&key, Err(&why[..]), &|| Value::Null);
                    tally[3] += 1;
                    ("declined", json!(why))
                }
                Verdict::Judged { native, recorded } => {
                    tally[0] += 1;
                    let (a, b) = (canon(&native), canon(&recorded));
                    if a == b {
                        tally[1] += 1;
                        known_used.saw(&key, Ok(false), &|| Value::Null);
                        ("identical", Value::Null)
                    } else {
                        tally[2] += 1;
                        known_used.saw(&key, Ok(true), &|| a.clone());
                        if !known.contains_key(&key) && !known_used.is_decided(&key) {
                            unexplained.push(format!("{name} {key}"));
                        }
                        (
                            "different",
                            json!({ "native": a, "recorded": b, "known": known.get(&key) }),
                        )
                    }
                }
            };
            rows.push(json!({ "function": name, "key": key, "status": status, "detail": detail, "test": case["tests"][0] }));
        }
    }
    let seconds = started.elapsed().as_secs_f64();
    println!("{} pure-function cases", PACKAGE);
    println!(
        "{:<32} {:>6} {:>6} {:>9} {:>9} {:>9}  rust",
        "function", "cases", "judged", "identical", "differing", "declined"
    );
    for (name, [j, i, d, x]) in &per {
        let rust = MAPPED
            .iter()
            .find(|(n, _)| n == name)
            .map_or("none", |(_, r)| r);
        println!(
            "{name:<32} {:>6} {j:>6} {i:>9} {d:>9} {x:>9}  {rust}",
            j + x
        );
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
    let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
    for r in rows.iter().filter(|r| r["status"] == "declined") {
        *reasons
            .entry(
                r["detail"]
                    .as_str()
                    .unwrap_or_default()
                    .split(':')
                    .next()
                    .unwrap_or_default()
                    .to_string(),
            )
            .or_default() += 1;
    }
    println!("declined by reason: {reasons:?}");
    if let Ok(out) = std::env::var("CONFORMANCE_REPORT") {
        fs::write(
            out,
            serde_json::to_string_pretty(&json!({ "seconds": seconds, "rows": rows })).unwrap(),
        )
        .expect("report");
    }
    assert!(
        unexplained.is_empty(),
        "{} judged cases differ and are not in known-differences.json: {:?}",
        unexplained.len(),
        &unexplained[..unexplained.len().min(20)]
    );
    known_used.check(true);
}
