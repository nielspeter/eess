//! eess-md's `codeBlocks(parsed)` (`builders/code-blocks.ts`, finding 4632): the rule builder over
//! the code blocks one `parseCodeBlocks` call parsed, its predicates `resideInFile`/`resideInFolder`
//! (each a document predicate lifted to the block, `liftToDocument`) and conditions `parse()` and
//! `notExist()`, under the kernel's `RuleBuilder` (not `CorpusRuleBuilder`: no file index for the
//! selector fault), with the parser's instrument finding added once per rule when the parser failed.
//!
//! The parse itself is the host's: `parseCodeBlocks` runs the caller's parser (a third-party package
//! such as `mermaid`) in the host, and hands over what it found as data, block by block, in its
//! order: the document, the fence's line, the block's text and the parser's verdict. A block is
//! `(document, index among the parsed blocks, fence line)`.
use crate::num::usize_of;
use eess_kernel::words::Words;
use std::rc::Rc;

use serde_json::Value;

use crate::builder::{self, Ctx, Found, Receipt, RunError, md_violation};
use crate::corpus_rule::{self, Chain, Cond, Leaf, M, Run};
use crate::lift::Lift;
use crate::link_rule::MdCorpus;

/// The instrument's identity (`CODE_BLOCK_PARSER_INSTRUMENT`).
pub const INSTRUMENT: &str = "eess-md: code-block parser";

/// `(document, index among the parsed blocks, fence line)`
pub type B = (usize, usize, usize);

#[derive(Clone, Debug)]
pub enum BlockLeaf {
    Lift(Rc<Lift>),
}

impl Leaf<B> for BlockLeaf {
    fn description(&self) -> String {
        match self {
            BlockLeaf::Lift(l) => l.description(),
        }
    }
    fn judge(&self, c: &MdCorpus, e: &B) -> M {
        match self {
            BlockLeaf::Lift(l) => l.judge(c, e.0, e.2),
        }
    }
    fn sections(&self) -> Option<Vec<corpus_rule::SectionDecl>> {
        match self {
            BlockLeaf::Lift(l) => l.sections(),
        }
    }
    fn globs(&self) -> Option<corpus_rule::GlobTree> {
        match self {
            BlockLeaf::Lift(l) => l.globs(),
        }
    }
    fn origin_label(&self) -> Option<String> {
        match self {
            BlockLeaf::Lift(l) => l.origin_label(),
        }
    }
    fn lift(&self) -> Option<&Lift> {
        match self {
            BlockLeaf::Lift(l) => Some(l),
        }
    }
}

#[derive(Clone, Debug)]
pub enum BlockCond {
    /// `parse()`: `parse with <parser name> <version>`.
    Parse(String),
    NotExist,
}

impl Cond for BlockCond {
    fn description(&self) -> String {
        match self {
            BlockCond::Parse(by) => format!("parse with {by}"),
            BlockCond::NotExist => "not exist".into(),
        }
    }
    fn not_exist(&self) -> bool {
        matches!(self, BlockCond::NotExist)
    }
}

pub type CodeBlockRule = Chain<BlockLeaf, BlockCond>;

/// A parser's verdict on one block (`CodeBlockVerdict`).
#[derive(Clone, Debug, PartialEq)]
pub enum Verdict {
    Valid,
    Invalid {
        message: String,
        remedy: String,
        /// The line inside the block the parser named, when it named one.
        line: Option<i64>,
    },
    Unrecognised {
        message: String,
        remedy: String,
    },
}

/// One parsed block: its document, its fence's line, how many lines its body holds, and the verdict
/// (`None` only beside the parser's failure).
#[derive(Clone, Debug)]
pub struct Block {
    pub doc: usize,
    pub line: usize,
    pub lines: usize,
    pub verdict: Option<Verdict>,
}

/// What one `parseCodeBlocks` call found (`ParsedCodeBlocks`), its documents named in the held
/// corpus.
#[derive(Clone, Debug)]
pub struct Parsed {
    pub language: String,
    pub name: String,
    pub version: String,
    /// The parser's failure for the batch: its cause and remedy.
    pub failure: Option<(String, String)>,
    pub blocks: Vec<Block>,
}

impl Parsed {
    /// `<name> <version>`, as the findings name the parser.
    pub fn by(&self) -> String {
        format!("{} {}", self.name, self.version)
    }
}

fn text(v: &Value, key: &str) -> Result<String, String> {
    v[key]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("the parsed blocks' `{key}` is not text"))
}

fn verdict_of(v: &Value) -> Result<Option<Verdict>, String> {
    if v.is_null() {
        return Ok(None);
    }
    Ok(Some(match v["outcome"].as_str() {
        Some("valid") => Verdict::Valid,
        Some("invalid") => Verdict::Invalid {
            message: text(v, "message")?,
            remedy: text(v, "remedy")?,
            line: v["line"].as_i64(),
        },
        Some("unrecognised") => Verdict::Unrecognised {
            message: text(v, "message")?,
            remedy: text(v, "remedy")?,
        },
        _ => return Err("a verdict that is neither valid, invalid nor unrecognised".into()),
    }))
}

/// `bodyLineCount`: a body's lines, none for an empty one.
fn body_lines(value: &str) -> usize {
    if value.is_empty() {
        0
    } else {
        value.split('\n').count()
    }
}

/// The parsed blocks as the host hands them (`{ language, parser: { name, version }, failure,
/// blocks: [{ doc, line, value, verdict }] }`), each document found in the held corpus by its path.
pub fn parsed_of(v: &Value, c: &MdCorpus) -> Result<Parsed, String> {
    let failure = match &v["failure"] {
        Value::Null => None,
        f => Some((text(f, "cause")?, text(f, "remedy")?)),
    };
    let blocks = v["blocks"]
        .as_array()
        .ok_or("the parsed blocks without their list")?
        .iter()
        .map(|b| {
            let rel = b["doc"].as_str().ok_or("a block without its document")?;
            let doc =
                c.docs.iter().position(|d| d.rel == rel).ok_or_else(|| {
                    format!("a block in {rel}, a document the corpus does not hold")
                })?;
            Ok(Block {
                doc,
                line: usize_of(b["line"].as_u64().ok_or("a block without its line")?),
                lines: body_lines(b["value"].as_str().ok_or("a block without its text")?),
                verdict: verdict_of(&b["verdict"])?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    if failure.is_none() && blocks.iter().any(|b| b.verdict.is_none()) {
        return Err("a block with no verdict and no failure of the parser".into());
    }
    Ok(Parsed {
        language: text(v, "language")?,
        name: text(&v["parser"], "name")?,
        version: text(&v["parser"], "version")?,
        failure,
        blocks,
    })
}

/// The `parse()` condition's findings over the selected blocks.
fn parse_findings(parsed: &Parsed, c: &MdCorpus, els: &[B], ctx: &Ctx) -> Vec<Found> {
    let by = parsed.by();
    let language = &parsed.language;
    els.iter()
        .filter_map(|&(d, i, _)| {
            let b = &parsed.blocks[i];
            let where_ = format!("{}:{}", c.docs[d].rel, b.line);
            let file = c.file(d);
            let source = Some(&*c.docs[d].text);
            match b.verdict.as_ref()? {
                Verdict::Valid => None,
                Verdict::Unrecognised { message, remedy } => Some(md_violation(
                    &ctx.with_suggestion(Some(remedy.clone())),
                    &where_,
                    &file,
                    b.line,
                    &format!("{by} does not recognise this `{language}` block: {message}"),
                    source,
                    None,
                )),
                Verdict::Invalid {
                    message,
                    remedy,
                    line: inner,
                } => {
                    let inside = inner.filter(|&n| n >= 1 && usize_of(n) <= b.lines);
                    let line = inside.map_or(b.line, |n| b.line + usize_of(n));
                    let note = match (inside, inner) {
                        (Some(_), _) => String::new(),
                        (None, None) => " (the line inside the block is unknown)".to_string(),
                        (None, Some(n)) => {
                            format!(" (the parser gave line {n} for a {}-line block)", b.lines)
                        }
                    };
                    Some(md_violation(
                        &ctx.with_suggestion(Some(remedy.clone())),
                        &where_,
                        &file,
                        line,
                        &format!(
                            "this `{language}` block does not parse with {by}: {message}{note}"
                        ),
                        source,
                        None,
                    ))
                }
            }
        })
        .collect()
}

/// The instrument finding, once per rule when the parser failed: the literal `collectViolations`
/// writes, with its keys in its order.
fn instrument(parsed: &Parsed) -> Option<Found> {
    let (cause, remedy) = parsed.failure.as_ref()?;
    let mut found = Found::of(eess_kernel::Violation {
        rule: INSTRUMENT.to_string(),
        rule_id: Some(INSTRUMENT.to_string()),
        element: format!("{}@{}", parsed.name, parsed.version),
        file: String::new(),
        line: 0,
        message: format!(
            "the {} blocks were not checked: {}. No block of the language has a verdict, so this rule cannot pass.",
            parsed.language,
            cause.strip_suffix('.').unwrap_or(cause)
        ),
        suggestion: Some(remedy.clone()),
        bypass_filters: true,
        ..eess_kernel::Violation::default()
    });
    found.given = Some(
        [
            "rule",
            "ruleId",
            "element",
            "file",
            "line",
            "message",
            "suggestion",
        ]
        .iter()
        .map(std::string::ToString::to_string)
        .collect(),
    );
    Some(found)
}

/// `.violations()` of a `codeBlocks()` rule: the kernel's run over the parsed blocks, the instrument
/// finding after the base's, the terminal's evidence (a selector fault read from the glob's text
/// alone: `ParsedCodeBlocks` carries no file index), and the filters.
pub fn violations(
    rule: &CodeBlockRule,
    parsed: &Parsed,
    c: &MdCorpus,
) -> Result<Receipt, RunError> {
    let elements: Vec<B> = parsed
        .blocks
        .iter()
        .enumerate()
        .map(|(i, b)| (b.doc, i, b.line))
        .collect();
    let locate = |&(d, _, line): &B| (d, line);
    let evaluate = |cond: &BlockCond, els: &[B], ctx: &Ctx| -> Vec<Found> {
        match cond {
            BlockCond::Parse(_) => parse_findings(parsed, c, els, ctx),
            BlockCond::NotExist => els
                .iter()
                .map(|&(d, _, line)| {
                    let name = format!("{}:{line}", c.docs[d].rel);
                    md_violation(
                        ctx,
                        &name,
                        &c.file(d),
                        line,
                        &format!("{name} should not exist"),
                        None,
                        None,
                    )
                })
                .collect(),
        }
    };
    let extra = |_: &Ctx, _: &Receipt| (instrument(parsed).into_iter().collect(), 0);
    let unit = format!("{} blocks", parsed.language);
    let run = Run {
        elements,
        noun: "blocks",
        unit: Some(&unit),
        of: None,
        locate: &locate,
        visible: None,
        own_sections: Vec::new(),
        miss_reason: "this rule does not read it",
        extra: Some(&extra),
    };
    let sentence = rule.sentence();
    let collected = corpus_rule::collect(rule, c, &run, &sentence, &evaluate);
    let sites = rule.selector_sites();
    let evidenced = builder::evidenced(
        &rule.t,
        &sentence,
        collected,
        rule.asserts_cardinality(),
        || corpus_rule::selector_fault_over(&sites, &[], &[], &|_| false),
    );
    let text_of = |file: &str| c.text_of_file(file);
    Ok(builder::violations(
        &rule.t,
        &sentence,
        evidenced,
        &mut builder::CorpusWaivers { text_of: &text_of },
    )?)
}

/// `tagIsLanguage(lang, language)`: does a code block's tag name this language? Letter case is
/// folded on both sides and nothing else is normalised (ADR-019); a fence with no tag names none.
pub fn tag_is_language(lang: Option<&str>, language: &str) -> bool {
    lang.is_some_and(|l| l.to_lowercase() == language.to_lowercase())
}

// ─── parseCodeBlocks outside a rule (finding 5209): the engine reads, the host runs the parser ───

const MAX_TIMER_MS: f64 = 2_147_483_647.0;
const DEFAULT_START_UP_MS: f64 = 10_000.0;
const DEFAULT_PER_BLOCK_MS: f64 = 250.0;
const ENVIRONMENT_REMEDY: &str = "Fix the parser's environment or the parser itself: this failure is not a verdict about any block, and no block was judged.";

/// `nonEmpty`: a string that is not only white space.
fn non_empty(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| !crate::html::js_trim(s).is_empty())
}

/// `JSON.stringify(v) ?? 'undefined'`, of a value as a plan holds it.
fn stringified(v: Option<&Value>) -> String {
    match v {
        None => "undefined".into(),
        Some(v) if v.get("$undefined").is_some() => "undefined".into(),
        Some(v) if v.get("$number").is_some() => "null".into(),
        Some(v) => v.to_string(),
    }
}

/// `budgetPart(value, fallback, field)`: a whole number of milliseconds within a timer's range.
fn budget_part(
    v: Option<&Value>,
    fallback: f64,
    field: &str,
    words: &Words,
) -> Result<f64, String> {
    let v = match v {
        None | Some(Value::Null) => return Ok(fallback),
        Some(v) if v.get("$undefined").is_some() => return Ok(fallback),
        Some(v) => v,
    };
    match v.as_f64() {
        Some(n) if n.fract() == 0.0 && (0.0..=MAX_TIMER_MS).contains(&n) => Ok(n),
        _ => Err(format!(
            "{}: budget.{} is {}; it must be a whole number of milliseconds from 0 to 2147483647.",
            words.step("parseCodeBlocks"),
            words.step(field),
            v.get("$number").and_then(Value::as_str).map_or_else(
                || v.to_string(),
                |w| if w == "NaN" || w.contains("Infinity") {
                    "null".to_string()
                } else {
                    w.to_string()
                }
            )
        )),
    }
}

/// A count as JavaScript's `String(n)` writes a whole number.
fn whole(n: f64) -> String {
    format!("{n:.0}")
}

/// `summarise(language, identity, blocks, failure)`.
fn summary(language: &str, name: &str, version: &str, n: usize, failure: Option<&str>) -> String {
    let noun = format!("{language} block{}", if n == 1 { "" } else { "s" });
    match failure {
        None => format!("{n} {noun} parsed with {name} {version}"),
        Some(cause) => format!("0 of {n} {noun} checked: {name} {version} failed — {cause}"),
    }
}

/// `parseCodeBlocks(corpus, { language, parser, budget })` up to running the parser: the options
/// checked as eess-md checks them, the blocks of the language in document order, the texts the
/// parser is given (the canaries first) and the budget it runs in.
pub fn parse_plan(
    args: &[Value],
    corpora: &crate::judge::Corpora,
    words: &Words,
) -> Result<crate::judge::Judgement, String> {
    use crate::judge::Judgement;
    let step = words.step("parseCodeBlocks");
    let refuse = |m: String| Ok(Judgement::Refused(m));
    let o = args.get(1).unwrap_or(&Value::Null);
    let Some(language) = non_empty(&o["language"]) else {
        return refuse(format!(
            "{step}: `language` is empty. Name the info-string tag to check, e.g. \"mermaid\"."
        ));
    };
    let parser = &o["parser"];
    let (name, version) = match (non_empty(&parser["name"]), non_empty(&parser["version"])) {
        (Some(n), Some(v)) => (n, v),
        (n, _) => {
            return refuse(format!(
                "{step}: the parser has no {}. A parser names itself, so a finding can say what judged the block.",
                if n.is_some() { "version" } else { "name" }
            ));
        }
    };
    if let Some(why) = parser["canaries"]["$unreadable"].as_str() {
        return refuse(format!(
            "{step}: the canaries of {name}@{version} could not be read: {why}"
        ));
    }
    let declared = parser["canaries"].as_array().cloned().unwrap_or_default();
    if declared.is_empty() {
        return refuse(format!(
            "{step}: the parser {name}@{version} declares no canaries. A parser declares at least one block it must reject, so a parser that accepts everything is caught."
        ));
    }
    let mut canaries = Vec::new();
    for (i, c) in declared.iter().enumerate() {
        let expect = c.get("expect");
        match (non_empty(&c["text"]), expect.and_then(Value::as_str)) {
            (Some(text), Some(e @ ("invalid" | "unrecognised"))) => {
                canaries.push(serde_json::json!({ "text": text, "expect": e }));
            }
            _ => {
                return refuse(format!(
                    "{step}: canary {} of {name}@{version} is not a block the parser must reject: it needs a non-empty `text` and `expect` of \"invalid\" or \"unrecognised\" (got {}). A canary the parser may accept catches nothing.",
                    i + 1,
                    stringified(expect)
                ));
            }
        }
    }
    let budget = &o["budget"];
    let part = |name: &str, default| budget_part(budget.get(name), default, name, words);
    let (start_up, per_block) = match (
        part("startUpMs", DEFAULT_START_UP_MS),
        part("perBlockMs", DEFAULT_PER_BLOCK_MS),
    ) {
        (Ok(start_up), Ok(per_block)) => (start_up, per_block),
        (Err(m), _) | (_, Err(m)) => return refuse(m),
    };
    let held = crate::calls::held_of(args, 0, corpora)?;
    let c = &held.md;
    let mut blocks = Vec::new();
    let mut texts: Vec<Value> = canaries.iter().map(|c| c["text"].clone()).collect();
    for (d, model) in c.models.iter().enumerate() {
        for (index, block) in model.code_blocks.iter().enumerate() {
            if tag_is_language(block.lang.as_deref(), language) {
                blocks.push(
                    serde_json::json!({ "doc": c.docs[d].rel, "index": index, "line": block.line }),
                );
                texts.push(Value::String(block.value.to_string()));
            }
        }
    }
    let wanted = start_up + per_block * texts.len() as f64;
    let budget_ms = wanted.min(MAX_TIMER_MS);
    let from_caller = !budget.get("startUpMs").is_none_or(Value::is_null)
        || !budget.get("perBlockMs").is_none_or(Value::is_null);
    let budget_text = format!(
        "{} ms ({} ms start-up + {} ms × {} texts, from {}{})",
        whole(budget_ms),
        whole(start_up),
        whole(per_block),
        texts.len(),
        if from_caller {
            "the caller's budget"
        } else {
            "the defaults"
        },
        if wanted > MAX_TIMER_MS {
            format!(
                ", capped from {} ms at the longest a timer holds",
                whole(wanted)
            )
        } else {
            String::new()
        }
    );
    Ok(Judgement::Output(serde_json::json!({ "value": {
        "language": language, "name": name, "version": version, "canaries": canaries,
        "texts": texts, "budgetMs": budget_ms, "budgetText": budget_text, "blocks": blocks,
        "summary": summary(language, name, version, blocks.len(), None),
    }})))
}

/// `readVerdict(value)`: a verdict, or what is wrong with it.
fn read_verdict(v: &Value) -> Result<Value, String> {
    if let Some(why) = v["$unreadable"].as_str() {
        return Err(format!("could not be read ({why})"));
    }
    let Some(o) = v.as_object().filter(|o| o.contains_key("outcome")) else {
        return Err("is not a verdict".into());
    };
    let outcome = &o["outcome"];
    if outcome == "valid" {
        return Ok(serde_json::json!({ "outcome": "valid" }));
    }
    if outcome != "invalid" && outcome != "unrecognised" {
        return Err(format!(
            "is not a verdict (outcome {})",
            stringified(Some(outcome))
        ));
    }
    let (Some(message), Some(remedy)) = (
        o.get("message").and_then(non_empty),
        o.get("remedy").and_then(non_empty),
    ) else {
        return Err(if o.get("message").and_then(non_empty).is_none() {
            "has an empty message".into()
        } else {
            "has an empty remedy".into()
        });
    };
    if outcome == "unrecognised" {
        return Ok(serde_json::json!({ "outcome": outcome, "message": message, "remedy": remedy }));
    }
    match o.get("line") {
        Some(Value::Null) => Ok(
            serde_json::json!({ "outcome": outcome, "message": message, "line": null, "remedy": remedy }),
        ),
        Some(Value::Number(n)) if n.as_f64().is_some_and(|f| f.fract() == 0.0) => Ok(
            serde_json::json!({ "outcome": outcome, "message": message, "line": n, "remedy": remedy }),
        ),
        _ => Err("has a line that is neither a whole number nor null".into()),
    }
}

/// The option that gives the parser more time, as it is written.
fn larger_budget(words: &Words) -> String {
    let budget = words.record(&[("startUpMs", None), ("perBlockMs", None)]);
    words.option("budget", &budget)
}

/// A parser run that returned: its verdicts past the canaries, or why they cannot be read (the budget,
/// the count, a verdict's shape, a canary answered wrongly), with its remedy.
fn read_returned(
    (ran, canaries): (&Value, &[Value]),
    text_count: usize,
    budget_ms: f64,
    budget_text: &str,
    words: &Words,
) -> Result<Vec<Value>, (String, String)> {
    let fail = |cause: String, remedy: &str| (cause, remedy.to_string());
    let elapsed = ran["elapsedMs"].as_f64().unwrap_or(0.0);
    if elapsed > budget_ms {
        return Err(fail(
            format!(
                "the parse took {} ms, past its budget of {budget_text}",
                whole((elapsed + 0.5).floor())
            ),
            &format!(
                "Find the block that slows the parser, or raise the budget with `{}` if the parser is merely slow.",
                larger_budget(words)
            ),
        ));
    }
    let values = ran["values"].as_array();
    if values.is_none_or(|v| v.len() != text_count) {
        let got = values.map_or("no array of".to_string(), |v| v.len().to_string());
        return Err(fail(
            format!(
                "the parser returned the wrong number of verdicts: {text_count} texts, {got} verdicts"
            ),
            "A parser returns exactly one verdict per text, in order.",
        ));
    }
    let mut verdicts = Vec::new();
    for (i, v) in values.into_iter().flatten().enumerate() {
        match read_verdict(v) {
            Ok(v) => verdicts.push(v),
            Err(problem) => {
                return Err(fail(
                    format!("the parser's answer for text {} {problem}", i + 1),
                    &format!(
                        "Return {}, {} or {} for every text, with a non-empty message and remedy.",
                        words.record(&[("outcome", Some("valid"))]),
                        words.record(&[
                            ("outcome", Some("invalid")),
                            ("message", None),
                            ("line", None),
                            ("remedy", None)
                        ]),
                        words.record(&[
                            ("outcome", Some("unrecognised")),
                            ("message", None),
                            ("remedy", None)
                        ])
                    ),
                ));
            }
        }
    }
    for (i, c) in canaries.iter().enumerate() {
        let got = verdicts.get(i).map(|v| v["outcome"].clone());
        if got.as_ref() != Some(&c["expect"]) {
            return Err(fail(
                format!(
                    "canary {} was answered wrongly: expected \"{}\", got \"{}\"; a parser that accepts a block it must reject cannot be trusted to reject a broken one",
                    i + 1,
                    c["expect"].as_str().unwrap_or_default(),
                    got.as_ref().and_then(Value::as_str).unwrap_or("nothing")
                ),
                "Check that the parser is the real one, at a version whose errors its canaries were written for, and that it is not catching its own errors.",
            ));
        }
    }
    Ok(verdicts.split_off(canaries.len()))
}

/// What the parser's run says, read as eess-md reads it (`readAll` and the run's failures): each
/// block's verdict, or the instrument's failure, and the summary.
pub fn read_verdicts(args: &[Value], words: &Words) -> Result<crate::judge::Judgement, String> {
    let plan = args.first().unwrap_or(&Value::Null);
    let ran = args.get(1).unwrap_or(&Value::Null);
    let canaries = plan["canaries"].as_array().cloned().unwrap_or_default();
    let blocks = plan["blocks"].as_array().cloned().unwrap_or_default();
    let text_count = canaries.len() + blocks.len();
    let budget_ms = plan["budgetMs"].as_f64().unwrap_or(0.0);
    let budget_text = plan["budgetText"].as_str().unwrap_or_default();
    let where_ = |index: Option<u64>| -> String {
        let Some(i) = index.map(usize_of) else {
            return String::new();
        };
        if i < canaries.len() {
            return format!(" while parsing canary {}", i + 1);
        }
        blocks.get(i - canaries.len()).map_or(String::new(), |b| {
            format!(
                " at the block at {}:{}",
                b["doc"].as_str().unwrap_or_default(),
                b["line"]
            )
        })
    };
    let error = &ran["error"];
    let own_remedy = non_empty(&error["remedy"]).map(str::to_string);
    let block_index = error["blockIndex"].as_u64();
    let read: Result<Vec<Value>, (String, String)> = match ran["kind"].as_str() {
        Some("threw") => Err((
            format!(
                "the parser threw{}: {}",
                where_(block_index),
                error["message"].as_str().unwrap_or_default()
            ),
            own_remedy.unwrap_or_else(|| ENVIRONMENT_REMEDY.to_string()),
        )),
        Some("timeout") => Err((
            format!("the parse ran past its budget of {budget_text}{}", where_(block_index)),
            own_remedy.unwrap_or_else(|| format!("Find the block that hangs the parser, or raise the budget with `{}` if the parser is merely slow.", larger_budget(words))),
        )),
        Some("returned") => read_returned(
            (ran, &canaries),
            text_count,
            budget_ms,
            budget_text,
            words,
        ),
        _ => return Err("a parser run that is not described".into()),
    };
    let (language, name, version) = (
        plan["language"].as_str().unwrap_or_default(),
        plan["name"].as_str().unwrap_or_default(),
        plan["version"].as_str().unwrap_or_default(),
    );
    Ok(crate::judge::Judgement::Output(
        serde_json::json!({ "value": match read {
            Ok(verdicts) => serde_json::json!({
                "verdicts": verdicts, "failure": null,
                "summary": summary(language, name, version, blocks.len(), None),
            }),
            Err((cause, remedy)) => serde_json::json!({
                "verdicts": null, "failure": { "cause": cause, "remedy": remedy },
                "summary": summary(language, name, version, blocks.len(), Some(&cause)),
            }),
        }}),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_body_s_lines_are_counted_as_eess_md_counts_them() {
        assert_eq!(body_lines(""), 0);
        assert_eq!(body_lines("graph TD"), 1);
        assert_eq!(body_lines("a\nb\n"), 3);
    }

    #[test]
    fn a_verdict_is_read_or_refused_by_what_it_lacks() {
        assert_eq!(verdict_of(&Value::Null), Ok(None));
        assert_eq!(
            verdict_of(&serde_json::json!({ "outcome": "valid" })),
            Ok(Some(Verdict::Valid))
        );
        assert_eq!(
            verdict_of(
                &serde_json::json!({ "outcome": "invalid", "message": "m", "remedy": "r", "line": null })
            ),
            Ok(Some(Verdict::Invalid {
                message: "m".into(),
                remedy: "r".into(),
                line: None
            }))
        );
        assert!(verdict_of(&serde_json::json!({ "outcome": "unrecognised" })).is_err());
        assert!(verdict_of(&serde_json::json!({ "outcome": "maybe" })).is_err());
    }
}
