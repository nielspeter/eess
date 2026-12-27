//! eess-md's exported functions a caller calls outside a rule, answered by the engine (finding
//! 5209): `{"op":"judge","kind":"call","plan":{"chain":[{"name","from","args"}]}}`, one recorded
//! call, its arguments as a plan holds them. What the host holds of a corpus is named, never sent:
//!
//! - `{"corpus": id}`: a corpus handed over (`corpus`), as a rule names it;
//! - `{"document": {"ticket", "index"}}`: a document of a corpus the engine loaded (`load`), with
//!   `"file"` when it names a copy the caller made of one with a `file` of its own (finding 5940);
//! - `{"tree": {"ticket", "index"} | {"text"}}`: a tree the engine read, of such a document or of a
//!   text: the readers read the text it is the parse of, as eess-md's own readers read the tree.
//!
//! The answer is the function's value (`Judgement::Output({"value"})`), or eess-md's refusal
//! (`Judgement::Refused`, thrown as its `ArchConfigError`), or a decline by its reason: an argument
//! the engine cannot read is never guessed at.
use eess_kernel::words::Words;
use std::collections::HashMap;

use serde_json::{Value, json};

use crate::docs::{D, FieldSpec, RegionOf};
use crate::field_reading::{self, Depth, Reading, Refused};
use crate::fields::{Cut, Form, Grammar};
use crate::judge::{Corpora, Held, Judgement};

static NULL: Value = Value::Null;

/// The field readers' patterns, compiled once for the process, where each call compiled them again
/// (finding 5949).
fn grammar() -> &'static Grammar {
    static GRAMMAR: std::sync::OnceLock<Grammar> = std::sync::OnceLock::new();
    GRAMMAR.get_or_init(Grammar::new)
}

/// Argument `i` of a call.
fn at(args: &[Value], i: usize) -> &Value {
    args.get(i).unwrap_or(&NULL)
}

/// A value, as the call's answer.
fn value(v: Value) -> Judgement {
    let mut o = serde_json::Map::new();
    o.insert("value".into(), v);
    Judgement::Output(Value::Object(o))
}

/// The loaded corpus and the index a reference (`{"ticket", "index"}`) names.
fn loaded_of(r: &Value) -> Result<(std::sync::Arc<crate::cmd::loaded::Loaded>, usize), String> {
    let (Some(ticket), Some(index)) = (r["ticket"].as_u64(), r["index"].as_u64()) else {
        return Err("a reference that names no document".into());
    };
    let loaded = crate::cmd::loaded::loaded(ticket)
        .ok_or("a document of a corpus the engine no longer holds")?;
    Ok((loaded, usize::try_from(index).unwrap_or(usize::MAX)))
}

/// The text a tree or document reference names, or a text given as it is.
fn text_of(v: &Value) -> Result<String, String> {
    if let Some(s) = v.as_str() {
        return Ok(s.to_string());
    }
    let named = v.get("tree").or_else(|| v.get("document"));
    let Some(r) = named else {
        return Err("a tree or document the engine did not read".into());
    };
    if let Some(text) = r["text"].as_str() {
        return Ok(text.to_string());
    }
    let (loaded, index) = loaded_of(r)?;
    loaded
        .document(index)
        .map(|d| d.text.to_string())
        .ok_or_else(|| "a document its corpus does not hold".into())
}

/// A document a call names (`{"document": {"ticket", "index"}, "file"?}`), as the readers read one.
fn document_of(v: &Value) -> Result<D, String> {
    let r = v
        .get("document")
        .ok_or("a document that is not one of a corpus the engine loaded")?;
    let (loaded, index) = loaded_of(r)?;
    let d = loaded
        .document(index)
        .ok_or("a document its corpus does not hold")?;
    // The parse the engine holds of the document, as a rule's field readers read it, where each call
    // parsed the text again (finding 5949).
    let mut read = D::of_facts(
        d.root, d.rel, d.frozen, d.text, d.not_read, d.model, &d.facts,
    );
    // A copy the caller made of the document with a `file` of its own (finding 5940): eess-md's
    // readers write `doc.file`, the copy's.
    if let Some(file) = v["file"].as_str() {
        read.file = file.to_string();
    }
    Ok(read)
}

fn strings(v: &Value, what: &str) -> Result<Vec<String>, String> {
    match v {
        Value::Null => Ok(Vec::new()),
        Value::Array(items) => items
            .iter()
            .map(|x| {
                x.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| format!("{what} holds a value that is not a string"))
            })
            .collect(),
        _ => Err(format!("{what} is not an array")),
    }
}

/// A recorded call (`{"chain": [{"name", "args"}]}`): its name and arguments.
fn call_of(v: &Value) -> Option<(&str, &[Value])> {
    let [call] = v.get("chain")?.as_array()?.as_slice() else {
        return None;
    };
    Some((
        call["name"].as_str()?,
        call["args"].as_array().map_or(&[][..], Vec::as_slice),
    ))
}

/// A field's `value`: eess-md's `cleanValue`, `longestOf(words)` or `untilDelimiter(chars)`.
fn cut_of(v: &Value) -> Result<Cut, String> {
    crate::judge::cut_named(v).ok_or_else(|| {
        "a `value` that is not cleanValue, longestOf or untilDelimiter, called outside a rule"
            .into()
    })
}

/// `resolveFieldValue`'s `region` option: the region read and the depth `checkRegion` checks.
fn region_of(v: &Value) -> Result<(RegionOf, Depth<'_>), String> {
    Ok(match v {
        Value::Null => (RegionOf::Whole, Depth::Absent),
        Value::String(s) if s == "header" => (RegionOf::Header, Depth::Absent),
        Value::Object(r) => {
            if let Some(k) = r.keys().find(|k| *k != "section" && *k != "depth") {
                return Err(format!("the region option `{k}`"));
            }
            let section = r
                .get("section")
                .and_then(Value::as_str)
                .ok_or("a region section that is not text")?;
            let (depth, native) = match r.get("depth") {
                None | Some(Value::Null) => (Depth::Absent, None),
                Some(Value::Number(n)) => {
                    (Depth::Number(n.as_f64().unwrap_or(f64::NAN)), n.as_u64())
                }
                Some(Value::Object(m)) => match m.get("$number").and_then(Value::as_str) {
                    Some(w) => (Depth::Written(w), None),
                    None => (Depth::NotANumber, None),
                },
                Some(_) => (Depth::NotANumber, None),
            };
            (
                RegionOf::Section(
                    crate::corpus_rule::NameOf::Exact(section.to_string()),
                    native,
                ),
                depth,
            )
        }
        other => return Err(format!("a region eess-md refuses as malformed: {other}")),
    })
}

/// `resolveFieldValue(doc, options)`: the value `haveField` reads, absent, or why it cannot be read.
fn resolve_field_value(args: &[Value], words: &Words) -> Result<Judgement, String> {
    let Value::Object(o) = at(args, 1) else {
        return Err("options that are not an object".into());
    };
    if let Some(k) = o.keys().find(|k| {
        ![
            "label", "aliases", "forms", "region", "oneOf", "value", "split",
        ]
        .contains(&k.as_str())
    }) {
        return Err(format!("the option `{k}` outside a rule"));
    }
    let label = o
        .get("label")
        .and_then(Value::as_str)
        .ok_or("a label that is not a string")?;
    let aliases = strings(o.get("aliases").unwrap_or(&NULL), "aliases")?;
    let forms = strings(o.get("forms").unwrap_or(&NULL), "forms")?
        .iter()
        .map(|f| Form::of(f))
        .collect::<Result<Vec<_>, _>>()?;
    let one_of = o.get("oneOf").is_some_and(|v| !v.is_null());
    // eess-md's own order: the labels, the forms, `oneOf`, then the region (`checkRegion`).
    if let Err(Refused::Config(m)) =
        field_reading::check_reader_options(label, &aliases, &forms, one_of, Depth::Absent)
    {
        return Ok(Judgement::Refused(m));
    }
    if let Some(m) = crate::judge::region_refusal(o.get("region"), "resolveFieldValue", words) {
        return Ok(Judgement::Refused(m));
    }
    let (region, depth) = region_of(o.get("region").unwrap_or(&NULL))?;
    if let Err(Refused::Config(m)) =
        field_reading::check_reader_options(label, &aliases, &forms, one_of, depth)
    {
        return Ok(Judgement::Refused(m));
    }
    // The caller's own `value` and `split`, called back on each text (`host.rs`).
    let cut = match o.get("value") {
        None | Some(Value::Null) => Cut::Clean,
        Some(v) if call_of(v).is_none() => match crate::host::function(v) {
            Some((id, _)) => Cut::Host(crate::host::HostCall::registered(id)),
            None => return Err("a `value` that is neither a function nor eess-md's cut".into()),
        },
        Some(v) => cut_of(v)?,
    };
    let split = match o.get("split") {
        None | Some(Value::Null) => None,
        Some(v) => match crate::host::function(v) {
            Some((id, _)) => Some(crate::host::HostCall::registered(id)),
            None => return Err("a `split` that is not a function".into()),
        },
    };
    let d = document_of(at(args, 0))?;
    let g = grammar();
    let spec = FieldSpec::general(label, &aliases, &forms, cut, region).with_split(split);
    Ok(match field_reading::resolve_field_value(&spec, g, &d) {
        Ok(reading) => value(reading_value(&reading)),
        Err(Refused::Config(m)) => Judgement::Refused(m),
        Err(Refused::ContractBroken) => return Err("the verdict broke its contract".into()),
    })
}

/// A field's reading, as `resolveFieldValue` answers it.
fn reading_value(reading: &Reading) -> Value {
    let undecided = |u: &field_reading::Undecided| json!({ "file": u.file, "line": u.line, "element": u.element, "message": u.message });
    match reading {
        Reading::Value {
            values,
            line,
            label,
            form,
            notes,
        } => json!({
            "kind": "value", "values": values, "line": line, "label": label, "form": form.name(),
            "notes": notes.iter().map(undecided).collect::<Vec<_>>(),
        }),
        Reading::Absent { message } => json!({ "kind": "absent", "message": message }),
        Reading::Unreadable { causes } => json!({
            "kind": "unreadable", "causes": causes.iter().map(undecided).collect::<Vec<_>>(),
        }),
    }
}

/// `collectTaskItems(root, { marks, source })`: the boxes of `source`, the text `root` is the parse of.
fn collect_task_items(args: &[Value], words: &Words) -> Result<Judgement, String> {
    let Value::Object(o) = at(args, 1) else {
        return Err("options that are not an object".into());
    };
    if let Some(k) = o.keys().find(|k| *k != "marks" && *k != "source") {
        return Err(format!("the option `{k}`"));
    }
    let source = o
        .get("source")
        .and_then(Value::as_str)
        .ok_or("options without the source text")?;
    if text_of(at(args, 0))? != source {
        return Err("a tree that is not the parse of `source`".into());
    }
    let marks = match crate::ledger_preset::validate_marks(&Value::Object(o.clone()), words) {
        Ok(m) => m,
        Err(crate::ledger_preset::Refusal::Config(m)) => return Ok(Judgement::Refused(m)),
        Err(crate::ledger_preset::Refusal::Unsupported(why)) => return Err(why),
    };
    Ok(value(crate::queries::collect_task_items(source, &marks)))
}

/// `findState(text, vocabulary, root?, labels = ['State'])`: the first state line of the header.
fn find_state(args: &[Value]) -> Result<Judgement, String> {
    let text = at(args, 0).as_str().ok_or("a text that is not a string")?;
    if !at(args, 2).is_null() && text_of(at(args, 2))? != text {
        return Err("a tree that is not the parse of the text".into());
    }
    let vocabulary = strings(at(args, 1), "the vocabulary")?;
    let labels = match at(args, 3) {
        Value::Null => vec!["State".to_string()],
        v => strings(v, "the labels")?,
    };
    let labels: Vec<&str> = if labels.is_empty() {
        vec!["State"]
    } else {
        labels.iter().map(String::as_str).collect()
    };
    let doc = crate::ledger::Doc::load("", String::new(), text.to_string());
    let found = crate::ledger::StateReader::new(&vocabulary, &labels)
        .states_in(&crate::ledger::Grammar::new(), &doc.prose())
        .into_iter()
        .next();
    Ok(value(found.map_or(Value::Null, |f| {
        let mut o = serde_json::Map::new();
        if let Some(state) = f.state {
            o.insert("state".into(), json!(state));
        }
        o.insert("raw".into(), json!(f.raw));
        o.insert("line".into(), json!(f.line));
        Value::Object(o)
    })))
}

/// The text a reader of code blocks is asked of (`proseText`, `unclosedFences`, `unterminatedFence`):
/// its tree, when one is passed, must be the engine's parse of it.
fn prose_text_arg(args: &[Value], tree_at: usize) -> Result<String, String> {
    let text = at(args, 0).as_str().ok_or("a text that is not a string")?;
    if !at(args, tree_at).is_null() && text_of(at(args, tree_at))? != text {
        return Err("a tree that is not the parse of the text".into());
    }
    Ok(text.to_string())
}

/// `proseText(text, setAside, root?)`, `unclosedFences(text, root?)`, `unterminatedFence(text, root)`.
fn prose(name: &str, args: &[Value]) -> Result<Judgement, String> {
    let (text, want) = match name {
        "proseText" => {
            let want = match at(args, 1).as_str() {
                Some(w @ ("code-blocks" | "closed-fences")) => w,
                _ => return Err("a set-aside mode that is neither".into()),
            };
            (prose_text_arg(args, 2)?, want)
        }
        "unclosedFences" => (prose_text_arg(args, 1)?, "unclosed-fences"),
        _ => (prose_text_arg(args, 1)?, "unterminated"),
    };
    let parsed = crate::link_rule::Parsed::of(&text);
    if want == "unterminated" {
        let doc = crate::ledger::Doc::load("", String::new(), text);
        return Ok(value(json!(doc.unterminated_fence())));
    }
    Ok(value(crate::cmd::loaded::prose_value(&text, &parsed, want)))
}

/// A cut's text: `cleanValue(raw)`, or the function `untilDelimiter(chars)` or `longestOf(words)`
/// made, called (`cut`: that function, `raw` the text).
fn cut(name: &str, args: &[Value]) -> Result<Judgement, String> {
    let (cut, raw) = match name {
        "cleanValue" => (Cut::Clean, at(args, 0)),
        _ => (cut_of(at(args, 0))?, at(args, 1)),
    };
    let raw = raw.as_str().ok_or("a value that is not a string")?;
    let units: Vec<u16> = raw.encode_utf16().collect();
    Ok(value(json!(String::from_utf16_lossy(
        &cut.cut(grammar(), &units)
    ))))
}

/// `tagIsLanguage(lang, language)`: a fence's tag names the language (ADR-019).
fn tag_is_language(args: &[Value]) -> Result<Judgement, String> {
    let language = at(args, 1)
        .as_str()
        .ok_or("a language that is not a string")?;
    let lang = match at(args, 0) {
        Value::Null => None,
        Value::String(s) => Some(s.as_str()),
        _ => return Err("a tag that is neither text nor null".into()),
    };
    Ok(value(json!(crate::code_blocks_rule::tag_is_language(
        lang, language
    ))))
}

/// The corpus argument `i` names (`{"corpus": id}`), held on this link.
pub(crate) fn held_of<'h>(
    args: &[Value],
    i: usize,
    corpora: &'h Corpora,
) -> Result<&'h Held, String> {
    let id = at(args, i)["corpus"]
        .as_str()
        .ok_or("a corpus the engine did not load (one built by hand)")?;
    corpora
        .get(id)
        .map(AsRef::as_ref)
        .ok_or_else(|| "a corpus the link does not hold".into())
}

/// A corpus the caller assembled by hand (`{"handBuilt": {"corpus", "root", "fileIndex",
/// "documents"}}`, finding 5302): answered as the loaded corpus `corpus` when it is that corpus's
/// root, index and documents, in its order (each document named by the corpus the engine loaded it
/// in and its index); any other is declined by what differs.
fn hand_built_of(made: &Value, held: &Held) -> Result<(), String> {
    let corpus = &held.given.corpus;
    if made["root"].as_str() != Some(corpus.root.as_str()) {
        return Err("a corpus built by hand whose root is not its documents' corpus's".into());
    }
    let index = strings(&made["fileIndex"], "a hand-built corpus's file index")?;
    let unique: std::collections::HashSet<&str> = index.iter().map(String::as_str).collect();
    let held_index: std::collections::HashSet<&str> =
        corpus.file_index.iter().map(String::as_str).collect();
    if unique != held_index {
        return Err(
            "a corpus built by hand whose file index is not its documents' corpus's".into(),
        );
    }
    let docs = made["documents"].as_array().map_or(&[][..], Vec::as_slice);
    let same = docs.len() == corpus.documents.len()
        && docs
            .iter()
            .enumerate()
            .all(|(i, d)| loaded_of(&d["document"]).is_ok_and(|(l, at)| at == i && l.holds(held)));
    if same {
        Ok(())
    } else {
        Err(
            "a corpus built by hand whose documents are not one loaded corpus's, in its order"
                .into(),
        )
    }
}

/// A query's answer as a call's: its value; what it threw or declined, the call's error.
fn answered(answer: crate::queries::Answer) -> Result<Judgement, String> {
    match answer {
        crate::queries::Answer::Output(v) => Ok(value(v)),
        crate::queries::Answer::Threw(t) => Err(format!("it threw {t}")),
        crate::queries::Answer::Declined(why) => Err(why),
    }
}

/// Patterns compiled, by source and flags: a call is asked again with the same pattern, and
/// compiling it cost each call 61 to 70 µs (bug 0707). At most [`PATTERNS_KEPT`]; past that the
/// kept ones go and are compiled again when asked.
static PATTERNS: std::sync::LazyLock<std::sync::Mutex<KeptPatterns>> =
    std::sync::LazyLock::new(Default::default);
type KeptPatterns = HashMap<(String, String), std::sync::Arc<crate::handoff::mentions::Pattern>>;
const PATTERNS_KEPT: usize = 256;

/// The pattern of `source` and `flags`, compiled once ([`PATTERNS`]); one that does not compile is
/// an error each time, never kept.
fn compiled(
    source: &str,
    flags: &str,
) -> Result<std::sync::Arc<crate::handoff::mentions::Pattern>, String> {
    compiled_in(&PATTERNS, source, flags)
}

/// Drops the compiled patterns: what a handle keeps goes with `clear()` (ADR-025 clause 12).
pub fn forget_patterns() {
    if let Ok(mut kept) = PATTERNS.lock() {
        kept.clear();
    }
}

/// [`compiled`], in the map `patterns`.
fn compiled_in(
    patterns: &std::sync::Mutex<KeptPatterns>,
    source: &str,
    flags: &str,
) -> Result<std::sync::Arc<crate::handoff::mentions::Pattern>, String> {
    let key = (source.to_string(), flags.to_string());
    if let Some(p) = patterns
        .lock()
        .ok()
        .and_then(|kept| kept.get(&key).cloned())
    {
        return Ok(p);
    }
    let made = std::sync::Arc::new(crate::handoff::mentions::Pattern::new(source, flags)?);
    if let Ok(mut kept) = patterns.lock() {
        if kept.len() >= PATTERNS_KEPT {
            kept.clear();
        }
        kept.insert(key, std::sync::Arc::clone(&made));
    }
    Ok(made)
}

/// `collectMentions(root, pattern, reading)`: every mention of `pattern` in one document, read and
/// unread, as `mentions()` finds them, without where each sits in the source.
fn collect_mentions(args: &[Value]) -> Result<Judgement, String> {
    let p = at(args, 1);
    let (Some(source), Some(flags)) = (p["regex"].as_str(), p["flags"].as_str()) else {
        return Err("a pattern that is not a RegExp".into());
    };
    let reading = at(args, 2);
    if let Some(k) = reading
        .as_object()
        .and_then(|o| o.keys().find(|k| k.as_str() != "keepBackticks"))
    {
        return Err(format!("the reading option `{k}`"));
    }
    let keep = reading["keepBackticks"] == true;
    let pattern = compiled(source, flags)?;
    // eess-md reads the tree alone (`findMentions(root, pattern, undefined)`): no source text.
    let arg = at(args, 0);
    let held = arg
        .get("tree")
        .filter(|r| r.get("text").is_none())
        .and_then(|r| loaded_of(r).ok())
        .and_then(|(loaded, index)| loaded.phrasing(index));
    let scanned = if let Some(phrasing) = held {
        crate::handoff::mentions::scan_phrasing(&phrasing, "", &pattern, keep)
    } else if arg.get("tree").is_some() {
        crate::parse::with_root!(&crate::cmd::corpus::tree_once(&text_of(arg)?), |root| {
            crate::handoff::mentions::scan(root, "", &pattern, keep)
        })
    } else if arg["type"] == "root" {
        crate::handoff::mentions::scan(arg, "", &pattern, keep)
    } else {
        return Err("a tree that is neither the engine's nor an mdast root".into());
    };
    if let Some((at, run)) = &scanned.first_empty {
        return Ok(Judgement::Refused(format!(
            "mentions: the pattern /{source}/{flags} matched an empty string at offset {at} of \"{run}\", so it cannot say where a mention is. Write a pattern that needs at least one character."
        )));
    }
    let found = scanned.found.json();
    let mentions: Vec<Value> = found["mentions"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|m| {
            let mut o = serde_json::Map::new();
            for k in ["line", "text", "groups", "inCode"] {
                o.insert(k.into(), m[k].clone());
            }
            if let Some(url) = m.get("link").map(|l| l["url"].clone()) {
                o.insert("link".into(), json!({ "url": url }));
            }
            if let Some(g) = m.get("codeGroups") {
                o.insert("codeGroups".into(), g.clone());
            }
            Value::Object(o)
        })
        .collect();
    Ok(value(json!({
        "mentions": mentions,
        "unread": found["unread"].clone(),
    })))
}

/// `matchTableRows(doc, { section, columns }, mode)`: the rows of the document's tables under the
/// section that carry every column, each with its table's index in the document's `tables`.
fn match_table_rows(args: &[Value]) -> Result<Judgement, String> {
    let r = at(args, 0)
        .get("document")
        .ok_or("a document that is not one of a corpus the engine loaded")?;
    let (loaded, index) = loaded_of(r)?;
    let d = loaded
        .document(index)
        .ok_or("a document its corpus does not hold")?;
    let mut q = crate::rows_rule::query_of(at(args, 1))?;
    q.first = match at(args, 2) {
        Value::Null => false,
        Value::String(m) if m == "all" => false,
        Value::String(m) if m == "first" => true,
        _ => return Err("a mode that is neither 'all' nor 'first'".into()),
    };
    Ok(value(crate::model::table_rows(&d.model, &q)))
}

/// `vocabulary(corpus, options)`'s terms: each a text (a term `normalize` made into anything else
/// is declined by name).
fn vocabulary(args: &[Value], corpora: &Corpora, words: &Words) -> Result<Judgement, String> {
    let held = held_of(args, 0, corpora)?;
    let Value::Object(o) = at(args, 1) else {
        return Err("vocabulary options that are not an object".into());
    };
    let v = crate::terms_rule::vocabulary(&held.md, &crate::judge::vocabulary_options(o, words)?)?;
    if v.objects > 0 || v.terms.iter().any(|t| t.starts_with('\u{0}')) {
        return Err("a term `normalize` made into something other than text".into());
    }
    let mut terms: Vec<&String> = v.terms.iter().collect();
    terms.sort();
    Ok(value(json!(terms)))
}

/// The corpus argument 1 names and the index in it of the document argument 2 names (by its path).
fn held_document<'h>(args: &[Value], corpora: &'h Corpora) -> Result<(&'h Held, usize), String> {
    let held = held_of(args, 1, corpora)?;
    let rel = at(args, 2)["relPath"]
        .as_str()
        .ok_or("a document that is not one of a corpus the engine loaded")?;
    let d = held
        .md
        .docs
        .iter()
        .position(|x| x.rel == rel)
        .ok_or("a document its corpus does not hold")?;
    Ok((held, d))
}

/// A document predicate eess-md exports, asked of one document of a corpus outside a rule (finding
/// 5252): `token.test(doc)` and `token.undecided(doc)`. The token is read as `docs(corpus).that()
/// .satisfy(token)` reads it, and judged on that document: `membership` true, false, or `null` with
/// the causes it cannot judge the document by (ADR-021).
fn test_document(args: &[Value], corpora: &Corpora, words: &Words) -> Result<Judgement, String> {
    let (held, d) = held_document(args, corpora)?;
    let c = &held.md;
    let chain = [
        json!({ "name": "docs", "args": [at(args, 1)] }),
        json!({ "name": "that", "args": [] }),
        json!({ "name": "satisfy", "args": [at(args, 0)] }),
    ];
    let rule = match crate::judge::doc_rule_of(&chain, words) {
        Ok(r) => r,
        Err(crate::builder::RunError::Config(m)) => return Ok(Judgement::Refused(m)),
        Err(crate::builder::RunError::Unsupported(why)) => return Err(why),
    };
    // Read as `liftToDocument`'s `docMembership` reads `inDocuments(p)`'s `p`, which is what the host
    // hands here for it: `membership([p], 'all', doc)` (finding 5738). eess-md's own document
    // predicates read their hand-written ones as they hold them.
    let _reading = crate::host::reading(crate::host::Reading::Spread { all: true });
    let m = crate::corpus_rule::fold(rule.preds.iter().map(|p| p.judge(c, &d)), true);
    let refusal = refusal_of_test(args, &m);
    let mut answer = membership_answer(m, None)?;
    if let (Some(refusal), Judgement::Output(Value::Object(o))) = (refusal, &mut answer)
        && let Some(Value::Object(v)) = o.get_mut("value")
    {
        v.insert("refusal".into(), refusal);
    }
    Ok(answer)
}

/// What `predicateHaveField(...).test(doc)` throws, asked by the caller itself (`args[3]`, `true`:
/// the token, not a lift of it), for a document it cannot judge: eess-md's own refusal, naming the
/// first cause (`{"subject", "message"}`). Every other token's undecided `test()` is the kernel's
/// `refuseUndecided`.
fn refusal_of_test(args: &[Value], m: &crate::corpus_rule::M) -> Option<Value> {
    let crate::corpus_rule::M::Unknown(causes) = m else {
        return None;
    };
    if at(args, 3) != &Value::Bool(true)
        || at(args, 0)["chain"][0]["name"].as_str() != Some("predicateHaveField")
    {
        return None;
    }
    let first = causes.first();
    let element = first.map_or("", |c| c.element.as_str());
    let message = first.map_or("", |c| c.message.as_str());
    Some(json!({
        "subject": first.map_or("predicateHaveField()", |c| c.element.as_str()),
        "message": format!(
            "predicateHaveField cannot judge {element}: {message}. Apply it through a rule, which reports this, or forward its undecided() with its test() (ADR-021)."
        ),
    }))
}

/// A membership, as `testDocument` and `testInSections` answer it: `true`, `false`, or `null` with
/// the causes. `file_as` is the file of the document the caller made of the corpus's (a copy, finding
/// 5940): a cause on the corpus's document is written on it, as eess-md writes `doc.file`.
fn membership_answer(
    m: crate::corpus_rule::M,
    file_as: Option<(&str, &str)>,
) -> Result<Judgement, String> {
    let cause = |u: &crate::corpus_rule::Undecided| {
        let file = match file_as {
            Some((of, made)) if u.file == of => made,
            _ => u.file.as_str(),
        };
        let mut c =
            json!({ "file": file, "line": u.line, "element": u.element, "message": u.message });
        // A member the host holds is named by its place, and the host hands back its own: the
        // reader that writes it is the host's (`refuseUndecided`, finding 5758).
        if let (Some(w), Value::Object(o)) = (&u.written, &mut c) {
            for (k, v) in w.iter().filter(|(_, v)| v.get("$member").is_some()) {
                o.insert(k.clone(), v.clone());
            }
        }
        c
    };
    Ok(value(match m {
        crate::corpus_rule::M::Yes => json!({ "membership": true, "causes": [] }),
        crate::corpus_rule::M::No => json!({ "membership": false, "causes": [] }),
        crate::corpus_rule::M::Unknown(u) => {
            json!({ "membership": null, "causes": u.iter().map(cause).collect::<Vec<_>>() })
        }
        crate::corpus_rule::M::Throws | crate::corpus_rule::M::Pending => {
            return Err("a predicate the host has not answered for this document".into());
        }
    }))
}

/// Whether a plan's value holds something the caller wrote (a value the host holds, `{"host": n}`),
/// at any depth.
fn holds_host(v: &Value) -> bool {
    match v {
        Value::Object(o) => crate::host::reference(v).is_some() || o.values().any(holds_host),
        Value::Array(items) => items.iter().any(holds_host),
        _ => false,
    }
}

/// `inSections(p).test(e)` and `.undecided(e)` of an element the caller made on a line of a document
/// of a corpus the engine loaded (`{ doc, line }`, finding 5940): `p` read as a rule reads
/// `inSections(p)`'s, and judged on the element's document and line as a rule judges its elements
/// (strong Kleene `any` over the sections `p` selects that hold the line).
fn test_in_sections(args: &[Value], corpora: &Corpora, words: &Words) -> Result<Judgement, String> {
    let (held, d) = held_document(args, corpora)?;
    let doc = at(args, 2);
    let c = &held.md;
    let lift = crate::judge::in_sections_of(at(args, 0), words)?;
    let made = doc["file"].as_str();
    // eess-md hands a section predicate the sections of the caller's copy, each `doc` the copy; the
    // engine's sections are of the corpus's document, so a hand-written one is not asked of them.
    if made.is_some() && holds_host(at(args, 0)) {
        return Err(
            "a hand-written section predicate asked of a copy the caller made of a document".into(),
        );
    }
    let of = c.file(d);
    let file_as = made.map(|made| (of.as_str(), made));
    if at(args, 3).is_null() {
        return lines_table(&lift, c, d, holds_host(at(args, 0)), file_as);
    }
    let line = at(args, 3)
        .as_u64()
        .and_then(|l| usize::try_from(l).ok())
        .ok_or("a line that is not a whole number")?;
    membership_answer(lift.judge(c, d, line), file_as)
}

/// `testInSections` with no line: the answer for every line from 0 to the last any section holds,
/// asked once per token and document by a caller that asks of many lines (finding 5940). Each line
/// names its answer in `answers` (`{"membership", "causes"}`, as one line's call answers); `null`
/// for a line whose call would not be answered so. A token with something the caller wrote in it
/// (`{"table": null}`) is asked a line at a time, as each of its asks calls the caller's functions.
fn lines_table(
    lift: &crate::lift::Lift,
    c: &crate::link_rule::MdCorpus,
    d: usize,
    holds_host: bool,
    file_as: Option<(&str, &str)>,
) -> Result<Judgement, String> {
    if holds_host {
        return Ok(value(json!({ "table": null })));
    }
    let last = c.models[d]
        .sections
        .iter()
        .map(|s| crate::num::usize_of(s.end_line))
        .max()
        .unwrap_or(0);
    let mut answers: Vec<Value> = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut lines: Vec<Value> = Vec::with_capacity(last + 1);
    for m in lift.judge_lines(c, d, last) {
        let Ok(Judgement::Output(v)) = membership_answer(m, file_as) else {
            lines.push(Value::Null);
            continue;
        };
        let answer = v.get("value").cloned().unwrap_or(Value::Null);
        let key = answer.to_string();
        let i = *seen.entry(key).or_insert_with(|| {
            answers.push(answer);
            answers.len() - 1
        });
        lines.push(json!(i));
    }
    Ok(value(
        json!({ "table": { "answers": answers, "lines": lines } }),
    ))
}

/// One of eess-md's exported functions, called outside a rule.
pub fn call(step: &Value, corpora: &Corpora, words: &Words) -> Judgement {
    let name = step["name"].as_str().unwrap_or_default();
    let args = step["args"].as_array().map_or(&[][..], Vec::as_slice);
    let answer = match name {
        "resolveFieldValue" => resolve_field_value(args, words),
        "collectTaskItems" => collect_task_items(args, words),
        "findState" => find_state(args),
        "proseText" | "unclosedFences" | "unterminatedFence" => prose(name, args),
        "cleanValue" | "cut" => cut(name, args),
        "tagIsLanguage" => tag_is_language(args),
        "presentExternalRoots" => strings(at(args, 0), "the roots")
            .map(|roots| value(json!(crate::pointers::present_external_roots(&roots)))),
        "ledgerStats" => {
            let chain = [step.clone()];
            return match held_of(args, 0, corpora) {
                Ok(held) => match crate::judge::judge_ledger(name, &chain, held, false, words) {
                    Judgement::Output(v) => value(v),
                    other => other,
                },
                Err(why) => Judgement::Declined(format!("ledgerStats(): {why}")),
            };
        }
        "trim" => at(args, 0)
            .as_str()
            .map(|t| value(json!(crate::html::js_trim(t))))
            .ok_or_else(|| "a value that is not a string".to_string()),
        "collectMentions" => collect_mentions(args),
        "resolveLink" => {
            let hand_built = at(args, 1).get("handBuilt");
            let held = match hand_built {
                Some(made) => held_of(std::slice::from_ref(&made["corpus"]), 0, corpora)
                    .and_then(|held| hand_built_of(made, held).map(|()| held)),
                None => held_of(args, 1, corpora),
            };
            held.and_then(|held| {
                answered(crate::queries::resolve_link_with(
                    args,
                    &held.md,
                    hand_built.is_none(),
                ))
            })
        }
        // Every link of the named documents at once, for the host's kept answers (bug 0698).
        "resolveLinksOf" => held_of(args, 1, corpora)
            .and_then(|held| answered(crate::queries::resolve_links_of(args, &held.md))),
        "matchTableRows" => match_table_rows(args),
        "githubAnchors" => at(args, 0)
            .as_str()
            .and_then(|q| crate::resolve::github_answer(q, args.get(1..).unwrap_or(&[])))
            .map(value)
            .ok_or_else(|| "a question githubAnchors does not answer".to_string()),
        "vocabulary" => vocabulary(args, corpora, words),
        "testDocument" => test_document(args, corpora, words),
        "testInSections" => test_in_sections(args, corpora, words),
        "parseCodeBlocks" => crate::code_blocks_rule::parse_plan(args, corpora, words),
        "readCodeBlockVerdicts" => crate::code_blocks_rule::read_verdicts(args, words),
        _ => Err(format!(
            "{name}() is not one of eess-md's functions the engine answers"
        )),
    };
    answer.unwrap_or_else(|why| Judgement::Declined(format!("{name}(): {why}")))
}

#[cfg(test)]
mod tests {
    /// Bug 0707: a pattern asked again is the one compiled before; one that does not compile is an
    /// error each time.
    #[test]
    fn a_pattern_is_compiled_once() {
        let one = super::compiled("bug (\\d{4})", "g").unwrap();
        let two = super::compiled("bug (\\d{4})", "g").unwrap();
        assert!(std::sync::Arc::ptr_eq(&one, &two));
        assert!(super::compiled("(", "g").is_err());
        assert!(super::compiled("(", "g").is_err());
    }

    /// Bug 0707: past [`super::PATTERNS_KEPT`] the kept patterns go, and the one asked is kept.
    #[test]
    fn the_kept_patterns_are_bounded() {
        let patterns = std::sync::Mutex::default();
        for i in 0..=super::PATTERNS_KEPT {
            super::compiled_in(&patterns, &format!("bug {i}"), "g").unwrap();
        }
        let kept = patterns.lock().unwrap();
        assert!(kept.len() <= super::PATTERNS_KEPT, "{}", kept.len());
        assert!(kept.contains_key(&(format!("bug {}", super::PATTERNS_KEPT), "g".to_string())));
    }
}
