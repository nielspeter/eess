//! The recorded eess-md rule executions (`native/conformance/cases/eess-md/`, schema
//! `eess-md-conformance/0`, recorded by `native/conformance/md-spike/setup.mjs`), replayed natively.
//!
//! Every case's corpus is staged from what the case carries (the case reader): a corpus of tracked
//! files under the clone is read there, each document checked against its recorded sha1; a text
//! corpus is rebuilt from its text map by `corpusFromText`, its root named by the map's content; a
//! corpus of a temporary folder is rebuilt from its recorded texts and file index. The native
//! `corpus()`/`corpusFromText()` (`corpus_load.rs`) loads each, refusals included, and must load the
//! documents, in the order and with the frozen flags, the recording has.
//!
//! A case whose preset or rule has a native path is then run and compared on every field of every
//! finding (the seventeen the recorder writes), `examined` where recorded, what it threw, and
//! `ledgerStats`' output. A builder rule (`links()`, `docs()`, `sections()`, `pointers()`,
//! `taskItems()`, `mentions()`, `terms()`, `fields()`) and the `adrEnforcement` preset are read from
//! their recorded chains into the native builder layer (`link_rule.rs`, `docs_rule.rs`, … over
//! `corpus_rule.rs` and `builder.rs`) and compared the same way, with the receipt's `declaredEmpty`,
//! `sourceEmpty` and `deadGlob` too, and what a rule threw when it ran; a corpus reads a file it did
//! not load from the case's own texts, as eess-md's `readCorpusFile` does. A hand-written function is
//! read only where its text is one of the stand-ins of `stand_in.rs`, by exact text. A `codeBlocks()`
//! rule is judged through the library's judging entry (`judge::judge`), the host's
//! `parseCodeBlocks` stood in for where the recorded parser is one of eess-md's own tests' (by its
//! exact source text: `host_parsed`). Every other case
//! is declined, counted by reason. A judged case that differs fails the test unless
//! `known-differences.json` names it with its cause. Recorded answers are never edited.
//!
//!   cargo test -p eess-md-native --test md_cases -- --nocapture
//!   MD_CASES=<dir>, EESS_ROOT=<clone>, MD_ACCEPTANCE=<acceptance.json>, CONFORMANCE_REPORT=<file>,
//!   MD_ONLY=<file#key> (one case)
#![expect(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use serde_json::{Map, Value, json};

#[path = "../../../conformance/replay/known.rs"]
mod known;

use eess_md_native::builder::{self, Excluded, Meta};
use eess_md_native::corpus_load::{self, Corpus, Options, Refused};
use eess_md_native::ledger::Doc;
use eess_md_native::ledger_findings::V;
use eess_md_native::ledger_preset::{self, Answer, Refusal};
use std::rc::Rc;

use eess_kernel::filters::Silence;
use eess_kernel::report::ReportMode;
use eess_kernel::words::TYPESCRIPT;
use eess_md_native::adr_rule::{self, AdrOptions, Answer as AdrAnswer};
use eess_md_native::agree_rule::{
    self, Direction, Field, FolderAgreement, FolderGroup, HaveField, PathAgreement,
};
use eess_md_native::builder::RunError;
use eess_md_native::corpus_rule::{NameOf, Pat, Pred, SectionDecl};
use eess_md_native::docs::FieldSpec;
use eess_md_native::docs_rule::{self, DocCond, DocLeaf, DocProp, DocRule};
use eess_md_native::fields::{Cut, Form};
use eess_md_native::lift::{Lift, Satisfying};
use eess_md_native::link_rule::{
    Condition, LiftLeaf, LinkRule, MdCorpus, Predicate, ResolveOptions, SectionName,
};
use eess_md_native::mention_fix::MentionFix;
use eess_md_native::mentions_rule::{self, MentionCond, MentionLeaf, MentionRule};
use eess_md_native::pointers_rule::{
    self, PointerCond, PointerLeaf, PointerRule, ResolveOptions as PointerResolveOptions,
};
use eess_md_native::sections_rule::{self, Holding, SectionCond, SectionLeaf, SectionRule};
use eess_md_native::stand_in;
use eess_md_native::tasks_rule::{self, TaskCond, TaskLeaf, TaskRule};
use eess_md_native::terms_rule::{
    self, Allowed as TermAllowed, Source as TermSource, TermCond, TermLeaf, TermRule,
    VocabularyOptions,
};

const TOKEN: &str = "<EESS>";
const FIELDS: [&str; 17] = [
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
    "measuredUnit",
    "relatedFiles",
    "identity",
    "fix",
];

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
    unread: Vec<String>,
    /// The stock bugs the native release fixes that this corpus's recorded call meets, so it is
    /// staged as the call a user writes to keep stock's reading (finding 6089): eess bug 0497 (no
    /// `frozen` named, stock's default globs named), eess bug 0478 (a root with files but no
    /// Markdown, named in `expectEmptyRoots`). Each such corpus is listed in
    /// `known-differences.json` `corpora`.
    intended: Vec<&'static str>,
}

/// Stock 8595143's default `frozen` globs, which the native release does not have (eess bug 0497).
const STOCK_FROZEN: [&str; 2] = ["**/completed/**", "**/archived/**"];

/// The options a user writes to keep what stock 8595143 read from `options`, where the native
/// loader answers `loaded` otherwise because of a stock bug the native release fixes (finding
/// 6089), and the bugs it meets; `None` when it meets none.
fn stock_equivalent(
    options: &Options,
    loaded: &Result<Corpus, Refused>,
) -> Option<(Options, &'static str)> {
    match loaded {
        // eess bug 0478: the roots refused for holding files but no Markdown are declared.
        Err(Refused::Config(m)) if m.contains("matches files but no Markdown document") => {
            let roots: Vec<String> = m
                .split('\'')
                .collect::<Vec<_>>()
                .windows(2)
                .filter(|w| w[1].starts_with(" matches files but no Markdown document"))
                .map(|w| w[0].to_string())
                .collect();
            let mut o = options.clone();
            o.expect_empty_roots.extend(roots);
            Some((o, "0478"))
        }
        // eess bug 0497: no `frozen` named, which stock read as its two default globs; named, each
        // that marks no document is declared in `expectEmptyFrozen`, as the loader asks.
        Ok(c) if options.frozen.is_none() => {
            let globs: Vec<eess_kernel::glob::Glob> = STOCK_FROZEN
                .iter()
                .filter_map(|g| eess_kernel::glob::Glob::negatable(g, false).ok())
                .collect();
            let marks =
                |g: &eess_kernel::glob::Glob| c.documents.iter().any(|d| g.is_match(&d.rel));
            if !globs.iter().any(marks) {
                return None;
            }
            let mut o = options.clone();
            o.frozen = Some(STOCK_FROZEN.iter().map(|g| (*g).to_string()).collect());
            o.expect_empty_frozen.extend(
                STOCK_FROZEN
                    .iter()
                    .zip(&globs)
                    .filter(|(_, g)| !marks(g))
                    .map(|(g, _)| (*g).to_string()),
            );
            Some((o, "0497"))
        }
        _ => None,
    }
}

/// Why a corpus has no native stand-in: it cannot be staged (declined), or the native loader
/// answers it differently from the recording (a difference of the case reader).
#[derive(Clone)]
enum StageFault {
    Declined(String),
    Differs(String),
}

/// The verdict on a case whose corpus could not be staged as recorded.
fn unstaged(fault: &StageFault) -> Verdict {
    match fault {
        StageFault::Declined(why) => Verdict::Declined(format!("corpus: {why}")),
        StageFault::Differs(why) => {
            Verdict::Differs(format!("corpus: {why}"), json!({ "corpus": why }))
        }
    }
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
    let loaded: (Result<Corpus, Refused>, Vec<&'static str>) = match kind {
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
            let options = options_of(o)?;
            staged_load(&options, &|o: &Options| corpus_load::corpus(&cwd, o))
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
            let options = options_of(&o)?;
            staged_load(&options, &|o: &Options| {
                corpus_load::corpus_from_text(&files, root.as_deref(), o)
            })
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
            staged_load(&options, &|o: &Options| {
                corpus_load::assemble(
                    &recorded_root,
                    corpus_load::walk_order(&index),
                    &read,
                    &roots,
                    o,
                )
            })
        }
        other => return Err(declined(&format!("a corpus of kind `{other}`"))),
    };
    let (loaded, intended) = loaded;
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
        intended,
    })
}

/// The corpus `load` makes of the recorded `options`, or, where that meets a stock bug the native
/// release fixes, of the options a user writes to keep stock's reading ([`stock_equivalent`]), with
/// the bugs it met.
fn staged_load(
    options: &Options,
    load: &dyn Fn(&Options) -> Result<Corpus, Refused>,
) -> (Result<Corpus, Refused>, Vec<&'static str>) {
    let mut options = options.clone();
    let mut loaded = load(&options);
    let mut intended = Vec::new();
    // A refusal of a root with no Markdown comes first; the frozen flags are read once it loads.
    while let Some((equivalent, bug)) = stock_equivalent(&options, &loaded) {
        if intended.contains(&bug) {
            break;
        }
        intended.push(bug);
        options = equivalent;
        loaded = load(&options);
    }
    (loaded, intended)
}

// ---------------------------------------------------------------- the presets
/// A finding as the recorder writes it, the clone's path tokenized.
fn finding(v: &V, eess: &str) -> Value {
    let t = |s: &str| s.replace(eess, TOKEN);
    let opt = |s: &Option<String>| s.as_deref().map_or(Value::Null, |s| json!(t(s)));
    json!({
        "rule": t(&v.rule), "ruleId": opt(&v.rule_id), "severity": v.severity.map(|s| s.as_str()),
        "element": t(&v.element), "file": if v.file.is_empty() { Value::Null } else { json!(t(&v.file)) },
        "line": if v.file.is_empty() { Value::Null } else { json!(v.line) },
        "kind": if v.bypass { "configuration" } else { "violation" }, "message": t(&v.message),
        "because": opt(&v.because), "suggestion": opt(&v.suggestion), "docs": opt(&v.docs), "codeFrame": opt(&v.code_frame),
        // The ledger's findings carry none of these; the comparison still reads them.
        "measured": null, "measuredUnit": null, "relatedFiles": null, "identity": null, "fix": null,
    })
}

/// The first field that differs, or `None` when every finding agrees in order.
fn compare_findings(native: &[Value], recorded: &[Value]) -> Option<String> {
    if native.len() != recorded.len() {
        return Some(format!(
            "{} findings, recorded {}",
            native.len(),
            recorded.len()
        ));
    }
    for (i, (n, r)) in native.iter().zip(recorded).enumerate() {
        for f in FIELDS {
            if n[f] != r[f] {
                return Some(format!(
                    "finding {i} `{f}`: native {} recorded {}",
                    n[f], r[f]
                ));
            }
        }
        if let Some(extra) = r
            .as_object()
            .and_then(|m| m.keys().find(|k| !FIELDS.contains(&k.as_str())))
        {
            return Some(format!(
                "finding {i} has a field this runner does not compare: `{extra}`"
            ));
        }
    }
    None
}

/// The recorder's `threw`: `<name>: <first line of the message, 300 UTF-16 units>`.
fn threw(name: &str, message: &str) -> String {
    let first: Vec<u16> = message
        .split('\n')
        .next()
        .unwrap_or("")
        .encode_utf16()
        .take(300)
        .collect();
    format!("{name}: {}", String::from_utf16_lossy(&first))
}

enum Verdict {
    Identical,
    /// Why, and native's answer as compared (what a decided answer pins, finding 6127).
    Differs(String, Value),
    Declined(String),
}

fn judge_preset(case: &Value, staged: &Staged, eess: &str) -> Verdict {
    let step = &case["plan"]["chain"][0];
    let name = step["name"].as_str().unwrap_or("");
    let options = step["args"].get(1).cloned().unwrap_or(Value::Null);
    if step["args"].as_array().is_some_and(|a| a.len() > 2) {
        return Verdict::Declined(format!("{name}: more arguments than the preset takes"));
    }
    let docs: Vec<Doc> = staged
        .corpus
        .documents
        .iter()
        .map(|d| Doc::load(&staged.corpus.root, d.rel.clone(), d.text.clone()))
        .collect();
    let tok = |s: &str| s.replace(eess, TOKEN);
    let recorded_threw = case["threw"].as_str();
    let refusal = |r: Refusal| match r {
        Refusal::Config(m) => {
            let native = tok(&threw("ArchConfigError", &m));
            match recorded_threw {
                Some(t) if t == native && case["findings"].is_null() => Verdict::Identical,
                _ => Verdict::Differs(
                    format!(
                        "native refuses ({native}); recorded {}",
                        recorded_threw.unwrap_or("no refusal")
                    ),
                    json!({ "threw": native }),
                ),
            }
        }
        Refusal::Unsupported(why) => Verdict::Declined(format!("{name}: {why}")),
    };
    if name == "ledgerStats" {
        return match ledger_preset::ledger_stats(&docs, &options, &TYPESCRIPT) {
            Err(r) => refusal(r),
            Ok(s) => {
                let got = json!({ "scanned": s.scanned, "withReadableState": s.with_readable_state, "unreadableState": s.unreadable_state, "doneItems": s.done_items });
                if recorded_threw.is_some() {
                    Verdict::Differs(
                        format!(
                            "native returns {got}; recorded threw {}",
                            recorded_threw.unwrap_or("")
                        ),
                        json!({ "output": got }),
                    )
                } else if got == case["output"] {
                    Verdict::Identical
                } else {
                    Verdict::Differs(
                        format!("output: native {got} recorded {}", case["output"]),
                        json!({ "output": got }),
                    )
                }
            }
        };
    }
    let texts = |file: &str| docs.iter().find(|d| d.file == file).map(|d| d.text.clone());
    let answer = match ledger_preset::honesty_at_close(&docs, &options, &TYPESCRIPT, &texts) {
        Err(r) => return refusal(r),
        Ok(a) => a,
    };
    let recorded: Vec<Value> = case["findings"].as_array().cloned().unwrap_or_default();
    let (native, examined, native_threw) = match &answer {
        Answer::Returned(r) => (
            r.v.iter().map(|v| finding(v, eess)).collect::<Vec<_>>(),
            Some(r.examined),
            None,
        ),
        Answer::Threw(v, message) => (
            v.iter().map(|v| finding(v, eess)).collect(),
            None,
            Some(threw("ArchRuleError", message)),
        ),
    };
    let whole = json!({ "threw": native_threw, "findings": native, "examined": examined });
    if case["findings"].is_null() {
        return Verdict::Differs(
            format!(
                "native reports {} findings; recorded threw before reporting: {}",
                native.len(),
                recorded_threw.unwrap_or("")
            ),
            whole,
        );
    }
    if native_threw.as_deref() != recorded_threw {
        return Verdict::Differs(
            format!("threw: native {native_threw:?} recorded {recorded_threw:?}"),
            whole,
        );
    }
    if let Some(why) = compare_findings(&native, &recorded) {
        return Verdict::Differs(why, whole);
    }
    match (examined, case["examined"].as_u64()) {
        (Some(n), Some(r)) if n != r => {
            Verdict::Differs(format!("examined: native {n} recorded {r}"), whole)
        }
        (None, Some(r)) => Verdict::Differs(format!("examined: native none recorded {r}"), whole),
        _ => Verdict::Identical,
    }
}

/// A case's verdict; a case holding a hand-written function the stand-ins do not know is declined
/// under that one reason, whatever else the reader stopped at.
fn judge(
    case: &Value,
    corpora: &HashMap<String, Result<Staged, StageFault>>,
    eess: &str,
) -> Verdict {
    let verdict = judge_case(case, corpora, eess);
    match (
        &verdict,
        case.get("notData").is_some() && !stand_in::all_known(&case["plan"]),
    ) {
        (Verdict::Declined(_), true) => {
            let entry = case["plan"]["chain"][0]["name"].as_str().unwrap_or("");
            Verdict::Declined(match entry {
                "codeBlocks" => "codeBlocks(): a hand-written code-block parser (stays with Node)".into(),
                "rows" | "correspondence" => format!("{entry}(): a hand-written function (stays with Node, with the builder)"),
                _ => "a hand-written function whose text is not one of the stand-ins (stays with Node)".into(),
            })
        }
        _ => verdict,
    }
}

/// What a case needs that this runner has.
fn judge_case(
    case: &Value,
    corpora: &HashMap<String, Result<Staged, StageFault>>,
    eess: &str,
) -> Verdict {
    // The chain's arguments name the clone by its token, as the findings do.
    let untokened: Value = serde_json::from_str(
        &serde_json::to_string(&case["plan"]["chain"])
            .unwrap_or_default()
            .replace(TOKEN, eess),
    )
    .unwrap_or(Value::Null);
    let Some(chain) = untokened.as_array() else {
        return Verdict::Declined("the rule's making was not recorded".into());
    };
    let entry = chain.first().and_then(|s| s["name"].as_str()).unwrap_or("");
    let ids: Vec<&str> = case["corpora"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let staged = |id: &str| corpora.get(id).expect("staged");
    if case["kind"] == "preset" {
        if entry == "adrEnforcement" {
            let [id] = ids.as_slice() else {
                return Verdict::Declined(format!("{entry}: {} corpora", ids.len()));
            };
            return match staged(id) {
                Ok(s) => judge_adr(case, chain, s, eess),
                Err(fault) => unstaged(fault),
            };
        }
        let [id] = ids.as_slice() else {
            return Verdict::Declined(format!("{entry}: {} corpora", ids.len()));
        };
        return match staged(id) {
            Ok(s) => judge_preset(case, s, eess),
            Err(fault) => unstaged(fault),
        };
    }
    if case["kind"] == "rule" && entry == "links" {
        let [id] = ids.as_slice() else {
            return Verdict::Declined(format!("links(): {} corpora", ids.len()));
        };
        return match staged(id) {
            Ok(s) => judge_links(case, chain, s, eess),
            Err(fault) => unstaged(fault),
        };
    }
    if case["kind"] == "rule" && entry == "codeBlocks" {
        let [id] = ids.as_slice() else {
            return Verdict::Declined(format!("codeBlocks(): {} corpora", ids.len()));
        };
        return match staged(id) {
            Ok(s) => judge_code_blocks(case, chain, s, eess),
            Err(fault) => unstaged(fault),
        };
    }
    let judge_one: Option<JudgeOne> = match entry {
        "docs" => Some(judge_docs),
        "sections" => Some(judge_sections),
        "pointers" => Some(judge_pointers),
        "taskItems" => Some(judge_tasks),
        "mentions" => Some(judge_mentions),
        "terms" | "fields" => Some(judge_terms),
        "rows" => Some(judge_rows),
        _ => None,
    };
    if let (true, Some(judge_one)) = (case["kind"] == "rule", judge_one) {
        let [id] = ids.as_slice() else {
            return Verdict::Declined(format!("{entry}(): {} corpora", ids.len()));
        };
        return match staged(id) {
            Ok(s) => judge_one(case, chain, s, eess),
            Err(fault) => unstaged(fault),
        };
    }
    Verdict::Declined(format!(
        "a builder rule, {entry}(): no native builder layer yet"
    ))
}

// ---------------------------------------------------------------- the builder rules (P0b, P3)
/// A recorded `RegExp` (`{ regex, flags }`) or a string.
fn text_or_pattern(v: &Value) -> Option<Result<String, (String, String)>> {
    if let Some(s) = v.as_str() {
        return Some(Ok(s.to_string()));
    }
    let o = v.as_object()?;
    if o.len() != 2 {
        return None;
    }
    Some(Err((
        o.get("regex")?.as_str()?.to_string(),
        o.get("flags")?.as_str()?.to_string(),
    )))
}

/// `LinkResolveOptions` as recorded; `Err` names what this reader does not take.
fn resolve_options(args: &[Value]) -> Result<ResolveOptions, String> {
    let mut o = ResolveOptions::default();
    let v = match args {
        [] | [Value::Null] => return Ok(o),
        [v @ Value::Object(_)] => v,
        _ => return Err("options that are not one object".into()),
    };
    for (k, x) in v.as_object().unwrap() {
        match (k.as_str(), x) {
            ("tryExtensions", Value::Array(a)) => {
                o.try_extensions = a
                    .iter()
                    .map(|e| {
                        e.as_str()
                            .map(str::to_string)
                            .ok_or("a tryExtensions entry that is not text")
                    })
                    .collect::<Result<_, _>>()?
            }
            ("tryIndex", Value::String(s)) => o.try_index = Some(s.clone()),
            ("rootDir", Value::String(s)) => o.root_dir = Some(s.clone()),
            ("resolveDirectories", Value::Bool(b)) => o.resolve_directories = *b,
            (_, Value::Null) => {}
            (k, _) => return Err(format!("the resolve option `{k}`")),
        }
    }
    Ok(o)
}

/// A chain word the terminal owns (`.because()`, `.rule()`, `.excluding()`, `.expectEmpty()`,
/// `.expectNonEmpty()`, `.that()`, `.should()`, `.and()`, `.andShould()`): `Ok(true)` when it was one.
fn terminal_word(t: &mut builder::Terminal, name: &str, args: &[Value]) -> Result<bool, String> {
    match name {
        "that" => t.that(),
        "and" | "andShould" => {}
        "should" => t.should(),
        "because" => match args {
            [Value::String(s)] => t.because(s),
            _ => return Err("`.because()` with arguments this reader does not take".into()),
        },
        "rule" => {
            let [Value::Object(m)] = args else {
                return Err("`.rule()` without one object".into());
            };
            let mut meta = Meta::default();
            for (k, v) in m {
                let text = v.as_str().map(str::to_string);
                match k.as_str() {
                    "id" => meta.id = text,
                    "because" => meta.because = text,
                    "suggestion" => meta.suggestion = text,
                    "docs" => meta.docs = text,
                    other => return Err(format!("`.rule()` with `{other}`")),
                }
            }
            t.rule(meta);
        }
        "excluding" => {
            let mut patterns = Vec::new();
            for a in args {
                patterns.push(match text_or_pattern(a) {
                    Some(Ok(s)) => (Excluded::Text(s), Silence::Plain),
                    Some(Err((source, flags))) => {
                        (Excluded::Pattern { source, flags }, Silence::Plain)
                    }
                    None => return Err("`.excluding()` with an argument that is neither text nor a pattern (silent())".into()),
                });
            }
            t.excluding(patterns);
        }
        "expectEmpty" => t.expect_empty = Some(true),
        "expectNonEmpty" => t.expect_empty = Some(false),
        _ => return Ok(false),
    }
    Ok(true)
}

/// A recorded pattern, compiled; a string or anything else is `None`.
fn pat_of(v: &Value) -> Option<Pat> {
    match text_or_pattern(v)? {
        Err((source, flags)) => {
            Some(Pat::new(&source, &flags).expect("a recorded pattern compiles"))
        }
        Ok(_) => None,
    }
}

/// A name as `haveSection()`/`haveTitle()` take it: a string, or a pattern.
fn name_of(v: &Value) -> Option<NameOf> {
    match text_or_pattern(v)? {
        Ok(s) => Some(NameOf::Exact(s)),
        Err((source, flags)) => Some(NameOf::Pattern(
            Pat::new(&source, &flags).expect("a recorded pattern compiles"),
        )),
    }
}

/// A recorded expression (`{ chain: [call] }`): the one call's name and arguments.
fn call_of(v: &Value) -> Option<(&str, Vec<Value>)> {
    let chain = v.get("chain")?.as_array()?;
    let [call] = chain.as_slice() else {
        return None;
    };
    Some((
        call["name"].as_str()?,
        call["args"].as_array().cloned().unwrap_or_default(),
    ))
}

/// The kernel's `and`/`or`/`not` over a builder's own predicates, read by `leaf`.
/// How one recorded case of a builder is judged.
type JudgeOne = fn(&Value, &[Value], &Staged, &str) -> Verdict;
/// Reads one leaf of a builder's predicate from its recorded call.
type LeafOf<L> = dyn Fn(&str, &[Value]) -> Result<L, String>;
/// Runs a rule over a corpus: its receipt, and what it threw.
type RunRule<'a> = dyn Fn(&MdCorpus) -> Result<(builder::Receipt, Option<String>), RunError> + 'a;

fn pred_of<L>(v: &Value, leaf: &LeafOf<L>) -> Result<Pred<L>, String> {
    if let Some(description) = stand_in::never_predicate(v) {
        return Ok(Pred::Never(description));
    }
    let Some((name, args)) = call_of(v) else {
        return Err("a predicate that is not one recorded call (a hand-written object)".into());
    };
    match name {
        "and" | "or" => {
            let ps = args
                .iter()
                .map(|a| pred_of(a, leaf))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(if name == "and" {
                Pred::All(ps)
            } else {
                Pred::Any(ps)
            })
        }
        "not" => match args.as_slice() {
            [a] => Ok(Pred::Not(Box::new(pred_of(a, leaf)?))),
            _ => Err("`not()` with other than one argument".into()),
        },
        _ => Ok(Pred::Leaf(leaf(name, &args)?)),
    }
}

/// A heading depth option: `{ depth }` or nothing; `Err` names what else it holds.
fn depth_of(v: Option<&Value>) -> Result<Option<u64>, String> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Object(m)) => {
            if let Some(k) = m.keys().find(|k| k.as_str() != "depth") {
                return Err(format!("the section option `{k}`"));
            }
            match m.get("depth") {
                None => Ok(None),
                Some(d) => d
                    .as_u64()
                    .filter(|d| (1..=6).contains(d))
                    .map(Some)
                    .ok_or_else(|| {
                        "a depth the reader does not take (refused by checkDepth)".to_string()
                    }),
            }
        }
        _ => Err("section options that are not an object".into()),
    }
}

/// `FieldOptions` (and `oneOf` where `one_of` allows it), as recorded.
fn field_of(v: &Value, one_of: bool) -> Result<(Field, Option<Pat>), String> {
    let Some(o) = v.as_object() else {
        return Err("field options that are not an object".into());
    };
    let mut label = None;
    let mut aliases = Vec::new();
    let mut forms = Vec::new();
    let mut region = (None, false);
    let mut cut = Cut::Clean;
    let mut allowed = None;
    for (k, x) in o {
        match (k.as_str(), x) {
            (_, Value::Null) => {}
            ("label", Value::String(s)) => label = Some(s.clone()),
            ("aliases", Value::Array(a)) => {
                aliases = a
                    .iter()
                    .map(|x| {
                        x.as_str()
                            .map(str::to_string)
                            .ok_or("an alias that is not text")
                    })
                    .collect::<Result<_, _>>()?
            }
            ("forms", Value::Array(a)) => {
                for f in a {
                    match f.as_str() {
                        Some(n @ ("bold" | "heading" | "bold-line" | "plain")) => {
                            forms.push(Form::of(n).expect("a recorded form"))
                        }
                        _ => return Err("a form this reader does not take".into()),
                    }
                }
            }
            ("region", Value::String(s)) if s == "header" => region = (None, true),
            ("region", Value::Object(r)) => {
                if let Some(k) = r
                    .keys()
                    .find(|k| k.as_str() != "section" && k.as_str() != "depth")
                {
                    return Err(format!("the region option `{k}`"));
                }
                let name = r
                    .get("section")
                    .and_then(name_of)
                    .ok_or("a region section that is neither text nor a pattern")?;
                let depth = depth_of(Some(&Value::Object(
                    r.iter()
                        .filter(|(k, _)| k.as_str() == "depth")
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect(),
                )))?;
                region = (Some(SectionDecl { name, depth }), false);
            }
            ("value", x) => {
                cut = match call_of(x) {
                    Some(("cleanValue", _)) => Cut::Clean,
                    Some(("longestOf", a)) => Cut::of(
                        &json!({ "kind": "longestOf", "words": a.first().cloned().unwrap_or(Value::Null) }),
                    ),
                    Some(("untilDelimiter", a)) => Cut::of(
                        &json!({ "kind": "untilDelimiter", "chars": a.first().cloned().unwrap_or(Value::Null) }),
                    ),
                    _ => {
                        return Err(
                            "a field `value` that is not cleanValue, longestOf or untilDelimiter"
                                .into(),
                        );
                    }
                }
            }
            ("oneOf", x) if one_of => {
                allowed = Some(
                    pat_of(x)
                        .ok_or("a `oneOf` that is not a pattern (a vocabulary: package P8)")?,
                )
            }
            (k, _) => return Err(format!("the field option `{k}`")),
        }
    }
    let label = label.ok_or("field options without a label")?;
    if forms.is_empty() {
        return Err("field options without forms (refused by eess-md)".into());
    }
    let spec = FieldSpec::general(
        &label,
        &aliases,
        &forms,
        cut,
        agree_rule::region_of(region.0.as_ref(), region.1),
    );
    Ok((
        Field {
            label,
            spec,
            region: region.0,
        },
        allowed,
    ))
}

fn have_field_of(args: &[Value]) -> Result<Rc<HaveField>, String> {
    let [v] = args else {
        return Err("`haveField()` with other than one options object".into());
    };
    let (field, one_of) = field_of(v, true)?;
    Ok(Rc::new(HaveField::new(field, one_of)))
}

/// `agreeWithFolder(options)`, as recorded.
fn folder_of(args: &[Value]) -> Result<FolderAgreement, String> {
    let [Value::Object(o)] = args else {
        return Err("`agreeWithFolder()` without one options object".into());
    };
    if let Some(k) = o
        .keys()
        .find(|k| !["field", "groups", "direction"].contains(&k.as_str()))
    {
        return Err(format!("the agreeWithFolder option `{k}`"));
    }
    let (field, _) = field_of(&o["field"], false)?;
    let mut groups = Vec::new();
    for g in o
        .get("groups")
        .and_then(Value::as_array)
        .ok_or("groups that are not an array")?
    {
        let values = g["values"]
            .as_array()
            .ok_or("group values that are not an array")?
            .iter()
            .map(|x| {
                x.as_str()
                    .map(str::to_string)
                    .ok_or("a value that is not text")
            })
            .collect::<Result<_, _>>()?;
        let folders = match &g["folders"] {
            Value::String(s) if s == "rest" => None,
            Value::Array(a) => Some(
                a.iter()
                    .map(|x| {
                        x.as_str()
                            .map(str::to_string)
                            .ok_or("a folder that is not text")
                    })
                    .collect::<Result<_, _>>()?,
            ),
            _ => return Err("group folders that are neither globs nor 'rest'".into()),
        };
        groups.push(FolderGroup { values, folders });
    }
    let direction = match o.get("direction").and_then(Value::as_str) {
        Some("left-to-right") => Ok(Direction::LeftToRight),
        Some("right-to-left") => Ok(Direction::RightToLeft),
        Some("both") => Ok(Direction::Both),
        other => Err(other.unwrap_or("").to_string()),
    };
    Ok(FolderAgreement::new(field, groups, direction))
}

/// `docs()`' own predicates, as `satisfy()` and the chain words give them.
fn doc_leaf(name: &str, args: &[Value]) -> Result<DocLeaf, String> {
    let glob = || match args {
        [Value::String(g)] => Ok(g.clone()),
        _ => Err(format!(
            "`{name}()` with arguments this reader does not take"
        )),
    };
    Ok(match name {
        "resideInFolder" => DocLeaf::located(true, &glob()?).expect("a recorded glob compiles"),
        "resideInFile" => DocLeaf::located(false, &glob()?).expect("a recorded glob compiles"),
        "haveNameMatching" => DocLeaf::NameMatching(
            args.first()
                .and_then(pat_of)
                .ok_or("`haveNameMatching()` without a pattern")?,
        ),
        "haveField" | "predicateHaveField" => DocLeaf::HaveField(have_field_of(args)?),
        "areFrozen" => DocLeaf::Frozen,
        "areLive" => DocLeaf::Live,
        "haveSection" | "predicateHaveSection" => {
            let name = args
                .first()
                .and_then(name_of)
                .ok_or("`haveSection()` with a name that is neither text nor a pattern")?;
            match section_options(args.get(1))? {
                (depth, None) => DocLeaf::HaveSection { name, depth },
                (depth, Some(p)) => DocLeaf::Satisfying(Rc::new(Satisfying { name, depth, p })),
            }
        }
        "haveTitle" => DocLeaf::Titled(match args.first() {
            None | Some(Value::Null) => None,
            Some(v) => Some(
                name_of(v).ok_or("`haveTitle()` with a name that is neither text nor a pattern")?,
            ),
        }),
        other => {
            return Err(format!(
                "docs(): the predicate `{other}()` is not built natively"
            ));
        }
    })
}

/// The recorded chain after `docs(corpus)`, built natively; `Err` is why it is declined.
fn doc_rule_of(chain: &[Value]) -> Result<DocRule, RunError> {
    let mut r = DocRule::default();
    for step in &chain[1..] {
        let name = step["name"].as_str().unwrap_or("");
        let args: Vec<Value> = step["args"].as_array().cloned().unwrap_or_default();
        if terminal_word(&mut r.t, name, &args).map_err(|w| format!("docs(): {w}"))? {
            continue;
        }
        let condition = r.t.in_conditions;
        let u = |s: &str| RunError::Unsupported(s.to_string());
        match name {
            "satisfy" => {
                let [a] = args.as_slice() else {
                    return Err(u("docs(): `satisfy()` with other than one argument"));
                };
                if let Some(d) = stand_in::empty_condition(a) {
                    r.condition(DocCond::Empty(d));
                    continue;
                }
                r.predicate(pred_of(a, &doc_leaf).map_err(|w| format!("docs(): satisfy: {w}"))?);
            }
            "haveSection" if condition => {
                let n = args.first().and_then(name_of).ok_or(u(
                    "docs(): `haveSection()` with a name that is neither text nor a pattern",
                ))?;
                match section_options(args.get(1)).map_err(|w| format!("docs(): {w}"))? {
                    (depth, None) => r.condition(DocCond::HaveSection { name: n, depth }),
                    (depth, Some(p)) => r.condition(DocCond::Satisfying(Rc::new(Satisfying {
                        name: n,
                        depth,
                        p,
                    }))),
                }
            }
            "haveTitle" if condition => r.condition(DocCond::HaveTitle(match args.first() {
                None | Some(Value::Null) => None,
                Some(v) => Some(name_of(v).ok_or(u(
                    "docs(): `haveTitle()` with a name that is neither text nor a pattern",
                ))?),
            })),
            "haveTable" => {
                let [Value::Object(o)] = args.as_slice() else {
                    return Err(u("docs(): `haveTable()` without one options object"));
                };
                if let Some(k) = o
                    .keys()
                    .find(|k| k.as_str() != "columns" && k.as_str() != "section")
                {
                    return Err(u(&format!("docs(): the haveTable option `{k}`")));
                }
                let columns = o
                    .get("columns")
                    .and_then(Value::as_array)
                    .ok_or(u("docs(): `haveTable()` without columns"))?
                    .iter()
                    .map(|c| pat_of(c).ok_or(u("docs(): a column that is not a pattern")))
                    .collect::<Result<Vec<_>, _>>()?;
                let section = match o.get("section") {
                    None | Some(Value::Null) => None,
                    Some(v) => Some(name_of(v).ok_or(u(
                        "docs(): a table section that is neither text nor a pattern",
                    ))?),
                };
                r.condition(DocCond::HaveTable { section, columns });
            }
            "notExist" => r.condition(DocCond::NotExist),
            "beUniqueBy" => match args.as_slice() {
                [f, Value::String(what)] => match stand_in::property_of(f).and_then(DocProp::of) {
                    Some(prop) => r.condition(DocCond::UniqueBy {
                        prop,
                        what: what.clone(),
                    }),
                    None => {
                        return Err(u(
                            "docs(): `beUniqueBy()` with a key that is not a stood-in property read",
                        ));
                    }
                },
                _ => {
                    return Err(u(
                        "docs(): `beUniqueBy()` with arguments this reader does not take",
                    ));
                }
            },
            "haveField" if condition => r.condition(DocCond::HaveField(
                have_field_of(&args).map_err(|w| format!("docs(): {w}"))?,
            )),
            "agreeWithFolder" => r.condition(DocCond::Folder(Rc::new(
                folder_of(&args).map_err(|w| format!("docs(): {w}"))?,
            ))),
            "agreeWithPath" => {
                let [Value::Object(o)] = args.as_slice() else {
                    return Err(RunError::Unsupported(
                        "docs(): `agreeWithPath()` without one options object".into(),
                    ));
                };
                if let Some(k) = o
                    .keys()
                    .find(|k| k.as_str() != "path" && k.as_str() != "title")
                {
                    return Err(RunError::Unsupported(format!(
                        "docs(): the agreeWithPath option `{k}`"
                    )));
                }
                let (Some(path), Some(title)) = (
                    o.get("path").and_then(pat_of),
                    o.get("title").and_then(pat_of),
                ) else {
                    return Err(RunError::Unsupported(
                        "docs(): agreeWithPath patterns that are not patterns".into(),
                    ));
                };
                r.condition(DocCond::Path(Rc::new(PathAgreement::new(
                    path,
                    title,
                    &TYPESCRIPT,
                )?)));
            }
            _ => r.predicate(Pred::Leaf(doc_leaf(name, &args)?)),
        }
    }
    Ok(r)
}

/// `sections()`' own predicates (and the exported `sectionsNamed()`, … they are).
fn section_leaf(name: &str, args: &[Value]) -> Result<SectionLeaf, String> {
    let named = || {
        args.first().and_then(name_of).ok_or(format!(
            "`{name}()` with a name that is neither text nor a pattern"
        ))
    };
    let no_args = || {
        if args.iter().all(Value::is_null) {
            Ok(())
        } else {
            Err(format!(
                "`{name}()` with arguments this reader does not take"
            ))
        }
    };
    Ok(match name {
        "areNamed" | "sectionsNamed" => SectionLeaf::Named(named()?),
        "areInSection" | "sectionsInSection" => SectionLeaf::InSection(named()?),
        "areAtDepth" | "sectionsAtDepth" => SectionLeaf::AtDepth(
            depth_of(Some(
                &json!({ "depth": args.first().cloned().unwrap_or(Value::Null) }),
            ))?
            .ok_or("`areAtDepth()` without a depth")?,
        ),
        "haveSubsection" | "sectionsWithSubsection" => SectionLeaf::WithSubsection {
            name: named()?,
            depth: depth_of(args.get(1))?,
        },
        _ if lift_of(name, args).is_some() => SectionLeaf::Lift(lift_of(name, args).unwrap()?),
        _ => {
            let h = holding_of(name, args).ok_or_else(|| {
                format!("sections(): the predicate `{name}()` is not built natively")
            })?;
            if !matches!(h, Holding::CodeBlock(_)) {
                no_args()?;
            }
            SectionLeaf::Holding(h)
        }
    })
}

/// A holding, by its builder word or its exported predicate.
fn holding_of(name: &str, args: &[Value]) -> Option<Holding> {
    Some(match name {
        "haveContent" | "sectionsWithContent" => Holding::Content,
        "haveCodeBlock" | "sectionsWithCodeBlock" => match args.first() {
            None | Some(Value::Null) => Holding::CodeBlock(None),
            Some(Value::Object(o)) if o.keys().all(|k| k == "lang") => {
                Holding::CodeBlock(o.get("lang").and_then(Value::as_str).map(str::to_string))
            }
            _ => return None,
        },
        "haveListItem" | "sectionsWithListItem" => Holding::ListItem,
        "haveLink" | "sectionsWithLink" => Holding::Link,
        "haveCodePointer" | "sectionsWithCodePointer" => Holding::CodePointer,
        _ => return None,
    })
}

/// The recorded chain after `sections(corpus)`, built natively.
fn section_rule_of(chain: &[Value]) -> Result<SectionRule, RunError> {
    let mut r = SectionRule::default();
    for step in &chain[1..] {
        let name = step["name"].as_str().unwrap_or("");
        let args: Vec<Value> = step["args"].as_array().cloned().unwrap_or_default();
        if terminal_word(&mut r.t, name, &args).map_err(|w| format!("sections(): {w}"))? {
            continue;
        }
        let condition = r.t.in_conditions;
        let u = |s: String| RunError::Unsupported(format!("sections(): {s}"));
        match name {
            "satisfy" => {
                let [a] = args.as_slice() else {
                    return Err(u("`satisfy()` with other than one argument".into()));
                };
                if let Some(d) = stand_in::empty_condition(a) {
                    r.condition(SectionCond::Empty(d));
                    continue;
                }
                r.predicate(pred_of(a, &section_leaf).map_err(|w| u(format!("satisfy: {w}")))?);
            }
            "notExist" => r.condition(SectionCond::NotExist),
            "haveTable" => {
                let [Value::Object(o)] = args.as_slice() else {
                    return Err(u("`haveTable()` without one options object".into()));
                };
                if o.contains_key("section") {
                    return Err(RunError::Config("sections().haveTable() takes { columns } only: the sections are the selection, so select them with .that().areNamed(…) instead of passing `section`".into()));
                }
                let columns = o
                    .get("columns")
                    .and_then(Value::as_array)
                    .ok_or(u("`haveTable()` without columns".into()))?
                    .iter()
                    .map(|c| pat_of(c).ok_or(u("a column that is not a pattern".into())))
                    .collect::<Result<Vec<_>, _>>()?;
                r.condition(SectionCond::Table(columns));
            }
            "haveSubsection" if condition => {
                let n = args.first().and_then(name_of).ok_or(u(
                    "`haveSubsection()` with a name that is neither text nor a pattern".into(),
                ))?;
                r.condition(SectionCond::Subsection {
                    name: n,
                    depth: depth_of(args.get(1)).map_err(u)?,
                });
            }
            _ if condition && holding_of(name, &args).is_some() => {
                r.condition(SectionCond::Holds(holding_of(name, &args).unwrap()))
            }
            _ => r.predicate(Pred::Leaf(section_leaf(name, &args).map_err(u)?)),
        }
    }
    Ok(r)
}

/// The recorded chain after `pointers(corpus)`, built natively.
fn pointer_rule_of(chain: &[Value]) -> Result<PointerRule, RunError> {
    let mut r = PointerRule::default();
    for step in &chain[1..] {
        let name = step["name"].as_str().unwrap_or("");
        let args: Vec<Value> = step["args"].as_array().cloned().unwrap_or_default();
        if terminal_word(&mut r.t, name, &args).map_err(|w| format!("pointers(): {w}"))? {
            continue;
        }
        let u = |s: String| RunError::Unsupported(format!("pointers(): {s}"));
        match name {
            "satisfy" => {
                let [a] = args.as_slice() else {
                    return Err(u("`satisfy()` with other than one argument".into()));
                };
                if let Some(d) = stand_in::empty_condition(a) {
                    r.condition(PointerCond::Empty(d));
                    continue;
                }
                let leaf = |name: &str, args: &[Value]| -> Result<PointerLeaf, String> {
                    match lift_of(name, args) {
                        Some(l) => Ok(PointerLeaf::Lift(l?)),
                        None => Err(format!("the predicate `{name}()` is not built natively")),
                    }
                };
                r.predicate(pred_of(a, &leaf).map_err(|w| u(format!("satisfy: {w}")))?);
            }
            "areLive" => r.predicate(Pred::Leaf(PointerLeaf::Live)),
            "areFrozen" => r.predicate(Pred::Leaf(PointerLeaf::Frozen)),
            "notExist" => r.condition(PointerCond::NotExist),
            "resolve" => {
                let mut o = PointerResolveOptions::default();
                match args.as_slice() {
                    [] | [Value::Null] => {}
                    [Value::Object(m)] => {
                        for (k, v) in m {
                            match (k.as_str(), v) {
                                (_, Value::Null) => {}
                                ("paths", Value::String(p)) if p == "exact" || p == "suffix" => {
                                    o.exact = p == "exact"
                                }
                                ("externalRoots", Value::Array(a)) => {
                                    o.external_roots = a
                                        .iter()
                                        .map(|x| {
                                            x.as_str().map(str::to_string).ok_or(u(
                                                "an external root that is not text".into(),
                                            ))
                                        })
                                        .collect::<Result<_, _>>()?
                                }
                                (k, _) => return Err(u(format!("the resolve option `{k}`"))),
                            }
                        }
                    }
                    _ => return Err(u("`resolve()` with options that are not one object".into())),
                }
                r.condition(PointerCond::Resolve(o));
            }
            other => return Err(u(format!("`{other}()` is not built natively"))),
        }
    }
    Ok(r)
}

fn judge_pointers(case: &Value, chain: &[Value], staged: &Staged, eess: &str) -> Verdict {
    let rule = match pointer_rule_of(chain) {
        Ok(r) => r,
        Err(RunError::Unsupported(why)) => return Verdict::Declined(why),
        Err(RunError::Config(m)) => return refused(case, eess, &m),
    };
    judge_rule(case, staged, eess, "pointers()", &|c| {
        pointers_rule::violations(&rule, c)
    })
}

// ---------------------------------------------------------------- codeBlocks() (finding 4632)
/// What a parser of eess-md's own tests does, read by its exact source text: a verdict per text, or
/// what it throws (its message, `remedy` and `blockIndex`).
enum StandInParser {
    Verdicts(fn(&str) -> Value),
    Throws(&'static str, Option<&'static str>, Option<usize>),
}

/// `code-block-parse.test.ts`' `judge`: `BROKEN` on body line N is invalid at N, `UNKNOWN`
/// unrecognised, the two canaries as their names say.
fn stub_judge(text: &str) -> Value {
    if text.starts_with("%%canary-unrecognised") {
        return json!({ "outcome": "unrecognised", "message": "not a diagram", "remedy": "declare a kind" });
    }
    if let Some(i) = text
        .split('\n')
        .position(|l| l.contains("BROKEN") || l.starts_with("%%canary-invalid"))
    {
        return json!({ "outcome": "invalid", "message": "unexpected token", "line": i + 1, "remedy": "fix it" });
    }
    if text.starts_with("UNKNOWN") {
        return json!({ "outcome": "unrecognised", "message": "no such kind", "remedy": "name a diagram kind" });
    }
    json!({ "outcome": "valid" })
}

/// The parsers this runner stands in for, by their recorded source text; any other is declined.
fn stand_in_parser(source: &str) -> Option<StandInParser> {
    use StandInParser::{Throws, Verdicts};
    Some(match source {
        "(texts) => texts.map(judge)" | "async (texts) => Promise.resolve(texts.map(judge))" => {
            Verdicts(stub_judge)
        }
        "(texts) => texts.map(() => ({ outcome: \"valid\" }))" => {
            Verdicts(|_| json!({ "outcome": "valid" }))
        }
        // `in-documents.test.ts`
        "(texts) => texts.map((t) => t === \"%%canary\" ? {\n\t\toutcome: \"invalid\",\n\t\tmessage: \"bad\",\n\t\tline: 1,\n\t\tremedy: \"fix it\"\n\t} : { outcome: \"valid\" })" => {
            Verdicts(|t| {
                if t == "%%canary" {
                    json!({ "outcome": "invalid", "message": "bad", "line": 1, "remedy": "fix it" })
                } else {
                    json!({ "outcome": "valid" })
                }
            })
        }
        // `not-exist.test.ts`
        "(texts) => texts.map((t) => t.startsWith(\"%%canary-invalid\") ? {\n\t\toutcome: \"invalid\",\n\t\tmessage: \"x\",\n\t\tline: 1,\n\t\tremedy: \"x\"\n\t} : t.startsWith(\"%%canary-unrecognised\") ? {\n\t\toutcome: \"unrecognised\",\n\t\tmessage: \"x\",\n\t\tremedy: \"x\"\n\t} : { outcome: \"valid\" })" => {
            Verdicts(|t| {
                if t.starts_with("%%canary-invalid") {
                    json!({ "outcome": "invalid", "message": "x", "line": 1, "remedy": "x" })
                } else if t.starts_with("%%canary-unrecognised") {
                    json!({ "outcome": "unrecognised", "message": "x", "remedy": "x" })
                } else {
                    json!({ "outcome": "valid" })
                }
            })
        }
        "() => {\n\t\t\t\tthrow new Error(\"boom\");\n\t\t\t}" => Throws("boom", None, None),
        "() => {\n\t\t\t\t\tthrow new Error(\"DOMPurify.addHook is not a function\");\n\t\t\t\t}" => {
            Throws("DOMPurify.addHook is not a function", None, None)
        }
        "() => {\n\t\t\t\tthrow Object.assign(new Error(\"worker exited\"), {\n\t\t\t\t\tremedy: \"install the peer: npm i -D mermaid\",\n\t\t\t\t\tblockIndex: 3\n\t\t\t\t});\n\t\t\t}" => {
            Throws(
                "worker exited",
                Some("install the peer: npm i -D mermaid"),
                Some(3),
            )
        }
        "() => {\n\t\t\t\tthrow Object.assign(new Error(\"worker exited\"), {\n\t\t\t\t\tremedy: \"reinstall\",\n\t\t\t\t\tblockIndex: 1\n\t\t\t\t});\n\t\t\t}" => {
            Throws("worker exited", Some("reinstall"), Some(1))
        }
        _ => return None,
    })
}

/// What eess-md's `parseCodeBlocks` (`model/code-block-parse.ts`) hands the engine for the recorded
/// `parseCodeBlocks(corpus, { language, parser })`, as the host's `parsedData` writes it: the
/// blocks of the language in document order (`tagIsLanguage`), the canaries parsed first and
/// checked, or the parser's failure. `Err` is why this runner cannot stand in for the host.
fn host_parsed(options: &Value, staged: &Staged, held: &str) -> Result<Value, String> {
    const ENVIRONMENT_REMEDY: &str = "Fix the parser's environment or the parser itself: this failure is not a verdict about any block, and no block was judged.";
    let o = options
        .as_object()
        .ok_or("parseCodeBlocks options that are not an object")?;
    if o.keys().any(|k| k != "language" && k != "parser") {
        return Err("parseCodeBlocks options beyond `language` and `parser`".into());
    }
    let language = o["language"]
        .as_str()
        .filter(|l| !l.is_empty())
        .ok_or("no language")?;
    let parser = &o["parser"];
    let source = parser["sources"]["parse"].as_str().unwrap_or("");
    let stand_in = match (parser["members"].as_array(), stand_in_parser(source)) {
        (Some(m), Some(p)) if m.len() == 1 && m[0] == "parse" => p,
        _ => return Err("a code-block parser this runner does not stand in for".into()),
    };
    let data = &parser["data"];
    let (Some(name), Some(version)) = (data["name"].as_str(), data["version"].as_str()) else {
        return Err("a parser without its name and version".into());
    };
    let canaries: Vec<(&str, &str)> = data["canaries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| Some((c["text"].as_str()?, c["expect"].as_str()?)))
        .collect();
    if canaries.is_empty() {
        return Err("a parser without canaries (eess-md refuses it)".into());
    }
    let wanted = language.to_lowercase();
    let mut located: Vec<(String, u64, String)> = Vec::new();
    for d in &staged.corpus.documents {
        let text = match &staged.texts {
            Some(map) => map.get(&d.rel).cloned().unwrap_or_default(),
            None => fs::read_to_string(std::path::Path::new(&staged.corpus.root).join(&d.rel))
                .map_err(|e| format!("{}: {e}", d.rel))?,
        };
        let parsed = eess_md_native::parse::parse_full(&text);
        let doc = eess_md_native::model::build_of(&parsed.root, &text);
        for c in &doc.code_blocks {
            if c.lang
                .as_deref()
                .is_some_and(|l| l.to_lowercase() == wanted)
            {
                located.push((d.rel.clone(), c.line, c.value.to_string()));
            }
        }
    }
    let texts: Vec<&str> = canaries
        .iter()
        .map(|c| c.0)
        .chain(located.iter().map(|l| l.2.as_str()))
        .collect();
    let mut failure = Value::Null;
    let mut verdicts: Option<Vec<Value>> = None;
    if !located.is_empty() {
        match stand_in {
            StandInParser::Throws(message, remedy, index) => {
                let at = match index {
                    None => String::new(),
                    Some(i) if i < canaries.len() => format!(" while parsing canary {}", i + 1),
                    Some(i) => located.get(i - canaries.len()).map_or(String::new(), |l| {
                        format!(" at the block at {}:{}", l.0, l.1)
                    }),
                };
                failure = json!({ "cause": format!("the parser threw{at}: {message}"),
                    "remedy": remedy.unwrap_or(ENVIRONMENT_REMEDY) });
            }
            StandInParser::Verdicts(judge) => {
                let all: Vec<Value> = texts.iter().map(|t| judge(t)).collect();
                let wrong = canaries
                    .iter()
                    .enumerate()
                    .find(|(i, c)| all[*i]["outcome"] != c.1);
                match wrong {
                    Some((i, c)) => {
                        failure = json!({
                            "cause": format!("canary {} was answered wrongly: expected \"{}\", got \"{}\"; a parser that accepts a block it must reject cannot be trusted to reject a broken one", i + 1, c.1, all[i]["outcome"].as_str().unwrap_or("nothing")),
                            "remedy": "Check that the parser is the real one, at a version whose errors its canaries were written for, and that it is not catching its own errors.",
                        });
                    }
                    None => verdicts = Some(all[canaries.len()..].to_vec()),
                }
            }
        }
    }
    let blocks: Vec<Value> = located
        .iter()
        .enumerate()
        .map(|(i, (rel, line, value))| {
            let verdict = verdicts.as_ref().map_or(Value::Null, |v| v[i].clone());
            json!({ "doc": rel, "line": line, "value": value, "verdict": verdict })
        })
        .collect();
    Ok(json!({ "corpus": { "corpus": held }, "language": language,
        "parser": { "name": name, "version": version }, "failure": failure, "blocks": blocks }))
}

/// `codeBlocks(parseCodeBlocks(corpus, options))…`: the host's parse stood in for
/// ([`host_parsed`]), then the rule judged as the host's request is, by the library's reader and
/// its judging entry (`judge::judge`, filters applied natively), and compared with the recording.
fn judge_code_blocks(case: &Value, chain: &[Value], staged: &Staged, eess: &str) -> Verdict {
    let made = &chain[0]["args"][0]["chain"];
    let (Some(made), true) = (made.as_array(), made[0]["name"] == "parseCodeBlocks") else {
        return Verdict::Declined("codeBlocks(): blocks not made by parseCodeBlocks()".into());
    };
    if made.len() != 1 {
        return Verdict::Declined("codeBlocks(): parseCodeBlocks() with further steps".into());
    }
    let parsed = match host_parsed(&made[0]["args"][1], staged, "held") {
        Ok(p) => p,
        Err(why) => return Verdict::Declined(format!("codeBlocks(): {why}")),
    };
    let mut steps = vec![json!({ "name": "codeBlocks", "args": [{ "parsed": parsed }] })];
    steps.extend(chain[1..].iter().cloned());
    let plan = json!({ "chain": steps });
    judge_built(case, staged, eess, "codeBlocks()", &|_| {
        let given = eess_md_native::judge::Given {
            corpus: staged.corpus.clone(),
            texts: staged.texts.clone().map(eess_md_native::judge::file_texts),
        };
        let held = eess_md_native::judge::Held::new(given).map_err(RunError::Unsupported)?;
        let corpora = HashMap::from([("held".to_string(), std::sync::Arc::new(held))]);
        match eess_md_native::judge::judge("rule", &plan, &corpora, false) {
            eess_md_native::judge::Judgement::Judged { receipt, threw, .. } => {
                Ok((*receipt, threw))
            }
            eess_md_native::judge::Judgement::Refused(m) => Err(RunError::Config(m)),
            eess_md_native::judge::Judgement::Declined(why) => Err(RunError::Unsupported(why)),
            eess_md_native::judge::Judgement::Output(_) => {
                Err(RunError::Unsupported("an output, not a receipt".into()))
            }
        }
    })
}

/// `rows(corpus, options)…`, read by the library's reader (`judge::row_rule_of`).
fn judge_rows(case: &Value, chain: &[Value], staged: &Staged, eess: &str) -> Verdict {
    let rule = match eess_md_native::judge::row_rule_of(chain, &TYPESCRIPT) {
        Ok(r) => r,
        Err(RunError::Unsupported(why)) => return Verdict::Declined(why),
        Err(RunError::Config(m)) => return refused(case, eess, &m),
    };
    judge_rule(case, staged, eess, "rows()", &|c| {
        eess_md_native::rows_rule::violations(&rule, c)
    })
}

/// `inDocuments(p)` and `inSections(p)`, the lifts any element on a line of a document takes.
fn lift_of(name: &str, args: &[Value]) -> Option<Result<Rc<Lift>, String>> {
    let one = || match args {
        [a] => Ok(a),
        _ => Err(format!("`{name}()` with other than one predicate")),
    };
    Some(match name {
        "inDocuments" => one()
            .and_then(|a| pred_of(a, &doc_leaf))
            .map(|p| Rc::new(Lift::Documents(p))),
        "inSections" => one()
            .and_then(|a| pred_of(a, &section_leaf))
            .map(|p| Rc::new(Lift::Sections(p))),
        _ => return None,
    })
}

/// `{ depth, satisfying }`, the options of `haveSection()`: the depth, and the section predicate.
fn section_options(v: Option<&Value>) -> Result<(Option<u64>, Option<Pred<SectionLeaf>>), String> {
    let Some(Value::Object(o)) = v else {
        return Ok((depth_of(v)?, None));
    };
    let satisfying = match o.get("satisfying") {
        None | Some(Value::Null) => None,
        Some(p) => Some(pred_of(p, &section_leaf)?),
    };
    let rest: Map<String, Value> = o
        .iter()
        .filter(|(k, _)| k.as_str() != "satisfying")
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    Ok((depth_of(Some(&Value::Object(rest)))?, satisfying))
}

/// `taskItems()`' own predicates, and the exported `predicateHaveTextMatching()`.
fn task_leaf(name: &str, args: &[Value]) -> Result<TaskLeaf, String> {
    Ok(match name {
        "areOpen" => TaskLeaf::Open,
        "areChecked" => TaskLeaf::Checked,
        "haveTextMatching" | "predicateHaveTextMatching" => TaskLeaf::TextMatching(
            args.first()
                .and_then(pat_of)
                .ok_or("`haveTextMatching()` without a pattern")?,
        ),
        _ if lift_of(name, args).is_some() => TaskLeaf::Lift(lift_of(name, args).unwrap()?),
        other => return Err(format!("the predicate `{other}()` is not built natively")),
    })
}

/// The recorded chain after `taskItems(corpus, options)`, built natively.
fn task_rule_of(chain: &[Value]) -> Result<TaskRule, RunError> {
    let mut r = TaskRule::default();
    let options = chain[0]["args"].get(1).cloned().unwrap_or(Value::Null);
    if let Some(k) = options
        .as_object()
        .and_then(|o| o.keys().find(|k| k.as_str() != "marks"))
    {
        return Err(RunError::Unsupported(format!(
            "taskItems(): the option `{k}`"
        )));
    }
    r.marks = ledger_preset::validate_marks(&options, &TYPESCRIPT).map_err(|e| match e {
        Refusal::Config(m) => RunError::Config(m),
        Refusal::Unsupported(m) => RunError::Unsupported(format!("taskItems(): {m}")),
    })?;
    for step in &chain[1..] {
        let name = step["name"].as_str().unwrap_or("");
        let args: Vec<Value> = step["args"].as_array().cloned().unwrap_or_default();
        if terminal_word(&mut r.chain.t, name, &args).map_err(|w| format!("taskItems(): {w}"))? {
            continue;
        }
        let condition = r.chain.t.in_conditions;
        let u = |s: String| RunError::Unsupported(format!("taskItems(): {s}"));
        match name {
            "satisfy" => {
                let [a] = args.as_slice() else {
                    return Err(u("`satisfy()` with other than one argument".into()));
                };
                if let Some(d) = stand_in::empty_condition(a) {
                    r.chain.condition(TaskCond::Empty(d));
                    continue;
                }
                r.chain
                    .predicate(pred_of(a, &task_leaf).map_err(|w| u(format!("satisfy: {w}")))?);
            }
            "notExist" => r.chain.condition(TaskCond::NotExist),
            "haveTextMatching" if condition => r.chain.condition(TaskCond::TextMatching(
                args.first()
                    .and_then(pat_of)
                    .ok_or(u("`haveTextMatching()` without a pattern".into()))?,
            )),
            _ => r
                .chain
                .predicate(Pred::Leaf(task_leaf(name, &args).map_err(u)?)),
        }
    }
    Ok(r)
}

fn judge_tasks(case: &Value, chain: &[Value], staged: &Staged, eess: &str) -> Verdict {
    let rule = match std::panic::catch_unwind(|| task_rule_of(chain)) {
        Ok(Ok(r)) => r,
        Ok(Err(RunError::Unsupported(why))) => return Verdict::Declined(why),
        Ok(Err(RunError::Config(m))) => return refused(case, eess, &m),
        Err(_) => {
            return Verdict::Declined("taskItems(): a pattern this reader does not compile".into());
        }
    };
    judge_rule(case, staged, eess, "taskItems()", &|c| {
        tasks_rule::violations(&rule, c)
    })
}

/// `{ records, key: { mention, record }, target, foreign }`, when its functions are stand-ins.
fn mention_fix_of(v: &Value) -> Option<MentionFix> {
    let (sources, data) = stand_in::object(v, &["target"])?;
    let target = stand_in::property_read(sources[0])?.to_string();
    if data
        .keys()
        .any(|k| !["records", "key", "foreign"].contains(&k.as_str()))
    {
        return None;
    }
    let (identify, records) = stand_in::object(data.get("records")?, &["identify"])?;
    if identify[0] != stand_in::IDENTIFY_BY_KEY
        || records.keys().any(|k| k != "elements" && k != "label")
    {
        return None;
    }
    // `object` gives the sources in the order asked: `mention`, then `record`.
    let (keys, _) = stand_in::object(data.get("key")?, &["mention", "record"])?;
    let (mention, record) = (keys[0], keys[1]);
    if mention != stand_in::BUG_KEY {
        return None;
    }
    Some(MentionFix::new(
        records.get("elements")?.as_array()?.clone(),
        records.get("label")?.as_str()?.to_string(),
        eess_md_native::mention_fix::RecordFn::Property(
            stand_in::property_read(record)?.to_string(),
        ),
        eess_md_native::mention_fix::RecordFn::Property(target),
        eess_md_native::mention_fix::MentionKey::Bug,
        pat_of(data.get("foreign")?)?,
    ))
}

/// The recorded chain after `mentions(corpus, options)`, built natively.
fn mention_rule_of(chain: &[Value]) -> Result<MentionRule, RunError> {
    let mut r = MentionRule::default();
    let u = |s: String| RunError::Unsupported(format!("mentions(): {s}"));
    let options = chain[0]["args"].get(1).cloned().unwrap_or(Value::Null);
    let Some(o) = options.as_object() else {
        return Err(u("options that are not an object".into()));
    };
    for (k, v) in o {
        match (k.as_str(), v) {
            ("pattern", p) => {
                let Some(Err((source, flags))) = text_or_pattern(p) else {
                    return Err(u("a pattern that is not a pattern".into()));
                };
                r.source = source;
                r.flags = flags;
            }
            ("keepBackticks", Value::Bool(b)) => r.keep = *b,
            (_, Value::Null) => {}
            (k, _) => return Err(u(format!("the option `{k}`"))),
        }
    }
    mentions_rule::validate_pattern(&r.source, &r.flags)?;
    let leaf = |name: &str, args: &[Value]| -> Result<MentionLeaf, String> {
        match name {
            "areLinked" => Ok(MentionLeaf::Linked),
            _ => match lift_of(name, args) {
                Some(l) => Ok(MentionLeaf::Lift(l?)),
                None => Err(format!("the predicate `{name}()` is not built natively")),
            },
        }
    };
    for step in &chain[1..] {
        let name = step["name"].as_str().unwrap_or("");
        let args: Vec<Value> = step["args"].as_array().cloned().unwrap_or_default();
        if terminal_word(&mut r.chain.t, name, &args).map_err(|w| format!("mentions(): {w}"))? {
            continue;
        }
        match name {
            "satisfy" => {
                let [a] = args.as_slice() else {
                    return Err(u("`satisfy()` with other than one argument".into()));
                };
                if let Some(d) = stand_in::empty_condition(a) {
                    r.chain.condition(MentionCond::Empty(d));
                    continue;
                }
                r.chain
                    .predicate(pred_of(a, &leaf).map_err(|w| u(format!("satisfy: {w}")))?);
            }
            "resideInFile" | "resideInFolder" => {
                r.chain
                    .predicate(Pred::Leaf(MentionLeaf::Lift(Rc::new(Lift::Plain(
                        Pred::Leaf(doc_leaf(name, &args).map_err(u)?),
                    )))))
            }
            "beLinked" => match args.as_slice() {
                [] | [Value::Null] => r.chain.condition(MentionCond::BeLinked(None)),
                [Value::Object(o)] if o.values().all(Value::is_null) => {
                    r.chain.condition(MentionCond::BeLinked(None))
                }
                [Value::Object(o)] if o.keys().all(|k| k == "fix") => {
                    let fix = mention_fix_of(&o["fix"]).ok_or(u(
                        "`beLinked({ fix })` whose functions are not the stand-ins".into(),
                    ))?;
                    let foreign = fix.checked(&TYPESCRIPT)?;
                    r.chain
                        .condition(MentionCond::BeLinked(Some(Rc::new((fix, foreign)))));
                }
                _ => {
                    return Err(u(
                        "`beLinked()` with options this reader does not take".into()
                    ));
                }
            },
            "appearInTheCitedFile" => {
                r.refuse_code_reference()?;
                r.chain.condition(MentionCond::AppearInTheCitedFile);
            }
            "notExist" => r.chain.condition(MentionCond::NotExist),
            other => return Err(u(format!("`{other}()` is not built natively"))),
        }
    }
    Ok(r)
}

fn judge_mentions(case: &Value, chain: &[Value], staged: &Staged, eess: &str) -> Verdict {
    let rule = match std::panic::catch_unwind(|| mention_rule_of(chain)) {
        Ok(Ok(r)) => r,
        Ok(Err(RunError::Unsupported(why))) => return Verdict::Declined(why),
        Ok(Err(RunError::Config(m))) => return refused(case, eess, &m),
        Err(_) => {
            return Verdict::Declined("mentions(): a pattern this reader does not compile".into());
        }
    };
    judge_rule(case, staged, eess, "mentions()", &|c| {
        mentions_rule::violations(&rule, c)
    })
}

/// The recorded chain after `terms(corpus, options)` or `fields(corpus, options)`, built natively.
fn term_rule_of(chain: &[Value]) -> Result<TermRule, RunError> {
    let u = |s: String| {
        RunError::Unsupported(format!(
            "{}(): {s}",
            chain[0]["name"].as_str().unwrap_or("")
        ))
    };
    let corpus = chain[0]["args"][0]["corpus"].clone();
    let options = chain[0]["args"].get(1).cloned().unwrap_or(Value::Null);
    let source = if chain[0]["name"] == "terms" {
        let Some(o) = options.as_object() else {
            return Err(u("options that are not an object".into()));
        };
        if let Some(k) = o
            .iter()
            .find(|(k, v)| k.as_str() != "label" && !v.is_null())
            .map(|(k, _)| k)
        {
            return Err(u(format!("the option `{k}`")));
        }
        TermSource::Pattern(
            o.get("label")
                .and_then(pat_of)
                .ok_or(u("a label that is not a pattern".into()))?,
        )
    } else {
        TermSource::Fields(Box::new(field_of(&options, false).map_err(u)?.0))
    };
    let mut r = TermRule {
        chain: Default::default(),
        source,
    };
    let leaf = |name: &str, args: &[Value]| -> Result<TermLeaf, String> {
        match lift_of(name, args) {
            Some(l) => Ok(TermLeaf::Lift(l?)),
            None => Err(format!("the predicate `{name}()` is not built natively")),
        }
    };
    for step in &chain[1..] {
        let name = step["name"].as_str().unwrap_or("");
        let args: Vec<Value> = step["args"].as_array().cloned().unwrap_or_default();
        if terminal_word(&mut r.chain.t, name, &args).map_err(&u)? {
            continue;
        }
        match name {
            "satisfy" => {
                let [a] = args.as_slice() else {
                    return Err(u("`satisfy()` with other than one argument".into()));
                };
                if let Some(d) = stand_in::empty_condition(a) {
                    r.chain.condition(TermCond::Empty(d));
                    continue;
                }
                r.chain
                    .predicate(pred_of(a, &leaf).map_err(|w| u(format!("satisfy: {w}")))?);
            }
            "beUniqueBy" => match args.as_slice() {
                [f, Value::String(what)] => match stand_in::property_of(f)
                    .filter(|p| ["value", "raw", "label"].contains(p))
                {
                    Some(prop) => r.chain.condition(TermCond::UniqueBy {
                        key: eess_md_native::terms_rule::Key::Property(prop.to_string()),
                        what: what.clone(),
                    }),
                    None => {
                        return Err(u(
                            "`beUniqueBy()` with a key that is not a stood-in property read".into(),
                        ));
                    }
                },
                _ => {
                    return Err(u(
                        "`beUniqueBy()` with arguments this reader does not take".into()
                    ));
                }
            },
            "resideInFile" => match args.as_slice() {
                [Value::String(g)] => r.chain.predicate(Pred::Leaf(
                    TermLeaf::in_file(g).expect("a recorded glob compiles"),
                )),
                _ => return Err(u("`resideInFile()` without one glob".into())),
            },
            "notExist" => r.chain.condition(TermCond::NotExist),
            "resolveAgainst" => {
                let [a] = args.as_slice() else {
                    return Err(u("`resolveAgainst()` with other than one argument".into()));
                };
                let allowed = match (pat_of(a), call_of(a)) {
                    (Some(p), _) => TermAllowed::Pattern(p),
                    (None, Some(("vocabulary", vargs))) => {
                        if vargs.first().map(|v| &v["corpus"]) != Some(&corpus) {
                            return Err(u("a vocabulary over another corpus".into()));
                        }
                        let Some(Value::Object(vo)) = vargs.get(1) else {
                            return Err(u("vocabulary options that are not an object".into()));
                        };
                        let mut o = VocabularyOptions::default();
                        for (k, v) in vo {
                            match (k.as_str(), v) {
                                (_, Value::Null) => {}
                                ("fromFolders", Value::String(g)) => {
                                    o.from_folders = Some(g.clone())
                                }
                                ("fromHeadings", Value::Object(h)) => {
                                    let files = h
                                        .get("files")
                                        .and_then(Value::as_str)
                                        .ok_or(u("fromHeadings without files".into()))?;
                                    o.from_headings = Some((
                                        files.to_string(),
                                        eess_md_native::terms_rule::HeadingDepth::of(
                                            h.get("depth"),
                                        ),
                                    ));
                                }
                                ("terms", Value::Array(t)) => {
                                    o.terms = t
                                        .iter()
                                        .map(|x| {
                                            x.as_str()
                                                .map(str::to_string)
                                                .ok_or(u("a term that is not text".into()))
                                        })
                                        .collect::<Result<_, _>>()?
                                }
                                (k, _) => return Err(u(format!("the vocabulary option `{k}`"))),
                            }
                        }
                        TermAllowed::Vocabulary(o)
                    }
                    _ => {
                        return Err(u(
                            "`resolveAgainst()` with neither a pattern nor a vocabulary".into(),
                        ));
                    }
                };
                r.chain.condition(TermCond::ResolveAgainst(allowed));
            }
            other => return Err(u(format!("`{other}()` is not built natively"))),
        }
    }
    Ok(r)
}

fn judge_terms(case: &Value, chain: &[Value], staged: &Staged, eess: &str) -> Verdict {
    let rule = match std::panic::catch_unwind(|| term_rule_of(chain)) {
        Ok(Ok(r)) => r,
        Ok(Err(RunError::Unsupported(why))) => return Verdict::Declined(why),
        Ok(Err(RunError::Config(m))) => return refused(case, eess, &m),
        Err(_) => {
            return Verdict::Declined("terms(): a pattern this reader does not compile".into());
        }
    };
    let what = format!("{}()", chain[0]["name"].as_str().unwrap_or(""));
    judge_rule(case, staged, eess, &what, &|c| {
        terms_rule::violations(&rule, c)
    })
}

/// The recorded chain after `links(corpus)`, built natively; `Err` is why it is declined.
fn link_rule_of(chain: &[Value]) -> Result<LinkRule, String> {
    let mut r = LinkRule::new();
    for step in &chain[1..] {
        let name = step["name"].as_str().unwrap_or("");
        let args: Vec<Value> = step["args"].as_array().cloned().unwrap_or_default();
        let one_text = || match args.as_slice() {
            [Value::String(s)] => Ok(s.clone()),
            _ => Err(format!(
                "links(): `{name}()` with arguments this reader does not take"
            )),
        };
        match name {
            "that" => r.that(),
            "and" | "andShould" => {}
            "should" => r.should(),
            "areInternal" => r.predicate(Predicate::Internal),
            "areExternal" => r.predicate(Predicate::External),
            "areLabelled" => r.predicate(Predicate::Labelled(one_text()?)),
            "areInSection" => {
                let n = match args.as_slice() {
                    [v] => match text_or_pattern(v) {
                        Some(Ok(s)) => SectionName::Exact(s),
                        Some(Err((source, flags))) => {
                            SectionName::pattern(source, flags).expect("a recorded pattern compiles")
                        }
                        None => return Err("links(): `areInSection()` with a name that is neither text nor a pattern".into()),
                    },
                    _ => return Err("links(): `areInSection()` with other than one name".into()),
                };
                r.predicate(Predicate::InSection(n));
            }
            "haveLiveTargets" => r.predicate(Predicate::LiveTargets(
                resolve_options(&args).map_err(|w| format!("links(): {w}"))?,
            )),
            "resolve" => r.condition(Condition::Resolve(
                resolve_options(&args).map_err(|w| format!("links(): {w}"))?,
            )),
            "beLinkedBack" => r.condition(Condition::LinkedBack(
                resolve_options(&args).map_err(|w| format!("links(): {w}"))?,
            )),
            "notExist" => r.condition(Condition::NotExist),
            "because" => r.t.because(&one_text()?),
            "rule" => {
                let [Value::Object(m)] = args.as_slice() else {
                    return Err("`.rule()` without one object".into());
                };
                let mut meta = Meta::default();
                for (k, v) in m {
                    let text = v.as_str().map(str::to_string);
                    match k.as_str() {
                        "id" => meta.id = text,
                        "because" => meta.because = text,
                        "suggestion" => meta.suggestion = text,
                        "docs" => meta.docs = text,
                        other => return Err(format!("`.rule()` with `{other}`")),
                    }
                }
                r.t.rule(meta);
            }
            "excluding" => {
                let mut patterns = Vec::new();
                for a in &args {
                    patterns.push(match text_or_pattern(a) {
                        Some(Ok(s)) => (Excluded::Text(s), Silence::Plain),
                        Some(Err((source, flags))) => {
                            (Excluded::Pattern { source, flags }, Silence::Plain)
                        }
                        None => return Err("`.excluding()` with an argument that is neither text nor a pattern (silent())".into()),
                    });
                }
                r.t.excluding(patterns);
            }
            "expectEmpty" => r.t.expect_empty = Some(true),
            "expectNonEmpty" => r.t.expect_empty = Some(false),
            "satisfy" => {
                let [a] = args.as_slice() else {
                    return Err("links(): `satisfy()` with other than one argument".into());
                };
                if let Some(d) = stand_in::empty_condition(a) {
                    r.condition(Condition::Empty(d));
                    continue;
                }
                let leaf = |name: &str, args: &[Value]| -> Result<LiftLeaf, String> {
                    match lift_of(name, args) {
                        Some(l) => Ok(LiftLeaf::Lift(l?)),
                        None => Err(format!("the predicate `{name}()` is not built natively")),
                    }
                };
                r.predicate(Predicate::Lifted(
                    pred_of(a, &leaf).map_err(|w| format!("links(): satisfy: {w}"))?,
                ));
            }
            other => return Err(format!("links(): `{other}()` is not built natively yet")),
        }
    }
    Ok(r)
}

fn judge_links(case: &Value, chain: &[Value], staged: &Staged, eess: &str) -> Verdict {
    let rule = match link_rule_of(chain) {
        Ok(r) => r,
        Err(why) => return Verdict::Declined(why),
    };
    judge_rule(case, staged, eess, "links()", &|c| {
        rule.violations(c).map_err(RunError::Unsupported)
    })
}

fn judge_docs(case: &Value, chain: &[Value], staged: &Staged, eess: &str) -> Verdict {
    let rule = match std::panic::catch_unwind(|| doc_rule_of(chain)) {
        Ok(Ok(r)) => r,
        Ok(Err(RunError::Unsupported(why))) => return Verdict::Declined(why),
        Ok(Err(RunError::Config(m))) => return refused(case, eess, &m),
        Err(_) => {
            return Verdict::Declined(
                "docs(): a pattern or glob this reader does not compile".into(),
            );
        }
    };
    judge_rule(case, staged, eess, "docs()", &|c| {
        docs_rule::violations(&rule, c)
    })
}

fn judge_sections(case: &Value, chain: &[Value], staged: &Staged, eess: &str) -> Verdict {
    let rule = match std::panic::catch_unwind(|| section_rule_of(chain)) {
        Ok(Ok(r)) => r,
        Ok(Err(RunError::Unsupported(why))) => return Verdict::Declined(why),
        Ok(Err(RunError::Config(m))) => return refused(case, eess, &m),
        Err(_) => {
            return Verdict::Declined("sections(): a pattern this reader does not compile".into());
        }
    };
    judge_rule(case, staged, eess, "sections()", &|c| {
        sections_rule::violations(&rule, c)
    })
}

/// `adrEnforcement(corpus, options)`'s options, as recorded.
fn adr_options(v: &Value) -> Result<AdrOptions, String> {
    let mut o = AdrOptions::default();
    let Some(m) = v.as_object() else {
        return if v.is_null() {
            Ok(o)
        } else {
            Err("options that are not an object".into())
        };
    };
    for (k, x) in m {
        match (k.as_str(), x) {
            (_, Value::Null) => {}
            ("dir", Value::String(d)) => o.dir = d.clone(),
            ("section", x) => {
                o.section = name_of(x).ok_or("a section that is neither text nor a pattern")?
            }
            ("columns", Value::Object(cols)) => {
                for (i, role) in ["tier", "mechanism", "status"].iter().enumerate() {
                    o.columns[i] = cols
                        .get(*role)
                        .and_then(pat_of)
                        .ok_or(format!("a `{role}` column that is not a pattern"))?;
                }
            }
            ("tiers", Value::Array(t)) => {
                o.tiers = t
                    .iter()
                    .map(|n| n.as_u64().ok_or("a tier that is not a whole number"))
                    .collect::<Result<_, _>>()?
            }
            ("verifyCitations", Value::Bool(b)) => o.verify = *b,
            ("overrides", Value::Object(ov)) => {
                o.overrides = ov
                    .iter()
                    .map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string()))
                    .collect()
            }
            ("report", Value::String(r)) => {
                o.report = match r.as_str() {
                    "throw" => ReportMode::Throw,
                    "return" => ReportMode::Return,
                    "warn" => ReportMode::Warn,
                    _ => return Err("a `report` mode readReportMode refuses".into()),
                }
            }
            ("expectEmpty", Value::Bool(b)) => o.expect_empty = *b,
            ("reason", Value::String(r)) => o.reason = Some(r.clone()),
            (k, _) => return Err(format!("the option `{k}`")),
        }
    }
    Ok(o)
}

fn judge_adr(case: &Value, chain: &[Value], staged: &Staged, eess: &str) -> Verdict {
    let options = match adr_options(&chain[0]["args"].get(1).cloned().unwrap_or(Value::Null)) {
        Ok(o) => o,
        Err(why) => return Verdict::Declined(format!("adrEnforcement: {why}")),
    };
    judge_built(case, staged, eess, "adrEnforcement", &|c| {
        Ok(match adr_rule::adr_enforcement(c, &options)? {
            AdrAnswer::Returned(r) => {
                let examined = r.evidence.as_ref().map_or(0, |e| e.examined) as usize;
                (
                    builder::Receipt {
                        found: r.violations.into_iter().map(builder::Found::of).collect(),
                        examined,
                        ..builder::Receipt::default()
                    },
                    None,
                )
            }
            AdrAnswer::Threw(v, message) => (
                builder::Receipt {
                    found: v.into_iter().map(builder::Found::of).collect(),
                    ..builder::Receipt::default()
                },
                Some(threw("ArchRuleError", &message)),
            ),
        })
    })
}

/// A native `ArchConfigError`, judged against what the recording threw (`errorText`).
fn refused(case: &Value, eess: &str, message: &str) -> Verdict {
    let first: Vec<u16> = message
        .split('\n')
        .next()
        .unwrap_or("")
        .encode_utf16()
        .take(300)
        .collect();
    let native = String::from_utf16_lossy(&first).replace(eess, TOKEN);
    match case["threw"].as_str() {
        Some(t) if t == native => Verdict::Identical,
        other => Verdict::Differs(
            format!(
                "native refuses ({native}); recorded {}",
                other.unwrap_or("no refusal")
            ),
            json!({ "threw": native }),
        ),
    }
}

/// A builder rule over one staged corpus: run natively and compared with the recording.
fn judge_rule(
    case: &Value,
    staged: &Staged,
    eess: &str,
    what: &str,
    run: &dyn Fn(&MdCorpus) -> Result<builder::Receipt, RunError>,
) -> Verdict {
    judge_built(case, staged, eess, what, &|c| run(c).map(|r| (r, None)))
}

/// `judge_rule` for a run that may throw with findings, as a preset's `ArchRuleError` does: the
/// second member is what it threw (the recorder's `threw`), and the receipt then has no `examined`.
fn judge_built(
    case: &Value,
    staged: &Staged,
    eess: &str,
    what: &str,
    run: &RunRule<'_>,
) -> Verdict {
    // `.check()` throws an `ArchRuleError` when it reports: the recorder kept the findings.
    let check_threw = case["checkThrew"] == "ArchRuleError" && !case["findings"].is_null();
    if case.get("checkThrew").is_some() && !check_threw {
        return Verdict::Declined(format!("{what}: a terminal that threw"));
    }
    let root = staged.corpus.root.clone();
    let texts = staged.texts.clone();
    let unread = staged.unread.clone();
    // A corpus's reader may be called from any thread (finding 4154): the flag is shared so.
    let missed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let seen = missed.clone();
    let read: Box<eess_md_native::ReadFile<'static>> = Box::new(move |rel: &str| {
        if unread.iter().any(|u| u == rel) {
            seen.store(true, std::sync::atomic::Ordering::Relaxed);
            return None;
        }
        match &texts {
            Some(map) => map.get(rel).cloned(),
            None => eess_md_native::read_text(std::path::Path::new(&root), rel),
        }
    });
    let text = staged.texts.is_some();
    let corpus = match MdCorpus::new(&staged.corpus, read) {
        Ok(c) => c.of_texts(text),
        Err(why) => return Verdict::Declined(format!("{what}: {why}")),
    };
    let (receipt, native_threw) =
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&corpus))) {
            Ok(Ok(r)) => r,
            Ok(Err(RunError::Unsupported(why))) => {
                return Verdict::Declined(format!("{what}: {why}"));
            }
            Ok(Err(RunError::Config(m))) => return refused(case, eess, &m),
            Err(_) => {
                return Verdict::Declined(format!(
                    "{what}: a pattern this reader does not compile"
                ));
            }
        };
    let tok = |v: Value| -> Value {
        serde_json::from_str(&serde_json::to_string(&v).unwrap().replace(eess, TOKEN)).unwrap()
    };
    let native: Vec<Value> = receipt
        .found
        .iter()
        .map(|f| tok(builder::finding_json(f)))
        .collect();
    let native_threw = native_threw.map(|t| t.replace(eess, TOKEN));
    let dead_glob = receipt
        .dead_glob
        .as_ref()
        .map_or(Value::Null, |d| tok(json!(d)));
    // Native's whole answer, as the fields below compare it.
    let whole = json!({
        "threw": native_threw,
        "findings": native,
        "examined": if native_threw.is_some() { Value::Null } else { json!(receipt.examined) },
        "declaredEmpty": receipt.declared_empty,
        "sourceEmpty": receipt.source_empty,
        "deadGlob": dead_glob,
    });
    if native_threw.as_deref() != case["threw"].as_str() {
        return Verdict::Differs(
            format!(
                "threw: native {native_threw:?} recorded {:?}",
                case["threw"].as_str()
            ),
            whole,
        );
    }
    if missed.load(std::sync::atomic::Ordering::Relaxed) {
        return Verdict::Declined(format!(
            "{what}: the rule reads a file whose text the recorder did not carry (it writes no cause: a NUL byte, over 200 KB, or unreadable)"
        ));
    }
    let recorded: Vec<Value> = case["findings"].as_array().cloned().unwrap_or_default();
    if case["findings"].is_null() {
        return Verdict::Differs(
            format!(
                "native reports {} findings; the recording has none",
                native.len()
            ),
            whole,
        );
    }
    if let Some(why) = compare_findings(&native, &recorded) {
        return Verdict::Differs(why, whole);
    }
    if check_threw && native.is_empty() {
        return Verdict::Differs(
            "check() threw an ArchRuleError; native reports nothing".into(),
            whole,
        );
    }
    for (field, native, recorded) in [
        (
            "examined",
            if native_threw.is_some() {
                Value::Null
            } else {
                json!(receipt.examined)
            },
            case["examined"].clone(),
        ),
        (
            "declaredEmpty",
            json!(receipt.declared_empty),
            json!(case["declaredEmpty"] == true),
        ),
        (
            "sourceEmpty",
            json!(receipt.source_empty),
            json!(case["sourceEmpty"] == true),
        ),
        (
            "deadGlob",
            dead_glob.clone(),
            case.get("deadGlob").cloned().unwrap_or(Value::Null),
        ),
    ] {
        if native != recorded {
            return Verdict::Differs(
                format!("{field}: native {native} recorded {recorded}"),
                whole,
            );
        }
    }
    Verdict::Identical
}

#[test]
fn recorded_md_cases() {
    let started = Instant::now();
    let dir = env_path("MD_CASES", "../../conformance/cases/eess-md");
    let eess = std::env::var("EESS_ROOT").unwrap_or_else(|_| {
        fs::canonicalize(here().join("../../../native/eess-stock"))
            .map(|p| p.display().to_string())
            .unwrap_or_default()
    });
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
    // The corpora whose recorded call meets a stock bug the native release fixes (finding 6089),
    // each by `<case file>@<corpus id>`: staged as stock read them, their cases compared in full.
    let known_corpora: Map<String, Value> = fs::read_to_string(dir.join("known-differences.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v["corpora"].as_object().cloned())
        .unwrap_or_default();
    let mut corpora_used = known::KnownUse::new(
        "known-differences.json `corpora`",
        known_corpora.keys().cloned(),
        &dir,
        &["corpora"],
    );
    let mut intended_corpora: Vec<String> = Vec::new();
    let mut unlisted_corpora: Vec<String> = Vec::new();
    let acceptance: Vec<(String, Vec<String>)> = fs::read_to_string(env_path(
        "MD_ACCEPTANCE",
        "../../conformance/md-spike/acceptance.json",
    ))
    .ok()
    .and_then(|t| serde_json::from_str::<Value>(&t).ok())
    .and_then(|v| {
        v.as_array().map(|steps| {
            steps
                .iter()
                .map(|s| {
                    (
                        s["step"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join("+"),
                        s["cases"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|x| x.as_str().map(str::to_string))
                            .collect::<Vec<String>>(),
                    )
                })
                .collect::<Vec<_>>()
        })
    })
    .unwrap_or_default();

    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .expect("cases dir")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    let mut tally: BTreeMap<String, usize> = BTreeMap::new();
    let mut staging: BTreeMap<String, usize> = BTreeMap::new();
    let mut verdicts: BTreeMap<String, Value> = BTreeMap::new();
    let (mut cases, mut judged, mut identical) = (0, 0, 0);
    let mut differing: Vec<(String, String)> = Vec::new();
    let mut unexplained: Vec<String> = Vec::new();
    // Native's answer to each case that differs.
    let mut answers: BTreeMap<String, Value> = BTreeMap::new();
    for path in files {
        let doc: Value =
            serde_json::from_str(&fs::read_to_string(&path).expect("read")).expect("json");
        if doc["schema"] != "eess-md-conformance/0" || !doc["cases"].is_array() {
            continue;
        }
        let file = path.file_stem().unwrap().to_string_lossy().into_owned();
        let empty = Map::new();
        let corpora_of = doc["corpora"].as_object().unwrap_or(&empty);
        let staged: HashMap<String, Result<Staged, StageFault>> = corpora_of
            .iter()
            .map(|(id, c)| (id.clone(), stage(c, &eess)))
            .collect();
        let mut ids: Vec<&String> = staged.keys().collect();
        ids.sort();
        for id in ids {
            let Ok(st) = &staged[id] else { continue };
            if std::env::var("MD_ONLY").is_ok() {
                continue;
            }
            let key = format!("{file}@{id}");
            corpora_used.saw(
                &key,
                Ok(!st.intended.is_empty()),
                &|| json!({ "meets": st.intended }),
            );
            if !st.intended.is_empty() {
                let bugs = st.intended.join(", ");
                if !known_corpora.contains_key(&key) && !corpora_used.is_decided(&key) {
                    unlisted_corpora.push(format!(
                        "{key}: corpus: its recorded call meets eess bug {bugs}, fixed in the native release, and it is not in known-differences.json `corpora`"
                    ));
                }
                intended_corpora.push(format!("{key} (eess bug {bugs})"));
            }
        }
        for s in staged.values() {
            let key = match s {
                Ok(st) if !st.intended.is_empty() => format!(
                    "loaded as stock read it (eess bug {}, fixed natively)",
                    st.intended.join(", ")
                ),
                Ok(_) => "loaded as recorded".to_string(),
                Err(StageFault::Declined(w)) => format!("declined: {w}"),
                Err(StageFault::Differs(w)) => {
                    format!("DIFFERS: {}", w.chars().take(160).collect::<String>())
                }
            };
            *staging.entry(key).or_default() += 1;
        }
        for case in doc["cases"].as_array().unwrap() {
            let key = format!("{file}#{}", case["key"].as_str().unwrap_or(""));
            // `MD_ONLY=<file#key>` runs one case, for a look at it.
            if std::env::var("MD_ONLY").is_ok_and(|only| only != key) {
                continue;
            }
            cases += 1;
            let (class, detail) = match judge(case, &staged, &eess) {
                Verdict::Identical => {
                    judged += 1;
                    identical += 1;
                    ("identical", Value::Null)
                }
                Verdict::Differs(why, native) => {
                    judged += 1;
                    if !known.contains_key(&key) && !known_used.is_decided(&key) {
                        unexplained.push(format!("{key}: {why}"));
                    }
                    differing.push((key.clone(), why.clone()));
                    answers.insert(key.clone(), native);
                    let decided = known_used.is_decided(&key);
                    (
                        "differs",
                        json!({ "why": why, "known": known.get(&key), "decided": decided }),
                    )
                }
                Verdict::Declined(why) => {
                    *tally.entry(why.clone()).or_default() += 1;
                    ("declined", json!(why))
                }
            };
            known_used.saw(
                &key,
                match class {
                    "identical" => Ok(false),
                    "differs" => Ok(true),
                    _ => Err(detail.as_str().unwrap_or(class)),
                },
                &|| answers.get(&key).cloned().unwrap_or(Value::Null),
            );
            verdicts.insert(key, json!({ "verdict": class, "detail": detail }));
        }
    }

    println!(
        "eess-md recorded cases: {cases}; judged {judged}; identical {identical}; differing {} ({} known); declined {}",
        differing.len(),
        differing.len() - unexplained.len(),
        cases - judged
    );
    for (key, why) in &differing {
        println!(
            "  differs  {key}: {why}{}",
            known.get(key).map_or(String::new(), |c| format!(
                "  [known: {}]",
                c.as_str().unwrap_or("")
            ))
        );
    }
    println!("declined, by reason:");
    for (why, n) in &tally {
        println!("  {n:5}  {why}");
    }
    println!(
        "corpora staged as stock read them, their recorded call meeting a stock bug the native release fixes (finding 6089): {}",
        intended_corpora.len()
    );
    for c in &intended_corpora {
        println!("  {c}");
    }
    println!("corpora staged (the case reader), by outcome:");
    for (what, n) in &staging {
        println!("  {n:5}  {what}");
    }
    let verdict_of = |id: &String| {
        verdicts
            .get(id)
            .map(|v| v["verdict"].as_str().unwrap_or("").to_string())
            .unwrap_or_else(|| "missing".into())
    };
    let mut steps: Vec<Value> = Vec::new();
    for (n, (name, ids)) in acceptance.iter().enumerate() {
        let mut tally: BTreeMap<String, usize> = BTreeMap::new();
        for id in ids {
            let v = verdict_of(id);
            let v = if v == "differs" && known.contains_key(id) {
                "differs (known)".to_string()
            } else {
                v
            };
            *tally.entry(v).or_default() += 1;
        }
        println!(
            "step {} acceptance, {name} ({} cases): {tally:?}",
            n + 1,
            ids.len()
        );
        steps.push(json!({ "step": name, "cases": ids.len(), "verdicts": tally }));
    }
    println!("({:.2} s)", started.elapsed().as_secs_f64());
    if let Ok(out) = std::env::var("CONFORMANCE_REPORT") {
        fs::write(out, serde_json::to_string_pretty(&json!({ "cases": cases, "judged": judged, "identical": identical, "declined": tally, "staging": staging, "acceptance": steps, "verdicts": verdicts })).unwrap()).expect("write report");
    }
    assert!(
        unexplained.is_empty(),
        "{} judged cases differ and are not in known-differences.json: {:?}",
        unexplained.len(),
        &unexplained[..unexplained.len().min(20)]
    );
    assert!(
        unlisted_corpora.is_empty(),
        "{} corpora are staged as stock read them and not in known-differences.json `corpora`: {:?}",
        unlisted_corpora.len(),
        unlisted_corpora
    );
    known_used.check(std::env::var("MD_ONLY").is_err());
    corpora_used.check(std::env::var("MD_ONLY").is_err());
}
