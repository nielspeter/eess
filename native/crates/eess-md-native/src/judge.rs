//! The judging entry point: one eess-md rule, as the recorder writes it (`{ chain }`, each step's
//! name and arguments, a hand-written function as its source text: `native/conformance/md-spike/`),
//! over a corpus the caller has already loaded, judged by the native builder layer. The answer is
//! the receipt (every finding with every report field, `examined`, `sourceEmpty`, `declaredEmpty`,
//! `deadGlob`, `undecided`), the `ArchConfigError` eess-md throws for it, or a decline by its named
//! reason. A rule is judged whole or declined whole; a decline never changes a verdict, because the
//! caller then runs the rule on eess-md.
//!
//! The chain readers are the ones `tests/md_cases.rs` proves on eess-md's recorded cases, with each
//! `expect` there a decline here. `cmd/serve.rs` puts this behind a line link for JavaScript.
use crate::num::{u32_of, usize_of};
use std::collections::HashMap;
use std::rc::Rc;

use serde_json::{Map, Value, json};

use crate::adr_rule::{self, AdrOptions, Answer as AdrAnswer};
use crate::agree_rule::{
    self, Direction, Field, FolderAgreement, FolderGroup, HaveField, PathAgreement,
};
use crate::builder::{self, Excluded, Meta, RunError};
use crate::corpus_load;
use crate::corpus_rule::{NameOf, Pat, Pred, SectionDecl};
use crate::docs::FieldSpec;
use crate::docs_rule::{self, DocCond, DocLeaf, DocProp, DocRule};
use crate::fields::{Cut, Form};
use crate::ledger::Doc;
use crate::ledger_findings::V;
use crate::ledger_preset::{self, Answer, Refusal};
use crate::lift::{Lift, Satisfying};
use crate::link_rule::{
    Condition, LiftLeaf, LinkRule, MdCorpus, Predicate, ResolveOptions, SectionName,
};
use crate::mention_fix::{MentionFix, MentionKey, RecordFn};
use crate::mentions_rule::{self, MentionCond, MentionLeaf, MentionRule};
use crate::pointers_rule::{
    self, PointerCond, PointerLeaf, PointerRule, ResolveOptions as PointerResolveOptions,
};
use crate::sections_rule::{self, Holding, SectionCond, SectionLeaf, SectionRule};
use crate::stand_in;
use crate::tasks_rule::{self, TaskCond, TaskLeaf, TaskRule};
use crate::terms_rule::{
    self, Allowed as TermAllowed, Source as TermSource, TermCond, TermLeaf, TermRule,
    VocabularyOptions,
};
use eess_kernel::filters::Silence;
use eess_kernel::jsre::why_refused;
use eess_kernel::report::ReportMode;
use eess_kernel::words::{Language, TYPESCRIPT, Words};

/// A corpus as the caller loaded it: its documents and index, the globs it was loaded with, and,
/// for a text corpus, the texts of its files (`readCorpusFile` reads those, not the disk).
pub struct Given {
    pub corpus: corpus_load::Corpus,
    pub texts: Option<FileTexts>,
}

/// A text corpus's files by path, shared by every corpus held of it: each held corpus copied
/// them twice, and they were most of what a text corpus held beyond its parses (finding 5180).
pub type FileTexts = std::sync::Arc<HashMap<String, std::sync::Arc<str>>>;

/// A text corpus's files, as [`Given`] holds them.
pub fn file_texts(texts: HashMap<String, String>) -> FileTexts {
    std::sync::Arc::new(texts.into_iter().map(|(k, v)| (k, v.into())).collect())
}

/// A loaded corpus as the rules read it, and the ledger presets' view of its documents.
pub struct Held {
    pub md: MdCorpus,
    pub given: Given,
    ledger: std::sync::OnceLock<Vec<Doc>>,
    /// `taskItems()`' boxes, per declaration of marks, read the first time a rule or select asks;
    /// shared by every corpus held of one loaded corpus ([`Held::sharing_boxes`]).
    boxes: Boxes,
}

/// The corpora a request may name, each by the name its plan gives it. Shared, for a corpus a host
/// loaded is held once by its link, whatever name each request gives it (`cmd::serve`).
pub type Corpora = HashMap<String, std::sync::Arc<Held>>;

/// The boxes of a held corpus read with one declaration of marks.
type BoxesFor = (Vec<(String, String)>, std::sync::Arc<tasks_rule::Boxes>);

/// The boxes read of a corpus, per declaration of marks: one list for every corpus of one content.
pub type Boxes = std::sync::Arc<std::sync::Mutex<Vec<BoxesFor>>>;

impl Held {
    /// Parses every document once; `Err` is why the native layer cannot hold this corpus.
    pub fn new(given: Given) -> Result<Held, String> {
        Held::from_parsed(given, None)
    }

    /// As [`Held::new`], with each document's parse given (`parsed[i]` is document `i`'s).
    /// The documents' texts are held once, by the corpus (`md.docs[i].text`): `given`'s are
    /// emptied (finding 4278).
    pub fn from_parsed(
        mut given: Given,
        parsed: Option<Vec<crate::link_rule::Parsed>>,
    ) -> Result<Held, String> {
        let root = given.corpus.root.clone();
        let texts = given.texts.clone();
        let text = texts.is_some();
        let read: Box<crate::ReadFile<'static>> = Box::new(move |rel: &str| match &texts {
            Some(map) => map.get(rel).map(ToString::to_string),
            None => crate::read_text(std::path::Path::new(&root), rel),
        });
        let md = match parsed {
            Some(p) => MdCorpus::from_parsed(&given.corpus, p, read)?,
            None => MdCorpus::new(&given.corpus, read)?,
        }
        .of_texts(text);
        for d in &mut given.corpus.documents {
            d.text = String::new();
        }
        Ok(Held {
            md,
            given,
            ledger: std::sync::OnceLock::new(),
            boxes: Boxes::default(),
        })
    }

    /// The corpus held with the boxes `boxes` lists: those of another corpus of the same content
    /// (a loaded corpus's, `cmd::loaded`), read once for all of them (finding 4390: each held
    /// corpus of the adopter's lanes read every tree again for its boxes).
    pub fn sharing_boxes(mut self, boxes: &Boxes) -> Held {
        self.boxes = std::sync::Arc::clone(boxes);
        self
    }

    /// The corpus's boxes read with `marks`, read once: every `taskItems()` rule and select over
    /// this corpus with the same marks reads the same boxes (a corpus that is held does not change).
    pub fn boxes(&self, marks: &[(String, String)]) -> std::sync::Arc<tasks_rule::Boxes> {
        let mut kept = self
            .boxes
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((_, b)) = kept.iter().find(|(m, _)| m.as_slice() == marks) {
            return std::sync::Arc::clone(b);
        }
        let b = std::sync::Arc::new(tasks_rule::Boxes::of(&self.md, marks));
        kept.push((marks.to_vec(), std::sync::Arc::clone(&b)));
        b
    }

    /// The ledger presets' view of the documents, built the first time a preset reads it.
    pub fn ledger_docs(&self) -> &[Doc] {
        let (root, documents) = (&self.given.corpus.root, &self.md.docs);
        self.ledger.get_or_init(|| {
            eess_kernel::pool::map(documents, |d| {
                Doc::load(root, d.rel.clone(), d.text.to_string())
            })
        })
    }
}

/// What a rule came to.
pub enum Judgement {
    /// Judged: the receipt, and what the run threw (a preset's `ArchRuleError`: its message).
    Judged {
        /// Behind a pointer: it is the largest part of an answer.
        receipt: Box<builder::Receipt>,
        threw: Option<String>,
        /// What the run's filters wrote on stderr and the findings their waivers removed (a preset
        /// judged whole, whose filters run here: finding 4645), for the host to write and record.
        writes: crate::ledger_findings::Writes,
    },
    /// `ledgerStats`' counts.
    Output(Value),
    /// The `ArchConfigError` eess-md throws when this rule is built or run: its message.
    Refused(String),
    /// Not judged: why.
    Declined(String),
}

/// The corpus ids a plan names (`{ corpus: id }`), each once, in order.
pub fn corpus_refs(plan: &Value) -> Vec<String> {
    fn walk(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            Value::Object(o) => {
                if o.len() == 1
                    && let Some(Value::String(id)) = o.get("corpus")
                {
                    if !out.contains(id) {
                        out.push(id.clone());
                    }
                    return;
                }
                o.values().for_each(|x| walk(x, out));
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(plan, &mut out);
    out
}

/// Whether a plan holds a value that is not data (a hand-written function, an object with one).
pub(crate) fn holds_opaque(v: &Value) -> bool {
    match v {
        Value::Array(a) => a.iter().any(holds_opaque),
        Value::Object(o) => o.contains_key("opaque") || o.values().any(holds_opaque),
        _ => false,
    }
}

/// Judges one rule (`kind` `rule`) or preset call (`kind` `preset`). `unfiltered` asks for the
/// receipt before the kernel's filters (`evidencedViolations()`), for a caller that runs them.
pub fn judge(kind: &str, plan: &Value, corpora: &Corpora, unfiltered: bool) -> Judgement {
    judge_with(
        kind,
        plan,
        corpora,
        unfiltered,
        None,
        &eess_kernel::Invocation::default(),
        &TYPESCRIPT,
    )
}

/// [`judge`], with the host that evaluates the rule's hand-written functions (`host.rs`), run as
/// `run` says: the working directory and colour of what a preset writes on stderr (finding 4993).
pub fn judge_with(
    kind: &str,
    plan: &Value,
    corpora: &Corpora,
    unfiltered: bool,
    host: Option<&crate::host::Host>,
    run: &eess_kernel::Invocation,
    words: &Words,
) -> Judgement {
    // A rule whose readers call the caller's functions on what they read (a field's `value` and
    // `split`, a `normalize`) is read again with each wanted argument answered, until nothing new
    // is wanted (a cut feeds a split: a few rounds).
    crate::host::open_frame();
    crate::resolve::open_rules();
    let mut rounds = 0;
    let judgement = loop {
        crate::resolve::reread_rules();
        crate::host::start_reading();
        let judgement = judge_plan((run, words), kind, plan, corpora, unfiltered, host);
        let outcome = crate::host::take_outcome();
        let wanted = crate::host::take_wanted();
        // A hand-written predicate inside `and`/`or`/`not` or a lift is asked about an element
        // only when the rule reaches it (finding 4695): a reading per layer of answers.
        let wanted_preds = crate::host::take_wanted_preds();
        // A cause's member the host holds, written where a reader writes it (finding 5758).
        let wanted_writes = crate::host::take_wanted_writes();
        if wanted.is_empty() && wanted_preds.is_empty() && wanted_writes.is_empty() {
            // A value a hand-written predicate answered whose causes this engine cannot carry
            // declines (finding 5665).
            break match outcome {
                // What JavaScript throws there, thrown by the host (finding 5711).
                Some(crate::host::Outcome::Throw { name, message }) => Judgement::Declined(
                    host.map_or_else(
                        || Err(format!("{name}: {message}, and no host to throw it")),
                        |h| {
                            h.ask(&serde_json::json!({
                                "call": "raise",
                                "error": { "name": name, "message": message },
                            }))
                        },
                    )
                    .err()
                    .unwrap_or_else(|| format!("the host did not throw {name}: {message}")),
                ),
                Some(crate::host::Outcome::Decline(why)) => Judgement::Declined(why),
                Some(crate::host::Outcome::Refuse(m)) => Judgement::Refused(m),
                None => judgement,
            };
        }
        // A reading that asked for a value read in order (`agreeWithFolder`'s declared values, one
        // per reading, as eess-md hands them) moves on by one value of a declared list: it settles
        // once the list is read, so it is not counted (finding 5460).
        if !crate::host::asked_in_order() {
            rounds += 1;
        }
        if rounds > 16 {
            break Judgement::Declined(
                "a hand-written function whose arguments did not settle in 16 rounds".into(),
            );
        }
        // The writes first: a reading that wants one waited for nothing else before it.
        if let Some(e) = crate::host::write_wanted(host, &wanted_writes)
            .err()
            .or_else(|| {
                wanted_preds
                    .iter()
                    .find_map(|(pred, keys)| pred.fill_wanted(host, keys).err())
            })
            .or_else(|| {
                wanted
                    .iter()
                    .find_map(|(call, args)| call.prefetch(host, args).err())
            })
        {
            break match e {
                RunError::Unsupported(why) => Judgement::Declined(why),
                RunError::Config(m) => Judgement::Refused(m),
            };
        }
    };
    crate::host::close_frame();
    // A caller's anchor rule that broke its contract (`anchors`' refusal) throws, as in eess-md.
    let judgement = match crate::resolve::close_rules() {
        Some(refusal) => Judgement::Refused(refusal),
        None => judgement,
    };
    match judgement {
        Judgement::Declined(_) if holds_opaque(plan) && !stand_in::all_known(plan) => {
            let entry = plan["chain"][0]["name"].as_str().unwrap_or("");
            Judgement::Declined(match entry {
                "codeBlocks" => {
                    format!("{step}(): a hand-written code-block parser (stays with Node)", step = words.step("codeBlocks"))
                }
                "rows" | "correspondence" => format!(
                    "{entry}(): a hand-written function (stays with Node, with the builder)"
                ),
                _ => "a hand-written function whose text is not one of the stand-ins (stays with Node)"
                    .into(),
            })
        }
        Judgement::Declined(why) => Judgement::Declined(why_refused(plan, words, why)),
        Judgement::Refused(why) => Judgement::Refused(why_refused(plan, words, why)),
        other => other,
    }
}

fn judge_plan(
    (run, words): (&eess_kernel::Invocation, &Words),
    kind: &str,
    plan: &Value,
    corpora: &Corpora,
    unfiltered: bool,
    host: Option<&crate::host::Host>,
) -> Judgement {
    let Some(chain) = plan["chain"].as_array().filter(|c| !c.is_empty()) else {
        return Judgement::Declined("the rule's making was not recorded".into());
    };
    if chain.iter().any(|s| s.get("opaque").is_some()) {
        return Judgement::Declined("a builder made outside the recorder".into());
    }
    let entry = chain[0]["name"].as_str().unwrap_or("");
    if kind == "describe" && plan["as"].as_str() == Some("rule") {
        // `describeRule().rule` of a builder (finding 5888).
        unread_one_of_vocabularies(plan);
        let corpus = corpus_refs(&chain[0])
            .first()
            .and_then(|id| corpora.get(id))
            .map(|h| &h.md);
        return match crate::queries::rule_sentence(chain, corpus, words) {
            Ok(rule) => Judgement::Output(json!({ "rule": rule })),
            Err(why) => Judgement::Declined(format!(
                "{step}() of {entry}(): {why}",
                step = words.step("describeRule")
            )),
        };
    }
    if kind == "describe" {
        // What a token eess-md exports says it is (finding 5206).
        let condition = plan["as"].as_str() == Some("condition");
        return match crate::queries::token_description(&chain[0], condition, words) {
            Some(d) => Judgement::Output(json!({ "description": d })),
            None => Judgement::Declined(format!(
                "no builder reads `{}()` as one {}",
                chain[0]["name"].as_str().unwrap_or_default(),
                if condition { "condition" } else { "predicate" }
            )),
        };
    }
    if kind == "call" {
        // One of eess-md's exported functions, called outside a rule (finding 5209).
        return crate::calls::call(&chain[0], corpora, words);
    }
    if kind == "validate" {
        // The step just written, checked as eess-md checks it at the call (finding 5205); a
        // function eess-md exports names no corpus.
        let corpus = match corpus_refs(&chain[0]).as_slice() {
            [id] => corpora.get(id).map(|h| &h.md),
            _ => None,
        };
        return match crate::queries::refused_at_call(chain, corpus, words) {
            Some(m) => Judgement::Refused(m),
            None => Judgement::Output(json!({ "ok": true })),
        };
    }
    read_one_of_vocabularies(plan, corpora, words);
    let ids = corpus_refs(&chain[0]);
    let held = match ids.as_slice() {
        [id] => match corpora.get(id) {
            Some(h) => h,
            None => {
                return Judgement::Declined(format!("{entry}: a corpus the link does not hold"));
            }
        },
        _ => return Judgement::Declined(format!("{entry}: {} corpora", ids.len())),
    };
    if kind == "preset" {
        return match entry {
            "adrEnforcement" => judge_adr(chain, held, unfiltered, (run, words)),
            "honestyAtClose" | "ledgerStats" => judge_ledger(entry, chain, held, unfiltered, words),
            _ => Judgement::Declined(format!("the preset {entry}() is not native")),
        };
    }
    if kind == "selectTables" {
        // A links selection written as tables its elements name (bug 0709).
        return match crate::queries::select_tables(chain, held, host) {
            Ok(v) => Judgement::Output(v),
            Err(crate::queries::Selected::Refused(m)) => Judgement::Refused(m),
            Err(crate::queries::Selected::Declined(why)) => Judgement::Declined(why),
        };
    }
    if kind == "select" {
        // `.select({ label, identify })` over the builder: the host keeps its options and makes
        // its elements from the views the engine selected (`host.rs`).
        return match crate::queries::select_views(chain, held, host) {
            Ok((elements, source_empty)) => {
                Judgement::Output(json!({ "elements": elements, "sourceEmpty": source_empty }))
            }
            Err(crate::queries::Selected::Refused(m)) => Judgement::Refused(m),
            Err(crate::queries::Selected::Declined(why)) => Judgement::Declined(why),
        };
    }
    if kind != "rule" {
        return Judgement::Declined(format!("a call of kind `{kind}`"));
    }
    judge_rule((entry, words), chain, (held, corpora), unfiltered, host)
}

/// A builder rule's receipt as the link answers it: judged, declined by its reason, or refused
/// with eess's message.
fn built(entry: &str, r: Result<builder::Receipt, RunError>) -> Judgement {
    match r {
        Ok(receipt) => Judgement::Judged {
            receipt: Box::new(receipt),
            threw: None,
            writes: Default::default(),
        },
        Err(RunError::Unsupported(why)) => Judgement::Declined(format!("{entry}(): {why}")),
        Err(RunError::Config(m)) => Judgement::Refused(m),
    }
}

/// A rule this reader could not read: declined by its reason, or refused with eess's message.
fn unread(r: RunError) -> Judgement {
    match r {
        RunError::Unsupported(why) => Judgement::Declined(why),
        RunError::Config(m) => Judgement::Refused(m),
    }
}

/// A builder rule (`kind: "rule"`), by the builder it starts with: read, then judged on the held
/// corpus (the other held corpora for a vocabulary over another).
fn judge_rule(
    (entry, words): (&str, &Words),
    chain: &[Value],
    (held, corpora): (&Held, &Corpora),
    unfiltered: bool,
    host: Option<&crate::host::Host>,
) -> Judgement {
    let c = &held.md;
    match entry {
        "links" => match link_rule_of(chain, words) {
            Ok(mut r) => {
                r.t.unfiltered = unfiltered;
                built(
                    entry,
                    r.violations_with(c, host).map_err(RunError::Unsupported),
                )
            }
            Err(why) => Judgement::Declined(why),
        },
        "docs" => match doc_rule_of(chain, words) {
            Ok(mut r) => {
                r.t.unfiltered = unfiltered;
                built(entry, docs_rule::violations_with(&r, c, host))
            }
            Err(e) => unread(e),
        },
        "sections" => match section_rule_of(chain, words) {
            Ok(mut r) => {
                r.t.unfiltered = unfiltered;
                built(entry, sections_rule::violations_with(&r, c, host))
            }
            Err(e) => unread(e),
        },
        "pointers" => match pointer_rule_of(chain, words) {
            Ok(mut r) => {
                r.t.unfiltered = unfiltered;
                built(entry, pointers_rule::violations_with(&r, c, host))
            }
            Err(e) => unread(e),
        },
        "taskItems" => match task_rule_of(chain, words) {
            Ok(mut r) => {
                r.chain.t.unfiltered = unfiltered;
                built(
                    entry,
                    tasks_rule::violations_on(&r, c, &held.boxes(&r.marks), host),
                )
            }
            Err(e) => unread(e),
        },
        "codeBlocks" => match code_block_rule_of(chain, words, c) {
            Ok((mut r, parsed)) => {
                r.t.unfiltered = unfiltered;
                built(entry, crate::code_blocks_rule::violations(&r, &parsed, c))
            }
            Err(e) => unread(e),
        },
        "mentions" => match mention_rule_of(chain, words) {
            Ok(mut r) => {
                r.chain.t.unfiltered = unfiltered;
                built(entry, mentions_rule::violations_with(&r, c, host))
            }
            Err(e) => unread(e),
        },
        "terms" | "fields" => match term_rule_of(chain, words) {
            Ok(mut r) => {
                r.chain.t.unfiltered = unfiltered;
                if let Err(why) = read_other_vocabularies(&mut r, corpora) {
                    return Judgement::Declined(format!("{entry}(): {why}"));
                }
                built(entry, terms_rule::violations_with(&r, c, host))
            }
            Err(e) => unread(e),
        },
        "rows" => match row_rule_of(chain, words) {
            Ok(mut r) => {
                r.chain.t.unfiltered = unfiltered;
                built(entry, crate::rows_rule::violations_with(&r, c, host))
            }
            Err(e) => unread(e),
        },
        _ => Judgement::Declined(format!(
            "a builder rule, {entry}(): no native builder layer"
        )),
    }
}

/// Each `resolveAgainst(vocabulary(other, …))` over another held corpus, read from that corpus.
fn read_other_vocabularies(r: &mut TermRule, corpora: &Corpora) -> Result<(), String> {
    for cond in &mut r.chain.conds {
        if let TermCond::ResolveAgainst(TermAllowed::Vocabulary(o)) = cond
            && let Some(id) = &o.other
        {
            let held = corpora
                .get(id)
                .ok_or("a vocabulary over a corpus the link does not hold")?;
            let v = terms_rule::vocabulary(&held.md, o)?;
            *cond = TermCond::ResolveAgainst(TermAllowed::Read(Rc::new(v)));
        }
    }
    Ok(())
}

/// `VocabularyOptions` as recorded; `Err` names an option this reader does not take.
pub(crate) fn vocabulary_options(
    vo: &Map<String, Value>,
    words: &Words,
) -> Result<VocabularyOptions, String> {
    let mut o = VocabularyOptions::default();
    for (k, v) in vo {
        match (k.as_str(), v) {
            (_, Value::Null) => {}
            ("fromFolders", Value::String(g)) => o.from_folders = Some(g.clone()),
            ("fromHeadings", Value::Object(h)) => {
                let files = h.get("files").and_then(Value::as_str).ok_or_else(|| {
                    format!("{step} without files", step = words.step("fromHeadings"))
                })?;
                o.from_headings = Some((
                    files.to_string(),
                    crate::terms_rule::HeadingDepth::of(h.get("depth")),
                ));
            }
            ("terms", Value::Array(t)) => {
                o.terms = t
                    .iter()
                    .map(|x| {
                        x.as_str()
                            .map(str::to_string)
                            .ok_or("a term that is not text")
                    })
                    .collect::<Result<_, _>>()?
            }
            ("normalize", f) if crate::host::function(f).is_some() => {
                o.normalize =
                    crate::host::function(f).map(|(id, _)| crate::host::HostCall::registered(id))
            }
            (k, _) => return Err(format!("the vocabulary option `{k}`")),
        }
    }
    Ok(o)
}

thread_local! {
    /// The vocabularies a plan names as a `haveField` `oneOf` (`vocabulary(corpus, options)`), each
    /// read from its corpus before the rule is read, by the call's recorded text: the field reader
    /// sits under the leaf readers, which see no corpus.
    static ONE_OF_VOCABULARIES: std::cell::RefCell<HashMap<String, Result<Rc<terms_rule::Vocabulary>, String>>> =
        std::cell::RefCell::new(HashMap::new());
}

/// Each `oneOf: vocabulary(corpus, options)` call of `plan`.
fn one_of_calls(plan: &Value) -> Vec<Value> {
    fn walk(v: &Value, out: &mut Vec<Value>) {
        match v {
            Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            Value::Object(o) => {
                if let Some(x) = o.get("oneOf")
                    && matches!(call_of(x), Some(("vocabulary", _)))
                {
                    out.push(x.clone());
                }
                o.values().for_each(|x| walk(x, out));
            }
            _ => {}
        }
    }
    let mut calls = Vec::new();
    walk(plan, &mut calls);
    calls
}

/// Each `oneOf: vocabulary(corpus, options)` of `plan` as a vocabulary whose terms are not read:
/// the rule's words say only that it is one (`have a State field in the vocabulary`), and reading
/// its terms would call the caller's `normalize` where stock's `describeRule()` calls nothing
/// (finding 5888).
fn unread_one_of_vocabularies(plan: &Value) {
    let unread = Rc::new(terms_rule::Vocabulary {
        terms: std::collections::HashSet::new(),
        objects: 0,
        normalize: None,
    });
    let read: HashMap<String, Result<Rc<terms_rule::Vocabulary>, String>> = one_of_calls(plan)
        .iter()
        .map(|c| (c.to_string(), Ok(Rc::clone(&unread))))
        .collect();
    ONE_OF_VOCABULARIES.with(|v| *v.borrow_mut() = read);
}

/// Reads each `oneOf: vocabulary(corpus, options)` of `plan` from the corpus it names (eess-md makes
/// the vocabulary when the caller calls `vocabulary()`, before the rule runs).
fn read_one_of_vocabularies(plan: &Value, corpora: &Corpora, words: &Words) {
    let calls = one_of_calls(plan);
    let read = |call: &Value| -> Result<Rc<terms_rule::Vocabulary>, String> {
        let (_, args) = call_of(call).ok_or("a vocabulary that is not one call")?;
        let held = args
            .first()
            .and_then(|c| c["corpus"].as_str())
            .and_then(|id| corpora.get(id))
            .ok_or("a vocabulary over a corpus the link does not hold")?;
        let Some(Value::Object(vo)) = args.get(1) else {
            return Err("vocabulary options that are not an object".into());
        };
        Ok(Rc::new(terms_rule::vocabulary(
            &held.md,
            &vocabulary_options(vo, words)?,
        )?))
    };
    let read: HashMap<String, Result<Rc<terms_rule::Vocabulary>, String>> =
        calls.iter().map(|c| (c.to_string(), read(c))).collect();
    ONE_OF_VOCABULARIES.with(|v| *v.borrow_mut() = read);
}

/// A `oneOf` that is a vocabulary: one `vocabulary()` made ([`read_one_of_vocabularies`]), or one
/// the caller made as data (`{ terms: Set, normalize }`); `None` when it is neither.
fn one_of_vocabulary(x: &Value) -> Option<Result<Rc<terms_rule::Vocabulary>, String>> {
    if matches!(call_of(x), Some(("vocabulary", _))) {
        let key = x.to_string();
        return Some(ONE_OF_VOCABULARIES.with(|v| {
            v.borrow()
                .get(&key)
                .cloned()
                .unwrap_or_else(|| Err("a vocabulary over a corpus the plan does not name".into()))
        }));
    }
    let o = x.as_object()?;
    let members = o.get("terms")?.get("set")?.as_array()?;
    Some(match o.get("normalize").and_then(crate::host::function) {
        Some((id, _)) => Ok(Rc::new(terms_rule::Vocabulary::of_set(
            members,
            Some(crate::host::HostCall::registered(id)),
        ))),
        None => Err("a vocabulary whose `normalize` is not a function".into()),
    })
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

/// A ledger finding as a builder's: the same members, the rest absent; written as the host's object
/// with the keys its constructor writes, in its order, where the finding has them (`V::keys`;
/// finding 4640).
fn found_of(v: V) -> builder::Found {
    let given = v
        .keys
        .as_ref()
        .map(|keys| keys.iter().map(std::string::ToString::to_string).collect());
    let mut found = builder::Found::of(eess_kernel::Violation {
        rule: v.rule,
        rule_id: v.rule_id,
        element: v.element,
        file: v.file,
        line: u32_of(v.line),
        message: v.message,
        bypass_filters: v.bypass,
        because: v.because,
        suggestion: v.suggestion,
        docs: v.docs,
        code_frame: v.code_frame,
        severity: v.severity,
        ..eess_kernel::Violation::default()
    });
    found.given = given;
    found
}

/// `honestyAtClose(corpus, options)` or `ledgerStats(corpus, options)`. `unfinished` asks for
/// `honestyAtClose`'s merged receipt before `finishPreset`, for a caller that finishes it (reports by
/// the options' `report`, `format` and `reason`), as [`judge_adr`] answers `adrEnforcement`.
pub(crate) fn judge_ledger(
    name: &str,
    chain: &[Value],
    held: &Held,
    unfinished: bool,
    words: &Words,
) -> Judgement {
    let step = &chain[0];
    let options = step["args"].get(1).cloned().unwrap_or(Value::Null);
    if step["args"].as_array().is_some_and(|a| a.len() > 2) {
        return Judgement::Declined(format!("{name}: more arguments than the preset takes"));
    }
    let refusal = |r: Refusal| match r {
        Refusal::Config(m) => Judgement::Refused(m),
        Refusal::Unsupported(why) => Judgement::Declined(format!("{name}: {why}")),
    };
    let docs = held.ledger_docs();
    if name == "ledgerStats" {
        return match ledger_preset::ledger_stats(docs, &options, words) {
            Err(r) => refusal(r),
            Ok(s) => Judgement::Output(
                json!({ "scanned": s.scanned, "withReadableState": s.with_readable_state, "unreadableState": s.unreadable_state, "doneItems": s.done_items }),
            ),
        };
    }
    let receipt_of = |r: crate::ledger_findings::Receipt| builder::Receipt {
        found: r.v.into_iter().map(found_of).collect(),
        examined: usize_of(r.examined),
        source_empty: r.source_empty,
        declared_empty: r.declared_empty,
        dead_glob: r.dead_glob,
        looked: r.looked,
        ..builder::Receipt::default()
    };
    let texts = |file: &str| docs.iter().find(|d| d.file == file).map(|d| d.text.clone());
    if unfinished {
        return match ledger_preset::honesty_at_close_unfinished(docs, &options, words, &texts) {
            Err(r) => refusal(r),
            Ok((r, writes)) => Judgement::Judged {
                receipt: Box::new(receipt_of(r)),
                threw: None,
                writes,
            },
        };
    }
    match ledger_preset::honesty_at_close(docs, &options, words, &texts) {
        Err(r) => refusal(r),
        Ok(Answer::Returned(r)) => Judgement::Judged {
            receipt: Box::new(receipt_of(r)),
            threw: None,
            writes: Default::default(),
        },
        Ok(Answer::Threw(v, message)) => Judgement::Judged {
            receipt: Box::new(builder::Receipt {
                found: v.into_iter().map(found_of).collect(),
                ..builder::Receipt::default()
            }),
            threw: Some(threw("ArchRuleError", &message)),
            writes: Default::default(),
        },
    }
}

/// `adrEnforcement(corpus, options)`. `unfinished` asks for the merged receipt before
/// `finishPreset`, for a caller that finishes it (reports by the options' `report` and `format`).
/// What the preset writes on stderr is the answer's (`writes`, finding 4993).
fn judge_adr(
    chain: &[Value],
    held: &Held,
    unfinished: bool,
    (run, words): (&eess_kernel::Invocation, &Words),
) -> Judgement {
    let mut options = match adr_options(
        &chain[0]["args"].get(1).cloned().unwrap_or(Value::Null),
        unfinished,
    ) {
        Ok(o) => o,
        Err(why) => {
            return Judgement::Declined(format!(
                "{step}: {why}",
                step = words.step("adrEnforcement")
            ));
        }
    };
    options.unfinished = unfinished;
    options.words = words.clone();
    let (answer, writes) = match adr_rule::adr_enforcement_writing(&held.md, &options, run) {
        Err(RunError::Unsupported(why)) => {
            return Judgement::Declined(format!(
                "{step}: {why}",
                step = words.step("adrEnforcement")
            ));
        }
        Err(RunError::Config(m)) => return Judgement::Refused(m),
        Ok(said) => said,
    };
    match answer {
        AdrAnswer::Returned(r) => {
            let e = r.evidence.unwrap_or_default();
            Judgement::Judged {
                receipt: Box::new(builder::Receipt {
                    found: r.violations.into_iter().map(builder::Found::of).collect(),
                    examined: usize_of(e.examined),
                    source_empty: e.source_empty,
                    declared_empty: e.declared_empty,
                    dead_glob: e.dead_glob,
                    undecided: usize_of(e.undecided),
                    looked: (e.looked.iter())
                        .flat_map(|each| each.rules().cloned())
                        .collect(),
                    ..builder::Receipt::default()
                }),
                threw: None,
                writes,
            }
        }
        AdrAnswer::Threw(v, message) => Judgement::Judged {
            receipt: Box::new(builder::Receipt {
                found: v.into_iter().map(builder::Found::of).collect(),
                ..builder::Receipt::default()
            }),
            threw: Some(threw("ArchRuleError", &message)),
            writes,
        },
    }
}

/// A judgement for a host that hands the receipt to the kernel's `terminal` as it is (`context`,
/// plan 0686's task 82): `{ judged, receipt: { violations, evidence }, rule }`, both in the form
/// that `terminal` reads, so the host takes nothing apart that a verdict hangs on. A run that threw
/// has no receipt, for it has no evidence. Everything else is [`answer_json`]'s.
pub fn terminal_json(j: &Judgement) -> Value {
    let Judgement::Judged {
        receipt,
        threw,
        writes,
    } = j
    else {
        return answer_json(j);
    };
    let mut m = Map::new();
    m.insert("judged".into(), json!(true));
    match threw {
        Some(threw) => m.insert("threw".into(), json!(threw)),
        None => m.insert("receipt".into(), builder::terminal_json(receipt)),
    };
    match &receipt.rule {
        Some(Ok(rule)) => {
            m.insert("rule".into(), rule.clone());
        }
        Some(Err(why)) => return json!({ "judged": false, "reason": why }),
        None => {}
    }
    written(writes, &mut m);
    Value::Object(m)
}

/// What a judgement wrote on stderr and the findings its waivers removed, where there are any.
fn written(writes: &crate::ledger_findings::Writes, m: &mut Map<String, Value>) {
    if !writes.stderr.is_empty() {
        m.insert("stderr".into(), json!(writes.stderr));
    }
    if !writes.suppressed.is_empty() {
        m.insert(
            "suppressions".into(),
            Value::Array(
                writes
                    .suppressed
                    .iter()
                    .map(eess_kernel::session::Suppression::relayed_as_stock)
                    .collect(),
            ),
        );
    }
}

/// A judgement as one line of JSON: `{ judged, findings, examined, … }` or `{ judged: false, reason }`.
pub fn answer_json(j: &Judgement) -> Value {
    match j {
        Judgement::Judged {
            receipt,
            threw,
            writes,
        } => {
            let findings: Vec<Value> = receipt
                .found
                .iter()
                .map(|f| {
                    let mut v = builder::host_json(f);
                    if let Value::Object(m) = &mut v {
                        m.insert("bypassFilters".into(), json!(f.v.bypass_filters));
                    }
                    v
                })
                .collect();
            let mut m = Map::new();
            m.insert("judged".into(), json!(true));
            m.insert("findings".into(), Value::Array(findings));
            m.insert(
                "examined".into(),
                if threw.is_some() {
                    Value::Null
                } else {
                    json!(receipt.examined)
                },
            );
            m.insert("sourceEmpty".into(), json!(receipt.source_empty));
            m.insert("declaredEmpty".into(), json!(receipt.declared_empty));
            m.insert(
                "deadGlob".into(),
                receipt.dead_glob.as_ref().map_or(Value::Null, |d| json!(d)),
            );
            m.insert("undecided".into(), json!(receipt.undecided));
            // The files its rule says hold a waiver of it, for the kernel's terminal the host ends it in (ADR-028 clause
            // 2): the host has that rule's other members in its own builder.
            if let Some(Ok(rule)) = &receipt.rule
                && let Some(files) = rule.get("waiverFiles")
            {
                m.insert("waiverFiles".into(), files.clone());
            }
            if !receipt.looked.is_empty() {
                m.insert("looked".into(), json!(receipt.looked));
            }
            m.insert(
                "threw".into(),
                threw.as_ref().map_or(Value::Null, |t| json!(t)),
            );
            written(writes, &mut m);
            Value::Object(m)
        }
        Judgement::Output(o) => json!({ "judged": true, "output": o }),
        Judgement::Refused(m) => json!({ "judged": true, "refused": m }),
        Judgement::Declined(why) => json!({ "judged": false, "reason": why }),
    }
}

// ---------------------------------------------------------------- the chain readers (md_cases.rs)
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

/// One argument of `.excluding(…)`, and what it says of itself in `silent(…)` ([`Silence`]).
pub(crate) fn excluded(given: &Value) -> Result<(Excluded, Silence), String> {
    let silent = given["chain"]
        .as_array()
        .and_then(|made| match made.as_slice() {
            [made] if made["name"] == "silent" => Some(&made["args"]),
            _ => None,
        });
    let (entry, silence) = match silent {
        Some(args) => (&args[0], Silence::stated(args[1].as_str())),
        None => (given, Silence::Plain),
    };
    match text_or_pattern(entry) {
        Some(Ok(text)) => Ok((Excluded::Text(text), silence)),
        Some(Err((source, flags))) => Ok((Excluded::Pattern { source, flags }, silence)),
        None => Err("`.excluding()` with an argument that is neither text nor a pattern".into()),
    }
}

/// `LinkResolveOptions` as recorded; `Err` names what this reader does not take.
pub(crate) fn resolve_options(args: &[Value], words: &Words) -> Result<ResolveOptions, String> {
    let mut o = ResolveOptions::default();
    let m = match args {
        [] | [Value::Null] => return Ok(o),
        [Value::Object(m)] => m,
        _ => return Err("options that are not one object".into()),
    };
    for (k, x) in m {
        match (k.as_str(), x) {
            ("tryExtensions", Value::Array(a)) => {
                o.try_extensions = a
                    .iter()
                    .map(|e| {
                        e.as_str().map(str::to_string).ok_or_else(|| {
                            format!(
                                "a {step} entry that is not text",
                                step = words.step("tryExtensions")
                            )
                        })
                    })
                    .collect::<Result<_, _>>()?
            }
            ("tryIndex", Value::String(s)) => o.try_index = Some(s.clone()),
            ("rootDir", Value::String(s)) => o.root_dir = Some(s.clone()),
            ("resolveDirectories", Value::Bool(b)) => o.resolve_directories = *b,
            // eess-md's own rule, or the caller's, its functions called back.
            ("anchorRule", r) if !r.is_null() => {
                o.anchor_rule = if call_of(r).is_some_and(|(n, _)| n == "githubAnchors") {
                    None
                } else {
                    Some(crate::link_rule::host_anchor_rule(r, words).ok_or_else(|| {
                        format!(
                            "the resolve option `{step}`",
                            step = words.step("anchorRule")
                        )
                    })?)
                };
            }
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
            t.excluding(args.iter().map(excluded).collect::<Result<_, _>>()?);
        }
        "expectEmpty" => t.expect_empty = Some(true),
        "expectNonEmpty" => t.expect_empty = Some(false),
        "expectAllExcluded" => t.expect_all_excluded = true,
        _ => return Ok(false),
    }
    Ok(true)
}

/// A recorded pattern, compiled; a string or anything else is `None`.
fn pat_of(v: &Value) -> Option<Pat> {
    match text_or_pattern(v)? {
        Err((source, flags)) => Pat::new(&source, &flags).ok(),
        Ok(_) => None,
    }
}

/// The flags that make a RegExp remember where it stopped (`lastIndex`).
const STATEFUL: &[char] = &['g', 'y'];

/// A pattern eess tests as the caller's own RegExp, not a copy (`haveNameMatching`, a table's
/// columns, a term label): with one of `flags` (`g` or `y`; `y` only for a label, whose `g` eess
/// drops) its `lastIndex` carries from one test to the next, so a later test can miss what an
/// earlier one found. This reader does not follow it: such a pattern is declined by that reason,
/// never judged as if the flag were not there (finding 4990).
fn caller_tested(p: Pat, flags: &[char]) -> Result<Pat, String> {
    match p.flags.chars().find(|c| flags.contains(c)) {
        Some(flag) => Err(format!(
            "the pattern {} has the flag `{flag}`: eess tests the caller's own RegExp, whose lastIndex carries from one test to the next, and this reader does not follow it",
            p.written()
        )),
        None => Ok(p),
    }
}

/// A name as `haveSection()`/`haveTitle()` take it: a string, or a pattern.
fn name_of(v: &Value) -> Option<NameOf> {
    match text_or_pattern(v)? {
        Ok(s) => Some(NameOf::Exact(s)),
        Err((source, flags)) => Some(NameOf::Pattern(Pat::new(&source, &flags).ok()?)),
    }
}

/// A step of a chain: its name and its arguments.
fn named(step: &Value) -> (&str, Vec<Value>) {
    (
        step["name"].as_str().unwrap_or(""),
        step["args"].as_array().cloned().unwrap_or_default(),
    )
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
/// Reads one leaf of a builder's predicate from its recorded call.
type LeafOf<'a, L> = dyn Fn(&str, &[Value]) -> Result<L, String> + 'a;

/// The name a leaf reader is asked under for a hand-written predicate the host evaluates (`host.rs`):
/// its one argument is the plan's reference.
pub(crate) const HOST_LEAF: &str = "(a hand-written predicate)";

/// A host's predicate, as a leaf reader reads it under [`HOST_LEAF`]: its id and description.
pub(crate) fn host_test<K: Eq + std::hash::Hash>(
    name: &str,
    args: &[Value],
) -> Option<Rc<crate::host::HostTest<K>>> {
    if name != HOST_LEAF {
        return None;
    }
    Some(Rc::new(crate::host::HostTest::of(args.first()?)?))
}

fn pred_of<L>(v: &Value, leaf: &LeafOf<'_, L>) -> Result<Pred<L>, String> {
    if let Some(description) = stand_in::never_predicate(v) {
        return Ok(Pred::Never(description));
    }
    if crate::host::reference(v).is_some() && !crate::host::is_condition(v, false) {
        return Ok(Pred::Leaf(leaf(HOST_LEAF, std::slice::from_ref(v))?));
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

/// `checkRegion(region, call)` (`model/fields.ts`): the `ArchConfigError` message for a region that
/// is neither `'header'` nor `{ section, depth? }`, or a section region's depth that is not an
/// integer from 1 to 6. `None` when it passes, or when the recorded value cannot say (a value the
/// recorder wrote as not data, a region object whose `JSON.stringify` this reader does not write):
/// the field reader then takes or declines it.
pub(crate) fn region_refusal(region: Option<&Value>, call: &str, words: &Words) -> Option<String> {
    let call = words.step(call);
    let region = match region {
        None | Some(Value::Null) => return None,
        Some(Value::String(s)) if s == "header" => return None,
        Some(r) => r,
    };
    let got = match region {
        Value::Object(o) if o.contains_key("opaque") => return None,
        Value::Object(o) => {
            let section = o.get("section");
            let named = section.is_some_and(|s| s.is_string() || pat_of(s).is_some());
            if !named {
                return None;
            }
            return match o.get("depth") {
                None | Some(Value::Null) => None,
                Some(Value::Object(d)) if d.contains_key("opaque") => None,
                // A number JSON cannot hold (`NaN`, `Infinity`), as JavaScript writes it.
                Some(Value::Object(d)) if d.get("$number").is_some_and(Value::is_string) => {
                    Some(format!(
                        "{call}: depth must be an integer from 1 to 6 (a heading's level), got {}",
                        d["$number"].as_str().unwrap_or_default()
                    ))
                }
                Some(Value::Number(n)) => (!n.as_u64().is_some_and(|d| (1..=6).contains(&d)))
                    .then(|| {
                        format!(
                            "{call}: depth must be an integer from 1 to 6 (a heading's level), got {n}"
                        )
                    }),
                Some(_) => Some(format!(
                    "{call}: a section region's depth must be a number"
                )),
            };
        }
        Value::String(_) | Value::Bool(_) | Value::Number(_) => {
            serde_json::to_string(region).ok()?
        }
        Value::Array(_) | Value::Null => return None,
    };
    let section = match words.language() {
        Language::TypeScript => "{ section, depth? }",
        Language::Python => r#"{"section": …}, with a "depth" where one is meant"#,
    };
    Some(format!(
        "{call}: region must be {} or {section}, got {got}",
        words.text("header")
    ))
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

/// A `haveField` `oneOf`: `judge(allowed)`'s two kinds.
enum OneOf {
    Pattern(Pat),
    Vocabulary(Rc<terms_rule::Vocabulary>),
}

/// `FieldOptions` (and `oneOf` where `one_of` allows it), as recorded.
/// A field's `region: { section, depth }`: the section the field is read in.
fn region_section_of(r: &Map<String, Value>) -> Result<SectionDecl, String> {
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
    Ok(SectionDecl { name, depth })
}

/// A field's `value`: eess-md's `cleanValue`, `longestOf(words)` or `untilDelimiter(chars)`.
fn cut_of(x: &Value, words: &Words) -> Result<Cut, String> {
    cut_named(x).ok_or_else(|| {
        format!(
            "a field `value` that is not {clean_value}, {longest_of} or {until_delimiter}",
            clean_value = words.step("cleanValue"),
            longest_of = words.step("longestOf"),
            until_delimiter = words.step("untilDelimiter")
        )
    })
}

/// The cut a recorded call names (`cleanValue`, `longestOf(words)`, `untilDelimiter(chars)`), if it
/// names one.
pub(crate) fn cut_named(x: &Value) -> Option<Cut> {
    match call_of(x) {
        Some(("cleanValue", _)) => Some(Cut::Clean),
        Some(("longestOf", a)) => Some(Cut::of(
            &json!({ "kind": "longestOf", "words": a.first().cloned().unwrap_or(Value::Null) }),
        )),
        Some(("untilDelimiter", a)) => Some(Cut::of(
            &json!({ "kind": "untilDelimiter", "chars": a.first().cloned().unwrap_or(Value::Null) }),
        )),
        _ => None,
    }
}

fn field_of(v: &Value, one_of: bool, words: &Words) -> Result<(Field, Option<OneOf>), String> {
    let Some(o) = v.as_object() else {
        return Err("field options that are not an object".into());
    };
    let mut label = None;
    let mut aliases = Vec::new();
    let mut forms = Vec::new();
    let mut region = (None, false);
    let mut cut = Cut::Clean;
    let mut split = None;
    let mut allowed = None;
    for (k, x) in o {
        match (k.as_str(), x) {
            (_, Value::Null) => {}
            // The caller's own `split`, called back on each cut value.
            ("split", f) if crate::host::function(f).is_some() => {
                split =
                    crate::host::function(f).map(|(id, _)| crate::host::HostCall::registered(id));
            }
            // The caller's own `value` (a cut that is none of eess-md's), called back on each text.
            ("value", f) if crate::host::function(f).is_some() && call_of(f).is_none() => {
                cut = Cut::Host(crate::host::HostCall::registered(
                    crate::host::function(f).map_or(0, |(id, _)| id),
                ));
            }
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
                            forms.push(Form::of(n)?)
                        }
                        _ => return Err("a form this reader does not take".into()),
                    }
                }
            }
            ("region", Value::String(s)) if s == "header" => region = (None, true),
            ("region", Value::Object(r)) => region = (Some(region_section_of(r)?), false),
            ("value", x) => cut = cut_of(x, words)?,
            ("oneOf", x) if one_of => {
                allowed = Some(match (pat_of(x), one_of_vocabulary(x)) {
                    (Some(p), _) => OneOf::Pattern(p),
                    (None, Some(v)) => OneOf::Vocabulary(v?),
                    (None, None) => {
                        return Err(format!(
                            "a `{step}` that is neither a pattern nor a vocabulary",
                            step = words.step("oneOf")
                        ));
                    }
                })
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
    )
    .with_split(split)
    .with_words(words);
    Ok((
        Field {
            label,
            spec,
            region: region.0,
        },
        allowed,
    ))
}

fn have_field_of(args: &[Value], words: &Words) -> Result<Rc<HaveField>, String> {
    let [v] = args else {
        return Err(format!(
            "`{step}()` with other than one options object",
            step = words.step("haveField")
        ));
    };
    Ok(Rc::new(match field_of(v, true, words)? {
        (field, Some(OneOf::Vocabulary(v))) => HaveField::in_vocabulary(field, v),
        (field, Some(OneOf::Pattern(p))) => HaveField::new(field, Some(p)),
        (field, None) => HaveField::new(field, None),
    }))
}

/// `agreeWithFolder(options)`, as recorded.
fn folder_of(args: &[Value], words: &Words) -> Result<FolderAgreement, String> {
    let [Value::Object(o)] = args else {
        return Err(format!(
            "`{step}()` without one options object",
            step = words.step("agreeWithFolder")
        ));
    };
    if let Some(k) = o.keys().find(|k| {
        !["field", "groups", "direction", "normalize"].contains(&k.as_str())
            || (k.as_str() == "normalize"
                && o.get("normalize").and_then(crate::host::function).is_none())
    }) {
        return Err(format!(
            "the {step} option `{k}`",
            step = words.step("agreeWithFolder")
        ));
    }
    let (field, _) = field_of(o.get("field").unwrap_or(&Value::Null), false, words)?;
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
    let mut agreement = FolderAgreement::new(field, groups, direction);
    agreement.normalize = o
        .get("normalize")
        .and_then(crate::host::function)
        .map(|(id, _)| crate::host::HostCall::registered(id));
    Ok(agreement)
}

/// `docs()`' own predicates, as `satisfy()` and the chain words give them.
fn doc_leaf(name: &str, args: &[Value], words: &Words) -> Result<DocLeaf, String> {
    if name == HOST_LEAF {
        let (id, description) = args
            .first()
            .and_then(crate::host::reference)
            .ok_or("a hand-written predicate without its reference")?;
        return Ok(DocLeaf::Host(Rc::new(docs_rule::HostLeaf {
            id,
            description,
            undecided: args.first().and_then(|a| a.get("undecided")) == Some(&Value::Bool(true)),
            defined: args
                .first()
                .and_then(|a| a.get("undecided"))
                .is_some_and(Value::is_boolean),
            values: std::cell::RefCell::new(None),
            memo: std::cell::Cell::new(false),
            refuses: std::cell::Cell::new(false),
        })));
    }
    // One glob; JavaScript drops the arguments past it (`globs.map(resideInFolder)` hands each glob
    // its index and the list too, and the recorder writes all three).
    let glob = || match args {
        [Value::String(g), ..] => Ok(g.clone()),
        _ => Err(format!(
            "`{name}()` with arguments this reader does not take"
        )),
    };
    Ok(match name {
        "resideInFolder" => DocLeaf::located(true, &glob()?)?,
        "resideInFile" => DocLeaf::located(false, &glob()?)?,
        "haveNameMatching" => DocLeaf::NameMatching(caller_tested(
            args.first().and_then(pat_of).ok_or_else(|| {
                format!(
                    "`{step}()` without a pattern",
                    step = words.step("haveNameMatching")
                )
            })?,
            STATEFUL,
        )?),
        "haveField" | "predicateHaveField" => DocLeaf::HaveField(have_field_of(args, words)?),
        "areFrozen" => DocLeaf::Frozen,
        "areLive" => DocLeaf::Live,
        "haveSection" | "predicateHaveSection" => {
            let name = args.first().and_then(name_of).ok_or_else(|| {
                format!(
                    "`{step}()` with a name that is neither text nor a pattern",
                    step = words.step("haveSection")
                )
            })?;
            match section_options(args.get(1), words)? {
                (depth, None) => DocLeaf::HaveSection { name, depth },
                (depth, Some(p)) => DocLeaf::Satisfying(Rc::new(Satisfying { name, depth, p })),
            }
        }
        "haveTitle" => DocLeaf::Titled(match args.first() {
            None | Some(Value::Null) => None,
            Some(v) => Some(name_of(v).ok_or_else(|| {
                format!(
                    "`{step}()` with a name that is neither text nor a pattern",
                    step = words.step("haveTitle")
                )
            })?),
        }),
        other => {
            return Err(format!(
                "docs(): the predicate `{other}()` is not built natively"
            ));
        }
    })
}

/// `haveTableRowsSatisfying(opts)` as recorded: its section, its columns (role to header pattern,
/// in order) and the caller's `row`.
fn table_rows_of(args: &[Value], words: &Words) -> Result<Rc<docs_rule::TableRows>, String> {
    let [Value::Object(o)] = args else {
        return Err("without one options object".into());
    };
    if let Some(k) = o
        .keys()
        .find(|k| !["section", "columns", "row"].contains(&k.as_str()))
    {
        return Err(format!("with the option `{k}`"));
    }
    let section = match o.get("section") {
        None | Some(Value::Null) => None,
        Some(v) => Some(name_of(v).ok_or("with a section that is neither text nor a pattern")?),
    };
    let columns = o
        .get("columns")
        .and_then(Value::as_object)
        .ok_or("without columns")?
        .iter()
        .map(|(role, p)| {
            let p =
                pat_of(p).ok_or_else(|| format!("with a `{role}` column that is not a pattern"))?;
            Ok((role.clone(), caller_tested(p, STATEFUL)?))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let row = o
        .get("row")
        .and_then(crate::host::function)
        .map(|(id, _)| crate::host::HostCall::registered(id))
        .ok_or("whose `row` is not a function")?;
    Ok(Rc::new(docs_rule::TableRows {
        section,
        columns,
        row: docs_rule::RowCheck::Host(Rc::new(docs_rule::HostRow {
            call: row,
            step: words.step("haveTableRowsSatisfying").to_string(),
            language: words.language(),
        })),
    }))
}

/// `satisfy(x)` in a `docs()` chain: a hand-written condition the host evaluates (or one whose
/// `evaluate` is `() => []`), a hand-written predicate, or a predicate built of eess-md's own.
fn doc_satisfy(
    r: &mut DocRule,
    args: &[Value],
    condition: bool,
    words: &Words,
) -> Result<(), RunError> {
    let [a] = args else {
        return Err(RunError::Unsupported(
            "docs(): `satisfy()` with other than one argument".into(),
        ));
    };
    if let Some(d) = stand_in::empty_condition(a) {
        r.condition(DocCond::Empty(d));
        return Ok(());
    }
    // A hand-written function the host evaluates (`host.rs`).
    if let Some((id, description)) = crate::host::reference(a) {
        if crate::host::is_condition(a, condition) {
            r.condition(DocCond::Host {
                id,
                description,
                cardinality: a.get("cardinality") == Some(&Value::Bool(true)),
            });
        } else {
            r.predicate(Pred::Leaf(DocLeaf::Host(Rc::new(docs_rule::HostLeaf {
                id,
                description,
                undecided: a.get("undecided") == Some(&Value::Bool(true)),
                defined: a.get("undecided").is_some_and(Value::is_boolean),
                values: std::cell::RefCell::new(None),
                memo: std::cell::Cell::new(false),
                refuses: std::cell::Cell::new(false),
            }))));
        }
        return Ok(());
    }
    r.predicate(
        pred_of(a, &|name: &str, args: &[Value]| doc_leaf(name, args, words))
            .map_err(|w| format!("docs(): satisfy: {w}"))?,
    );
    Ok(())
}

/// `haveSection(name, { depth, satisfying })` as a condition of `docs()`.
fn have_section_of(args: &[Value], words: &Words) -> Result<DocCond, RunError> {
    let n = args.first().and_then(name_of).ok_or_else(|| {
        RunError::Unsupported(format!(
            "docs(): `{step}()` with a name that is neither text nor a pattern",
            step = words.step("haveSection")
        ))
    })?;
    Ok(
        match section_options(args.get(1), words).map_err(|w| format!("docs(): {w}"))? {
            (depth, None) => DocCond::HaveSection { name: n, depth },
            (depth, Some(p)) => DocCond::Satisfying(Rc::new(Satisfying { name: n, depth, p })),
        },
    )
}

/// `haveTable({ columns, section })` as a condition of `docs()`.
fn have_table_of(args: &[Value], words: &Words) -> Result<DocCond, RunError> {
    let u = |s: &str| RunError::Unsupported(s.to_string());
    let [Value::Object(o)] = args else {
        return Err(u(&format!(
            "docs(): `{step}()` without one options object",
            step = words.step("haveTable")
        )));
    };
    if let Some(k) = o
        .keys()
        .find(|k| k.as_str() != "columns" && k.as_str() != "section")
    {
        return Err(u(&format!(
            "docs(): the {step} option `{k}`",
            step = words.step("haveTable")
        )));
    }
    let columns = o
        .get("columns")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            u(&format!(
                "docs(): `{step}()` without columns",
                step = words.step("haveTable")
            ))
        })?
        .iter()
        .map(|c| {
            let p = pat_of(c).ok_or(u("docs(): a column that is not a pattern"))?;
            caller_tested(p, STATEFUL).map_err(|w| u(&format!("docs(): {w}")))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let section = match o.get("section") {
        None | Some(Value::Null) => None,
        Some(v) => Some(name_of(v).ok_or(u(
            "docs(): a table section that is neither text nor a pattern",
        ))?),
    };
    Ok(DocCond::HaveTable { section, columns })
}

/// `beUniqueBy(key, what)` of `docs()`: a stood-in property read, or the caller's function.
fn doc_unique_by_of(args: &[Value], words: &Words) -> Result<DocCond, RunError> {
    let u = |s: &str| RunError::Unsupported(s.to_string());
    let [f, Value::String(what)] = args else {
        return Err(u(&format!(
            "docs(): `{step}()` with arguments this reader does not take",
            step = words.step("beUniqueBy")
        )));
    };
    match stand_in::property_of(f).and_then(DocProp::of) {
        Some(prop) => Ok(DocCond::UniqueBy {
            prop,
            what: what.clone(),
        }),
        None if crate::host::function(f).is_some() => {
            let id = crate::host::function(f).map_or(0, |(id, _)| id);
            Ok(DocCond::UniqueByHost {
                key: crate::host::HostCall::registered(id),
                what: what.clone(),
            })
        }
        None => Err(u(&format!(
            "docs(): `{step}()` with a key that is not a stood-in property read",
            step = words.step("beUniqueBy")
        ))),
    }
}

/// `agreeWithPath({ path, title, normalize })`, the caller's `normalize` called back.
fn agree_with_path_of(args: &[Value], words: &Words) -> Result<DocCond, RunError> {
    let [Value::Object(o)] = args else {
        return Err(RunError::Unsupported(format!(
            "docs(): `{step}()` without one options object",
            step = words.step("agreeWithPath")
        )));
    };
    if let Some(k) = o.keys().find(|k| {
        !["path", "title", "normalize"].contains(&k.as_str())
            || (k.as_str() == "normalize"
                && o.get("normalize").and_then(crate::host::function).is_none())
    }) {
        return Err(RunError::Unsupported(format!(
            "docs(): the {step} option `{k}`",
            step = words.step("agreeWithPath")
        )));
    }
    let (Some(path), Some(title)) = (
        o.get("path").and_then(pat_of),
        o.get("title").and_then(pat_of),
    ) else {
        return Err(RunError::Unsupported(format!(
            "docs(): {step} patterns that are not patterns",
            step = words.step("agreeWithPath")
        )));
    };
    let mut agreement = PathAgreement::new(path, title, words)?;
    agreement.normalize = o
        .get("normalize")
        .and_then(crate::host::function)
        .map(|(id, _)| crate::host::HostCall::registered(id));
    Ok(DocCond::Path(Rc::new(agreement)))
}

/// The recorded chain after `docs(corpus)`, built natively; `Err` is why it is declined.
pub(crate) fn doc_rule_of(chain: &[Value], words: &Words) -> Result<DocRule, RunError> {
    let mut r = DocRule::default();
    r.t.words = words.clone();
    for step in &chain[1..] {
        let mut name = step["name"].as_str().unwrap_or("");
        let mut args: Vec<Value> = step["args"].as_array().cloned().unwrap_or_default();
        if terminal_word(&mut r.t, name, &args).map_err(|w| format!("docs(): {w}"))? {
            continue;
        }
        let condition = r.t.in_conditions;
        // `.should().satisfy(haveSection(…))`: a condition eess-md exports, given to `satisfy()`, is
        // the builder's own condition of that name. Any other recorded call there is a condition
        // this reader does not build, never a predicate.
        let inner = match args.as_slice() {
            [a] if name == "satisfy" && condition && crate::host::reference(a).is_none() => {
                call_of(a).map(|(n, x)| (n.to_string(), x))
            }
            _ => None,
        };
        if let Some((inner, inner_args)) = &inner {
            if ![
                "haveSection",
                "haveTitle",
                "haveField",
                "haveTable",
                "haveTableRowsSatisfying",
                "notExist",
            ]
            .contains(&inner.as_str())
            {
                return Err(RunError::Unsupported(format!(
                    "docs(): the condition `{inner}()` given to satisfy() is not built natively"
                )));
            }
            name = inner.as_str();
            args = inner_args.clone();
        }
        let u = |s: &str| RunError::Unsupported(s.to_string());
        match name {
            "satisfy" => doc_satisfy(&mut r, &args, condition, words)?,
            "haveSection" if condition => r.condition(have_section_of(&args, words)?),
            "haveTitle" if condition => r.condition(DocCond::HaveTitle(match args.first() {
                None | Some(Value::Null) => None,
                Some(v) => Some(name_of(v).ok_or_else(|| {
                    u(&format!(
                        "docs(): `{step}()` with a name that is neither text nor a pattern",
                        step = words.step("haveTitle")
                    ))
                })?),
            })),
            "haveTable" => r.condition(have_table_of(&args, words)?),
            // `haveTableRowsSatisfying({ section, columns, row })`, the caller's `row` called back.
            "haveTableRowsSatisfying" if condition => r.condition(DocCond::TableRows(
                table_rows_of(&args, words).map_err(|w| {
                    RunError::Unsupported(format!(
                        "docs(): `{step}()` {w}",
                        step = words.step("haveTableRowsSatisfying")
                    ))
                })?,
            )),
            "notExist" => r.condition(DocCond::NotExist),
            "beUniqueBy" => r.condition(doc_unique_by_of(&args, words)?),
            "haveField" if condition => r.condition(DocCond::HaveField(
                have_field_of(&args, words).map_err(|w| format!("docs(): {w}"))?,
            )),
            "agreeWithFolder" => r.condition(DocCond::Folder(Rc::new(
                folder_of(&args, words).map_err(|w| format!("docs(): {w}"))?,
            ))),
            "agreeWithPath" => r.condition(agree_with_path_of(&args, words)?),
            _ => r.predicate(Pred::Leaf(doc_leaf(name, &args, words)?)),
        }
    }
    Ok(r)
}

/// `sections()`' own predicates (and the exported `sectionsNamed()`, … they are).
fn section_leaf(name: &str, args: &[Value], words: &Words) -> Result<SectionLeaf, String> {
    if let Some(h) = host_test(name, args) {
        return Ok(SectionLeaf::Host(h));
    }
    let named = || {
        args.first()
            .and_then(name_of)
            .ok_or_else(|| format!("`{name}()` with a name that is neither text nor a pattern"))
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
            .ok_or_else(|| {
                format!(
                    "`{step}()` without a depth",
                    step = words.step("areAtDepth")
                )
            })?,
        ),
        "haveSubsection" | "sectionsWithSubsection" => SectionLeaf::WithSubsection {
            name: named()?,
            depth: depth_of(args.get(1))?,
        },
        _ => {
            if let Some(l) = lift_of(name, args, words) {
                return Ok(SectionLeaf::Lift(l?));
            }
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
pub(crate) fn section_rule_of(chain: &[Value], words: &Words) -> Result<SectionRule, RunError> {
    let mut r = SectionRule::default();
    r.t.words = words.clone();
    for step in &chain[1..] {
        let (name, args) = named(step);
        if terminal_word(&mut r.t, name, &args).map_err(|w| format!("sections(): {w}"))? {
            continue;
        }
        let condition = r.t.in_conditions;
        let u = |s: String| RunError::Unsupported(format!("sections(): {s}"));
        if condition
            && !["satisfy", "notExist", "haveTable", "haveSubsection"].contains(&name)
            && let Some(h) = holding_of(name, &args)
        {
            r.condition(SectionCond::Holds(h));
            continue;
        }
        match name {
            "satisfy" => {
                let [a] = args.as_slice() else {
                    return Err(u("`satisfy()` with other than one argument".into()));
                };
                if let Some(d) = stand_in::empty_condition(a) {
                    r.condition(SectionCond::Empty(d));
                    continue;
                }
                // A hand-written condition the host evaluates (`host.rs`).
                if let Some((id, description)) = crate::host::reference(a)
                    && crate::host::is_condition(a, r.t.in_conditions)
                {
                    r.condition(SectionCond::Host { id, description });
                    continue;
                }
                // Not a predicate: a condition (`.should().satisfy(…)`) is read as one only where it is built.
                if r.t.in_conditions {
                    return Err(u("a condition given to `satisfy()` after `.should()` that this reader does not build (only a hand-written one the host evaluates, under `docs()`)".into()));
                }
                r.predicate(
                    pred_of(a, &|name: &str, args: &[Value]| {
                        section_leaf(name, args, words)
                    })
                    .map_err(|w| u(format!("satisfy: {w}")))?,
                );
            }
            "notExist" => r.condition(SectionCond::NotExist),
            "haveTable" => {
                let [Value::Object(o)] = args.as_slice() else {
                    return Err(u(format!(
                        "`{step}()` without one options object",
                        step = words.step("haveTable")
                    )));
                };
                if o.contains_key("section") {
                    return Err(RunError::Config(format!(
                        "sections().{}() takes {} only: the sections are the selection, so select them with .that().{}(…) instead of passing `section`",
                        words.step("haveTable"),
                        words.record(&[("columns", None)]),
                        words.step("areNamed")
                    )));
                }
                let columns = o
                    .get("columns")
                    .and_then(Value::as_array)
                    .ok_or_else(|| {
                        u(format!(
                            "`{step}()` without columns",
                            step = words.step("haveTable")
                        ))
                    })?
                    .iter()
                    .map(|c| {
                        let p = pat_of(c).ok_or(u("a column that is not a pattern".into()))?;
                        caller_tested(p, STATEFUL).map_err(u)
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                r.condition(SectionCond::Table(columns));
            }
            "haveSubsection" if condition => {
                let n = args.first().and_then(name_of).ok_or_else(|| {
                    u(format!(
                        "`{step}()` with a name that is neither text nor a pattern",
                        step = words.step("haveSubsection")
                    ))
                })?;
                r.condition(SectionCond::Subsection {
                    name: n,
                    depth: depth_of(args.get(1)).map_err(u)?,
                });
            }
            _ => r.predicate(Pred::Leaf(section_leaf(name, &args, words).map_err(u)?)),
        }
    }
    Ok(r)
}

/// The recorded chain after `pointers(corpus)`, built natively.
/// `codeBlocks(parsed)…`: the blocks one `parseCodeBlocks` call parsed, as the host hands them
/// (`{ parsed: { corpus, language, parser, failure, blocks } }`, finding 4632), and the rule.
pub(crate) fn code_block_rule_of(
    chain: &[Value],
    words: &Words,
    c: &crate::link_rule::MdCorpus,
) -> Result<
    (
        crate::code_blocks_rule::CodeBlockRule,
        crate::code_blocks_rule::Parsed,
    ),
    RunError,
> {
    use crate::code_blocks_rule::{BlockCond, BlockLeaf, CodeBlockRule};
    let u = |s: String| {
        RunError::Unsupported(format!("{step}(): {s}", step = words.step("codeBlocks")))
    };
    let given = &chain[0]["args"][0]["parsed"];
    if !given.is_object() {
        return Err(u(format!(
            "not the blocks a {step}() call parsed",
            step = words.step("parseCodeBlocks")
        )));
    }
    let parsed = crate::code_blocks_rule::parsed_of(given, c).map_err(u)?;
    let mut r = CodeBlockRule::default();
    r.t.words = words.clone();
    for step in &chain[1..] {
        let (name, args) = named(step);
        if terminal_word(&mut r.t, name, &args).map_err(u)? {
            continue;
        }
        match name {
            "resideInFile" | "resideInFolder" => r.predicate(Pred::Leaf(BlockLeaf::Lift(Rc::new(
                Lift::Plain(Pred::Leaf(doc_leaf(name, &args, words).map_err(u)?)),
            )))),
            // `.that().satisfy(inDocuments(…))`: a scope lifted to the block, as `pointers()` reads one.
            "satisfy" if !r.t.in_conditions => {
                let [a] = args.as_slice() else {
                    return Err(u("`satisfy()` with other than one argument".into()));
                };
                let leaf = |name: &str, args: &[Value]| -> Result<BlockLeaf, String> {
                    match lift_of(name, args, words) {
                        Some(l) => Ok(BlockLeaf::Lift(l?)),
                        None => Err(format!("the predicate `{name}()` is not built natively")),
                    }
                };
                r.predicate(pred_of(a, &leaf).map_err(|w| u(format!("satisfy: {w}")))?);
            }
            "parse" if args.is_empty() => r.condition(BlockCond::Parse(parsed.by())),
            "notExist" if args.is_empty() => r.condition(BlockCond::NotExist),
            other => return Err(u(format!("`{other}()` is not built natively"))),
        }
    }
    Ok((r, parsed))
}

pub(crate) fn pointer_rule_of(chain: &[Value], words: &Words) -> Result<PointerRule, RunError> {
    let mut r = PointerRule::default();
    r.t.words = words.clone();
    for step in &chain[1..] {
        let (name, args) = named(step);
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
                // Not a predicate: a condition (`.should().satisfy(…)`) is read as one only where it is built.
                if r.t.in_conditions {
                    return Err(u("a condition given to `satisfy()` after `.should()` that this reader does not build".into()));
                }
                let leaf = |name: &str, args: &[Value]| -> Result<PointerLeaf, String> {
                    if let Some(h) = host_test(name, args) {
                        return Ok(PointerLeaf::Host(h));
                    }
                    match lift_of(name, args, words) {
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

/// The recorded chain `rows(corpus, options)…`, built natively: its predicates are the lifted
/// scopes, its conditions `notExist` and a stood-in empty condition.
pub fn row_rule_of(chain: &[Value], words: &Words) -> Result<crate::rows_rule::RowRule, RunError> {
    use crate::rows_rule::{RowCond, RowLeaf, RowRule};
    let u = |s: String| RunError::Unsupported(format!("rows(): {s}"));
    let query =
        crate::rows_rule::query_of(chain[0]["args"].get(1).unwrap_or(&Value::Null)).map_err(u)?;
    let mut r = RowRule {
        chain: Default::default(),
        query,
    };
    r.chain.t.words = words.clone();
    for step in &chain[1..] {
        let (name, args) = named(step);
        if terminal_word(&mut r.chain.t, name, &args).map_err(&u)? {
            continue;
        }
        match name {
            "satisfy" => {
                let [a] = args.as_slice() else {
                    return Err(u("`satisfy()` with other than one argument".into()));
                };
                if let Some(d) = stand_in::empty_condition(a) {
                    r.chain.condition(RowCond::Empty(d));
                    continue;
                }
                // A hand-written function the host evaluates (`host.rs`).
                if let Some((id, description)) = crate::host::reference(a) {
                    if crate::host::is_condition(a, r.chain.t.in_conditions) {
                        r.chain.condition(RowCond::Host { id, description });
                    } else {
                        let h = crate::host::HostTest::of(a)
                            .unwrap_or_else(|| crate::host::HostTest::new(id, description));
                        r.chain.predicate(Pred::Leaf(RowLeaf::Host(Rc::new(h))));
                    }
                    continue;
                }
                // Not a predicate: a condition (`.should().satisfy(…)`) is read as one only where it is built.
                if r.chain.t.in_conditions {
                    return Err(u("a condition given to `satisfy()` after `.should()` that this reader does not build".into()));
                }
                let leaf = |name: &str, args: &[Value]| -> Result<RowLeaf, String> {
                    match lift_of(name, args, words) {
                        Some(l) => Ok(RowLeaf::Lift(l?)),
                        None => Err(format!("the predicate `{name}()` is not built natively")),
                    }
                };
                r.chain
                    .predicate(pred_of(a, &leaf).map_err(|w| u(format!("satisfy: {w}")))?);
            }
            "notExist" => r.chain.condition(RowCond::NotExist),
            other => return Err(u(format!("`{other}()` is not built natively"))),
        }
    }
    Ok(r)
}

/// `inDocuments(p)` and `inSections(p)`, the lifts any element on a line of a document takes.
fn lift_of(name: &str, args: &[Value], words: &Words) -> Option<Result<Rc<Lift>, String>> {
    let one = || match args {
        [a] => Ok(a),
        _ => Err(format!("`{name}()` with other than one predicate")),
    };
    Some(match name {
        "inDocuments" => one()
            .and_then(|a| pred_of(a, &|name: &str, args: &[Value]| doc_leaf(name, args, words)))
            .map(|p| {
                // Its hand-written predicates are kept per document by the host, as its memo keeps
                // them (finding 4695); where the lift has no `undecided`, its `test()` refuses a cause
                // and no document after it is asked (finding 5849).
                let lift = Lift::Documents(p);
                let refuses = !lift.can_be_undecided();
                if let Lift::Documents(p) = &lift {
                    for leaf in p.leaves() {
                        if let DocLeaf::Host(h) = leaf {
                            h.memo.set(true);
                            h.refuses.set(refuses);
                        }
                    }
                }
                Rc::new(lift)
            }),
        "inSections" => one()
            .and_then(|a| {
                pred_of(a, &|name: &str, args: &[Value]| {
                    section_leaf(name, args, words)
                })
            })
            .map(|p| Rc::new(Lift::Sections(p))),
        _ => return None,
    })
}

/// `inSections(p)` of the section predicate `p` a call names outside a rule, read as a rule reads
/// it (finding 5940).
pub(crate) fn in_sections_of(p: &Value, words: &Words) -> Result<Lift, String> {
    pred_of(p, &|name: &str, args: &[Value]| {
        section_leaf(name, args, words)
    })
    .map(Lift::Sections)
}

/// `{ depth, satisfying }`, the options of `haveSection()`: the depth, and the section predicate.
fn section_options(
    v: Option<&Value>,
    words: &Words,
) -> Result<(Option<u64>, Option<Pred<SectionLeaf>>), String> {
    let Some(Value::Object(o)) = v else {
        return Ok((depth_of(v)?, None));
    };
    let satisfying = match o.get("satisfying") {
        None | Some(Value::Null) => None,
        Some(p) => Some(pred_of(p, &|name: &str, args: &[Value]| {
            section_leaf(name, args, words)
        })?),
    };
    let rest: Map<String, Value> = o
        .iter()
        .filter(|(k, _)| k.as_str() != "satisfying")
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    Ok((depth_of(Some(&Value::Object(rest)))?, satisfying))
}

/// `taskItems()`' own predicates, and the exported `predicateHaveTextMatching()`.
fn task_leaf(name: &str, args: &[Value], words: &Words) -> Result<TaskLeaf, String> {
    if let Some(h) = host_test(name, args) {
        return Ok(TaskLeaf::Host(h));
    }
    Ok(match name {
        "areOpen" => TaskLeaf::Open,
        "areChecked" => TaskLeaf::Checked,
        "haveTextMatching" | "predicateHaveTextMatching" => {
            TaskLeaf::TextMatching(args.first().and_then(pat_of).ok_or_else(|| {
                format!(
                    "`{step}()` without a pattern",
                    step = words.step("haveTextMatching")
                )
            })?)
        }
        other => match lift_of(other, args, words) {
            Some(l) => TaskLeaf::Lift(l?),
            None => return Err(format!("the predicate `{other}()` is not built natively")),
        },
    })
}

/// The recorded chain after `taskItems(corpus, options)`, built natively.
pub(crate) fn task_rule_of(chain: &[Value], words: &Words) -> Result<TaskRule, RunError> {
    let mut r = TaskRule::default();
    r.chain.t.words = words.clone();
    let options = chain[0]["args"].get(1).cloned().unwrap_or(Value::Null);
    if let Some(k) = options
        .as_object()
        .and_then(|o| o.keys().find(|k| k.as_str() != "marks"))
    {
        return Err(RunError::Unsupported(format!(
            "{step}(): the option `{k}`",
            step = words.step("taskItems")
        )));
    }
    r.marks = ledger_preset::validate_marks(&options, words).map_err(|e| match e {
        Refusal::Config(m) => RunError::Config(m),
        Refusal::Unsupported(m) => {
            RunError::Unsupported(format!("{step}(): {m}", step = words.step("taskItems")))
        }
    })?;
    for step in &chain[1..] {
        let (name, args) = named(step);
        if terminal_word(&mut r.chain.t, name, &args)
            .map_err(|w| format!("{step}(): {w}", step = words.step("taskItems")))?
        {
            continue;
        }
        let condition = r.chain.t.in_conditions;
        let u = |s: String| {
            RunError::Unsupported(format!("{step}(): {s}", step = words.step("taskItems")))
        };
        match name {
            "satisfy" => {
                let [a] = args.as_slice() else {
                    return Err(u("`satisfy()` with other than one argument".into()));
                };
                if let Some(d) = stand_in::empty_condition(a) {
                    r.chain.condition(TaskCond::Empty(d));
                    continue;
                }
                // A hand-written function the host evaluates (`host.rs`).
                if let Some((id, description)) = crate::host::reference(a) {
                    if crate::host::is_condition(a, condition) {
                        r.chain.condition(TaskCond::Host { id, description });
                    } else {
                        let h = crate::host::HostTest::of(a)
                            .unwrap_or_else(|| crate::host::HostTest::new(id, description));
                        r.chain.predicate(Pred::Leaf(TaskLeaf::Host(Rc::new(h))));
                    }
                    continue;
                }
                // Not a predicate: a condition (`.should().satisfy(…)`) is read as one only where it is built.
                if r.chain.t.in_conditions {
                    return Err(u("a condition given to `satisfy()` after `.should()` that this reader does not build".into()));
                }
                r.chain.predicate(
                    pred_of(a, &|name: &str, args: &[Value]| {
                        task_leaf(name, args, words)
                    })
                    .map_err(|w| u(format!("satisfy: {w}")))?,
                );
            }
            "notExist" => r.chain.condition(TaskCond::NotExist),
            "haveTextMatching" if condition => r.chain.condition(TaskCond::TextMatching(
                args.first().and_then(pat_of).ok_or_else(|| {
                    u(format!(
                        "`{step}()` without a pattern",
                        step = words.step("haveTextMatching")
                    ))
                })?,
            )),
            _ => r
                .chain
                .predicate(Pred::Leaf(task_leaf(name, &args, words).map_err(u)?)),
        }
    }
    Ok(r)
}

/// `{ records, key: { mention, record }, target, foreign }`: as the recorder wrote it, when its
/// functions are stand-ins; or as a host hands it over, its records its own values by reference
/// and its functions called back (a mention key whose text is the stand-in's is read natively).
fn mention_fix_of(v: &Value) -> Option<MentionFix> {
    if let Some(fix) = hosted_mention_fix(v) {
        return Some(fix);
    }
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
        RecordFn::Property(stand_in::property_read(record)?.to_string()),
        RecordFn::Property(target),
        MentionKey::Bug,
        pat_of(data.get("foreign")?)?,
    ))
}

/// The fix as a host hands it over: every function a host function (`host.rs`).
fn hosted_mention_fix(v: &Value) -> Option<MentionFix> {
    let o = v.as_object()?;
    if o.keys()
        .any(|k| !["records", "key", "foreign", "target"].contains(&k.as_str()))
    {
        return None;
    }
    let records = o.get("records")?.as_object()?;
    if records
        .keys()
        .any(|k| !["elements", "label", "identify"].contains(&k.as_str()))
    {
        return None;
    }
    crate::host::function(records.get("identify")?)?;
    let hosted = |v: &Value| -> Option<Rc<crate::host::HostCall>> {
        let (id, _) = crate::host::function(v)?;
        Some(crate::host::HostCall::registered(id))
    };
    let key = o.get("key")?.as_object()?;
    let mention = key.get("mention")?;
    let mention_key = match crate::host::function(mention)? {
        (_, Some(s)) if s == stand_in::BUG_KEY => MentionKey::Bug,
        _ => MentionKey::Host(hosted(mention)?),
    };
    Some(MentionFix::new(
        records.get("elements")?.as_array()?.clone(),
        records.get("label")?.as_str()?.to_string(),
        RecordFn::Host(hosted(key.get("record")?)?),
        RecordFn::Host(hosted(o.get("target")?)?),
        mention_key,
        pat_of(o.get("foreign")?)?,
    ))
}

/// `areInTitleLinks(options)` as recorded: its two prefixes, each the caller's pattern.
fn title_links_of(
    args: &[Value],
    words: &Words,
) -> Result<Rc<crate::mentions_rule::TitleLinks>, String> {
    let mut t = crate::mentions_rule::TitleLinks::default();
    match args {
        [] | [Value::Null] => {}
        [Value::Object(o)] => {
            for (k, v) in o {
                let prefix = || {
                    pat_of(v)
                        .map(|p| crate::mentions_rule::TitleLinks::copy_of(&p))
                        .ok_or_else(|| {
                            format!(
                                "`{step}()` whose `{k}` is not a pattern",
                                step = words.step("areInTitleLinks")
                            )
                        })
                };
                match k.as_str() {
                    _ if v.is_null() => {}
                    "linkPrefix" => t.link_prefix = Some(prefix()?),
                    "titlePrefix" => t.title_prefix = Some(prefix()?),
                    _ => {
                        return Err(format!(
                            "`{step}()` with the option `{k}`",
                            step = words.step("areInTitleLinks")
                        ));
                    }
                }
            }
        }
        _ => {
            return Err(format!(
                "`{step}()` with arguments this reader does not take",
                step = words.step("areInTitleLinks")
            ));
        }
    }
    Ok(Rc::new(t))
}

/// The recorded chain after `mentions(corpus, options)`, built natively.
/// A predicate of `mentions()` by its name: eess-md's own, a hand-written one, or a lift.
fn mention_leaf(name: &str, args: &[Value], words: &Words) -> Result<MentionLeaf, String> {
    match name {
        "areLinked" => Ok(MentionLeaf::Linked),
        "areInTitleLinks" => title_links_of(args, words).map(MentionLeaf::InTitleLinks),
        "areSelfMentions" => {
            let keys = args.first().and_then(Value::as_object);
            let key = |k: &str| {
                keys.and_then(|o| o.get(k))
                    .and_then(crate::host::function)
                    .map(|(id, _)| crate::host::HostCall::registered(id))
            };
            match (key("mention"), key("document")) {
                (Some(mention), Some(document)) => Ok(MentionLeaf::SelfMention(Rc::new(
                    crate::mentions_rule::SelfKeys { mention, document },
                ))),
                _ => Err(format!(
                    "`{step}()` whose keys are not two functions",
                    step = words.step("areSelfMentions")
                )),
            }
        }
        _ if name == HOST_LEAF => host_test(name, args)
            .map(MentionLeaf::Host)
            .ok_or_else(|| "a hand-written predicate without its reference".to_string()),
        _ => match lift_of(name, args, words) {
            Some(l) => Ok(MentionLeaf::Lift(l?)),
            None => Err(format!("the predicate `{name}()` is not built natively")),
        },
    }
}

/// `beLinked()`, or `beLinked({ fix })` with the stand-ins' functions and its foreign pattern
/// checked.
fn be_linked_of(args: &[Value], words: &Words) -> Result<MentionCond, RunError> {
    let u = |s: &str| RunError::Unsupported(format!("mentions(): {s}"));
    match args {
        [] | [Value::Null] => Ok(MentionCond::BeLinked(None)),
        [Value::Object(o)] if o.values().all(Value::is_null) => Ok(MentionCond::BeLinked(None)),
        [Value::Object(o)] if o.keys().all(|k| k == "fix") => {
            let fix = o.get("fix").and_then(mention_fix_of).ok_or_else(|| {
                u(&format!(
                    "`{step}({{ fix }})` whose functions are not the stand-ins",
                    step = words.step("beLinked")
                ))
            })?;
            let foreign = fix.checked(words)?;
            Ok(MentionCond::BeLinked(Some(Rc::new((fix, foreign)))))
        }
        _ => Err(u(&format!(
            "`{step}()` with options this reader does not take",
            step = words.step("beLinked")
        ))),
    }
}

pub(crate) fn mention_rule_of(chain: &[Value], words: &Words) -> Result<MentionRule, RunError> {
    let mut r = MentionRule::default();
    r.chain.t.words = words.clone();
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
            // How a mention's link target is resolved: read by its view (`link.target`) only.
            ("resolve", v) => r.resolve = v.clone(),
            (_, Value::Null) => {}
            (k, _) => return Err(u(format!("the option `{k}`"))),
        }
    }
    mentions_rule::validate_pattern(&r.source, &r.flags)?;
    for step in &chain[1..] {
        let (name, args) = named(step);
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
                // A hand-written condition the host evaluates (`host.rs`).
                if let Some((id, description)) = crate::host::reference(a)
                    && crate::host::is_condition(a, r.chain.t.in_conditions)
                {
                    r.chain.condition(MentionCond::Host { id, description });
                    continue;
                }
                // A predicate is a filter wherever `satisfy()` is given it (`'test' in custom`):
                // after `.should()` too, where the kernel records it as misplaced (bug 0155). What
                // this reader cannot read as a predicate there is a condition it does not build.
                let in_conditions = r.chain.t.in_conditions;
                let p = pred_of(a, &|name: &str, args: &[Value]| mention_leaf(name, args, words)).map_err(|w| {
                    if in_conditions {
                        u("a condition given to `satisfy()` after `.should()` that this reader does not build".into())
                    } else {
                        u(format!("satisfy: {w}"))
                    }
                })?;
                r.chain.predicate(p);
            }
            "resideInFile" | "resideInFolder" => {
                r.chain
                    .predicate(Pred::Leaf(MentionLeaf::Lift(Rc::new(Lift::Plain(
                        Pred::Leaf(doc_leaf(name, &args, words).map_err(u)?),
                    )))))
            }
            "beLinked" => r.chain.condition(be_linked_of(&args, words)?),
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

/// The recorded chain after `terms(corpus, options)` or `fields(corpus, options)`, built natively.
/// `beUniqueBy(key, what)` of `terms()`/`fields()`: a stood-in read of `value`, `raw` or
/// `label`, or the caller's function.
fn term_unique_by_of(args: &[Value], words: &Words) -> Result<TermCond, String> {
    let [f, Value::String(what)] = args else {
        return Err(format!(
            "`{step}()` with arguments this reader does not take",
            step = words.step("beUniqueBy")
        ));
    };
    match (
        stand_in::property_of(f).filter(|p| ["value", "raw", "label"].contains(p)),
        crate::host::function(f),
    ) {
        (Some(prop), _) => Ok(TermCond::UniqueBy {
            key: crate::terms_rule::Key::Property(prop.to_string()),
            what: what.clone(),
        }),
        (None, Some((id, _))) => Ok(TermCond::UniqueBy {
            key: crate::terms_rule::Key::Host(crate::host::HostCall::registered(id)),
            what: what.clone(),
        }),
        (None, None) => Err(format!(
            "`{step}()` with a key that is not a stood-in property read",
            step = words.step("beUniqueBy")
        )),
    }
}

/// `resolveAgainst(allowed)`: a pattern, or `vocabulary(corpus, options)` (over another corpus
/// than the rule's `corpus`, read from that corpus before the run).
fn resolve_against_of(args: &[Value], corpus: &Value, words: &Words) -> Result<TermCond, String> {
    let [a] = args else {
        return Err(format!(
            "`{step}()` with other than one argument",
            step = words.step("resolveAgainst")
        ));
    };
    let allowed = match (pat_of(a), call_of(a)) {
        (Some(p), _) => TermAllowed::Pattern(p),
        (None, Some(("vocabulary", vargs))) => {
            let Some(Value::Object(vo)) = vargs.get(1) else {
                return Err("vocabulary options that are not an object".into());
            };
            let mut other = None;
            if vargs.first().map(|v| &v["corpus"]) != Some(corpus) {
                match vargs.first().and_then(|v| v["corpus"].as_str()) {
                    Some(id) => other = Some(id.to_string()),
                    None => return Err("a vocabulary over a corpus the plan does not name".into()),
                }
            }
            TermAllowed::Vocabulary(VocabularyOptions {
                other,
                ..vocabulary_options(vo, words)?
            })
        }
        _ => {
            return Err(format!(
                "`{step}()` with neither a pattern nor a vocabulary",
                step = words.step("resolveAgainst")
            ));
        }
    };
    Ok(TermCond::ResolveAgainst(allowed))
}

pub(crate) fn term_rule_of(chain: &[Value], words: &Words) -> Result<TermRule, RunError> {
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
            caller_tested(
                o.get("label")
                    .and_then(pat_of)
                    .ok_or(u("a label that is not a pattern".into()))?,
                &['y'],
            )
            .map_err(u)?,
        )
    } else {
        if let Some(m) = region_refusal(options.get("region"), "fields", words) {
            return Err(RunError::Config(m));
        }
        TermSource::Fields(Box::new(field_of(&options, false, words).map_err(u)?.0))
    };
    let mut r = TermRule {
        chain: Default::default(),
        source,
    };
    r.chain.t.words = words.clone();
    let leaf = |name: &str, args: &[Value]| -> Result<TermLeaf, String> {
        if let Some(h) = host_test(name, args) {
            return Ok(TermLeaf::Host(h));
        }
        match lift_of(name, args, words) {
            Some(l) => Ok(TermLeaf::Lift(l?)),
            None => Err(format!("the predicate `{name}()` is not built natively")),
        }
    };
    for step in &chain[1..] {
        let (name, args) = named(step);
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
                // Not a predicate: a condition (`.should().satisfy(…)`) is read as one only where it is built.
                if r.chain.t.in_conditions {
                    return Err(u("a condition given to `satisfy()` after `.should()` that this reader does not build".into()));
                }
                r.chain
                    .predicate(pred_of(a, &leaf).map_err(|w| u(format!("satisfy: {w}")))?);
            }
            "beUniqueBy" => r
                .chain
                .condition(term_unique_by_of(&args, words).map_err(&u)?),
            "resideInFile" => match args.as_slice() {
                [Value::String(g)] => r
                    .chain
                    .predicate(Pred::Leaf(TermLeaf::in_file(g).map_err(&u)?)),
                _ => {
                    return Err(u(format!(
                        "`{step}()` without one glob",
                        step = words.step("resideInFile")
                    )));
                }
            },
            "notExist" => r.chain.condition(TermCond::NotExist),
            "resolveAgainst" => r
                .chain
                .condition(resolve_against_of(&args, &corpus, words).map_err(&u)?),
            other => return Err(u(format!("`{other}()` is not built natively"))),
        }
    }
    Ok(r)
}

/// The recorded chain after `links(corpus)`, built natively; `Err` is why it is declined.
/// `areInSection(name)`: a section's name as text or as a pattern.
fn section_name_of(args: &[Value], words: &Words) -> Result<SectionName, String> {
    let [v] = args else {
        return Err(format!(
            "links(): `{step}()` with other than one name",
            step = words.step("areInSection")
        ));
    };
    match text_or_pattern(v) {
        Some(Ok(s)) => Ok(SectionName::Exact(s)),
        Some(Err((source, flags))) => SectionName::pattern(source, flags).map_err(|e| {
            format!(
                "links(): `{step}()` with a pattern this reader does not compile: {e}",
                step = words.step("areInSection")
            )
        }),
        None => Err(format!(
            "links(): `{step}()` with a name that is neither text nor a pattern",
            step = words.step("areInSection")
        )),
    }
}

/// `.rule({ id, because, suggestion, docs })`.
fn meta_of(args: &[Value]) -> Result<Meta, String> {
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
    Ok(meta)
}

/// `satisfy(x)` in a `links()` chain: a condition whose `evaluate` is `() => []`, a hand-written
/// predicate or condition the host evaluates, or a predicate built of lifts.
fn link_satisfy(r: &mut LinkRule, args: &[Value], words: &Words) -> Result<(), String> {
    let [a] = args else {
        return Err("links(): `satisfy()` with other than one argument".into());
    };
    if let Some(d) = stand_in::empty_condition(a) {
        r.condition(Condition::Empty(d));
        return Ok(());
    }
    // A hand-written predicate or condition the host evaluates (`host.rs`).
    if let Some((id, description)) = crate::host::reference(a) {
        if crate::host::is_condition(a, r.t.in_conditions) {
            r.condition(Condition::Host { id, description });
        } else {
            let h = crate::host::HostTest::of(a)
                .unwrap_or_else(|| crate::host::HostTest::new(id, description));
            r.predicate(Predicate::Host(Rc::new(h)));
        }
        return Ok(());
    }
    // Not a predicate: a condition (`.should().satisfy(…)`) is read as one only where it is built.
    if r.t.in_conditions {
        return Err("links(): a condition given to `satisfy()` after `.should()` that this reader does not build".into());
    }
    let leaf = |name: &str, args: &[Value]| -> Result<LiftLeaf, String> {
        if let Some(h) = host_test(name, args) {
            return Ok(LiftLeaf::Host(h));
        }
        match lift_of(name, args, words) {
            Some(l) => Ok(LiftLeaf::Lift(l?)),
            None => Err(format!("the predicate `{name}()` is not built natively")),
        }
    };
    r.predicate(Predicate::Lifted(
        pred_of(a, &leaf).map_err(|w| format!("links(): satisfy: {w}"))?,
    ));
    Ok(())
}

pub(crate) fn link_rule_of(chain: &[Value], words: &Words) -> Result<LinkRule, String> {
    let mut r = LinkRule::new();
    r.t.words = words.clone();
    for step in &chain[1..] {
        let (name, args) = named(step);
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
            "areInSection" => r.predicate(Predicate::InSection(section_name_of(&args, words)?)),
            "haveLiveTargets" => r.predicate(Predicate::LiveTargets(
                resolve_options(&args, words).map_err(|w| format!("links(): {w}"))?,
            )),
            "resolve" => r.condition(Condition::Resolve(
                resolve_options(&args, words).map_err(|w| format!("links(): {w}"))?,
            )),
            "beLinkedBack" => r.condition(Condition::LinkedBack(
                resolve_options(&args, words).map_err(|w| format!("links(): {w}"))?,
            )),
            "notExist" => r.condition(Condition::NotExist),
            "because" => r.t.because(&one_text()?),
            "rule" => r.t.rule(meta_of(&args)?),
            "excluding" => {
                r.t.excluding(args.iter().map(excluded).collect::<Result<_, _>>()?);
            }
            "expectEmpty" => r.t.expect_empty = Some(true),
            "expectAllExcluded" => r.t.expect_all_excluded = true,
            "expectNonEmpty" => r.t.expect_empty = Some(false),
            "satisfy" => link_satisfy(&mut r, &args, words)?,
            other => return Err(format!("links(): `{other}()` is not built natively yet")),
        }
    }
    Ok(r)
}

/// `adrEnforcement(corpus, options)`'s options, as recorded.
/// `AdrEnforcementOptions`; `finishing`: the caller finishes the receipt, so the report's own
/// options (`format`) are its to read.
fn adr_options(v: &Value, finishing: bool) -> Result<AdrOptions, String> {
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
                    o.columns[i] = caller_tested(
                        cols.get(*role)
                            .and_then(pat_of)
                            .ok_or_else(|| format!("a `{role}` column that is not a pattern"))?,
                        STATEFUL,
                    )?;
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
            ("format", Value::String(_)) if finishing => {}
            (k, _) => return Err(format!("the option `{k}`")),
        }
    }
    Ok(o)
}

#[cfg(test)]
mod written_tests {
    use super::*;

    /// An argument of `.excluding(…)` is read as the kernel's own readers read one, `silent(…)` among them (bug 0918): with a
    /// reason it declares, and with none it does not. What is neither a text nor a pattern is refused.
    #[test]
    fn an_exclusion_is_read_with_what_silent_says_of_it() {
        let silent = |args: Value| json!({ "chain": [{ "name": "silent", "args": args }] });
        for (given, read) in [
            (json!("a.md"), Silence::Plain),
            (json!({ "regex": "^a", "flags": "i" }), Silence::Plain),
            (
                silent(json!(["a.md", "the release writes it"])),
                Silence::Stated,
            ),
            (
                silent(json!([{ "regex": "^a", "flags": "" }, "why"])),
                Silence::Stated,
            ),
            (silent(json!(["a.md"])), Silence::Unstated),
        ] {
            assert_eq!(
                excluded(&given).map(|(_, silence)| silence),
                Ok(read),
                "{given}"
            );
        }
        for given in [
            json!(1),
            silent(json!([])),
            json!({ "chain": [{ "name": "loud", "args": ["a"] }] }),
        ] {
            assert!(excluded(&given).is_err(), "{given}");
        }
    }

    /// What a judgement wrote, and what its waivers removed, go to the host beside the receipt; nothing is said of what is not there.
    #[test]
    fn what_a_judgement_wrote_and_waived_is_beside_its_receipt() {
        let mut writes = crate::ledger_findings::Writes::default();
        let said = |writes: &crate::ledger_findings::Writes| {
            let mut m = Map::new();
            written(writes, &mut m);
            Value::Object(m)
        };
        assert_eq!(said(&writes), json!({}));
        writes.stderr.push("a notice".into());
        writes.suppressed.push(eess_kernel::session::Suppression {
            rule_id: "adr/valid-tiers".into(),
            file: "/adr/1.md".into(),
            comment: eess_kernel::exclusion_comments::SLASHES,
            line: 0,
            waivers: Vec::new(),
        });
        assert_eq!(
            said(&writes),
            json!({ "stderr": ["a notice"], "suppressions": [{ "ruleId": "adr/valid-tiers", "file": "/adr/1.md" }] })
        );
        // The waivers that made it go with it: the run knows by them that a comment is in use (ADR-028).
        writes.suppressed[0].waivers = vec![("adr/valid-tiers".into(), 7)];
        assert_eq!(
            said(&writes)["suppressions"],
            json!([{ "ruleId": "adr/valid-tiers", "file": "/adr/1.md", "waivers": [["adr/valid-tiers", 7]] }])
        );
    }
}

#[cfg(test)]
mod send_probe {
    fn shared<T: Send + Sync>() {}
    #[test]
    fn held_is_send_and_sync() {
        shared::<super::Held>();
    }
}
