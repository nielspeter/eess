//! The questions a test asks an eess-md builder without running it (the builder-query seam,
//! `native/conformance/cases/queries/eess-md/`): `.select({ label, identify })`, and a builder step
//! that throws while the chain is written. A selection's elements are eess-md's element objects as
//! data (`MdSection`, `MdLink`, `MdMention`, `MdTaskItem`, `MdTerm`, `MdPointer`, a document), each
//! with its document written `{ $document: relPath, file, frozen }`. `identify` is the test's own
//! function handed back (`{ $echo: "function" }`), not an answer.
//!
//! `select()` is `RuleBuilder.select`: the elements every predicate admits (`partition`); a subject a
//! predicate cannot judge refuses (`refuseUndecided`), and `links()`/`mentions()` refuse first when
//! their predicates reach a link or mention they cannot read.
use crate::num::usize_of;
use eess_kernel::words::{TYPESCRIPT, Words};
use serde_json::{Map, Value, json};

use crate::builder::RunError;
use crate::corpus_rule::{self, Pred, Undecided};
use crate::judge::{self, Held};
use crate::link_rule::MdCorpus;

/// eess's answer to one question, natively.
#[derive(Debug, PartialEq)]
pub enum Answer {
    /// What the question returned, as data.
    Output(Value),
    /// What it threw: `<name>: <first line of the message, 300 UTF-16 units>`.
    Threw(String),
    /// Not answered natively: why.
    Declined(String),
}

/// `refuseUndecided`'s remedy for a door named by a string.
const REPORTING_TERMINALS: &str =
    "or use the rule's check(), warn() or violations(), which report it";

/// The recorder's `threw`: `<name>: <first line of the message, 300 UTF-16 units>`.
pub fn threw(name: &str, message: &str) -> String {
    let first: Vec<u16> = message
        .split('\n')
        .next()
        .unwrap_or("")
        .encode_utf16()
        .take(300)
        .collect();
    format!("{name}: {}", String::from_utf16_lossy(&first))
}

/// Why a selection has no elements: the answer that stands instead, or the `ArchConfigError` a
/// door throws, with its whole message.
pub enum Stop {
    Answer(Answer),
    Refused(String),
}

impl From<Answer> for Stop {
    fn from(a: Answer) -> Stop {
        Stop::Answer(a)
    }
}

impl Stop {
    /// As the recorder writes it.
    fn answer(self) -> Answer {
        match self {
            Stop::Answer(a) => a,
            Stop::Refused(m) => Answer::Threw(threw("ArchConfigError", &m)),
        }
    }
}

/// `refuseUndecided(undecided, 'select()')`: the `ArchConfigError` it throws.
fn refusal(undecided: &[(String, String)]) -> Stop {
    let Some(first) = undecided.first() else {
        return Stop::Answer(Answer::Declined(
            "a lifted predicate that cannot judge a document (an undecided scope over links)"
                .into(),
        ));
    };
    refusal_of(first, undecided.len())
}

/// [`refusal`] naming `first` of `count` causes.
fn refusal_of((element, message): &(String, String), count: usize) -> Stop {
    let more = if count == 1 {
        String::new()
    } else {
        format!(" (and {} more)", count - 1)
    };
    Stop::Refused(format!(
        "select() cannot answer: a predicate cannot judge a subject, and select() hands back no findings to report it. {element}: {message}{more}. Fix the cause, {REPORTING_TERMINALS}."
    ))
}

/// `selectMatching`'s door over what the predicates `kept` and the causes they gave: `const [first]
/// = undecided` reads only the first cause (finding 5736): one `undefined` refuses nothing, and
/// `select()` answers what the predicates admitted; one `null` throws reading its `element`, which
/// the host throws; any other refuses, naming it.
pub(crate) fn door<E>(kept: E, undecided: &[Undecided]) -> Result<E, Stop> {
    let Some(first) = undecided.first() else {
        return Ok(kept);
    };
    match first.absent() {
        Some("null") => {
            crate::host::throw_reading("null", "element");
            Ok(kept)
        }
        Some(_) => Ok(kept),
        // `${first.element}: ${first.message}`, each member the host holds written there
        // (findings 5737, 5758): where writing one threw, or is waited for, the reading ends there.
        None => match crate::host::door_texts(
            first.written.as_deref(),
            (&first.element, &first.message),
        ) {
            Some(pair) => Err(refusal_of(&pair, undecided.len())),
            None => Ok(kept),
        },
    }
}

/// A document of the corpus, as an answer names it.
pub(crate) fn doc_json(c: &MdCorpus, d: usize) -> Value {
    json!({ "$document": c.docs[d].rel, "file": c.file(d), "frozen": c.frozen[d] })
}

/// A JavaScript number from a float: an integer is written without a fraction.
pub(crate) fn js_num(x: f64) -> Value {
    if x.fract() == 0.0 && x.is_finite() && x.abs() < 9e15 {
        json!(x as i64)
    } else {
        json!(x)
    }
}

/// Answers one recorded question: `function` (`select`, `(throws)`), the receiver's `plan`, the
/// arguments, over the corpus the plan names.
pub fn answer(function: &str, plan: &Value, args: &[Value], held: &Held) -> Answer {
    let Some(chain) = plan["chain"].as_array().filter(|c| !c.is_empty()) else {
        return Answer::Declined("the builder's making was not recorded".into());
    };
    if chain.iter().any(|s| s.get("opaque").is_some()) {
        return Answer::Declined("a builder made outside the recorder".into());
    }
    match function {
        "select" => select(chain, args, held),
        "(throws)" => {
            // The chain with the step that threw: `select` refuses when it runs; any other step
            // refuses while the builder is read.
            let (last, before) = chain.split_last().unwrap_or((&chain[0], &[]));
            if last["name"] == "select" && !before.is_empty() {
                let args = last["args"].as_array().cloned().unwrap_or_default();
                return select(before, &args, held);
            }
            match built(chain, &held.md) {
                Err(a) => a,
                Ok(()) => Answer::Output(json!({ "$built": true })),
            }
        }
        "parseCodeBlocks" => Answer::Declined(
            "parseCodeBlocks(): a hand-written code-block parser (stays with Node)".into(),
        ),
        // A function the test handed a corpus (`pure function (dialect)` tests).
        "resolveLink" => resolve_link(step_args(&chain[0]), &held.md),
        "classify" | "lines" | "tokens" if chain.len() == 1 && chain[0]["name"] == "citedPaths" => {
            cited_paths(function, step_args(&chain[0]), args, &held.md)
        }
        "honestyAtClose" | "ledgerStats" => ledger(function, chain, held),
        // A builder's entry point is a case only when it threw (a builder it returns is a recipe):
        // the refusal it throws while the builder is written.
        entry if chain.len() == 1 && chain[0]["name"] == entry && BUILDERS.contains(&entry) => {
            match built(chain, &held.md) {
                Err(a) => a,
                Ok(()) => Answer::Output(json!({ "$built": true })),
            }
        }
        other => Answer::Declined(format!("the query `{other}` has no native counterpart")),
    }
}

/// The builders `built` reads.
const BUILDERS: [&str; 9] = [
    "docs",
    "sections",
    "pointers",
    "taskItems",
    "mentions",
    "terms",
    "fields",
    "rows",
    "links",
];

fn step_args(step: &Value) -> &[Value] {
    step["args"].as_array().map(Vec::as_slice).unwrap_or(&[])
}

/// `honestyAtClose(corpus, options)` and `ledgerStats(corpus, options)` called by the test: what
/// they throw while the options are read, and `ledgerStats`' counts.
fn ledger(name: &str, chain: &[Value], held: &Held) -> Answer {
    match judge::judge_ledger(name, chain, held, false, &TYPESCRIPT) {
        judge::Judgement::Refused(m) => Answer::Threw(threw("ArchConfigError", &m)),
        judge::Judgement::Output(v) => Answer::Output(v),
        judge::Judgement::Declined(why) => Answer::Declined(why),
        judge::Judgement::Judged { .. } => Answer::Declined(format!(
            "{name}(): its receipt as a query's answer is not written natively"
        )),
    }
}

/// `resolveLink(link, corpus, options?)` (`model/resolve-link.ts`): the one case the link is, its
/// target document written as an answer names one.
pub(crate) fn resolve_link(args: &[Value], c: &MdCorpus) -> Answer {
    resolve_link_with(args, c, true)
}

/// [`resolve_link`]; without the corpus's own matchers (`internals: false`) for a corpus the caller
/// assembled by hand from a loaded one's documents, root and index, which `corpus()` registered
/// none for: a file it did not load is outside its roots (plan 0404).
pub(crate) fn resolve_link_with(args: &[Value], c: &MdCorpus, internals: bool) -> Answer {
    let link = args.first().unwrap_or(&Value::Null);
    if !args
        .get(1)
        .is_some_and(|a| a.get("corpus").is_some() || a.get("handBuilt").is_some())
    {
        return Answer::Declined("resolveLink(): no corpus as the second argument".into());
    }
    let (Some(url), Some(external), Some(from)) = (
        link["url"].as_str(),
        link["external"].as_bool(),
        link["doc"]["relPath"].as_str(),
    ) else {
        return Answer::Declined(
            "resolveLink(): a link whose url, external or doc.relPath is not text or a boolean"
                .into(),
        );
    };
    let options = match judge::resolve_options(args.get(2..).unwrap_or(&[]), &TYPESCRIPT) {
        Ok(o) => o,
        Err(why) => return Answer::Declined(format!("resolveLink(): {why}")),
    };
    if external {
        return Answer::Output(json!({ "kind": "external" }));
    }
    let root = std::path::PathBuf::from(&c.root);
    let target = if internals {
        c.resolver(&root).resolve(url, from, &options.native())
    } else {
        crate::resolve::Corpus::new(&root, &c.roots, &c.files, &c.docs).resolve(
            url,
            from,
            &options.native(),
        )
    };
    Answer::Output(target_json(c, &target))
}

/// `resolveLinksOf(documents, corpus)`: what `resolveLink(link, corpus)` answers, with the default
/// options, for every distinct link (`url`, `external`) each named document of the held corpus
/// holds, in one request and from one resolver (bug 0698: a call per link cost about 30 µs where
/// eess-md 0.19.0 took 1.5 to 2.3). `{"targets": [answer…], "rows": [[document, url, external,
/// target]…]}`: each distinct answer once, as [`resolve_link_with`] writes it; `target` its place, or
/// `null` for an answer read from a file outside the corpus, which may change and is not kept
/// ([`crate::resolve::Corpus::resolve_vouched`]). A document the corpus does not hold has no rows.
pub(crate) fn resolve_links_of(args: &[Value], c: &MdCorpus) -> Answer {
    let Some(named) = args.first().and_then(Value::as_array) else {
        return Answer::Declined("resolveLinksOf(): no list of documents".into());
    };
    let native = judge::resolve_options(&[], &TYPESCRIPT).map(|o| o.native());
    let Ok(native) = native else {
        return Answer::Declined("resolveLinksOf(): the default options".into());
    };
    let root = std::path::PathBuf::from(&c.root);
    let resolver = c.resolver(&root);
    let mut targets: Vec<Value> = Vec::new();
    let mut placed: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut rows: Vec<Value> = Vec::new();
    for rel in named.iter().filter_map(Value::as_str) {
        let Some(d) = c.docs.iter().position(|x| x.rel == rel) else {
            continue;
        };
        let mut seen: std::collections::HashSet<(&str, bool)> = std::collections::HashSet::new();
        for l in &c.links[d].links {
            if !seen.insert((l.url.as_str(), l.external)) {
                continue;
            }
            let (answer, vouched) = if l.external {
                (json!({ "kind": "external" }), true)
            } else {
                let (target, vouched) = resolver.resolve_vouched(&l.url, rel, &native);
                (target_json(c, &target), vouched)
            };
            let place = vouched.then(|| {
                let n = targets.len();
                let at = *placed.entry(answer.to_string()).or_insert(n);
                if at == n {
                    targets.push(answer);
                }
                at
            });
            rows.push(json!([rel, l.url, l.external, place]));
        }
    }
    Answer::Output(json!({ "targets": targets, "rows": rows }))
}

/// A question asked of no corpus: a predicate's `test(element)` (the seam `condition or predicate on
/// elements`), the element as the recorder wrote it, whole.
pub fn answer_element(function: &str, plan: &Value, args: &[Value]) -> Answer {
    let Some(chain) = plan["chain"].as_array().filter(|c| !c.is_empty()) else {
        return Answer::Declined("the predicate's making was not recorded".into());
    };
    let made = chain[0]["name"].as_str().unwrap_or("");
    if chain.iter().any(judge::holds_opaque) {
        return Answer::Declined(format!(
            "a predicate written as a function ({made}(): a hand-written object; stays with Node)"
        ));
    }
    // A `test()` that threw is written as the chain with the step: the same question.
    let (function, chain_len, args) = match (function, chain.as_slice()) {
        ("(throws)", [_, step]) if step["name"] == "test" => ("test", 1, step_args(step)),
        _ => (function, chain.len(), args),
    };
    match (function, made, chain_len, args) {
        ("test", "areInTitleLinks", 1, [m]) => in_title_link(step_args(&chain[0]), m),
        ("test", "sectionsHolding", 1, [s]) => section_holding(step_args(&chain[0]), s),
        _ => Answer::Declined(format!(
            "`{function}` of {made}() over an element: no native counterpart"
        )),
    }
}

/// `sectionsHolding({ kind: 'link' }).test(section)` (`predicates/section.ts`): whether the section
/// holds a link, and the refusal when a link in it cannot be read. The section's document is read
/// natively from its recorded text, alone: the predicate reads nothing else.
fn section_holding(made: &[Value], s: &Value) -> Answer {
    if made
        .first()
        .map(|o| o.as_object().map(serde_json::Map::len))
        != Some(Some(1))
        || made[0]["kind"] != "link"
    {
        return Answer::Declined("sectionsHolding(): a kind other than `link`".into());
    }
    let doc = &s["doc"];
    let (Some(rel), Some(text), Some(name), Some(line)) = (
        doc["relPath"].as_str(),
        doc["text"].as_str(),
        s["name"].as_str(),
        s["line"].as_u64(),
    ) else {
        return Answer::Declined("a section whose name, line or document is not data".into());
    };
    let files = [(rel.to_string(), text.to_string())];
    let options = crate::corpus_load::Options {
        roots: Some(vec![rel.to_string()]),
        ..Default::default()
    };
    let held = crate::corpus_load::corpus_from_text(&files, None, &options)
        .map_err(|_| "the section's document does not load alone".to_string())
        .and_then(|corpus| {
            judge::Held::new(judge::Given {
                corpus,
                texts: Some(judge::file_texts(files.iter().cloned().collect())),
            })
        });
    let held = match held {
        Ok(h) => h,
        Err(why) => return Answer::Declined(format!("sectionsHolding(): {why}")),
    };
    let c = &held.md;
    let Some(i) = c.models.first().and_then(|m| {
        m.sections
            .iter()
            .position(|x| x.line == line && x.name == name)
    }) else {
        return Answer::Declined("a section its document's native parse does not hold".into());
    };
    let leaf = crate::sections_rule::SectionLeaf::Holding(crate::sections_rule::Holding::Link);
    match corpus_rule::Leaf::judge(&leaf, c, &(0, i)) {
        corpus_rule::M::Yes => Answer::Output(json!(true)),
        corpus_rule::M::No => Answer::Output(json!(false)),
        corpus_rule::M::Unknown(u) => match u.first() {
            Some(first) => Answer::Threw(threw(
                "ArchConfigError",
                &format!(
                    "haveLink cannot judge section \"{name}\": {}. Apply it through a rule, which reports this, or forward its undecided() with its test() (ADR-021).",
                    first.message
                ),
            )),
            None => Answer::Declined("an undecided section with no cause".into()),
        },
        corpus_rule::M::Throws => Answer::Declined("a predicate that throws".into()),
        corpus_rule::M::Pending => Answer::Declined("a predicate the host has not answered".into()),
    }
}

/// `areInTitleLinks(options).test(mention)` (`predicates/mentions.ts`): the mention sits in a link to
/// a corpus document whose text, less `linkPrefix`, is the target's title, less `titlePrefix`. The
/// target's title is read natively from the target document's text, as `titleOf` reads it.
fn in_title_link(made: &[Value], m: &Value) -> Answer {
    let options = made.first().unwrap_or(&Value::Null);
    let pattern = |key: &str| -> Result<Option<crate::re::Re>, String> {
        match options.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => match (
                v.get("regex").and_then(Value::as_str),
                v.get("flags").and_then(Value::as_str),
            ) {
                (Some(source), Some(flags)) => crate::re::Re::new(source, flags).map(Some),
                _ => Err(format!(
                    "areInTitleLinks(): a `{key}` that is not a pattern"
                )),
            },
        }
    };
    if let Some(k) = options.as_object().and_then(|o| {
        o.keys()
            .find(|k| !["linkPrefix", "titlePrefix"].contains(&k.as_str()))
    }) {
        return Answer::Declined(format!("areInTitleLinks(): the option `{k}`"));
    }
    let (link_prefix, title_prefix) = match (pattern("linkPrefix"), pattern("titlePrefix")) {
        (Ok(l), Ok(t)) => (l, t),
        (Err(why), _) | (_, Err(why)) => return Answer::Declined(why),
    };
    let link = &m["link"];
    if link.is_null() || link["target"]["kind"] != "document" {
        return Answer::Output(json!(false));
    }
    let (Some(mention), Some(text)) = (m["text"].as_str(), link["text"].as_str()) else {
        return Answer::Declined("a mention whose text or link text is not text".into());
    };
    // `saysMore`: a letter or digit in the link's text outside the mention.
    let rest =
        crate::re::collapse(&text.replace('`', "")).replacen(&crate::re::collapse(mention), "", 1);
    if !crate::re::Re::fixed(r"[\p{L}\p{N}]", "u").test_str(&rest) {
        return Answer::Output(json!(false));
    }
    let Some(target_text) = link["target"]["doc"]["text"].as_str() else {
        return Answer::Declined("a target document whose text was not recorded".into());
    };
    let parsed = crate::link_rule::Parsed::of(target_text);
    let title = match parsed.model.sections.first() {
        Some(s) if s.depth == 1 => s.name.clone(),
        _ => return Answer::Output(json!(false)),
    };
    let Some(offset) = link["offset"].as_u64() else {
        return Answer::Output(json!(false));
    };
    // `prefixLength`: the prefix's match at the start, in UTF-16 units.
    let prefix = |units: &[u16], re: &Option<crate::re::Re>| -> usize {
        re.as_ref()
            .and_then(|re| re.exec(units, 0))
            .filter(|f| f.start == 0)
            .map_or(0, |f| f.end)
    };
    let text_units = crate::re::units(text);
    let cut = prefix(&text_units, &link_prefix);
    if usize_of(offset) < cut {
        return Answer::Output(json!(false));
    }
    let title_units = crate::re::units(&title);
    let title_cut = prefix(&title_units, &title_prefix);
    let lower = |s: String| {
        s.chars()
            .map(|c| c.to_ascii_lowercase())
            .collect::<String>()
    };
    let compared = lower(crate::re::collapse(&crate::re::string(&text_units[cut..])));
    let titled = lower(crate::re::collapse(&crate::re::string(
        &title_units[title_cut..],
    )));
    Answer::Output(json!(compared == titled))
}

/// `citedPaths(corpus, mode).classify(path)`, `.lines(rel)`, `.tokens(rel)` (`model/code-path.ts`).
fn cited_paths(method: &str, made: &[Value], args: &[Value], c: &MdCorpus) -> Answer {
    let suffix = match made.get(1).and_then(Value::as_str) {
        Some("suffix") => true,
        Some("exact") => false,
        _ => return Answer::Declined("citedPaths(): a mode other than suffix or exact".into()),
    };
    let ([Value::String(arg)], true) = (args, made.len() == 2) else {
        return Answer::Declined(format!(
            "citedPaths().{method}(): arguments other than one text"
        ));
    };
    if method == "classify" {
        let wanted = arg
            .strip_prefix("./")
            .or_else(|| arg.strip_prefix('/'))
            .unwrap_or(arg);
        let index = crate::pointers::PathIndex::new(&c.files);
        return Answer::Output(match index.find(wanted) {
            Ok(rel) => json!({ "kind": "resolved", "rel": rel }),
            Err(files) => match (suffix, files.as_slice()) {
                (true, [rel]) => json!({ "kind": "resolved", "rel": rel }),
                (true, [_, _, ..]) => {
                    json!({ "kind": "ambiguous", "wanted": wanted, "candidates": files })
                }
                (false, [rel]) => json!({ "kind": "broken", "wanted": wanted, "unique": rel }),
                _ => json!({ "kind": "broken", "wanted": wanted }),
            },
        });
    }
    // `readCorpusFile(corpus, rel)`: a file it cannot read throws, which this layer does not write.
    let Some(text) = c.read_file(arg) else {
        return Answer::Declined(format!(
            "citedPaths().{method}(): a file the corpus cannot read"
        ));
    };
    if method == "lines" {
        // `lineCount`: no line in an empty text; a final `\n` starts none.
        let n = if text.is_empty() {
            0
        } else {
            text.strip_suffix('\n').unwrap_or(&text).split('\n').count()
        };
        return Answer::Output(json!(n));
    }
    // `text.split(/[^A-Za-z0-9_$]+/)` without the empty tokens, as a Set: first seen first.
    let mut seen = std::collections::HashSet::new();
    let tokens: Vec<&str> = text
        .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '$'))
        .filter(|t| !t.is_empty() && seen.insert(*t))
        .collect();
    Answer::Output(json!({ "$set": tokens }))
}

/// A link's target as eess-md's `LinkTarget`: a loaded document's `doc` as an answer names one.
fn target_json(c: &MdCorpus, target: &crate::resolve::Target) -> Value {
    let mut t = target.json();
    let document = (t["kind"] == "document")
        .then(|| t["path"].as_str().map(str::to_string))
        .flatten();
    if let (Some(path), Value::Object(o)) = (document, &mut t)
        && let Some(i) = c.docs.iter().position(|x| x.rel == path)
    {
        o.insert("doc".into(), doc_json(c, i));
    }
    t
}

/// Reads the chain as the native layer does, with the refusals eess-md throws while it is written
/// and those its run checks first: `Ok` when the native layer builds it without a refusal.
fn built(chain: &[Value], c: &MdCorpus) -> Result<(), Answer> {
    let entry = chain[0]["name"].as_str().unwrap_or("");
    let config = |e: RunError| match e {
        RunError::Config(m) => Answer::Threw(threw("ArchConfigError", &m)),
        RunError::Unsupported(why) => unsupported(entry, &why),
    };
    for step in &chain[1..] {
        if let Some(m) = refused_step(step, &TYPESCRIPT) {
            return Err(Answer::Threw(threw("ArchConfigError", &m)));
        }
    }
    match entry {
        "docs" => {
            let r = judge::doc_rule_of(chain, &TYPESCRIPT).map_err(config)?;
            for cond in &r.conds {
                if let crate::docs_rule::DocCond::Folder(a) = cond {
                    a.start(c).map_err(config)?;
                }
            }
            Ok(())
        }
        "sections" => judge::section_rule_of(chain, &TYPESCRIPT)
            .map(|_| ())
            .map_err(config),
        "pointers" => {
            let r = judge::pointer_rule_of(chain, &TYPESCRIPT).map_err(config)?;
            crate::pointers_rule::refuse(c, &r).map_err(config)
        }
        "taskItems" => judge::task_rule_of(chain, &TYPESCRIPT)
            .map(|_| ())
            .map_err(config),
        "mentions" => {
            let r =
                judge::mention_rule_of(&without_resolve(chain).0, &TYPESCRIPT).map_err(config)?;
            if r.chain
                .conds
                .iter()
                .any(|x| matches!(x, crate::mentions_rule::MentionCond::AppearInTheCitedFile))
            {
                r.refuse_code_reference().map_err(config)?;
            }
            Ok(())
        }
        "terms" | "fields" => judge::term_rule_of(chain, &TYPESCRIPT)
            .map(|_| ())
            .map_err(config),
        "rows" => judge::row_rule_of(chain, &TYPESCRIPT)
            .map(|_| ())
            .map_err(config),
        "links" => judge::link_rule_of(chain, &TYPESCRIPT)
            .map(|_| ())
            .map_err(|why| unsupported("links", &why)),
        other => Err(Answer::Declined(format!(
            "a builder rule, {other}(): no native builder layer"
        ))),
    }
}

/// A chain the native reader does not take: why, naming a hand-written function as one.
fn unsupported(entry: &str, why: &str) -> Answer {
    let prefix = format!("{entry}(): ");
    let why = why.strip_prefix(&prefix).unwrap_or(why);
    if why.contains("a hand-written object") {
        return Answer::Declined(format!(
            "a predicate written as a function ({entry}(): {why}; stays with Node)"
        ));
    }
    if why.contains("option `opaque`") {
        return Answer::Declined(format!(
            "a mapping written as a function ({entry}(): {why}: a hand-written `split`; stays with Node)"
        ));
    }
    Answer::Declined(format!("{entry}(): {why}"))
}

/// The one description a builder's chain reads off a token: of its one condition (`condition`) or
/// its one predicate; `None` when it reads none or several.
fn descriptions<L, E, C>(chain: &corpus_rule::Chain<L, C>, condition: bool) -> Option<String>
where
    L: corpus_rule::Leaf<E>,
    C: corpus_rule::Cond,
{
    if condition {
        only(chain.conds.iter().map(corpus_rule::Cond::description))
    } else {
        only(chain.preds.iter().map(Pred::description))
    }
}

/// The one item of `words`, if there is exactly one.
fn only(mut words: impl Iterator<Item = String>) -> Option<String> {
    let one = words.next()?;
    words.next().is_none().then_some(one)
}

/// `describeRule().rule` of a builder rule (finding 5888): its chain read as the native layer reads
/// it to judge the rule, and the sentence eess's `ruleDescriptionOf` makes of what it declared, each
/// of eess-md's methods saying what stock's says. `corpus` is the one a `codeBlocks()` parse read.
/// `Err`: why the native layer does not read it.
pub fn rule_sentence(
    chain: &[Value],
    corpus: Option<&MdCorpus>,
    words: &Words,
) -> Result<String, String> {
    let why = |e: RunError| match e {
        RunError::Config(m) | RunError::Unsupported(m) => m,
    };
    match chain[0]["name"].as_str().unwrap_or("") {
        "docs" => judge::doc_rule_of(chain, words)
            .map(|r| r.sentence())
            .map_err(why),
        "sections" => judge::section_rule_of(chain, words)
            .map(|r| r.sentence())
            .map_err(why),
        "pointers" => judge::pointer_rule_of(chain, words)
            .map(|r| r.sentence())
            .map_err(why),
        "taskItems" => judge::task_rule_of(chain, words)
            .map(|r| r.chain.sentence())
            .map_err(why),
        "mentions" => judge::mention_rule_of(chain, words)
            .map(|r| r.chain.sentence())
            .map_err(why),
        "terms" | "fields" => judge::term_rule_of(chain, words)
            .map(|r| r.chain.sentence())
            .map_err(why),
        "rows" => judge::row_rule_of(chain, words)
            .map(|r| r.chain.sentence())
            .map_err(why),
        "links" => judge::link_rule_of(chain, words).map(|r| r.sentence()),
        "codeBlocks" => {
            let c = corpus.ok_or("codeBlocks(): a parse over a corpus the engine does not hold")?;
            judge::code_block_rule_of(chain, words, c)
                .map(|(r, _)| r.sentence())
                .map_err(why)
        }
        other => Err(format!(
            "a builder rule, {other}(): no native builder layer"
        )),
    }
}

/// What a predicate or condition eess-md exports says it is (its `description`), asked of the token
/// outside a rule (finding 5206): `step` read as the one predicate (`condition` false) or condition
/// of a rule over each builder that takes it, `docs()`, `sections()`, `taskItems()`, `mentions()` and
/// `links()` in turn, and the words that rule reads off it. `None`: no builder reads it.
pub fn token_description(step: &Value, condition: bool, words: &Words) -> Option<String> {
    let token = json!({ "chain": [step] });
    let marker = json!({ "name": if condition { "should" } else { "that" }, "args": [] });
    let satisfy = json!({ "name": "satisfy", "args": [token] });
    let chain = |head: Value| vec![head, marker.clone(), satisfy.clone()];
    let head = |name: &str| json!({ "name": name, "args": [{ "corpus": "" }] });
    if let Ok(r) = judge::doc_rule_of(&chain(head("docs")), words) {
        return descriptions(&r, condition);
    }
    if let Ok(r) = judge::section_rule_of(&chain(head("sections")), words) {
        return descriptions(&r, condition);
    }
    if let Ok(r) = judge::task_rule_of(&chain(head("taskItems")), words) {
        return descriptions(&r.chain, condition);
    }
    let mentions = json!({ "name": "mentions", "args": [{ "corpus": "" }, { "pattern": { "regex": "x", "flags": "g" } }] });
    if let Ok(r) = judge::mention_rule_of(&chain(mentions), words) {
        return descriptions(&r.chain, condition);
    }
    if let Ok(r) = judge::link_rule_of(&chain(head("links")), words) {
        return if condition {
            only(
                r.conditions
                    .iter()
                    .map(crate::link_rule::Condition::description),
            )
        } else {
            only(
                r.predicates
                    .iter()
                    .map(crate::link_rule::Predicate::description),
            )
        };
    }
    None
}

/// What eess-md refuses when a step is written, before any rule runs (finding 5205): the checks
/// its functions and builder methods make of their own arguments at the call, worded as eess-md
/// words them. `chain` is the chain so far, its last step the one just written (a function eess-md
/// exports is a chain of its own step); `corpus` is the chain's, where it names one. Only the
/// written step is read, in its entry and after the `that()` or `should()` it follows, so a check
/// eess-md makes only when the rule runs stays there. `None`: the step is not refused here (one this
/// reader does not take is declined when the rule is judged).
pub fn refused_at_call(
    chain: &[Value],
    corpus: Option<&MdCorpus>,
    words: &Words,
) -> Option<String> {
    let step = chain.last()?;
    if let Some(m) = refused_step(step, words) {
        return Some(m);
    }
    let [head, between @ .., _] = chain else {
        return None;
    };
    let marker = between
        .iter()
        .rev()
        .find(|s| matches!(s["name"].as_str(), Some("that" | "should" | "andShould")));
    let read: Vec<Value> = std::iter::once(head)
        .chain(marker)
        .chain(std::iter::once(step))
        .cloned()
        .collect();
    let config = |e: RunError| match e {
        RunError::Config(m) => Some(m),
        RunError::Unsupported(_) => None,
    };
    match (
        head["name"].as_str().unwrap_or(""),
        step["name"].as_str().unwrap_or(""),
    ) {
        // `haveField(spec)`'s region, checked under the name of the form it is written in
        // (finding 5251): `predicateHaveField` after `.that()`, `haveField` after `.should()`.
        ("docs", "haveField") => {
            let call = if marker.is_some_and(|m| m["name"] == "that") {
                "predicateHaveField"
            } else {
                "haveField"
            };
            judge::region_refusal(
                step["args"].get(0).and_then(|o| o.get("region")),
                call,
                words,
            )
        }
        ("docs", "agreeWithPath") => judge::doc_rule_of(&read, words).err().and_then(config),
        ("sections", "haveTable") => judge::section_rule_of(&read, words).err().and_then(config),
        // `refuseCodeReferenceReading`, of the reading `mentions(corpus, options)` was written with.
        ("mentions", "appearInTheCitedFile") => {
            match judge::mention_rule_of(&without_resolve(std::slice::from_ref(head)).0, words) {
                Ok(r) => r.refuse_code_reference().err().and_then(config),
                Err(e) => config(e),
            }
        }
        // `pointerResolves`' refusal: external roots over a corpus built from text.
        ("pointers", "resolve") => match (judge::pointer_rule_of(&read, words), corpus) {
            (Ok(r), Some(c)) => crate::pointers_rule::refuse(c, &r).err().and_then(config),
            (Err(e), _) => config(e),
            (Ok(_), None) => None,
        },
        _ => None,
    }
}

/// What eess-md checks of a step's arguments when the step is called, and the native reader takes
/// as "not native" instead: `checkDepth`, and `beLinked({ fix })`'s `checkedFix`.
fn refused_step(step: &Value, words: &Words) -> Option<String> {
    let written = step["name"].as_str().unwrap_or("");
    let args = step["args"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    // The exported predicates check their depth under the builder method's name, as eess-md's
    // `checkDepth(depth, call)` is called in each (`predicates/section.ts`, `predicates/document.ts`).
    let name = match written {
        "sectionsAtDepth" => "areAtDepth",
        "sectionsWithSubsection" => "haveSubsection",
        "predicateHaveSection" => "haveSection",
        other => other,
    };
    let depth = match name {
        "areAtDepth" => args.first(),
        "haveSubsection" | "haveSection" => args.get(1).and_then(|o| o.get("depth")),
        _ => None,
    };
    if let Some(Value::Number(n)) = depth
        && !n.as_u64().is_some_and(|d| (1..=6).contains(&d))
    {
        return Some(format!(
            "{}: depth must be an integer from 1 to 6 (a heading's level), got {n}",
            words.step(name)
        ));
    }
    if name == "beLinked"
        && let Some(fix) = args.first().and_then(|o| o.get("fix"))
    {
        return fix_refusal(fix, words).map(|w| format!("{}: the fix's {w}", words.step(name)));
    }
    // What an entry or a predicate eess-md exports checks of its options when it is called
    // (finding 5251): `taskItems`' marks, `mentions`' pattern, a field reader's region.
    match name {
        "taskItems" => {
            match crate::ledger_preset::validate_marks(args.get(1).unwrap_or(&Value::Null), words) {
                Err(crate::ledger_preset::Refusal::Config(m)) => Some(m),
                _ => None,
            }
        }
        "mentions" => {
            let pattern = args.get(1).and_then(|o| o.get("pattern"))?;
            let (source, flags) = (pattern["regex"].as_str()?, pattern["flags"].as_str()?);
            match crate::mentions_rule::validate_pattern(source, flags) {
                Err(crate::builder::RunError::Config(m)) => Some(m),
                _ => None,
            }
        }
        "fields" => {
            judge::region_refusal(args.get(1).and_then(|o| o.get("region")), "fields", words)
        }
        "predicateHaveField" => judge::region_refusal(
            args.first().and_then(|o| o.get("region")),
            "predicateHaveField",
            words,
        ),
        _ => None,
    }
}

/// A member of a recorded object: an object with functions keeps its functions by name.
#[derive(PartialEq)]
enum Member<'v> {
    Function,
    Value(&'v Value),
    Absent,
}

fn member<'v>(v: &'v Value, name: &str) -> Member<'v> {
    if v["opaque"] == "object with functions" {
        if v["members"]
            .as_array()
            .is_some_and(|m| m.iter().any(|x| x == name))
        {
            return Member::Function;
        }
        return v["data"].get(name).map_or(Member::Absent, member_value);
    }
    v.get(name).map_or(Member::Absent, member_value)
}

fn member_value(v: &Value) -> Member<'_> {
    match v {
        Value::Null => Member::Absent,
        Value::Object(o) if o.get("opaque").and_then(Value::as_str) == Some("function") => {
            Member::Function
        }
        // A function as a host hands it over (`{ host, as: 'function' }`, `host.rs`).
        Value::Object(_) if crate::host::function(v).is_some() => Member::Function,
        other => Member::Value(other),
    }
}

/// `checkedFix(fix)`: what it refuses, after "the fix's ".
fn fix_refusal(fix: &Value, words: &Words) -> Option<String> {
    let is_object = |m: &Member| matches!(m, Member::Value(Value::Object(_)));
    let records = member(fix, "records");
    let elements_array = match &records {
        Member::Value(v) => matches!(member(v, "elements"), Member::Value(Value::Array(_))),
        _ => false,
    };
    if !is_object(&records) || !elements_array {
        return Some(format!(
            "records must be a selection, {}, of the records a mention names",
            words.record(&[("elements", None), ("label", None), ("identify", None)])
        ));
    }
    let key = member(fix, "key");
    let both = match &key {
        Member::Value(v) => {
            member(v, "mention") == Member::Function && member(v, "record") == Member::Function
        }
        _ => false,
    };
    if !is_object(&key) || !both {
        return Some("key must hold two functions, mention and record, that key a mention and a record alike".into());
    }
    if member(fix, "target") != Member::Function {
        return Some("target must be a function giving a record's path or URL".into());
    }
    let foreign = member(fix, "foreign");
    let Member::Value(Value::Object(re)) = &foreign else {
        let got = match foreign {
            Member::Absent => "nothing",
            Member::Function => "function",
            Member::Value(Value::String(_)) => "string",
            Member::Value(Value::Number(_)) => "number",
            Member::Value(Value::Bool(_)) => "boolean",
            Member::Value(_) => "object",
        };
        return Some(format!(
            "foreign must be a RegExp naming how this corpus names another project; got {got}. A corpus that names no other project passes /(?!)/, which matches nothing."
        ));
    };
    let (Some(source), Some(flags)) = (
        re.get("regex").and_then(Value::as_str),
        re.get("flags").and_then(Value::as_str),
    ) else {
        return Some("foreign must be a RegExp naming how this corpus names another project; got object. A corpus that names no other project passes /(?!)/, which matches nothing.".into());
    };
    let plain: String = flags.chars().filter(|c| *c != 'g' && *c != 'y').collect();
    if crate::re::Re::new(source, &plain).is_ok_and(|r| r.test(&[])) {
        return Some(format!(
            "foreign /{source}/{flags} matches the empty string, so it would refuse every fix. Write a pattern that needs at least one character."
        ));
    }
    None
}

/// `.select({ label, identify })` over the builder the chain writes.
fn select(chain: &[Value], args: &[Value], held: &Held) -> Answer {
    let c = &held.md;
    let entry = chain[0]["name"].as_str().unwrap_or("");
    let label = args
        .first()
        .and_then(|a| a.get("data"))
        .and_then(|d| d.get("label"))
        .cloned()
        .unwrap_or(Value::Null);
    if !args.first().is_some_and(|a| {
        a["members"]
            .as_array()
            .is_some_and(|m| m.len() == 1 && m[0] == "identify")
    }) {
        return Answer::Declined("select() with options other than { label, identify }".into());
    }
    if let Err(a) = built(chain, c) {
        return a;
    }
    let elements = match elements(entry, chain, held, None) {
        Ok(e) => e,
        Err(stop) => return stop.answer(),
    };
    let mut out = Map::new();
    out.insert("elements".into(), Value::Array(elements));
    out.insert("label".into(), label);
    out.insert("identify".into(), json!({ "$echo": "function" }));
    if c.docs.is_empty() {
        out.insert("sourceEmpty".into(), json!(true));
    }
    Answer::Output(Value::Object(out))
}

/// Why `select_views` has no elements.
pub enum Selected {
    /// The `ArchConfigError` `select()` throws: its message.
    Refused(String),
    /// Not answered natively: why.
    Declined(String),
}

/// `.select()` over the builder `chain` writes, for the seam's host: the views of the elements
/// every predicate admits (the host makes its elements from them, `host.rs`), and whether the
/// corpus loaded nothing (`sourceEmpty`). Only the builders whose views a host reads:
/// `docs()`, `taskItems()`, `rows()` and `links()`.
pub fn select_views(
    chain: &[Value],
    held: &Held,
    host: Option<&crate::host::Host>,
) -> Result<(Vec<Value>, bool), Selected> {
    let c = &held.md;
    let entry = chain[0]["name"].as_str().unwrap_or("");
    if ![
        "docs",
        "taskItems",
        "rows",
        "links",
        "sections",
        "terms",
        "fields",
        "pointers",
        "mentions",
    ]
    .contains(&entry)
    {
        return Err(Selected::Declined(format!(
            "{entry}().select(): no view a host makes its elements from"
        )));
    }
    let stopped = |a: Answer| stopped_select(entry, a);
    built(chain, c).map_err(stopped)?;
    match elements(entry, chain, held, host) {
        Ok(e) => Ok((e, c.docs.is_empty())),
        Err(Stop::Refused(m)) => Err(Selected::Refused(m)),
        Err(Stop::Answer(a)) => Err(stopped(a)),
    }
}

/// The elements every predicate admits, as data, or the answer that stands instead. `host`
/// evaluates the hand-written predicates (`host.rs`).
/// What the predicates keep of `all`; a refusal when they cannot decide one.
fn kept_or_refused<E: Clone, L: corpus_rule::Leaf<E>>(
    c: &MdCorpus,
    all: &[E],
    preds: &[&Pred<L>],
) -> Result<Vec<E>, Stop> {
    let (kept, undecided) = corpus_rule::partition(c, all, preds);
    door(kept, &undecided)
}

/// `taskItems(…).select()`: the boxes the predicates keep, as views.
fn task_elements(
    chain: &[Value],
    held: &Held,
    host: Option<&crate::host::Host>,
) -> Result<Vec<Value>, Stop> {
    const ENTRY: &str = "taskItems";
    let c = &held.md;
    let declined = |e: RunError| match e {
        RunError::Config(m) => Answer::Threw(threw("ArchConfigError", &m)),
        RunError::Unsupported(why) => unsupported(ENTRY, &why),
    };
    let r = judge::task_rule_of(chain, &TYPESCRIPT).map_err(declined)?;
    let boxes = held.boxes(&r.marks);
    crate::tasks_rule::bind_hosts(&r.chain.preds, c, &boxes, host).map_err(declined)?;
    let mut all = Vec::new();
    for (d, l) in boxes.lists.iter().enumerate() {
        for (i, b) in l.iter().enumerate() {
            if let Some(s) = crate::tasks_rule::read_state(&b.state) {
                all.push(boxes.element(d, i, s));
            }
        }
    }
    let preds: Vec<&Pred<_>> = r.chain.preds.iter().collect();
    let kept = kept_or_refused(c, &all, &preds)?;
    Ok(kept
        .iter()
        .map(|e| crate::tasks_rule::view(c, &boxes, e))
        .collect())
}

/// `terms(…)`/`fields(…).select()`: the terms the predicates keep, as views.
fn term_elements(
    entry: &str,
    chain: &[Value],
    c: &MdCorpus,
    host: Option<&crate::host::Host>,
) -> Result<Vec<Value>, Stop> {
    let declined = |e: RunError| match e {
        RunError::Config(m) => Answer::Threw(threw("ArchConfigError", &m)),
        RunError::Unsupported(why) => unsupported(entry, &why),
    };
    let r = judge::term_rule_of(chain, &TYPESCRIPT).map_err(declined)?;
    let all = match &r.source {
        crate::terms_rule::Source::Pattern(p) => crate::terms_rule::collect_terms(c, p),
        crate::terms_rule::Source::Fields(f) => crate::terms_rule::field_terms(c, f),
    };
    crate::host::bind_views(
        c,
        &r.chain.preds,
        &all,
        host,
        |l| match l {
            crate::terms_rule::TermLeaf::Host(h) => Some(&**h),
            _ => None,
        },
        |t| crate::terms_rule::view(c, t),
    )
    .map_err(declined)?;
    let preds: Vec<&Pred<_>> = r.chain.preds.iter().collect();
    let kept = kept_or_refused(c, &all, &preds)?;
    Ok(kept.iter().map(|t| crate::terms_rule::view(c, t)).collect())
}

/// `pointers(…).select()`: the pointers the predicates keep, as views.
fn pointer_elements(
    chain: &[Value],
    c: &MdCorpus,
    host: Option<&crate::host::Host>,
) -> Result<Vec<Value>, Stop> {
    const ENTRY: &str = "pointers";
    let declined = |e: RunError| match e {
        RunError::Config(m) => Answer::Threw(threw("ArchConfigError", &m)),
        RunError::Unsupported(why) => unsupported(ENTRY, &why),
    };
    let r = judge::pointer_rule_of(chain, &TYPESCRIPT).map_err(declined)?;
    let lists: Vec<&[crate::pointers::Pointer]> =
        (0..c.docs.len()).map(|d| c.pointers(d)).collect();
    let all: Vec<crate::pointers_rule::P> = lists
        .iter()
        .enumerate()
        .flat_map(|(d, l)| l.iter().enumerate().map(move |(i, p)| (d, i, p.line)))
        .collect();
    crate::pointers_rule::bind_hosts(&r, c, &all, host).map_err(declined)?;
    let preds: Vec<&Pred<_>> = r.preds.iter().collect();
    let kept = kept_or_refused(c, &all, &preds)?;
    Ok(kept
        .iter()
        .map(|e| crate::pointers_rule::view(c, e))
        .collect())
}

fn elements(
    entry: &str,
    chain: &[Value],
    held: &Held,
    host: Option<&crate::host::Host>,
) -> Result<Vec<Value>, Stop> {
    let c = &held.md;
    let declined = |e: RunError| match e {
        RunError::Config(m) => Answer::Threw(threw("ArchConfigError", &m)),
        RunError::Unsupported(why) => unsupported(entry, &why),
    };
    match entry {
        "sections" => {
            let r = judge::section_rule_of(chain, &TYPESCRIPT).map_err(declined)?;
            let all = crate::sections_rule::all(c);
            crate::sections_rule::bind_hosts(&r, c, &all, host).map_err(declined)?;
            let preds: Vec<&Pred<_>> = r.preds.iter().collect();
            let kept = kept_or_refused(c, &all, &preds)?;
            Ok(kept
                .iter()
                .map(|&e| {
                    let s = crate::sections_rule::section(c, e);
                    json!({
                        "name": s.name.as_str(), "depth": s.depth, "line": s.line, "doc": doc_json(c, e.0),
                        "sectionPath": crate::piece::strs(&s.section_path), "endLine": s.end_line,
                    })
                })
                .collect())
        }
        "docs" => {
            let r = judge::doc_rule_of(chain, &TYPESCRIPT).map_err(declined)?;
            crate::docs_rule::bind_hosts(&r, c, host).map_err(declined)?;
            let all: Vec<usize> = (0..c.docs.len()).collect();
            let preds: Vec<&Pred<_>> = r.preds.iter().collect();
            let kept = kept_or_refused(c, &all, &preds)?;
            Ok(kept.iter().map(|&d| doc_json(c, d)).collect())
        }
        "taskItems" => task_elements(chain, held, host),
        "terms" | "fields" => term_elements(entry, chain, c, host),
        "pointers" => pointer_elements(chain, c, host),
        "mentions" => mentions(chain, c, host),
        "links" => {
            let r = judge::link_rule_of(chain, &TYPESCRIPT)
                .map_err(|why| unsupported("links", &why))?;
            r.bind_hosts(c, host)
                .map_err(|why| unsupported("links", &why))?;
            let (kept, causes) = r.select(c).map_err(|u| refusal(&u))?;
            let kept = door(kept, &causes)?;
            Ok(kept.iter().map(|&(d, l)| link_view(c, d, l)).collect())
        }
        "rows" => rows(chain, c, host),
        "codeBlocks" => Err(Answer::Declined(
            "codeBlocks(): a hand-written code-block parser (stays with Node)".into(),
        )
        .into()),
        other => Err(Answer::Declined(format!(
            "a builder rule, {other}(): no native builder layer"
        ))
        .into()),
    }
}

/// `links(…).select()` for the seam's host, written once per part (bug 0709): each document,
/// block, block path and section path the selected links name once, in tables, and each link as a
/// row naming them by place. A row is `[ordinal, doc, url, text, line, external, urlStart, urlEnd,
/// definition, blockPath, sectionPath]`: `ordinal` the link's place among its document's links
/// (with the document's place in the corpus, its identity in every answer over the held corpus),
/// `doc` a place in `docs` (`[corpus place, relPath]`), `blockPath` in `blockPaths` (places in
/// `blocks`) or `null`, `sectionPath` in `sectionPaths`. Tables are interned by value, so two rows
/// are equal but for their ordinal exactly where their views are equal: `alike` lists each row
/// whose view another row shares, with how many share it. Written whole, a selection of 9,640 links
/// was 7.1 MB, each link's document, block and paths again; as tables, 2.3 MB.
pub fn select_tables(
    chain: &[Value],
    held: &Held,
    host: Option<&crate::host::Host>,
) -> Result<Value, Selected> {
    let kept = selected_links(chain, held, host)?;
    link_tables(&held.md, &kept)
}

/// A selection's answer that stands for no selection, as `select()` says it.
fn stopped_select(entry: &str, a: Answer) -> Selected {
    match a {
        Answer::Declined(why) => Selected::Declined(why),
        Answer::Threw(t) => Selected::Declined(format!(
            "{entry}().select() throws natively where eess built the rule: {t}"
        )),
        Answer::Output(_) => Selected::Declined("an answer that is not a selection".into()),
    }
}

/// The links a `links(…)` chain selects, each by its document and itself, or what stands instead.
fn selected_links<'c>(
    chain: &[Value],
    held: &'c Held,
    host: Option<&crate::host::Host>,
) -> Result<Vec<(usize, &'c crate::links::Link)>, Selected> {
    let c = &held.md;
    let entry = chain[0]["name"].as_str().unwrap_or("");
    if entry != "links" {
        return Err(Selected::Declined(format!(
            "{entry}().select(): no tables written for it"
        )));
    }
    let stopped = |a: Answer| stopped_select(entry, a);
    built(chain, c).map_err(stopped)?;
    let stop = |s: Stop| match s {
        Stop::Refused(m) => Selected::Refused(m),
        Stop::Answer(a) => stopped(a),
    };
    let r = judge::link_rule_of(chain, &TYPESCRIPT)
        .map_err(|why| stopped(unsupported("links", &why)))?;
    r.bind_hosts(c, host)
        .map_err(|why| stopped(unsupported("links", &why)))?;
    let (kept, causes) = r.select(c).map_err(|u| stop(refusal(&u)))?;
    door(kept, &causes).map_err(stop)
}

/// [`select_tables`]' answer for the links `kept`, in their order.
fn link_tables(c: &MdCorpus, kept: &[(usize, &crate::links::Link)]) -> Result<Value, Selected> {
    let mut t = Tables::default();
    let mut alike: std::collections::HashMap<RowKey<'_>, Vec<usize>> =
        std::collections::HashMap::new();
    let mut rows: Vec<Value> = Vec::with_capacity(kept.len());
    let mut cursor = (usize::MAX, 0usize);
    for (k, &(d, l)) in kept.iter().enumerate() {
        let ordinal = ordinal_of(&c.links[d].links, l, d, &mut cursor).ok_or_else(|| {
            Selected::Declined("a selected link its document does not hold".into())
        })?;
        let doc = t.doc(d, &c.docs[d].rel);
        let path = t.block_path(&l.block_path);
        let section = t.section(&crate::piece::strs(&l.section_path));
        let span = l.span.map(|(s, e)| (c.docs[d].unit(s), c.docs[d].unit(e)));
        let definition = l.definition.as_ref().map(|(lb, ln)| (lb.as_str(), *ln));
        let key = (
            doc,
            l.url.as_str(),
            l.text.as_str(),
            l.line,
            l.external,
            span,
            definition,
            path,
            section,
        );
        alike.entry(key).or_default().push(k);
        rows.push(json!([
            ordinal,
            doc,
            l.url,
            l.text,
            l.line,
            l.external,
            span.map(|s| s.0),
            span.map(|s| s.1),
            definition.map(|(lb, ln)| json!([lb, ln])),
            path,
            section
        ]));
    }
    let mut shared: Vec<Value> = alike
        .values()
        .filter(|ks| ks.len() > 1)
        .flat_map(|ks| ks.iter().map(|&k| json!([k, ks.len()])))
        .collect();
    shared.sort_by_key(|v| v[0].as_u64());
    Ok(json!({
        "tables": true,
        "rows": rows,
        "docs": t.docs,
        "blocks": t.blocks,
        "blockPaths": t.paths,
        "sectionPaths": t.sections,
        "alike": shared,
        "sourceEmpty": c.docs.is_empty(),
    }))
}

/// What a row is written from, but its identity: two rows are alike where their keys are equal.
type RowKey<'a> = (
    usize,
    &'a str,
    &'a str,
    usize,
    bool,
    Option<(usize, usize)>,
    Option<(&'a str, usize)>,
    Option<usize>,
    usize,
);

/// `l`'s place among `list`, its document's links, read on from `cursor` (the document it last read
/// and where): the selection keeps each document's links in their order, so a pass reads each once.
fn ordinal_of(
    list: &[crate::links::Link],
    l: &crate::links::Link,
    d: usize,
    cursor: &mut (usize, usize),
) -> Option<usize> {
    if cursor.0 != d {
        *cursor = (d, 0);
    }
    while cursor.1 < list.len() && !std::ptr::eq(&list[cursor.1], l) {
        cursor.1 += 1;
    }
    if cursor.1 < list.len() {
        return Some(cursor.1);
    }
    let i = list.iter().position(|x| std::ptr::eq(x, l))?;
    cursor.1 = i;
    Some(i)
}

/// The tables of a links selection: each document, block, block path and section path once, by
/// value, each named by its place.
#[derive(Default)]
struct Tables<'a> {
    docs: Vec<Value>,
    doc_at: std::collections::HashMap<usize, usize>,
    blocks: Vec<Value>,
    block_at: std::collections::HashMap<(usize, &'a str), usize>,
    paths: Vec<Value>,
    path_at: std::collections::HashMap<Vec<usize>, usize>,
    sections: Vec<Value>,
    section_at: std::collections::HashMap<Vec<&'a str>, usize>,
}

impl<'a> Tables<'a> {
    /// The place of document `d` (its place in the corpus and its path).
    fn doc(&mut self, d: usize, rel: &str) -> usize {
        let docs = &mut self.docs;
        *self.doc_at.entry(d).or_insert_with(|| {
            docs.push(json!([d, rel]));
            docs.len() - 1
        })
    }

    /// The place of a link's block path, its blocks each once; `None` for a link in no block.
    fn block_path(&mut self, path: &'a [std::sync::Arc<crate::links::Block>]) -> Option<usize> {
        if path.is_empty() {
            return None;
        }
        let ids: Vec<usize> = path
            .iter()
            .map(|b| {
                let blocks = &mut self.blocks;
                *self
                    .block_at
                    .entry((b.line, b.text.as_str()))
                    .or_insert_with(|| {
                        blocks.push(json!([b.line, b.text.as_str()]));
                        blocks.len() - 1
                    })
            })
            .collect();
        let n = self.paths.len();
        let at = *self.path_at.entry(ids.clone()).or_insert(n);
        if at == n {
            self.paths.push(json!(ids));
        }
        Some(at)
    }

    /// The place of a section path.
    fn section(&mut self, strs: &[&'a str]) -> usize {
        let n = self.sections.len();
        let at = *self.section_at.entry(strs.to_vec()).or_insert(n);
        if at == n {
            self.sections.push(json!(strs));
        }
        at
    }
}

/// A link as eess-md's `links()` hands it to a rule (`MdLink`), as data, its document named.
pub(crate) fn link_view(c: &MdCorpus, d: usize, l: &crate::links::Link) -> Value {
    let doc = &c.docs[d];
    let mut m = Map::new();
    m.insert("url".into(), json!(l.url));
    m.insert("text".into(), json!(l.text));
    m.insert("line".into(), json!(l.line));
    m.insert("external".into(), json!(l.external));
    if let Some((s, e)) = l.span {
        m.insert("urlStart".into(), json!(doc.unit(s)));
        m.insert("urlEnd".into(), json!(doc.unit(e)));
    }
    if let Some((label, line)) = &l.definition {
        m.insert("definition".into(), json!({ "label": label, "line": line }));
    }
    if let Some(b) = l.block_path.last() {
        m.insert(
            "block".into(),
            json!({ "line": b.line, "text": b.text.as_str() }),
        );
        m.insert(
            "blockPath".into(),
            Value::Array(
                l.block_path
                    .iter()
                    .map(|b| json!({ "line": b.line, "text": b.text.as_str() }))
                    .collect(),
            ),
        );
    }
    m.insert(
        "sectionPath".into(),
        json!(crate::piece::strs(&l.section_path)),
    );
    m.insert("doc".into(), doc_json(c, d));
    Value::Object(m)
}

/// `mentions().select()`: the unread mentions the predicates reach refuse first, then the
/// mentions every predicate admits, as `findMentions` found them.
/// `reachedUnread`: each unread mention no predicate leaves out, as (element, why).
fn reached_unread(
    c: &MdCorpus,
    r: &crate::mentions_rule::MentionRule,
    unread: &[crate::mentions_rule::Mn],
) -> Vec<(String, String)> {
    use crate::corpus_rule::{M, fold};
    // `membership([p], 'all', seen)` (finding 5665).
    let _reading = crate::host::reading(crate::host::Reading::Spread { all: true });
    unread
        .iter()
        .filter(|u| {
            !r.chain
                .preds
                .iter()
                .any(|p| matches!(fold([p.judge(c, *u)], true), M::No))
        })
        .map(|u| {
            (
                format!("{}:{}", c.docs[u.d].rel, u.line),
                format!(
                    "\"{}\" sits in {}, which this rule does not read",
                    crate::mentions_rule::collapse_ws(&u.text),
                    crate::mentions_rule::where_of(u.unread.unwrap_or(""))
                ),
            )
        })
        .collect()
}

fn mentions(
    chain: &[Value],
    c: &MdCorpus,
    host: Option<&crate::host::Host>,
) -> Result<Vec<Value>, Stop> {
    use crate::corpus_rule::{M, fold};
    let (chain, resolve) = without_resolve(chain);
    let options = judge::resolve_options(std::slice::from_ref(&resolve), &TYPESCRIPT)
        .map_err(|why| unsupported("mentions", &why))?;
    let chain = chain.as_slice();
    let r = judge::mention_rule_of(chain, &TYPESCRIPT).map_err(|e| match e {
        RunError::Config(m) => Answer::Threw(threw("ArchConfigError", &m)),
        RunError::Unsupported(why) => unsupported("mentions", &why),
    })?;
    // What `select()` throws while it runs is a refusal, as eess-md throws it.
    let pattern =
        crate::handoff::mentions::Pattern::new(&r.source, &r.flags).map_err(Stop::Refused)?;
    let mut all = Vec::new();
    let mut found = Vec::new();
    let mut unread = Vec::new();
    let scan = crate::link_rule::Scan {
        source: r.source.clone(),
        flags: r.flags.clone(),
        keep: r.keep,
    };
    let keep = r.keep;
    let scanned = c.scanned(&scan, |d, phrasing| {
        crate::handoff::mentions::scan_phrasing(phrasing, &c.docs[d].text, &pattern, keep)
    });
    for (d, scanned) in scanned.iter().enumerate() {
        if let Some((at, run)) = &scanned.first_empty {
            return Err(Stop::Refused(format!(
                "mentions: the pattern {} matched an empty string at offset {at} of \"{}\", so it cannot say where a mention is. Write a pattern that needs at least one character.",
                r.pattern_written(),
                run
            )));
        }
        let f = &scanned.found;
        for m in &f.mentions {
            all.push(crate::mentions_rule::mention_of(d, m));
            found.push(std::sync::Arc::clone(m));
        }
        for u in &f.unread {
            unread.push(crate::mentions_rule::unread_of(d, u));
        }
    }
    // The hand-written predicates, asked about each mention's view (`host.rs`).
    let mut r = r;
    r.resolve = resolve.clone();
    let views_wanted = crate::mentions_rule::reads_views(&r);
    let bound = |e: RunError| match e {
        RunError::Config(m) => Stop::Refused(m),
        RunError::Unsupported(why) => unsupported("mentions", &why).into(),
    };
    if views_wanted
        && !crate::mentions_rule::bind_views(&r, c, &mut all, &mut unread, host).map_err(bound)?
    {
        return Ok(Vec::new());
    }
    let reached = reached_unread(c, &r, &unread);
    if !reached.is_empty() {
        return Err(refusal(&reached));
    }
    let preds: Vec<&Pred<_>> = r.chain.preds.iter().collect();
    let _reading = crate::host::reading_of(
        preds
            .iter()
            .any(|p| p.can_be_undecided::<crate::mentions_rule::Mn>()),
    );
    let mut kept = Vec::new();
    let mut undecided = Vec::new();
    for (e, m) in all.iter().zip(&found) {
        match fold(preds.iter().map(|p| p.judge(c, e)), true) {
            M::Yes => kept.push((e.d, m)),
            M::No | M::Throws | M::Pending => {}
            M::Unknown(u) => undecided.extend(u),
        }
    }
    let kept = door(kept, &undecided)?;
    Ok(with_mention_views(c, &options, |view| {
        kept.into_iter().map(|(d, m)| view(d, m)).collect()
    }))
}

/// `mentions(corpus, { resolve })`: the chain without `resolve` (how a mention's link target is
/// resolved, which no predicate or condition the native reader takes reads), and the option.
fn without_resolve(chain: &[Value]) -> (Vec<Value>, Value) {
    let mut chain = chain.to_vec();
    let mut resolve = Value::Null;
    if let Some(Value::Object(o)) = chain[0].get_mut("args").and_then(|a| a.get_mut(1)) {
        resolve = o.remove("resolve").unwrap_or(Value::Null);
    }
    (chain, resolve)
}

/// `body` with the view of a mention ([`mention_json`]) at hand, every link resolved by one resolver
/// of the corpus: making one is a walk of every file and document, too much to repeat per mention.
pub(crate) fn with_mention_views<R>(
    c: &MdCorpus,
    options: &crate::link_rule::ResolveOptions,
    body: impl FnOnce(&dyn Fn(usize, &crate::handoff::mentions::Mention) -> Value) -> R,
) -> R {
    let root = std::path::PathBuf::from(&c.root);
    let resolver = c.resolver(&root);
    let options = options.native();
    body(&|d, m| mention_json(c, d, m, &resolver, &options))
}

/// A mention as `findMentions` found it, with its document; a link's target document as an answer
/// names one.
fn mention_json(
    c: &MdCorpus,
    d: usize,
    m: &crate::handoff::mentions::Mention,
    resolver: &crate::resolve::Corpus,
    options: &crate::resolve::Options,
) -> Value {
    let mut out = m.json();
    out.insert("doc".into(), doc_json(c, d));
    // `link.offset`: where the mention starts in the link's text; `link.target`: where the link
    // points, resolved as `resolveLink` does with the rule's `resolve` options.
    let offset = out.remove("offset");
    if let Some(Value::Object(link)) = out.get_mut("link") {
        let url = link
            .get("url")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let target = if crate::links::is_external(&url) {
            crate::resolve::Target::External
        } else {
            resolver.resolve(&url, &c.docs[d].rel, options)
        };
        link.insert("target".into(), target_json(c, &target));
        if let Some(o) = offset {
            link.insert("offset".into(), o);
        }
    }
    Value::Object(out)
}

/// `collectTaskItems(root, { marks, source })` (`model/task-items.ts`), the element function over a
/// document's tree: every box of the document, as eess-md's `MdTaskItemRef` (`checked` from its
/// state). The tree is the native parse of `source`, the text the document was parsed from.
pub fn collect_task_items(source: &str, marks: &[(String, String)]) -> Value {
    let tree = crate::parse::tree(source);
    let m = crate::tasks::Marks::of(marks);
    let boxes = crate::parse::with_root!(&tree, |root| {
        crate::tasks::collect(root, &crate::re::units(source), &m)
    });
    Value::Array(
        boxes
            .iter()
            .map(|b| {
                json!({
                    "mark": b.mark, "state": b.state, "text": b.text,
                    "checked": b.state == "done", "line": b.line,
                })
            })
            .collect(),
    )
}

/// `rows().select()`: every row of every matching table (`matchTableRows`) every predicate admits,
/// with its table, its document, and `get` as what it answers for each role.
fn rows(
    chain: &[Value],
    c: &MdCorpus,
    host: Option<&crate::host::Host>,
) -> Result<Vec<Value>, Stop> {
    let r = judge::row_rule_of(chain, &TYPESCRIPT).map_err(|e| match e {
        RunError::Config(m) => Answer::Threw(threw("ArchConfigError", &m)),
        RunError::Unsupported(why) => unsupported("rows", why.trim_start_matches("rows(): ")),
    })?;
    let all = crate::rows_rule::rows_of(c, &r.query);
    crate::rows_rule::bind_hosts(&r.chain.preds, c, &all, host).map_err(|e| match e {
        RunError::Config(m) => Stop::Refused(m),
        RunError::Unsupported(why) => unsupported("rows", &why).into(),
    })?;
    let elements: Vec<crate::rows_rule::R> = all.iter().map(|(e, _)| *e).collect();
    let preds: Vec<&Pred<_>> = r.chain.preds.iter().collect();
    let (kept, undecided) = corpus_rule::partition(c, &elements, &preds);
    let kept = door(kept, &undecided)?;
    let kept: std::collections::HashSet<crate::rows_rule::R> = kept.into_iter().collect();
    let out: Vec<Value> = all
        .iter()
        .filter(|(e, _)| kept.contains(e))
        .filter_map(|(e, row)| crate::rows_rule::view(c, e.0, row))
        .collect();
    Ok(out)
}
