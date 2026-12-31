//! A binding as the host's package calls it (`eess-plan/1`, ADR-025 clause 4): the exported
//! function's name and its arguments as the host's recorder writes them (an input eess made is the
//! chain that made it: `corpus({ roots, cwd, ignore })`, `corpusFromText(files, options)`,
//! `project(tsconfig)`, `features({ cwd, roots })`, `diagram(input)`; options are data), judged here.
//!
//! A function the caller wrote (`extract`, `include`, `isExempt`, `entity`) is named in the
//! arguments as `{"host": n}` and called back on the host that wrote it (ADR-025 clause 6), once per
//! element it reads, before the binding runs: `{"fn": n, "args": [...]}`, an element as
//! `{"scenario": {"relPath", "line"}}`, `{"document": <relPath>}` or a title, answered
//! `{"value"}` or `{"threw"}`. `entity` and md↔gherkin's `extract` answer a value of the kind their
//! place takes, or the call is refused (`another_kind`, bug 1040): an answer of another kind is
//! never read as "none".
//!
//! A preset answers its receipt before `finishPreset` (`receipt`): the host hands it to the kernel's
//! own `finishPreset`, which reports and throws natively, on the line eess has always thrown from. A
//! stats function and the other functions answer their value (`returned`). A function, option or
//! input this crate does not read is refused by name (`refused`): nothing is guessed.
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use eess_gherkin_native::load::{self, FeatureSet};
use eess_kernel::collect_result::CollectResult;
use eess_kernel::recorded_rule::{Stopped, stopped_answer};
use eess_kernel::source_roots::SourceText;
use eess_kernel::violation::host_answer;
use eess_kernel::words::Words;
use eess_ts_native::project::SOURCE_FILE_NOT_READ;
use serde_json::{Map, Value, json};

use crate::cases::preset;
use crate::md::{self, Corpus};
use crate::preset::PresetOptions;
use crate::re::{Name, Re};
use crate::{files, gherkin_ts, it_title, md_gherkin, md_ts, mermaid_bind, ts};

/// Why a call was not judged: a reason for the host to refuse it by, and what it says.
pub struct Refusal {
    /// `value-not-data` (a hand-written function, a value the recorder could not write),
    /// `source-file-not-read` (a TypeScript project with a source file that cannot be read, bug 0910)
    /// or `rule-kind-not-ported` (a function, option or input shape this crate does not read).
    pub reason: &'static str,
    pub detail: String,
}

fn not_ported(detail: impl Into<String>) -> Refusal {
    Refusal {
        reason: "rule-kind-not-ported",
        detail: detail.into(),
    }
}

impl From<String> for Refusal {
    fn from(detail: String) -> Self {
        // A project's refusal is one text, which opens with its reason where it has one of its own.
        match detail.split_once(": ") {
            Some((SOURCE_FILE_NOT_READ, said)) => Refusal {
                reason: SOURCE_FILE_NOT_READ,
                detail: said.to_string(),
            },
            _ => not_ported(detail),
        }
    }
}

impl From<&str> for Refusal {
    fn from(detail: &str) -> Self {
        not_ported(detail)
    }
}

/// The first value in `v` the host's recorder could not write as data (`{ "opaque": … }`).
fn opaque(v: &Value) -> Option<String> {
    match v {
        Value::Object(o) if o.contains_key("opaque") => Some(
            o.get("opaque")
                .and_then(Value::as_str)
                .unwrap_or("a value that is not data")
                .to_string(),
        ),
        Value::Object(o) => o.values().find_map(opaque),
        Value::Array(a) => a.iter().find_map(opaque),
        _ => None,
    }
}

/// The single step a made input was made by, when it is that factory.
fn made<'a>(arg: &'a Value, factory: &str) -> Result<&'a Value, Refusal> {
    match arg["chain"].as_array().map(Vec::as_slice) {
        Some([step]) if step["name"] == factory => Ok(step),
        Some([step, ..]) => Err(not_ported(format!(
            "an input made by `{}`, where {factory}() is read",
            step["name"]
        ))),
        _ => Err(not_ported(format!(
            "an input that is not one {factory}() call"
        ))),
    }
}

/// What a recorded string-or-list option holds.
fn list(o: &Map<String, Value>, key: &str, what: &str) -> Result<Vec<String>, Refusal> {
    match o.get(key) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::String(s)) => Ok(vec![s.clone()]),
        Some(Value::Array(a)) => a
            .iter()
            .map(|v| {
                v.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| not_ported(format!("a {what} `{key}` that is not text")))
            })
            .collect(),
        Some(other) => Err(not_ported(format!("{what} `{key}` is {other}"))),
    }
}

/// `corpus({ roots, cwd, ignore })` or `corpusFromText(files, { root, roots, ignore })`, read in
/// the working directory `from`; a text corpus's texts are claimed on `realm`.
fn corpus_of(
    arg: &Value,
    from: &str,
    realm: &mut SourceText,
    words: &Words,
) -> Result<Corpus, Refusal> {
    if arg["chain"][0]["name"] == "corpusFromText" {
        return text_corpus_of(arg, realm);
    }
    let step = made(arg, "corpus")?;
    let o = step["args"][0]
        .as_object()
        .ok_or("corpus() without options")?;
    if let Some(k) = o.keys().find(|k| {
        ![
            "roots",
            "cwd",
            "ignore",
            "frozen",
            "expectEmptyRoots",
            "expectEmptyFrozen",
        ]
        .contains(&k.as_str())
    }) {
        return Err(not_ported(format!(
            "the corpus() option `{k}` is not read natively"
        )));
    }
    let cwd = match o.get("cwd") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => Some(s.clone()),
        Some(other) => return Err(not_ported(format!("corpus() `cwd` is {other}"))),
    };
    let declared = md::Declared {
        frozen: match o.get("frozen") {
            None | Some(Value::Null) => None,
            Some(_) => Some(list(o, "frozen", "corpus()")?),
        },
        expect_empty_roots: list(o, "expectEmptyRoots", "corpus()")?,
        expect_empty_frozen: list(o, "expectEmptyFrozen", "corpus()")?,
        words: words.clone(),
    };
    Ok(md::corpus_declared(
        &list(o, "roots", "corpus()")?,
        cwd.as_deref(),
        &list(o, "ignore", "corpus()")?,
        from,
        &declared,
    )?)
}

fn text_corpus_of(arg: &Value, realm: &mut SourceText) -> Result<Corpus, Refusal> {
    let step = made(arg, "corpusFromText")?;
    let texts: Vec<(String, String)> = step["args"][0]
        .as_object()
        .ok_or("corpusFromText() not given a map of texts")?
        .iter()
        .map(|(k, v)| {
            v.as_str()
                .map(|t| (k.clone(), t.to_string()))
                .ok_or_else(|| not_ported(format!("corpusFromText(): `{k}` is not text")))
        })
        .collect::<Result<_, _>>()?;
    let o = match step["args"].get(1) {
        None | Some(Value::Null) => Map::new(),
        Some(v) => v
            .as_object()
            .cloned()
            .ok_or("corpusFromText() options that are not an object")?,
    };
    if let Some(k) = o
        .keys()
        .find(|k| !["root", "roots", "ignore"].contains(&k.as_str()))
    {
        return Err(not_ported(format!(
            "the corpusFromText() option `{k}` is not read natively"
        )));
    }
    let roots = o
        .get("roots")
        .filter(|v| !v.is_null())
        .map(|_| list(&o, "roots", "corpusFromText()"))
        .transpose()?;
    Ok(md::corpus_from_text(
        &texts,
        o.get("root").and_then(Value::as_str),
        roots,
        &list(&o, "ignore", "corpusFromText()")?,
        realm,
    )?)
}

fn project_of(
    arg: &Value,
    from: &str,
    projects: &mut ts::Projects,
) -> Result<Arc<ts::Project>, Refusal> {
    let step = made(arg, "project")?;
    let path = step["args"][0]
        .as_str()
        .ok_or("project() not given one tsconfig path")?;
    if step["args"].as_array().is_some_and(|a| a.len() > 1) {
        return Err("project() with options".into());
    }
    Ok(projects.load(path, from)?)
}

fn features_of(arg: &Value, from: &str) -> Result<FeatureSet, Refusal> {
    let call = eess_gherkin_native::plan::features_call(arg)?;
    Ok(
        load::features(&call.roots, call.cwd.as_deref().unwrap_or(from), from)
            .map_err(|e| e.to_string())?,
    )
}

fn diagram_of(arg: &Value) -> Result<String, Refusal> {
    let step = made(arg, "diagram")?;
    Ok(step["args"][0]
        .as_str()
        .ok_or("diagram() not given a string")?
        .to_string())
}

/// The options object, refusing a key the binding is not given natively.
fn options_of(arg: Option<&Value>, keys: &[&str]) -> Result<Map<String, Value>, Refusal> {
    let Some(v) = arg.filter(|v| !v.is_null()) else {
        return Ok(Map::new());
    };
    let o = v.as_object().ok_or("options that are not an object")?;
    let preset_keys = ["format", "reason", "report", "expectEmpty"];
    if let Some(k) = o.keys().find(|k| {
        !keys.contains(&k.as_str()) && !preset_keys.contains(&k.as_str()) && !o[*k].is_null()
    }) {
        return Err(not_ported(format!("the option `{k}` is not read natively")));
    }
    // An option written as `undefined` is no option.
    Ok(o.iter()
        .filter(|(_, v)| !v.is_null())
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect())
}

/// A recorded pattern (`{ regex, flags }`) or string, as the bindings' readers take one
/// (`{ source, flags }`).
fn pattern(v: &Value) -> Value {
    match v.get("regex") {
        Some(source) => json!({ "source": source, "flags": v["flags"] }),
        None => v.clone(),
    }
}

/// A pattern the binding tests as the caller's own RegExp (`mechanismColumn`, `tableErAgree`'s
/// `section`, `name` and `type`). With `g` or `y` eess carries its `lastIndex` from one test to the
/// next, which this reader does not follow, so such a pattern is declined (finding 5009).
fn re(v: &Value, what: &str) -> Result<Re, Refusal> {
    let p = pattern(v);
    let flags = p["flags"].as_str().unwrap_or("");
    if flags.contains(['g', 'y']) {
        return Err(not_ported(format!(
            "a {what} with the `g` or `y` flag, which eess tests with its lastIndex carried from one test to the next"
        )));
    }
    Ok(Re::new(
        p["source"]
            .as_str()
            .ok_or_else(|| not_ported(format!("a {what} that is not a pattern")))?,
        flags,
    )?)
}

/// A preset's options as given, never reported here: the host's `finishPreset` reports.
fn unfinished(o: &Map<String, Value>) -> PresetOptions {
    PresetOptions {
        unfinished: true,
        ..preset(&Value::Object(o.clone()))
    }
}

fn md_ts_options(o: &Map<String, Value>) -> Result<md_ts::Options, Refusal> {
    let mut options = md_ts::Options {
        preset: unfinished(o),
        ..md_ts::Options::default()
    };
    if let Some(dir) = o.get("dir") {
        options.dir = dir.as_str().ok_or("a `dir` that is not text")?.to_string();
    }
    if let Some(section) = o.get("section") {
        options.section = Name::of(&pattern(section))?;
    }
    if let Some(column) = o.get("mechanismColumn") {
        options.mechanism_column = re(column, "mechanismColumn")?;
    }
    options.expect_non_empty = o
        .get("expectNonEmpty")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    Ok(options)
}

fn text_of(o: &Map<String, Value>, key: &str) -> Result<Option<String>, Refusal> {
    match o.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(other) => Err(not_ported(format!("a `{key}` that is not text: {other}"))),
    }
}

/// The host a call's functions are called back on: one JSON value in, one out (`Err`: no answer).
pub type Host<'a> = dyn FnMut(Value) -> Result<Value, String> + 'a;

/// The function of the caller's that a value names (`{"host": n}`), when it is one.
fn host_id(v: Option<&Value>) -> Option<u64> {
    v.and_then(|v| v.get("host")).and_then(Value::as_u64)
}

/// Calls function `id` back once per argument list of `each`, in one crossing of the seam: its
/// values, in order, or what it threw (`Ok(Err)`).
fn call_back(
    host: &mut Option<&mut Host<'_>>,
    id: u64,
    each: Vec<Vec<Value>>,
) -> Result<Result<Vec<Value>, String>, Refusal> {
    let Some(host) = host.as_mut() else {
        return Err(Refusal {
            reason: "value-not-data",
            detail: "a function the caller wrote, and no host to call it on".to_string(),
        });
    };
    if each.is_empty() {
        return Ok(Ok(Vec::new()));
    }
    let asked = each.len();
    let mut request = json!({ "fn": id });
    request["each"] = Value::Array(each.into_iter().map(Value::Array).collect());
    let said = host(request).map_err(not_ported)?;
    if let Some(threw) = said.get("threw") {
        return Ok(Err(threw
            .as_str()
            .unwrap_or("the caller's function threw")
            .to_string()));
    }
    match said.get("values").and_then(Value::as_array) {
        Some(values) if values.len() == asked => Ok(Ok(values.clone())),
        _ => Err(not_ported(
            "the host answered a call back with another number of values",
        )),
    }
}

/// What a function of the caller's answered, in the words a refusal says it with. The host writes
/// `undefined` as `null`, and names what JSON does not hold: `null` as `{"$null"}`, a number that
/// is not finite as `{"$number"}`, a bigint as `{"$bigint"}`, a function, a symbol or a promise as
/// `{"$opaque"}`, a value nested too deep as `{"$deep"}`. eess-md's host uses the last five names
/// for the same values; it sends `undefined` tagged and `null` bare, the other way round.
fn kind_of(v: &Value) -> String {
    match v {
        Value::Null => "`undefined`".to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => format!("the number {n}"),
        Value::String(_) => "a text".to_string(),
        Value::Array(_) => "a list".to_string(),
        Value::Object(o) => named(o).unwrap_or_else(|| "an object".to_string()),
    }
}

/// What the host named with `o` where JSON holds no such value, or none: `o` is a record. A name
/// is a record of that one member, as the kernel's reader has it: a record that holds a member so
/// named beside others is the caller's own.
fn named(o: &Map<String, Value>) -> Option<String> {
    let (tag, what) = o.iter().next().filter(|_| o.len() == 1)?;
    match (tag.as_str(), what.as_str()) {
        ("$null", _) => Some("null".to_string()),
        ("$number", Some(n)) => Some(format!("the number {n}")),
        ("$bigint", _) => Some("a bigint".to_string()),
        ("$deep", _) => Some("a value nested too deep to read".to_string()),
        ("$opaque", Some("promise")) => {
            Some("a promise (the function is not awaited: make it synchronous)".to_string())
        }
        ("$opaque", Some("symbol")) => Some("a symbol".to_string()),
        ("$opaque", _) => Some("a function".to_string()),
        _ => None,
    }
}

/// The refusal of a call whose function `option` answered `said` for `of`, where its place takes
/// `takes` (bug 1040). An answer of another kind is not "none": read so, the document or the line
/// it was asked of left the judgement, and the call passed without it.
fn another_kind(function: &str, option: &str, said: &str, of: &str, takes: &str) -> Refusal {
    Refusal {
        reason: "value-not-data",
        detail: format!(
            "{function}()'s `{option}` answered {said} for {of}. It answers {takes}. An answer of another kind is not read as none, since the call would pass without what it was asked of: correct the function."
        ),
    }
}

/// What `entity` answers.
const ENTITY_TAKES: &str = "a text, the name of the entity the document describes, or `undefined` to pass the document over";

/// The entity `entity` answered for the document `rel`: its name, or none for `undefined` and for
/// `null`. `null` is none on purpose (bug 1040): it is what `m && m[1]` answers for a document with
/// no heading, every version before passed such a document over where it has no diagram, and it
/// hides nothing `undefined` does not. Where the document has a diagram stock wrote the value into
/// a finding ("does not declare entity 'null'"), which this does not reproduce.
fn entity_answered(function: &str, rel: &str, v: &Value) -> Result<Option<String>, Refusal> {
    match v {
        Value::Null => Ok(None),
        Value::Object(o) if o.len() == 1 && o.contains_key("$null") => Ok(None),
        Value::String(name) => Ok(Some(name.clone())),
        other => Err(another_kind(
            function,
            "entity",
            &kind_of(other),
            &format!("the document {rel}"),
            ENTITY_TAKES,
        )),
    }
}

/// What md↔gherkin's `extract` answers.
const CITATIONS_TAKE: &str = "a list of citations, each `{ path, title? }` with a text for each, and an empty list for a line that cites nothing";

/// The citations md↔gherkin's `extract` answered for one prose line, or what it answered that is
/// none: no list, a citation that is no record, a `path` that is no text, a `title` that is there
/// and is no text.
fn citations_answered(v: &Value) -> Result<Vec<(String, Option<String>)>, String> {
    let Value::Array(cites) = v else {
        return Err(kind_of(v));
    };
    cites
        .iter()
        .map(|c| {
            let record = c
                .as_object()
                .filter(|o| named(o).is_none())
                .ok_or_else(|| format!("a citation that is {}", kind_of(c)))?;
            let path = match record.get("path") {
                Some(Value::String(path)) => path.clone(),
                Some(other) => {
                    return Err(format!("a citation whose `path` is {}", kind_of(other)));
                }
                None => return Err("a citation with no `path` of its own".to_string()),
            };
            match record.get("title") {
                None => Ok((path, None)),
                Some(Value::String(title)) => Ok((path, Some(title.clone()))),
                Some(other) => Err(format!("a citation whose `title` is {}", kind_of(other))),
            }
        })
        .collect()
}

/// A prose line as a refusal names it: the first document of `dir` that holds it and its number
/// there, since `extract` is asked once for a line's text wherever it stands, and the text, cut
/// where it is long.
fn line_named(corpus: &Corpus, dir: &str, line: &[u16]) -> String {
    const SHOWN: usize = 80;
    let text = String::from_utf16_lossy(line);
    let shown = if text.chars().count() <= SHOWN {
        text
    } else {
        let cut: String = text.chars().take(SHOWN).collect();
        format!("{cut}…")
    };
    let held = eess_kernel::glob::Glob::negatable(dir, false)
        .ok()
        .and_then(|in_dir| {
            corpus
                .docs
                .iter()
                .filter(|doc| in_dir.is_match(&doc.rel))
                .find_map(|doc| {
                    let at = doc
                        .prose_lines()
                        .iter()
                        .position(|l| l.as_slice() == line)?;
                    Some(format!("line {} of {}", at + 1, doc.rel))
                })
        });
    match held {
        Some(place) => format!("{place} (\"{shown}\")"),
        None => format!("the line \"{shown}\""),
    }
}

/// What the caller's `extract` read of each test title: the cited path and title, or nothing.
type Titles = HashMap<String, Option<(String, String)>>;

/// The caller's `extract`, read for every test title of the project, as a reader of titles.
/// The scenario a test title cites: by what the caller's `extract` answered for it when it gave
/// one, else by the binding's `defaultExtract`.
fn cited_by(read: Option<&Titles>, title: &str) -> Option<(String, String)> {
    match read {
        Some(read) => read.get(title).cloned().flatten(),
        None => gherkin_ts::default_extract(title),
    }
}

fn extract_of(
    function: Option<u64>,
    project: &ts::Project,
    host: &mut Option<&mut Host<'_>>,
) -> Result<Result<Option<Titles>, String>, Refusal> {
    let Some(id) = function else {
        return Ok(Ok(None));
    };
    let mut titles: Vec<String> = gherkin_ts::it_titles(project)
        .into_iter()
        .map(|s| s.title)
        .collect();
    titles.dedup();
    let unique: Vec<String> = {
        let mut seen = HashSet::new();
        titles
            .into_iter()
            .filter(|t| seen.insert(t.clone()))
            .collect()
    };
    let values = match call_back(host, id, unique.iter().map(|t| vec![json!(t)]).collect())? {
        Ok(v) => v,
        Err(threw) => return Ok(Err(threw)),
    };
    Ok(Ok(Some(
        unique
            .into_iter()
            .zip(values)
            .map(|(title, value)| {
                let cite = match (value["path"].as_str(), value["title"].as_str()) {
                    (Some(path), Some(title)) => Some((path.to_string(), title.to_string())),
                    _ => None,
                };
                (title, cite)
            })
            .collect(),
    )))
}

/// The scenarios the caller's predicate (`include`, `isExempt`) holds for, by path and line.
fn scenarios_of(
    id: u64,
    set: &FeatureSet,
    host: &mut Option<&mut Host<'_>>,
) -> Result<Result<HashSet<(String, usize)>, String>, Refusal> {
    let all = set.scenarios();
    let each = all
        .iter()
        .map(|s| vec![json!({ "scenario": { "relPath": s.rel_path, "line": s.line } })])
        .collect();
    let values = match call_back(host, id, each)? {
        Ok(v) => v,
        Err(threw) => return Ok(Err(threw)),
    };
    Ok(Ok(all
        .iter()
        .zip(values)
        .filter(|(_, v)| v.as_bool() == Some(true))
        .map(|(s, _)| (s.rel_path.clone(), s.line))
        .collect()))
}

/// What the caller's md↔gherkin `extract` read of each prose line, by its text.
type Lines = HashMap<Vec<u16>, Vec<(String, Option<String>)>>;

/// What the caller's md↔gherkin `extract` reads of each prose line of the documents in `dir`,
/// by the line's text.
fn line_citations_of(
    function: &str,
    id: u64,
    corpus: &Corpus,
    dir: &str,
    host: &mut Option<&mut Host<'_>>,
) -> Result<Result<Lines, String>, Refusal> {
    let mut seen = HashSet::new();
    let lines: Vec<Vec<u16>> = md_gherkin::prose_lines(corpus, dir)?
        .into_iter()
        .filter(|l| seen.insert(l.clone()))
        .collect();
    let each = lines
        .iter()
        .map(|l| vec![json!(String::from_utf16_lossy(l))])
        .collect();
    let values = match call_back(host, id, each)? {
        Ok(v) => v,
        Err(threw) => return Ok(Err(threw)),
    };
    let read = lines
        .into_iter()
        .zip(values)
        .map(|(line, value)| match citations_answered(&value) {
            Ok(cites) => Ok((line, cites)),
            Err(said) => Err(another_kind(
                function,
                "extract",
                &said,
                &line_named(corpus, dir, &line),
                CITATIONS_TAKE,
            )),
        })
        .collect::<Result<Lines, Refusal>>()?;
    Ok(Ok(read))
}

/// What a judged call answers: a preset's receipt before `finishPreset`, every finding the host's
/// object with `keys`, its evidence beside them, or with `context` as the kernel takes it, which a
/// host hands on unread; or a value.
fn receipt(r: &CollectResult, context: bool) -> Value {
    if context {
        return json!({ "judged": true, "receipt": r });
    }
    let evidence = r.evidence.clone().unwrap_or_default();
    json!({ "receipt": {
        "violations": r.violations.iter().map(host_answer).collect::<Vec<_>>(),
        "examined": evidence.examined,
        "sourceEmpty": evidence.source_empty,
        "declaredEmpty": evidence.declared_empty,
        "deadGlob": evidence.dead_glob,
        "undecided": evidence.undecided,
        "looked": evidence.looked,
    } })
}

fn returned(v: Value) -> Value {
    Value::Object(Map::from_iter([("returned".to_string(), v)]))
}

/// How the host that calls takes the answer.
#[derive(Default)]
pub struct Asked {
    /// A receipt as the kernel takes it, which the host hands on unread.
    pub context: bool,
    /// The words a refusal of its corpus is said in.
    pub words: Words,
}

/// The answer to `function(...args)` in the working directory `from`, the projects read kept on
/// `projects` (the handle's): `{"receipt"}`, `{"returned"}`, `{"threw"}` (a message the binding
/// throws, as eess throws it) or `{"refused", "detail"}`; with `asked.context`, as every dialect's rule
/// is answered (`stopped_answer`).
pub fn answer(
    function: &str,
    args: &[Value],
    from: &str,
    projects: &mut ts::Projects,
    host: Option<&mut Host<'_>>,
    asked: Asked,
) -> Value {
    let context = asked.context;
    let refused = |r: Refusal| {
        if context {
            stopped_answer(Stopped::Refused(r.detail))
        } else {
            json!({ "refused": r.reason, "detail": r.detail })
        }
    };
    if let Some(what) = args.iter().find_map(opaque) {
        return refused(Refusal {
            reason: "value-not-data",
            detail: format!("{function}() was given {what}"),
        });
    }
    let mut io = crate::preset::session(from);
    let answer = match judged(function, args, from, projects, &mut io, host, asked) {
        Ok(Ok(v)) => v,
        Ok(Err(message)) => json!({ "threw": message }),
        Err(r) => return refused(r),
    };
    // The binding's own message, or what a function of the caller's threw (`or_threw!`).
    match answer["threw"].as_str() {
        Some(threw) if context => stopped_answer(Stopped::Threw(threw.to_owned())),
        _ => answer,
    }
}

/// `?` on a function of the caller's that threw: the binding throws what it threw, the host's own
/// error (`by: host`).
macro_rules! or_threw {
    ($e:expr) => {
        match $e? {
            Ok(v) => v,
            Err(threw) => return Ok(Ok(json!({ "threw": threw, "by": "host" }))),
        }
    };
}

/// `Err`: refused. `Ok(Err)`: what the binding throws, a message.
fn judged(
    function: &str,
    args: &[Value],
    from: &str,
    projects: &mut ts::Projects,
    io: &mut eess_kernel::Session,
    host: Option<&mut Host<'_>>,
    asked: Asked,
) -> Result<Result<Value, String>, Refusal> {
    let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
    let mut call = Call {
        function,
        args,
        from,
        projects,
        io,
        host,
        realm: SourceText::default(),
        asked,
    };
    let judged: Result<Value, String> = match function {
        "adrCitationsResolve" | "adrCitationStats" => return call.md_ts(),
        "diagramMatchesCode" => return call.diagram(),
        "embeddedDiagramsMatchCode" | "embeddedDiagramStats" => return call.embedded(),
        "tableErAgree" | "tableErStats" => return call.table_er(),
        "scenarioCitationsResolve" | "scenarioCitationStats" => return call.md_gherkin(),
        "scenarioTestsResolve"
        | "scenariosCovered"
        | "scenarioExemptionsCurrent"
        | "scenarioTestStats" => return call.gherkin_ts(),
        "citedScenarioSites" => return call.cited_sites(),
        "gherkinTsDefaultExtract" | "mdGherkinDefaultExtract" => {
            let text = arg(0);
            let text = text
                .as_str()
                .ok_or_else(|| not_ported("defaultExtract() not given text"))?;
            Ok(returned(if function == "gherkinTsDefaultExtract" {
                gherkin_ts::default_extract(text).map_or(
                    Value::Null,
                    |(path, title)| json!({ "path": path, "title": title }),
                )
            } else {
                Value::Array(
                    md_gherkin::default_extract(&crate::re::units(text))
                        .into_iter()
                        .map(|(path, title)| match title {
                            Some(title) => json!({ "path": path, "title": title }),
                            None => json!({ "path": path }),
                        })
                        .collect(),
                )
            }))
        }
        "files" => {
            let o = options_of(args.first(), &["glob", "cwd", "ignore"])?;
            let selected = files::files(
                &list(&o, "glob", "files()")?,
                text_of(&o, "cwd")?.as_deref(),
                &list(&o, "ignore", "files()")?,
                from,
            )?;
            let mut out = json!({ "elements": selected.elements.iter().map(|(path, abs)| json!({ "path": path, "absPath": abs })).collect::<Vec<_>>() });
            if selected.source_empty {
                out["sourceEmpty"] = json!(true);
            }
            Ok(returned(out))
        }
        "itTitleOf" | "itOrTestTitleOf" | "citedItTitles" => {
            let text = arg(0);
            let text = text
                .as_str()
                .ok_or_else(|| not_ported(format!("{function}() not given text")))?;
            Ok(returned(match function {
                "itTitleOf" => json!(it_title::it_title_of(text)),
                "itOrTestTitleOf" => json!(it_title::it_or_test_title_of(text)),
                _ => json!(it_title::cited_it_titles(text)),
            }))
        }
        other => {
            return Err(not_ported(format!(
                "the binding `{other}` is not judged natively"
            )));
        }
    };
    Ok(judged)
}

/// One call of a binding: what it was given, where it runs, and the texts a `corpusFromText`
/// input claimed (the realm's registry the binding then runs on).
struct Call<'c, 'h> {
    function: &'c str,
    args: &'c [Value],
    from: &'c str,
    projects: &'c mut ts::Projects,
    io: &'c mut eess_kernel::Session,
    host: Option<&'c mut Host<'h>>,
    realm: SourceText,
    asked: Asked,
}

impl Call<'_, '_> {
    /// Argument `i`, `null` when it was not given.
    fn arg(&self, i: usize) -> Value {
        self.args.get(i).cloned().unwrap_or(Value::Null)
    }

    /// `adrCitationsResolve` and `adrCitationStats` (`md-ts.ts`).
    fn md_ts(&mut self) -> Result<Result<Value, String>, Refusal> {
        let function = self.function;
        let from = self.from;
        Ok({
            let stats = function == "adrCitationStats";
            let o = options_of(
                self.args.get(if stats { 1 } else { 2 }),
                &["dir", "section", "mechanismColumn", "expectNonEmpty"],
            )?;
            let options = md_ts_options(&o)?;
            if !stats && options.expect_non_empty && options.preset.expect_empty {
                // Each declaration contradicts the other: the binding's own configuration error,
                // thrown as eess throws it (`ArchConfigError`, its subject).
                return Ok(Ok(json!({
                    "threw": "adrCitationsResolve was given both expectNonEmpty and expectEmpty. Declare that the ADRs cite tests (expectNonEmpty) or that they legitimately cite none (expectEmpty), not both.",
                    "class": "ArchConfigError",
                    "subject": "expectEmpty",
                })));
            }
            let corpus = corpus_of(&self.arg(0), from, &mut self.realm, &self.asked.words)?;
            if stats {
                md_ts::stats(&corpus, &options).map(|(citations, adrs)| {
                    returned(json!({ "citations": citations, "adrs": adrs }))
                })
            } else {
                let project = project_of(&self.arg(1), from, self.projects)?;
                self.io.source_text = std::mem::take(&mut self.realm);
                md_ts::adr_citations_resolve(&corpus, &project, &options, self.io)
                    .map(|r| receipt(&r, self.asked.context))
            }
        })
    }

    /// `diagramMatchesCode` (`mermaid-ts.ts`).
    fn diagram(&mut self) -> Result<Result<Value, String>, Refusal> {
        let from = self.from;
        Ok({
            let o = options_of(self.args.get(2), &["scope", "completeness"])?;
            let classes = mermaid_bind::diagram_classes(&diagram_of(&self.arg(0))?, from)?;
            let project = project_of(&self.arg(1), from, self.projects)?;
            mermaid_bind::diagram_matches_code(
                &classes,
                &project,
                text_of(&o, "scope")?.as_deref(),
                text_of(&o, "completeness")?.as_deref(),
                &unfinished(&o),
                self.io,
            )
            .map(|r| receipt(&r, self.asked.context))
        })
    }

    /// `embeddedDiagramsMatchCode` and `embeddedDiagramStats` (`md-mermaid.ts`).
    fn embedded(&mut self) -> Result<Result<Value, String>, Refusal> {
        let function = self.function;
        let from = self.from;
        Ok({
            let corpus = corpus_of(&self.arg(0), from, &mut self.realm, &self.asked.words)?;
            if function == "embeddedDiagramStats" {
                if self.args.len() > 1 {
                    return Err("embeddedDiagramStats() with more than the corpus".into());
                }
                let (documents, diagrams, skipped) = mermaid_bind::embedded_diagram_stats(&corpus);
                Ok(returned(
                    json!({ "documents": documents, "diagrams": diagrams, "skipped": skipped }),
                ))
            } else {
                let o = options_of(self.args.get(2), &["scope", "completeness"])?;
                let project = project_of(&self.arg(1), from, self.projects)?;
                self.io.source_text = std::mem::take(&mut self.realm);
                mermaid_bind::embedded_diagrams_match_code(
                    &corpus,
                    &project,
                    text_of(&o, "scope")?.as_deref(),
                    text_of(&o, "completeness")?.as_deref(),
                    &unfinished(&o),
                    self.io,
                )
                .map(|r| receipt(&r, self.asked.context))
            }
        })
    }

    /// `tableErAgree` and `tableErStats` (`md-mermaid-er.ts`).
    fn table_er(&mut self) -> Result<Result<Value, String>, Refusal> {
        let function = self.function;
        let from = self.from;
        Ok({
            let o = options_of(self.args.get(1), &["table", "entity", "docs"])?;
            let table = o
                .get("table")
                .and_then(Value::as_object)
                .ok_or("tableErAgree() without `table`")?;
            if let Some(k) = table
                .keys()
                .find(|k| !["section", "name", "type"].contains(&k.as_str()))
            {
                return Err(not_ported(format!(
                    "the table option `{k}` is not read natively"
                )));
            }
            // eess calls `options.entity(doc)` for every document: without one it throws a
            // TypeError, which is not reproduced (finding 5008).
            let Some(entity) = host_id(o.get("entity")) else {
                return Err(not_ported(format!(
                    "{function}() was not given an `entity` function"
                )));
            };
            let mut options = mermaid_bind::ErOptions {
                docs: text_of(&o, "docs")?.unwrap_or_else(|| "**".to_string()),
                section: re(
                    table.get("section").ok_or("a table without `section`")?,
                    "section",
                )?,
                name: re(table.get("name").ok_or("a table without `name`")?, "name")?,
                ty: table.get("type").map(|t| re(t, "type")).transpose()?,
                entity: None,
                by_document: None,
            };
            let corpus = corpus_of(&self.arg(0), from, &mut self.realm, &self.asked.words)?;
            // Asked of the documents `docs` names, as the binding asks it.
            let in_docs = eess_kernel::glob::Glob::negatable(&options.docs, false)?;
            let asked: Vec<&md::Doc> = corpus
                .docs
                .iter()
                .filter(|d| in_docs.is_match(&d.rel))
                .collect();
            let values = or_threw!(call_back(
                &mut self.host,
                entity,
                asked
                    .iter()
                    .map(|d| vec![json!({ "document": d.rel })])
                    .collect()
            ));
            options.by_document = Some(
                asked
                    .iter()
                    .zip(values)
                    .map(|(d, v)| Ok((d.rel.clone(), entity_answered(function, &d.rel, &v)?)))
                    .collect::<Result<_, Refusal>>()?,
            );
            if function == "tableErStats" {
                mermaid_bind::table_er_stats(&corpus, &options).map(
                    |(docs, entities, attributes)| {
                        returned(
                            json!({ "docs": docs, "entities": entities, "attributes": attributes }),
                        )
                    },
                )
            } else {
                self.io.source_text = std::mem::take(&mut self.realm);
                mermaid_bind::table_er_agree(&corpus, &options, &unfinished(&o), self.io)
                    .map(|r| receipt(&r, self.asked.context))
            }
        })
    }

    /// `scenarioCitationsResolve` and `scenarioCitationStats` (`md-gherkin.ts`).
    fn md_gherkin(&mut self) -> Result<Result<Value, String>, Refusal> {
        let function = self.function;
        let from = self.from;
        Ok({
            let o = options_of(self.args.get(2), &["dir", "extract"])?;
            let dir = text_of(&o, "dir")?.unwrap_or_else(|| "**".to_string());
            let corpus = corpus_of(&self.arg(0), from, &mut self.realm, &self.asked.words)?;
            let set = features_of(&self.arg(1), from)?;
            // eess reads the option with `??`: `undefined` and `null` are the option left out, and
            // it calls anything else, so a value that is no function threw there. It is refused,
            // where it used to be read as the option left out (bug 1040).
            let read = match o.get("extract") {
                None => None,
                Some(given) => match host_id(Some(given)) {
                    Some(id) => Some(or_threw!(line_citations_of(
                        function,
                        id,
                        &corpus,
                        &dir,
                        &mut self.host
                    ))),
                    None => {
                        return Err(not_ported(format!(
                            "{function}() was given an `extract` that is no function the caller wrote ({}). Give it a function, or leave the option out for eess's own reading of a citation.",
                            kind_of(given)
                        )));
                    }
                },
            };
            let by_host = |line: &[u16]| {
                read.as_ref()
                    .and_then(|r| r.get(line).cloned())
                    .unwrap_or_default()
            };
            let extract: md_gherkin::Extract<'_> =
                if read.is_some() { Some(&by_host) } else { None };
            if function == "scenarioCitationStats" {
                md_gherkin::stats_by(&corpus, &set, &dir, extract).map(|(citations, features, scenarios)| {
                returned(json!({ "citations": citations, "features": features, "scenarios": scenarios }))
            })
            } else {
                self.io.source_text = std::mem::take(&mut self.realm);
                md_gherkin::scenario_citations_resolve_by(
                    &corpus,
                    &set,
                    &dir,
                    extract,
                    &unfinished(&o),
                    self.io,
                )
                .map(|r| receipt(&r, self.asked.context))
            }
        })
    }

    /// `scenarioTestsResolve`, `scenariosCovered`, `scenarioExemptionsCurrent` and `scenarioTestStats` (`gherkin-ts.ts`).
    fn gherkin_ts(&mut self) -> Result<Result<Value, String>, Refusal> {
        let function = self.function;
        let from = self.from;
        Ok({
            let o = options_of(self.args.get(2), &["extract", "include", "isExempt"])?;
            let project = project_of(&self.arg(0), from, self.projects)?;
            let set = features_of(&self.arg(1), from)?;
            let read = or_threw!(extract_of(
                host_id(o.get("extract")),
                &project,
                &mut self.host
            ));
            let extract = |title: &str| cited_by(read.as_ref(), title);
            match function {
                "scenarioTestStats" => {
                    let (citations, scenarios) = gherkin_ts::stats_by(&project, &set, &extract);
                    Ok(returned(
                        json!({ "citations": citations, "scenarios": scenarios }),
                    ))
                }
                "scenariosCovered" => {
                    let held = match host_id(o.get("include")) {
                        Some(id) => Some(or_threw!(scenarios_of(id, &set, &mut self.host))),
                        None => None,
                    };
                    let include = |s: &load::Scenario| {
                        held.as_ref()
                            .is_none_or(|h| h.contains(&(s.rel_path.clone(), s.line)))
                    };
                    gherkin_ts::scenarios_covered_by(
                        &project,
                        &set,
                        &extract,
                        &include,
                        &unfinished(&o),
                        self.io,
                    )
                    .map(|r| receipt(&r, self.asked.context))
                }
                "scenarioExemptionsCurrent" => {
                    let Some(id) = host_id(o.get("isExempt")) else {
                        return Err(not_ported(
                            "scenarioExemptionsCurrent() without an `isExempt` function",
                        ));
                    };
                    let held = or_threw!(scenarios_of(id, &set, &mut self.host));
                    let is_exempt =
                        |s: &load::Scenario| held.contains(&(s.rel_path.clone(), s.line));
                    gherkin_ts::scenario_exemptions_current_by(
                        &project,
                        &set,
                        &extract,
                        &is_exempt,
                        &unfinished(&o),
                        self.io,
                    )
                    .map(|r| receipt(&r, self.asked.context))
                }
                _ => gherkin_ts::scenario_tests_resolve_by(
                    &project,
                    &set,
                    &extract,
                    &unfinished(&o),
                    self.io,
                )
                .map(|r| receipt(&r, self.asked.context)),
            }
        })
    }

    /// `citedScenarioSites` (`gherkin-ts.ts`).
    fn cited_sites(&mut self) -> Result<Result<Value, String>, Refusal> {
        let from = self.from;
        Ok({
            let project = project_of(&self.arg(0), from, self.projects)?;
            let set = features_of(&self.arg(1), from)?;
            let given = self.arg(2);
            let read = or_threw!(extract_of(host_id(Some(&given)), &project, &mut self.host));
            let extract = |title: &str| cited_by(read.as_ref(), title);
            Ok(returned(Value::Array(
            gherkin_ts::cited_scenario_sites_by(&project, &set, &extract)
                .into_iter()
                .map(|(key, site)| json!([key, { "title": site.title, "file": site.file, "line": site.line }]))
                .collect(),
        )))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `docs/a.md` and `docs/old/b.md` in a folder of their own, removed when dropped: one per
    /// fixture, as tests run side by side in one process.
    struct Fixture(std::path::PathBuf);
    impl Fixture {
        fn new() -> Fixture {
            static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "eess-crossvalidate-frozen-{}-{n}",
                std::process::id()
            ));
            std::fs::create_dir_all(dir.join("docs/old")).unwrap();
            std::fs::write(dir.join("docs/a.md"), "# A\n").unwrap();
            std::fs::write(dir.join("docs/old/b.md"), "# B\n").unwrap();
            Fixture(dir)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// The documents a recorded `corpus({ cwd, roots: ['docs/**'], ...options })` loads, or what it
    /// refuses.
    fn loaded(options: Value) -> Result<Vec<String>, String> {
        let fx = Fixture::new();
        let mut o = json!({ "cwd": fx.0.to_string_lossy(), "roots": ["docs/**"] });
        if let (Value::Object(o), Value::Object(more)) = (&mut o, options) {
            o.extend(more);
        }
        let arg = json!({ "chain": [{ "name": "corpus", "args": [o] }] });
        corpus_of(&arg, "/", &mut SourceText::default(), &Words::default())
            .map(|c| c.docs.iter().map(|d| d.rel.clone()).collect())
            .map_err(|r| r.detail)
    }

    /// `tableErAgree` and `tableErStats` call `options.entity(doc)` for every document; without the
    /// option eess throws a TypeError. They are declined, where they used to judge each document by
    /// a guess at its entity (finding 5008).
    #[test]
    fn a_table_binding_without_an_entity_function_is_declined() {
        let fx = Fixture::new();
        let corpus = json!({ "chain": [{ "name": "corpus", "args": [{ "cwd": fx.0.to_string_lossy(), "roots": ["docs/**"] }] }] });
        let table = json!({ "table": {
            "section": { "regex": "Properties", "flags": "" },
            "name": { "regex": "Name", "flags": "" },
        } });
        for function in ["tableErAgree", "tableErStats"] {
            let a = answer(
                function,
                &[corpus.clone(), table.clone()],
                "/",
                &mut ts::Projects::default(),
                None,
                Asked::default(),
            );
            assert_eq!(a["refused"], "rule-kind-not-ported", "{function}: {a}");
            assert_eq!(
                a["detail"],
                format!("{function}() was not given an `entity` function"),
                "{a}"
            );
        }
    }

    /// A project with a source file that cannot be read is refused by that reason, not by the one of a
    /// shape this crate does not read (bug 0910).
    #[test]
    fn a_project_with_a_file_that_cannot_be_read_is_refused_by_its_own_reason() {
        let fx = Fixture::new();
        let tsconfig = fx.0.join("tsconfig.json").to_string_lossy().into_owned();
        std::fs::write(&tsconfig, r#"{ "files": ["gone.ts"] }"#).unwrap();
        let project = json!({ "chain": [{ "name": "project", "args": [tsconfig] }] });
        let refused = project_of(&project, "/", &mut ts::Projects::default())
            .err()
            .expect("a refusal");
        assert_eq!(refused.reason, "source-file-not-read", "{}", refused.detail);
        assert!(
            refused.detail.starts_with(&format!("{tsconfig}: ")),
            "{}",
            refused.detail
        );
    }

    /// A pattern the binding tests as the caller's own RegExp, given `g` or `y`, is declined: eess
    /// carries its `lastIndex` between tests (`md-ts.ts` `extractCitations`, `md-mermaid-er.ts`), so
    /// `/mechanism/gi` finds the column in `header.some()` and then misses it in `findIndex()`
    /// (finding 5009). Without either flag it is read.
    #[test]
    fn a_tested_pattern_with_g_or_y_is_declined() {
        for flags in ["g", "gi", "y"] {
            let got = re(
                &json!({ "regex": "mechanism", "flags": flags }),
                "mechanismColumn",
            );
            assert!(
                got.as_ref().is_err_and(|r| r.detail.contains("lastIndex")),
                "{flags}"
            );
        }
        assert!(
            re(
                &json!({ "regex": "mechanism", "flags": "i" }),
                "mechanismColumn"
            )
            .is_ok()
        );
    }

    /// The fixture's folder with `docs/job.md` (an entity's table and its diagram, which draws one
    /// attribute the table lacks), `docs/story.md` (a citation of a feature file that is not there)
    /// and `specs/job.feature` added.
    struct Answers(Fixture);
    impl Answers {
        fn new() -> Answers {
            let fx = Fixture::new();
            let dir = &fx.0;
            std::fs::create_dir_all(dir.join("specs")).unwrap();
            std::fs::write(
                dir.join("docs/job.md"),
                "# Entity: Job\n\n## Properties\n\n| Property | Type |\n| --- | --- |\n| id | UUID |\n\n```mermaid\nerDiagram\n    Job {\n        UUID id PK\n        String phantom\n    }\n```\n",
            )
            .unwrap();
            std::fs::write(
                dir.join("docs/story.md"),
                "# Story\n\nSee `specs/gone.feature` for it.\n",
            )
            .unwrap();
            std::fs::write(
                dir.join("specs/job.feature"),
                "Feature: Job\n\n  Scenario: Run\n    Given a job\n",
            )
            .unwrap();
            Answers(fx)
        }
        fn made(&self, name: &str, roots: &str) -> Value {
            json!({ "chain": [{ "name": name, "args": [{ "cwd": self.0.0.to_string_lossy(), "roots": [roots] }] }] })
        }
        /// `function(...args)` with a host whose function answers `value` for every element.
        fn asked(&self, function: &str, args: &[Value], value: &Value) -> Value {
            let mut host = |call: Value| {
                let asked = call["each"].as_array().map_or(0, Vec::len);
                Ok(json!({ "values": vec![value.clone(); asked] }))
            };
            answer(
                function,
                args,
                "/",
                &mut ts::Projects::default(),
                Some(&mut host),
                Asked::default(),
            )
        }
        fn table_er(&self, function: &str, value: &Value) -> Value {
            let options = json!({
                "table": {
                    "section": { "regex": "Properties", "flags": "" },
                    "name": { "regex": "^Property$", "flags": "" },
                },
                "entity": { "host": 0 },
                "docs": "docs/job.md",
            });
            self.asked(function, &[self.made("corpus", "docs/**"), options], value)
        }
        fn citations(&self, function: &str, options: Value, value: &Value) -> Value {
            let args = [
                self.made("corpus", "docs/story.md"),
                self.made("features", "specs/**"),
                options,
            ];
            self.asked(function, &args, value)
        }
    }
    /// `entity` answers the entity's name, or `undefined` (`null` here) to pass the document over.
    /// An answer of any other kind used to be read as that `undefined`: the document left the
    /// judgement and the call was green. It refuses the call, at both functions (bug 1040).
    #[test]
    fn an_entity_of_another_kind_refuses_the_call() {
        let fx = Answers::new();
        let named = fx.table_er("tableErAgree", &json!("Job"));
        assert_eq!(named["receipt"]["examined"], 1, "{named}");
        assert_eq!(
            named["receipt"]["violations"][0]["message"],
            "erDiagram attribute 'phantom' of 'Job' is not a row of the property table",
            "{named}"
        );
        // `undefined`, and `null`, which is none on purpose.
        for none in [Value::Null, json!({ "$null": true })] {
            let passed_over = fx.table_er("tableErAgree", &none);
            assert_eq!(passed_over["receipt"]["examined"], 0, "{passed_over}");
            assert_eq!(
                fx.table_er("tableErStats", &none)["returned"]["docs"],
                0,
                "{none}"
            );
        }
        for (value, said) in [
            (json!(5), "the number 5"),
            (json!({ "$number": "NaN" }), "the number NaN"),
            (json!({ "$bigint": "5" }), "a bigint"),
            (json!(true), "true"),
            (json!(["Job"]), "a list"),
            (json!({ "name": "Job" }), "an object"),
            (json!({ "$opaque": "function" }), "a function"),
            (json!({ "$opaque": "symbol" }), "a symbol"),
            (
                json!({ "$opaque": "promise" }),
                "a promise (the function is not awaited: make it synchronous)",
            ),
            (json!({ "$deep": true }), "a value nested too deep to read"),
            // A record that holds a member named as a tag beside others is the caller's own.
            (json!({ "$null": true, "name": "Job" }), "an object"),
        ] {
            for function in ["tableErAgree", "tableErStats"] {
                let a = fx.table_er(function, &value);
                assert_eq!(a["refused"], "value-not-data", "{function} {value}: {a}");
                assert_eq!(
                    a["detail"],
                    format!(
                        "{function}()'s `entity` answered {said} for the document docs/job.md. It answers {ENTITY_TAKES}. An answer of another kind is not read as none, since the call would pass without what it was asked of: correct the function."
                    ),
                    "{value}"
                );
            }
        }
    }

    /// md↔gherkin's `extract` answers a list of citations for a line. An answer that is no list, or
    /// a citation in it that is none, used to be read as no citation: the line left the judgement.
    /// It refuses the call, at both functions (bug 1040).
    #[test]
    fn an_extract_of_another_kind_refuses_the_call() {
        let fx = Answers::new();
        let extract = || json!({ "extract": { "host": 0 } });
        let cited = fx.citations(
            "scenarioCitationsResolve",
            extract(),
            &json!([{ "path": "specs/gone.feature" }]),
        );
        // The heading, the empty lines and the line that cites: four lines, each answered the citation.
        assert_eq!(cited["receipt"]["examined"], 4, "{cited}");
        assert_eq!(
            cited["receipt"]["violations"][0]["message"],
            "cites `specs/gone.feature` — no such feature file in the set",
            "{cited}"
        );
        let titled = fx.citations(
            "scenarioCitationStats",
            extract(),
            &json!([{ "path": "specs/job.feature", "title": "Run" }]),
        );
        assert_eq!(titled["returned"]["citations"], 4, "{titled}");
        let none = fx.citations("scenarioCitationStats", extract(), &json!([]));
        assert_eq!(none["returned"]["citations"], 0, "{none}");
        for (value, said) in [
            (Value::Null, "`undefined`"),
            (json!({ "$null": true }), "null"),
            (json!("specs/gone.feature"), "a text"),
            (json!(""), "a text"),
            (json!(5), "the number 5"),
            (json!({ "path": "specs/gone.feature" }), "an object"),
            (json!([["specs/gone.feature"]]), "a citation that is a list"),
            (json!([null]), "a citation that is `undefined`"),
            (json!([{ "$null": true }]), "a citation that is null"),
            (json!([5]), "a citation that is the number 5"),
            (json!([{}]), "a citation with no `path` of its own"),
            (
                json!({ "$opaque": "promise" }),
                "a promise (the function is not awaited: make it synchronous)",
            ),
            (
                json!([{ "path": 5 }]),
                "a citation whose `path` is the number 5",
            ),
            (
                json!([{ "path": { "$null": true } }]),
                "a citation whose `path` is null",
            ),
            (
                json!([{ "path": "specs/job.feature", "title": 5 }]),
                "a citation whose `title` is the number 5",
            ),
            (
                json!([{ "path": "specs/job.feature", "title": { "$null": true } }]),
                "a citation whose `title` is null",
            ),
            (
                json!([{ "path": "specs/job.feature", "title": { "$opaque": "function" } }]),
                "a citation whose `title` is a function",
            ),
        ] {
            for function in ["scenarioCitationsResolve", "scenarioCitationStats"] {
                let a = fx.citations(function, extract(), &value);
                assert_eq!(a["refused"], "value-not-data", "{function} {value}: {a}");
                assert_eq!(
                    a["detail"],
                    format!(
                        "{function}()'s `extract` answered {said} for line 1 of docs/story.md (\"# Story\"). It answers {CITATIONS_TAKE}. An answer of another kind is not read as none, since the call would pass without what it was asked of: correct the function."
                    ),
                    "{value}"
                );
            }
        }
    }

    /// An `extract` that is no function was read as the option left out, and the call judged by
    /// eess's own reading of a citation; eess called it, and threw. It is refused; `null` is the
    /// option left out, as eess's `??` reads it (bug 1040).
    #[test]
    fn an_extract_that_is_no_function_refuses_the_call() {
        let fx = Answers::new();
        for (given, said) in [
            (json!(5), "the number 5"),
            (json!(0), "the number 0"),
            (json!("stories"), "a text"),
            (json!(false), "false"),
            (json!({}), "an object"),
        ] {
            for function in ["scenarioCitationsResolve", "scenarioCitationStats"] {
                let a = fx.citations(function, json!({ "extract": given }), &Value::Null);
                assert_eq!(
                    a["refused"], "rule-kind-not-ported",
                    "{function} {given}: {a}"
                );
                assert_eq!(
                    a["detail"],
                    format!(
                        "{function}() was given an `extract` that is no function the caller wrote ({said}). Give it a function, or leave the option out for eess's own reading of a citation."
                    ),
                    "{given}"
                );
            }
        }
        let left_out = fx.citations(
            "scenarioCitationsResolve",
            json!({ "extract": null }),
            &Value::Null,
        );
        assert_eq!(left_out["receipt"]["examined"], 1, "{left_out}");
    }

    /// A citation that holds a member named as a tag beside its own is a citation, as stock read it.
    #[test]
    fn a_citation_with_a_member_named_as_a_tag_is_a_citation() {
        let fx = Answers::new();
        let cited = fx.citations(
            "scenarioCitationStats",
            json!({ "extract": { "host": 0 } }),
            &json!([{ "path": "specs/job.feature", "$null": true }]),
        );
        assert_eq!(cited["returned"]["citations"], 4, "{cited}");
    }

    /// A line is named by the first document that holds it and its number there, and by its text,
    /// cut where it is long; by its text alone where no document of the corpus holds it.
    #[test]
    fn a_line_is_named_by_its_place_and_its_text() {
        let fx = Answers::new();
        let corpus = corpus_of(
            &fx.made("corpus", "docs/**"),
            "/",
            &mut SourceText::default(),
            &Words::default(),
        )
        .ok()
        .expect("the corpus");
        let line = |text: &str| -> Vec<u16> { text.encode_utf16().collect() };
        assert_eq!(
            line_named(&corpus, "**", &line("See `specs/gone.feature` for it.")),
            "line 3 of docs/story.md (\"See `specs/gone.feature` for it.\")"
        );
        assert_eq!(
            line_named(&corpus, "docs/job.md", &line("# Story")),
            "the line \"# Story\""
        );
        assert_eq!(
            line_named(&corpus, "**", &line(&"é".repeat(81))),
            format!("the line \"{}…\"", "é".repeat(80))
        );
    }

    const FROZEN_TAIL: &str = " A frozen glob that marks nothing leaves a rule over the frozen documents judging fewer than you named, and an absence rule over them passing on none.";

    /// `corpus({ frozen, expectEmptyFrozen, expectEmptyRoots })` is read as eess-md reads it (stock
    /// eess-md 0.19's answers on the same folder): no binding reads a document's frozen flag, and
    /// each declaration is refused where eess-md refuses it. Before, every one of these corpora was
    /// declined (the corpus() option `frozen` is not read natively, finding 4831).
    #[test]
    fn a_corpus_s_frozen_and_empty_declarations_are_read_as_eess_md_reads_them() {
        let both = Ok(vec!["docs/a.md".to_string(), "docs/old/b.md".to_string()]);
        assert_eq!(loaded(json!({ "frozen": ["docs/old/**"] })), both);
        assert_eq!(
            loaded(json!({ "frozen": ["docs/gone/**"] })),
            Err(format!(
                "corpus frozen glob 'docs/gone/**' marks none of the corpus's 2 documents — correct the glob, or name it in expectEmptyFrozen if its folder holds no record yet. Removing it is not the same: a record that lands there later is read as live.{FROZEN_TAIL}"
            ))
        );
        assert_eq!(
            loaded(json!({ "frozen": ["docs/gone/**"], "expectEmptyFrozen": ["docs/gone/**"] })),
            both
        );
        assert_eq!(
            loaded(json!({ "frozen": ["docs/old/**"], "expectEmptyFrozen": ["docs/old/**"] })),
            Err(format!(
                "corpus frozen glob 'docs/old/**' is declared in expectEmptyFrozen, but it marks 1 document now — drop it from expectEmptyFrozen.{FROZEN_TAIL}"
            ))
        );
        assert_eq!(
            loaded(json!({ "roots": ["docs/**", "gone/**"], "expectEmptyRoots": ["gone/**"] })),
            both
        );
        assert_eq!(
            loaded(json!({ "expectEmptyRoots": ["docs/**"] })),
            Err("corpus root 'docs/**' is declared empty in expectEmptyRoots, but it loads documents now — remove it from expectEmptyRoots so they are read.".to_string())
        );
    }
}
