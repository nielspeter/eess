//! The questions the eess-md tests ask a builder without running it, replayed natively
//! (`native/conformance/cases/queries/eess-md/`, schema `eess-query-cases/1`, recorded by
//! `proto/conformance/record/md-query-setup.mjs`): `.select({ label, identify })` and a builder step
//! that throws, each with the builder as data, its corpus, and eess-md's answer. The selected elements
//! are compared as data, every field eess-md's element object holds (its document by relPath, file and
//! frozen), the label, and what a refusal threw (name and first line); a member whose value is
//! `undefined` counts as absent. `src/queries.rs` answers.
//!
//! Every case's corpus is staged as `md_cases.rs` stages it (the case reader below is its copy). A
//! case is judged, or declined with a reason (a hand-written function in the selection's elements,
//! a builder this layer does not read). A judged case that differs fails the test unless
//! `known-differences.json` (beside the cases: `{ "cases": { "<file stem>#<key>": "<cause>" } }`)
//! names it. Recorded answers are never edited.
//!
//!   cargo test -p eess-md-native --test query_cases -- --nocapture
//!   QUERY_CASES=<dir>, EESS_ROOT=<clone>, CONFORMANCE_REPORT=<file> (every case's verdict as JSON),
//!   QUERY_ONLY=<file stem#key> (one case)
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use serde_json::{Map, Value, json};

#[path = "../../../conformance/replay/known.rs"]
mod known;

use eess_md_native::corpus_load::{self, Corpus, Options, Refused};
use eess_md_native::judge::{Given, Held};
use eess_md_native::queries::{self, Answer};

const TOKEN: &str = "<EESS>";

fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}
fn env_path(key: &str, default: &str) -> PathBuf {
    std::env::var(key)
        .map(PathBuf::from)
        .unwrap_or_else(|_| here().join(default))
}

// ---------------------------------------------------------------- sha1 (the recorder's document check)
fn sha1(data: &[u8]) -> String {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5A827999),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let t = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(*wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = t;
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e]) {
            *x = x.wrapping_add(y);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

// ---------------------------------------------------------------- the case reader (P0a)
/// A case's corpus, loaded natively: the corpus, and the root the recording names it by.
struct Staged {
    corpus: Corpus,
    /// `readCorpusFile`'s texts: a text corpus's map, a temporary folder's recorded files. `None`
    /// is a corpus on disk, read there.
    texts: Option<HashMap<String, String>>,
    /// Files of a temporary folder whose text the recorder did not carry.
    #[expect(
        dead_code,
        reason = "kept as md_cases.rs reads it: a query reads no file outside the corpus's documents"
    )]
    unread: Vec<String>,
}

/// Why a corpus has no native stand-in: it cannot be staged (declined), or the native loader
/// answers it differently from the recording (a difference of the case reader).
#[derive(Clone)]
enum StageFault {
    Declined(String),
    Differs(String),
}

fn strings_of(v: Option<&Value>, what: &str) -> Result<Option<Vec<String>>, StageFault> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(a)) => a
            .iter()
            .map(|x| {
                x.as_str().map(str::to_string).ok_or_else(|| {
                    StageFault::Declined(format!(
                        "corpus option `{what}` holds a value that is not a string"
                    ))
                })
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Some),
        Some(_) => Err(StageFault::Declined(format!(
            "corpus option `{what}` is not an array of strings"
        ))),
    }
}

const CORPUS_OPTIONS: [&str; 7] = [
    "roots",
    "frozen",
    "ignore",
    "expectEmptyRoots",
    "expectEmptyFrozen",
    "cwd",
    "root",
];

fn options_of(o: &Value) -> Result<Options, StageFault> {
    if let Some(k) = o
        .as_object()
        .and_then(|m| m.keys().find(|k| !CORPUS_OPTIONS.contains(&k.as_str())))
    {
        return Err(StageFault::Declined(format!(
            "a corpus option the loader does not read: `{k}`"
        )));
    }
    Ok(Options {
        words: eess_kernel::words::Words::default(),
        roots: strings_of(o.get("roots"), "roots")?,
        frozen: strings_of(o.get("frozen"), "frozen")?,
        ignore: strings_of(o.get("ignore"), "ignore")?.unwrap_or_default(),
        expect_empty_roots: strings_of(o.get("expectEmptyRoots"), "expectEmptyRoots")?
            .unwrap_or_default(),
        expect_empty_frozen: strings_of(o.get("expectEmptyFrozen"), "expectEmptyFrozen")?
            .unwrap_or_default(),
    })
}

fn stage(c: &Value, eess: &str) -> Result<Staged, StageFault> {
    let untoken = |s: &str| s.replace(TOKEN, eess);
    let declined = |s: &str| StageFault::Declined(s.to_string());
    let recorded_root = untoken(
        c["root"]
            .as_str()
            .ok_or_else(|| declined("a corpus with no root"))?,
    );
    if c.get("handBuilt").is_some() || c.get("made").is_none() {
        return Err(declined(
            "a corpus built by hand (no corpus()/corpusFromText() call)",
        ));
    }
    let made = &c["made"];
    let kind = c["kind"].as_str().unwrap_or("");
    let mut texts: Option<HashMap<String, String>> = None;
    let loaded: Result<Corpus, Refused> = match kind {
        "disk" => {
            let o = &made["args"][0];
            let cwd = untoken(
                o["cwd"]
                    .as_str()
                    .ok_or_else(|| declined("a disk corpus without cwd (process.cwd())"))?,
            );
            if cwd != recorded_root {
                return Err(declined("a disk corpus whose root is not its cwd"));
            }
            // Tracked files by reference: each document must be the text the recording read.
            for d in c["documents"].as_array().into_iter().flatten() {
                let rel = d["relPath"].as_str().unwrap_or("");
                let bytes = fs::read(format!("{recorded_root}/{rel}"))
                    .map_err(|_| declined("a document of the recording is gone from the clone"))?;
                if d["sha1"].as_str() != Some(sha1(&bytes).as_str()) {
                    return Err(declined(
                        "a document of the recording has changed in the clone (sha1)",
                    ));
                }
            }
            corpus_load::corpus(&cwd, &options_of(o)?)
        }
        "text" => {
            let Some(map) = made["args"][0].as_object() else {
                return Err(declined("a text corpus whose map is not data"));
            };
            let files: Vec<(String, String)> = map
                .iter()
                .map(|(k, v)| (k.clone(), untoken(v.as_str().unwrap_or(""))))
                .collect();
            if map.values().any(|v| !v.is_string()) {
                return Err(declined(
                    "a text corpus whose map holds a value that is not text",
                ));
            }
            let o = made["args"].get(1).cloned().unwrap_or(Value::Null);
            let root = o.get("root").and_then(Value::as_str).map(untoken);
            texts = Some(files.iter().cloned().collect());
            corpus_load::corpus_from_text(&files, root.as_deref(), &options_of(&o)?)
        }
        "files" => {
            if c.get("unread").is_some() {
                let unread: Vec<&str> = c["unread"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect();
                if c["documents"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|d| unread.contains(&d["relPath"].as_str().unwrap_or("")))
                {
                    return Err(declined("the recorder did not carry a document's text"));
                }
            }
            let o = &made["args"][0];
            if o.get("cwd").and_then(Value::as_str).map(untoken).as_deref()
                != Some(recorded_root.as_str())
            {
                return Err(declined(
                    "a temporary-folder corpus whose root is not its cwd",
                ));
            }
            let map = c["files"].as_object().cloned().unwrap_or_default();
            let own: HashMap<&str, &str> = c["documents"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|d| Some((d["relPath"].as_str()?, d["text"].as_str()?)))
                .collect();
            let index: Vec<String> = c["fileIndex"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect();
            let read = |rel: &str| {
                own.get(rel)
                    .map(|t| untoken(t))
                    .or_else(|| map.get(rel).and_then(Value::as_str).map(untoken))
                    .unwrap_or_default()
            };
            let options = options_of(o)?;
            let roots = options.roots.clone().unwrap_or_default();
            let mut all: HashMap<String, String> = map
                .iter()
                .filter_map(|(k, v)| Some((k.clone(), untoken(v.as_str()?))))
                .collect();
            all.extend(own.iter().map(|(k, v)| (k.to_string(), untoken(v))));
            texts = Some(all);
            corpus_load::assemble(
                &recorded_root,
                corpus_load::walk_order(&index),
                &read,
                &roots,
                &options,
            )
        }
        other => return Err(declined(&format!("a corpus of kind `{other}`"))),
    };
    let corpus = match loaded {
        Ok(c) => c,
        Err(Refused::Config(m)) => {
            return Err(StageFault::Differs(format!(
                "the native loader refuses a corpus the recording loaded: {m}"
            )));
        }
        Err(Refused::Unreadable(m)) => return Err(declined(&m)),
    };
    if corpus.root != recorded_root {
        return Err(StageFault::Differs(format!(
            "root: native {} recorded {recorded_root}",
            corpus.root
        )));
    }
    let native: Vec<(String, bool)> = corpus
        .documents
        .iter()
        .map(|d| (d.rel.clone(), d.frozen))
        .collect();
    let recorded: Vec<(String, bool)> = c["documents"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|d| {
            (
                d["relPath"].as_str().unwrap_or("").to_string(),
                d["frozen"] == true,
            )
        })
        .collect();
    if native != recorded {
        let first = native
            .iter()
            .zip(&recorded)
            .position(|(a, b)| a != b)
            .unwrap_or(native.len().min(recorded.len()));
        return Err(StageFault::Differs(format!(
            "documents: native {} recorded {}; first difference at {first}: native {:?} recorded {:?}",
            native.len(),
            recorded.len(),
            native.get(first),
            recorded.get(first)
        )));
    }
    if kind == "disk" && c["fileIndexSize"].as_u64() != Some(corpus.file_index.len() as u64) {
        return Err(declined(
            "the clone's file index has changed since the recording",
        ));
    }
    let unread = c["unread"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(str::to_string))
        .collect();
    Ok(Staged {
        corpus,
        texts,
        unread,
    })
}

// ---------------------------------------------------------------- the queries
/// Every string of a native answer with the clone's root written `<EESS>`, as the recorder writes it.
fn tokenized(v: &Value, eess: &str) -> Value {
    match v {
        Value::String(s) => Value::String(s.replace(eess, TOKEN)),
        Value::Array(a) => Value::Array(a.iter().map(|x| tokenized(x, eess)).collect()),
        Value::Object(o) => Value::Object(
            o.iter()
                .map(|(k, x)| (k.clone(), tokenized(x, eess)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// An answer as compared: a member whose value is `undefined` is the member absent (an element object
/// that sets `urlStart: undefined` and one that leaves it out are the same answer to a test).
fn plain(v: &Value) -> Value {
    match v {
        Value::Array(a) => Value::Array(a.iter().map(plain).collect()),
        Value::Object(o) => Value::Object(
            o.iter()
                .filter(|(_, x)| x.get("$undefined") != Some(&Value::Bool(true)))
                .map(|(k, x)| (k.clone(), plain(x)))
                .collect(),
        ),
        other => other.clone(),
    }
}

enum Verdict {
    Judged { native: Value, recorded: Value },
    Declined(String),
}

fn judge(case: &Value, held: &HashMap<String, Result<Held, String>>, eess: &str) -> Verdict {
    if let Some(nd) = case.get("outputNotData") {
        return Verdict::Declined(format!(
            "output not data: {}",
            nd.as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let ids: Vec<&str> = case["corpora"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let recorded = match case.get("threw") {
        Some(t) => json!({ "threw": t }),
        None => json!({ "output": case["output"] }),
    };
    let args = case["args"].as_array().cloned().unwrap_or_default();
    let function = case["function"].as_str().unwrap_or("");
    let answer = match ids.as_slice() {
        // A predicate asked of an element the test holds: the element is the input, whole.
        [] => queries::answer_element(function, &case["plan"], &args),
        [id] => match held.get(*id) {
            Some(Ok(h)) => queries::answer(function, &case["plan"], &args, h),
            Some(Err(why)) => return Verdict::Declined(why.clone()),
            None => return Verdict::Declined("a corpus the file does not carry".into()),
        },
        _ => return Verdict::Declined(format!("a query over {} corpora", ids.len())),
    };
    match answer {
        Answer::Declined(why) => Verdict::Declined(why),
        Answer::Output(v) => Verdict::Judged {
            native: json!({ "output": tokenized(&v, eess) }),
            recorded,
        },
        Answer::Threw(t) => Verdict::Judged {
            native: json!({ "threw": t.replace(eess, TOKEN) }),
            recorded,
        },
    }
}

#[test]
fn query_cases() {
    let started = Instant::now();
    let dir = env_path("QUERY_CASES", "../../conformance/cases/queries/eess-md");
    let eess = std::env::var("EESS_ROOT").unwrap_or_else(|_| {
        fs::canonicalize(here().join("../../../native/eess-stock"))
            .map(|p| p.display().to_string())
            .unwrap_or_default()
    });
    let only = std::env::var("QUERY_ONLY").ok();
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
    // judged, identical, differing, declined
    let mut per: BTreeMap<String, [usize; 4]> = BTreeMap::new();
    let mut unexplained = Vec::new();
    for file in &files {
        let stem = file.file_stem().unwrap().to_string_lossy().to_string();
        let doc: Value =
            serde_json::from_str(&fs::read_to_string(file).expect("case file")).expect("case json");
        let mut held: HashMap<String, Result<Held, String>> = HashMap::new();
        for (id, c) in doc["corpora"].as_object().into_iter().flatten() {
            let h = match stage(c, &eess) {
                Ok(s) => Held::new(Given {
                    corpus: s.corpus,
                    texts: s.texts.map(eess_md_native::judge::file_texts),
                })
                .map_err(|why| format!("the native layer cannot hold the corpus: {why}")),
                Err(StageFault::Declined(why)) => Err(why),
                Err(StageFault::Differs(why)) => {
                    Err(format!("the corpus stages differently: {why}"))
                }
            };
            held.insert(id.clone(), h);
        }
        for case in doc["cases"].as_array().into_iter().flatten() {
            let name = case["function"].as_str().unwrap_or_default().to_string();
            let key = case["key"].as_str().unwrap_or_default().to_string();
            let id = format!("{stem}#{key}");
            if only.as_ref().is_some_and(|o| o != &id) {
                continue;
            }
            let builder = case["plan"]["chain"][0]["name"]
                .as_str()
                .unwrap_or("?")
                .to_string();
            let tally = per.entry(format!("{name} {builder}")).or_default();
            let (status, detail) = match judge(case, &held, &eess) {
                Verdict::Declined(why) => {
                    tally[3] += 1;
                    ("declined", json!(why))
                }
                Verdict::Judged { native, recorded } => {
                    tally[0] += 1;
                    let (native, recorded) = (plain(&native), plain(&recorded));
                    if native == recorded {
                        tally[1] += 1;
                        ("identical", Value::Null)
                    } else {
                        tally[2] += 1;
                        if !known.contains_key(&id) && !known_used.is_decided(&id) {
                            unexplained.push(id.clone());
                        }
                        if only.is_some() {
                            println!(
                                "native   {}\nrecorded {}",
                                serde_json::to_string(&native).unwrap(),
                                serde_json::to_string(&recorded).unwrap()
                            );
                        }
                        (
                            "different",
                            json!({ "native": native, "recorded": recorded, "known": known.get(&id) }),
                        )
                    }
                }
            };
            known_used.saw(
                &id,
                match status {
                    "identical" => Ok(false),
                    "different" => Ok(true),
                    _ => Err(detail.as_str().unwrap_or(status)),
                },
                &|| detail["native"].clone(),
            );
            rows.push(json!({ "function": name, "key": key, "file": stem, "status": status, "detail": detail, "test": case["tests"][0] }));
        }
    }
    let seconds = started.elapsed().as_secs_f64();
    println!("eess-md builder-query cases");
    println!(
        "{:<36} {:>6} {:>6} {:>9} {:>9} {:>9}",
        "query builder", "cases", "judged", "identical", "differing", "declined"
    );
    for (name, [j, i, d, x]) in &per {
        println!("{name:<36} {:>6} {j:>6} {i:>9} {d:>9} {x:>9}", j + x);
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
            .entry(r["detail"].as_str().unwrap_or_default().to_string())
            .or_default() += 1;
    }
    println!("declined by reason: {reasons:#?}");
    for r in rows.iter().filter(|r| r["status"] == "different") {
        println!("differs: {}#{} {}", r["file"], r["key"], r["test"]["test"]);
    }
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
    known_used.check(only.is_none());
}
