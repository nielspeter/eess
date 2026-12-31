//! The callback across the seam (decision 4200 item 3; seam build step 6 prototype): a rule that
//! holds a hand-written function is judged here, and the engine asks the host to evaluate that
//! function on the elements it selected. The function stays the adopter's own code in the host
//! language; selection, evidence and reporting stay the engine's.
//!
//! In a plan a hand-written predicate or condition is `{"host": <id>, "description": "…"}`, an
//! opaque reference the host numbered for this request. The engine calls the host with one JSON
//! text and reads one back:
//!
//!   {"call": "test", "fn": id, "elements": [ref, …], "read": "two" | "three" | "not"}
//!       → {"values": [true | false | [cause, …], …]}
//!                                                  a predicate, per element, as the context that
//!                                                  reads it asks it (findings 5665, 5713):
//!                                                  `two`, `test()`'s truthiness (a two-valued
//!                                                  selection's `every`); `three`, `membership`'s
//!                                                  `judge` (`predicate.undecided?.(element) ??
//!                                                  []`, then `test()`) and its spread of a value
//!                                                  that is not a boolean, made by the host element
//!                                                  by element (a spread that throws is the
//!                                                  function's throw); `not`, `not()`'s input (its
//!                                                  causes where it has `undecided`, else `test()`'s
//!                                                  truthiness). Each cause's four members tagged as
//!                                                  `apply` tags a value, a `null` or `undefined`
//!                                                  cause `{"$cause": …}`
//!   {"call": "evaluate", "fn": id, "elements": [ref, …], "context": {…}}
//!       → {"violations": [finding, …],             a condition, over the selection, with each
//!          "keys"?: [[key, …], …]}                 finding's own keys in order (finding 4501)
//!   {"call": "apply", "fn": id, "args": [[arg, …], …]}
//!       → {"values": [value, …],                   a plain function (a key, a `normalize`, a fix's
//!          "tagged"?: true}                        `target`), once per call, each value what it
//!                                                  returned (`undefined` as `{"$undefined": true}`);
//!                                                  `tagged`: the host writes each value JSON cannot
//!                                                  hold as its own tag (a number as
//!                                                  `{"$number": "NaN" | "Infinity" | "-Infinity"}`,
//!                                                  a bigint as `{"$bigint": digits}`, a function or
//!                                                  symbol as `{"$opaque": "function" | "symbol"}`),
//!                                                  so a `null` is `null` (finding 4992); without it
//!                                                  a `null` may have been any of them
//!   {"call": "raise", "error": {"name", "message"}}
//!                                                  the host throws that error (a `TypeError`):
//!                                                  what eess-md throws reading a cause that is
//!                                                  `null` or `undefined` (finding 5711)
//!   either → {"threw": "<message>"}                the function threw: the rule throws it
//!
//! A test answers `null` for an element the predicate could not read (an unread mention seen as
//! far as it is known, whose unknown field throws): the element leaves every combinator, as such
//! a throw does in eess-md.
//!
//! A ref names an element as the host can find it again: for `docs()`, the document's path; for
//! `rows()`, `taskItems()` and `links()`, the element's view, which is the element as eess-md's
//! builder makes it, as data (`queries.rs`' answers, which eess's recorded cases prove), each with
//! its document named `{ "$document": path, … }`: the host makes its own element from it, with its
//! own document in place.
use crate::num::usize_of;
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::Hash;

use serde_json::{Value, json};

use crate::builder::{Ctx, Found, RunError};
use crate::corpus_rule::{Leaf, M, Pred};
use crate::link_rule::MdCorpus;

/// The host's side of the callback: one request text in, one answer text out.
pub type HostFn<'a> = dyn FnMut(&str) -> Result<String, String> + 'a;

/// The host for one request. Calls are made on the thread that judges, one at a time.
pub struct Host<'a, 'f> {
    call: RefCell<&'a mut HostFn<'f>>,
}

impl<'a, 'f> Host<'a, 'f> {
    pub fn new(call: &'a mut HostFn<'f>) -> Self {
        Host {
            call: RefCell::new(call),
        }
    }

    /// One call; `Err` when the host could not answer or the function threw.
    pub fn ask(&self, request: &Value) -> Result<Value, String> {
        self.ask_text(&request.to_string())
    }

    /// [`Host::ask`] with the request's text.
    fn ask_text(&self, request: &str) -> Result<Value, String> {
        let text = {
            let mut call = self
                .call
                .try_borrow_mut()
                .map_err(|_| "the host was called while it was answering".to_string())?;
            (*call)(request)?
        };
        let answer: Value = serde_json::from_str(&text)
            .map_err(|e| format!("the host's answer is not JSON: {e}"))?;
        if let Some(threw) = answer.get("threw") {
            return Err(format!(
                "the hand-written function threw: {}",
                threw.as_str().unwrap_or("")
            ));
        }
        Ok(answer)
    }

    /// `test` over `elements`: one membership per element.
    pub fn test(&self, id: u64, elements: &[String]) -> Result<Vec<bool>, String> {
        let elements: Vec<Value> = elements.iter().map(|e| Value::String(e.clone())).collect();
        self.test_views(id, &elements)
    }

    /// `test` over documents named by their paths, as a lift asks it (`memo`: the host keeps each
    /// document's answer, as `inDocuments` memoizes its predicate per document): one membership
    /// per document, the causes where the predicate cannot judge it (`undecided`). `refuses`: the
    /// predicate of a lift whose `test()` refuses a cause, which ends the rule: the host answers the
    /// documents in order up to the first that gives causes (`"until": "causes"`), as stock asks
    /// none after it (finding 5849); the rest are asked again if a reading reaches them.
    pub fn test_documents(
        &self,
        id: u64,
        paths: &[String],
        (memo, refuses): (bool, bool),
        read: Reading,
    ) -> Result<Vec<Answer>, String> {
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        // `memo` only for a lift's predicate: any other call is the text it always was.
        let request = match (memo, refuses) {
            (true, true) => {
                json!({ "call": "test", "fn": id, "elements": paths, "memo": true, "until": "causes", "read": read.asked() })
            }
            (true, false) => {
                json!({ "call": "test", "fn": id, "elements": paths, "memo": true, "read": read.asked() })
            }
            (false, _) => {
                json!({ "call": "test", "fn": id, "elements": paths, "read": read.asked() })
            }
        };
        let answer = self.ask(&request)?;
        let values: Vec<Answer> = answer["values"]
            .as_array()
            .ok_or("the host's test answer has no values")?
            .iter()
            .map(|v| membership(v).unwrap_or(Answer::M(M::Throws)))
            .collect();
        let whole = values.len() == paths.len();
        if !whole && !(memo && refuses && !values.is_empty() && values.len() < paths.len()) {
            return Err("the host answered another number of values than elements".into());
        }
        Ok(values)
    }

    /// `test` over elements named by their views: one membership per element, read two-valued.
    pub fn test_views(&self, id: u64, elements: &[Value]) -> Result<Vec<bool>, String> {
        Ok(self
            .test_read(id, elements)?
            .into_iter()
            .map(|v| v.unwrap_or(false))
            .collect())
    }

    /// `test` over elements named by their views: one membership per element, `None` where the
    /// predicate could not read the element.
    pub fn test_read(&self, id: u64, elements: &[Value]) -> Result<Vec<Option<bool>>, String> {
        Ok(self
            .test_judged(id, elements, Reading::Truthy)?
            .into_iter()
            .map(|m| match m.map(read) {
                Some(M::Yes) => Some(true),
                Some(M::No) => Some(false),
                _ => None,
            })
            .collect())
    }

    /// `test` over elements named by their views: one membership per element (the causes where the
    /// predicate cannot judge it), `None` where it could not read the element.
    pub fn test_judged(
        &self,
        id: u64,
        elements: &[Value],
        read: Reading,
    ) -> Result<Vec<Option<Answer>>, String> {
        let answer = self.ask(
            &json!({ "call": "test", "fn": id, "elements": elements, "read": read.asked() }),
        )?;
        Self::judged(&answer, elements.len())
    }

    /// [`Host::test_judged`] over elements given as their views' JSON texts: the request written
    /// from them as they are, as `json!` writes it.
    pub fn test_judged_texts(
        &self,
        id: u64,
        elements: &[&str],
        read: Reading,
    ) -> Result<Vec<Option<Answer>>, String> {
        let len: usize = elements.iter().map(|e| e.len() + 1).sum();
        let mut request = String::with_capacity(len + 64);
        request.push_str(&format!("{{\"call\":\"test\",\"fn\":{id},\"elements\":["));
        for (i, e) in elements.iter().enumerate() {
            if i > 0 {
                request.push(',');
            }
            request.push_str(e);
        }
        request.push_str(&format!("],\"read\":\"{}\"}}", read.asked()));
        let answer = self.ask_text(&request)?;
        Self::judged(&answer, elements.len())
    }

    /// A `test` answer's memberships, one per element asked.
    fn judged(answer: &Value, asked: usize) -> Result<Vec<Option<Answer>>, String> {
        let values: Vec<Option<Answer>> = answer["values"]
            .as_array()
            .ok_or("the host's test answer has no values")?
            .iter()
            .map(membership)
            .collect();
        if values.len() != asked {
            return Err("the host answered another number of values than elements".into());
        }
        Ok(values)
    }

    /// `apply`: the function called once per entry of `calls` (each its arguments, as the host
    /// names them), what it returned each time; `undefined` is `null` here.
    pub fn apply(&self, id: u64, calls: &[Vec<Value>]) -> Result<Vec<Value>, String> {
        if calls.is_empty() {
            return Ok(Vec::new());
        }
        let answer = self.ask(&json!({ "call": "apply", "fn": id, "args": calls }))?;
        Self::applied(&answer, calls.len())
    }

    /// [`Host::apply`] with one argument per call, each given as its JSON text: the request is
    /// written from them as they are, as `json!` writes it.
    pub fn apply_texts(&self, id: u64, args: &[&str]) -> Result<Vec<Value>, String> {
        if args.is_empty() {
            return Ok(Vec::new());
        }
        let len: usize = args.iter().map(|a| a.len() + 3).sum();
        let mut request = String::with_capacity(len + 40);
        request.push_str(&format!("{{\"call\":\"apply\",\"fn\":{id},\"args\":["));
        for (i, a) in args.iter().enumerate() {
            if i > 0 {
                request.push(',');
            }
            request.push('[');
            request.push_str(a);
            request.push(']');
        }
        request.push_str("]}");
        let answer = self.ask_text(&request)?;
        Self::applied(&answer, args.len())
    }

    /// An `apply` answer's values, one per call asked, as the host wrote them: `undefined` as
    /// `{"$undefined": true}`, and a `null` from a host that does not tag what JSON cannot hold as
    /// `{"$untagged": null}` ([`plain`] reads both as `null`).
    fn applied(answer: &Value, asked: usize) -> Result<Vec<Value>, String> {
        let tagged = answer["tagged"] == Value::Bool(true);
        let values: Vec<Value> = answer["values"]
            .as_array()
            .ok_or("the host's apply answer has no values")?
            .iter()
            .map(|v| match v {
                Value::Null if !tagged => json!({ UNTAGGED: null }),
                _ => v.clone(),
            })
            .collect();
        if values.len() != asked {
            return Err("the host answered another number of values than calls".into());
        }
        Ok(values)
    }
}

/// What a function returned, as the host wrote it, for a reader that tells apart only what JSON
/// holds: `undefined`, and a `null` the host did not tag, are `null`.
fn plain(v: Value) -> Value {
    if v.get("$undefined").is_some() || v.get(UNTAGGED).is_some() {
        Value::Null
    } else {
        v
    }
}

/// The mark of a `null` an untagged answer held (finding 4992): it may have been `null`, `NaN`, an
/// infinity, a function or a symbol.
pub const UNTAGGED: &str = "$untagged";

/// A host's answer for one element: `true`/`false`; the causes `membership` made of what its
/// `undecided()` or `test()` answered (ADR-021, finding 5665), none where that spread made none;
/// `None` (`null`) where it read what the element cannot say.
fn membership(v: &Value) -> Option<Answer> {
    match v {
        Value::Bool(b) => Some(Answer::M(M::of(*b))),
        Value::Array(causes) if causes.is_empty() => Some(Answer::Nothing),
        // A cause this engine cannot carry declines the reading that spreads it, by its reason.
        Value::Array(causes) => Some(
            causes
                .iter()
                .map(cause)
                .collect::<Result<Vec<_>, _>>()
                .map_or_else(Answer::Declined, |c| Answer::M(M::Unknown(c))),
        ),
        _ => None,
    }
}

/// One cause as the host wrote it: eess's four members (`element`, `file`, `line`, `message`),
/// each tagged where JSON cannot hold it, a missing one `undefined`. A cause with a member that is
/// not text (a line, for `line`) is kept as written (`written`, `undefined` as `null` and `null` as
/// `{"$null": true}`), its text as a template literal writes it (finding 5711); a cause that is
/// `null` or `undefined` is kept as such ([`crate::corpus_rule::Undecided::absent`]), read where
/// stock reads it. A member that is not a primitive (an object, a function, a symbol, a bigint)
/// declines by its reason.
fn cause(u: &Value) -> Result<crate::corpus_rule::Undecided, String> {
    if let Some(kind) = u.get("$cause").and_then(Value::as_str) {
        let kind = if kind == "null" { "null" } else { "undefined" };
        return Ok(crate::corpus_rule::Undecided {
            element: String::new(),
            file: String::new(),
            line: 0,
            message: String::new(),
            written: Some(std::rc::Rc::new(
                [("$cause".to_string(), Value::from(kind))]
                    .into_iter()
                    .collect(),
            )),
        });
    }
    let mut written = serde_json::Map::new();
    for key in ["element", "file", "line", "message"] {
        let value = match u.get(key) {
            None => Value::Null,
            Some(v) if v.get("$undefined").is_some() => Value::Null,
            Some(Value::Null) => json!({ "$null": true }),
            Some(v @ (Value::String(_) | Value::Number(_) | Value::Bool(_))) => v.clone(),
            Some(Value::Object(o)) if o.contains_key("$number") => Value::Object(o.clone()),
            // Not a primitive, or a bigint (finding 5737): the host's own value, held, with what
            // stock's readers write of it; the finding hands it back.
            Some(Value::Object(o)) if o.contains_key("$member") => Value::Object(o.clone()),
            Some(other) => {
                return Err(format!(
                    "a hand-written predicate gave a cause whose `{key}` is {}, which this engine does not carry (finding 5737)",
                    kind_of(other)
                ));
            }
        };
        written.insert(key.to_string(), value);
    }
    let text = |key: &str| written.get(key).map_or_else(String::new, js_text);
    let plain = ["element", "file", "message"]
        .iter()
        .all(|k| written.get(*k).is_some_and(Value::is_string))
        && written.get("line").is_some_and(Value::is_u64);
    Ok(crate::corpus_rule::Undecided {
        element: text("element"),
        file: written
            .get("file")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        line: usize_of(written.get("line").and_then(Value::as_u64).unwrap_or(0)),
        message: text("message"),
        written: (!plain).then(|| std::rc::Rc::new(written)),
    })
}

/// What a member the host wrote is, as a reason names it.
fn kind_of(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::String(_) => "text",
        Value::Number(_) => "a number",
        Value::Bool(_) => "a boolean",
        Value::Array(_) => "an array",
        Value::Object(o) if o.contains_key("$number") => "a number JSON cannot hold",
        Value::Object(o) if o.contains_key("$bigint") => "a bigint",
        Value::Object(o) if o.contains_key("$opaque") => "a function or a symbol",
        _ => "an object",
    }
}

/// What a function of the caller's answered, as a refusal shows it to its author: by its kind, in
/// the words of the language the function is written in, and what it says where that is short.
pub(crate) fn shown(v: &Value, language: eess_kernel::words::Language) -> String {
    use eess_kernel::words::Language::{Python, TypeScript};
    let nothing = |v: &Value| v.is_null() || v.get(UNTAGGED).is_some();
    match (v, language) {
        (v, TypeScript) if v.get("$undefined").is_some() => "nothing (`undefined`)".into(),
        (v, TypeScript) if nothing(v) => "`null`".into(),
        (v, Python) if nothing(v) || v.get("$undefined").is_some() => "`None`".into(),
        (Value::Bool(b), TypeScript) => format!("`{b}`"),
        (Value::Bool(b), Python) => format!("`{}`", if *b { "True" } else { "False" }),
        (Value::String(s), _) if s.chars().count() > 60 => {
            let opening: String = s.chars().take(60).collect();
            format!("a text that opens {}", Value::String(opening))
        }
        (Value::String(_), _) => format!("the text {v}"),
        (Value::Number(n), _) => format!("the number {n}"),
        (Value::Array(_), _) => "a list".into(),
        (Value::Object(o), Python) if !o.keys().any(|k| k.starts_with('$')) => "a dict".into(),
        _ => kind_of(v).into(),
    }
}

/// What a function of the caller's answered, where its place takes a list of texts: the texts.
/// `Err`: what it answered that is none, as a refusal shows it (bugs 1112 and 1122): no list, or a
/// list that holds a member that is no text. Such an answer is never read as the quiet one.
pub(crate) fn list_of_texts(
    answer: &Value,
    language: eess_kernel::words::Language,
) -> Result<Vec<String>, String> {
    let Value::Array(members) = answer else {
        return Err(shown(answer, language));
    };
    members
        .iter()
        .map(|member| {
            member
                .as_str()
                .map(str::to_string)
                .ok_or_else(|| format!("a list that holds {}", shown(member, language)))
        })
        .collect()
}

/// Notes that the reading ends declined, by `why`: what a reader met that it does not judge.
pub(crate) fn decline(why: String) {
    note(Outcome::Decline(why));
}

/// A member of a cause as a template literal writes it (`${u.file}`): `null` here is `undefined`,
/// `{"$null": true}` is `null`, and a number JSON cannot hold is its tag's text. One the host holds
/// (`{"$member"}`, finding 5737) is no text here: the host writes it where a reader writes it
/// ([`write_member`], finding 5758).
pub fn js_text(v: &Value) -> String {
    if v.get("$member").is_some() {
        return String::new();
    }
    match v {
        Value::Null => "undefined".into(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n
            .as_f64()
            .map_or_else(|| n.to_string(), eess_kernel::js::number),
        Value::Object(o) if o.contains_key("$null") => "null".into(),
        Value::Object(o) => match o.get("$number") {
            Some(Value::String(t)) => t.clone(),
            _ => v.to_string(),
        },
        other => other.to_string(),
    }
}

/// Notes that the reading ends in what JavaScript throws there, thrown by the host.
pub fn throw_error(name: String, message: String) {
    note(Outcome::Throw { name, message });
}

/// A host's answer for one element, as the host gave it for the context that asked it: a
/// membership; a spread that made no cause, read by that context ([`read`]); or a cause this
/// engine cannot carry, by its reason.
#[derive(Clone, Debug)]
pub enum Answer {
    M(M),
    Nothing,
    Declined(String),
}

/// How the context that reads a hand-written predicate's answer asks it (findings 5665, 5713,
/// 5738): by its truthiness (a two-valued selection's `every`); as `not()`'s input (its causes
/// where it has `undecided`, else its truthiness); or as `membership` judges it, a value that is
/// not a boolean spread into the causes (`all`: whether that `membership` is `all`, where a spread
/// that makes no cause is `true`, or `any`, where it is `false`). `Unsaid`: no reader has said, so
/// the host is not asked: the reading declines by its reason ([`UNSAID`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    Unsaid,
    Truthy,
    Not,
    Spread { all: bool },
}

impl Reading {
    /// The host's name for how it is asked (`"read"`); `unsaid` is never sent.
    pub fn asked(self) -> &'static str {
        match self {
            Reading::Unsaid => "unsaid",
            Reading::Truthy => "two",
            Reading::Not => "not",
            Reading::Spread { .. } => "three",
        }
    }
}

/// Why a reading that did not say how it reads a hand-written predicate declines (finding 5738).
pub const UNSAID: &str =
    "a reader asked a hand-written predicate without saying how it reads the answer (finding 5738)";

/// The reading answers are read as now ([`reading`]).
pub fn current_reading() -> Reading {
    READING.with(std::cell::Cell::get)
}

thread_local! {
    static READING: std::cell::Cell<Reading> = const { std::cell::Cell::new(Reading::Unsaid) };
}

/// Reads answers as `reading` until the guard is dropped.
pub fn reading(reading: Reading) -> ReadingGuard {
    ReadingGuard(READING.with(|r| r.replace(reading)))
}

/// The reading [`reading`] set, put back when dropped.
pub struct ReadingGuard(Reading);

impl Drop for ReadingGuard {
    fn drop(&mut self) {
        READING.with(|r| r.set(self.0));
    }
}

/// The reading of a selection over `three_valued` predicates: `partition` spreads where any of
/// them can be undecided, and reads truthiness where none can.
pub fn reading_of(three_valued: bool) -> ReadingGuard {
    reading(if three_valued {
        Reading::Spread { all: true }
    } else {
        Reading::Truthy
    })
}

/// A host's answer as the context reads it ([`Reading`]): a spread that made no cause is `true` in
/// `membership`'s `all` and `false` in its `any`. A cause this engine cannot carry leaves every
/// combinator, and the judgement declines once read ([`take_outcome`]).
pub fn read(answer: Answer) -> M {
    match answer {
        Answer::M(m) => m,
        Answer::Nothing => match current_reading() {
            Reading::Spread { all } => M::of(all),
            Reading::Unsaid | Reading::Truthy | Reading::Not => M::Yes,
        },
        Answer::Declined(why) => {
            note(Outcome::Decline(why));
            M::Throws
        }
    }
}

/// What a reading of the rule must end in, beside its answer: the first cause it read that it
/// declined, or eess-md's refusal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Decline(String),
    /// What JavaScript throws there (`name`: `TypeError`), thrown by the host (`{"call": "raise"}`).
    Throw {
        name: String,
        message: String,
    },
    /// The `ArchConfigError` eess-md throws: its message.
    Refuse(String),
}

/// `refuseUndecided(causes, 'test()')` of a lift whose predicate has no `undecided`
/// (`liftToDocument`'s `test`): it throws, naming the first cause, as eess-md does (finding 5665).
/// As `const [first] = undecided` reads it (finding 5711): a first cause `undefined` refuses
/// nothing, and one `null` throws reading its `element`.
pub fn refuse_in_test(causes: &[crate::corpus_rule::Undecided]) {
    let Some(first) = causes.first() else {
        return;
    };
    match first.absent() {
        Some("null") => return throw_reading("null", "element"),
        Some(_) => return,
        None => {}
    }
    // `${first.element}: ${first.message}`, each member the host holds written there (findings
    // 5737, 5758): where writing one threw, or is waited for, the reading ends there.
    let Some((element, message)) =
        door_texts(first.written.as_deref(), (&first.element, &first.message))
    else {
        return;
    };
    let more = if causes.len() == 1 {
        String::new()
    } else {
        format!(" (and {} more)", causes.len() - 1)
    };
    note(Outcome::Refuse(format!(
        "test() cannot answer: a predicate cannot judge a subject, and test() hands back no findings to report it. {element}: {message}{more}. Fix the cause, or use the rule's check(), warn() or violations(), which report it."
    )));
}

/// The `TypeError` JavaScript throws reading `member` of a cause that is `null` or `undefined`
/// (`kind`), thrown by the host where stock reads it (finding 5711).
pub fn throw_reading(kind: &str, member: &str) {
    note(Outcome::Throw {
        name: "TypeError".into(),
        message: format!("Cannot read properties of {kind} (reading '{member}')"),
    });
}

fn note(outcome: Outcome) {
    FRAMES.with(|f| {
        if let Some(frame) = f.borrow_mut().last_mut() {
            frame.unsettled += 1;
            frame.outcome.get_or_insert(outcome);
        }
    });
}

/// What this reading must end in ([`Outcome`]), if anything.
pub fn take_outcome() -> Option<Outcome> {
    FRAMES.with(|f| {
        f.borrow_mut()
            .last_mut()
            .and_then(|frame| frame.outcome.take())
    })
}

/// A plain function the plan names (`{ host, as: "function", source }`): its id and its text.
pub fn function(v: &Value) -> Option<(u64, Option<&str>)> {
    if v.get("as").and_then(Value::as_str) != Some("function") {
        return None;
    }
    Some((
        v.get("host")?.as_u64()?,
        v.get("source").and_then(Value::as_str),
    ))
}

/// A plain function of one argument the host calls back, with what it returned for each argument
/// already asked (by the argument's JSON text): a function the engine asks about one value many
/// times is called once per value, as eess-md's own memo of a reading does.
#[derive(Debug)]
pub struct HostCall {
    pub id: u64,
    memo: RefCell<HashMap<String, Value>>,
    /// What a reader asked for and the host has not answered yet ([`HostCall::want`]), in the
    /// order asked, and by its JSON text.
    wanted: RefCell<Wanted<Value>>,
}

/// What readers asked for and the host has not answered yet: in the order asked, each once (found
/// by its text: a rule reads thousands of elements, each asked again by every round).
#[derive(Debug)]
struct Wanted<T> {
    order: Vec<T>,
    texts: std::collections::HashSet<String>,
}

impl<T> Default for Wanted<T> {
    fn default() -> Self {
        Wanted {
            order: Vec::new(),
            texts: std::collections::HashSet::new(),
        }
    }
}

impl<T> Wanted<T> {
    /// Notes `item`, whose text is `text`, unless it was noted already.
    fn note(&mut self, text: &str, item: impl FnOnce() -> T) {
        if !self.texts.contains(text) {
            self.texts.insert(text.to_string());
            self.order.push(item());
        }
    }

    /// Everything noted, in order; nothing is noted after.
    fn take(&mut self) -> Vec<T> {
        self.texts.clear();
        std::mem::take(&mut self.order)
    }
}

/// One judgement's functions and predicates, kept while its rule is read again.
#[derive(Default)]
struct Frame {
    calls: Vec<std::rc::Rc<HostCall>>,
    preds: Vec<std::rc::Rc<HostPred>>,
    /// This reading of the rule met an answer the host has not given yet: it is read again, and
    /// a condition over the selection is not called meanwhile (its selection may not be the one
    /// eess-md hands it).
    pending: bool,
    /// How often this judgement's readings met an answer the host has not given yet, or noted what
    /// they must end in: what a reading makes meanwhile is made of a stand-in, or has a refusal
    /// that only making it again notes again ([`kept`]).
    unsettled: usize,
    /// This reading asked for a value read in order ([`HostCall::want_in_order`]): it moved on by
    /// one value of a list the rule declares, so the judgement does not count it against its
    /// rounds (finding 5460).
    in_order: bool,
    /// Each hand-written condition's answer, by its request's text: a rule read again does not
    /// call it again (eess-md calls it once).
    evaluated: HashMap<String, Value>,
    /// What a reading made that the next reading makes the same, by what it was made of
    /// ([`kept`]).
    kept: HashMap<String, std::rc::Rc<dyn std::any::Any>>,
    /// What this reading must end in ([`Outcome`]).
    outcome: Option<Outcome>,
    /// The writes of causes' members the host holds ([`writes`], finding 5758).
    writes: writes::Writes,
}

impl Frame {
    /// This reading waits for an answer the host has not given.
    fn wait(&mut self) {
        self.pending = true;
        self.unsettled += 1;
    }
}

/// What `make` makes, made once per judgement: a rule read again for each layer of its host's
/// answers reads the same corpus the same way (finding 4861: every mention's view, each round).
/// `key` names everything it is made of. Outside a judgement it is made each time.
///
/// Not kept: what was made while it asked for an answer the host has not given yet, or noted what
/// the reading must end in ([`Outcome`]). The first is made of the reader's stand-in, which would
/// then be served for good once the answer is there, and nothing would read the answer (bug 1136);
/// the second would leave the next reading, which starts with no outcome, without its refusal. Such
/// a value is made again by the next reading: once more for each reading it asked in, and no more.
/// What a reading asks for beside it changes nothing here.
///
/// The count is moved by what asks. Three readers give a stand-in without asking where the reading
/// waits already, and do not move it: a cause's member the host writes ([`write_member`]), a value
/// `agreeWithFolder` normalizes (`agree_rule`'s `norm`) and a vocabulary's term (`terms_rule`'s
/// `has`). No value kept today is made through one of them; one that were, in a reading that waited
/// before, would be kept as the stand-in.
pub fn kept<T: 'static, E>(
    key: String,
    make: impl FnOnce() -> Result<T, E>,
) -> Result<std::rc::Rc<T>, E> {
    let found = FRAMES.with(|f| {
        f.borrow()
            .last()
            .and_then(|frame| frame.kept.get(&key).cloned())
            .and_then(|v| v.downcast::<T>().ok())
    });
    if let Some(v) = found {
        return Ok(v);
    }
    let before = unsettled();
    let v = std::rc::Rc::new(make()?);
    FRAMES.with(|f| {
        if let Some(frame) = f.borrow_mut().last_mut()
            && frame.unsettled == before
        {
            let any: std::rc::Rc<dyn std::any::Any> = v.clone();
            frame.kept.insert(key, any);
        }
    });
    Ok(v)
}

/// [`Frame::unsettled`] of the judgement on this thread.
fn unsettled() -> usize {
    FRAMES.with(|f| f.borrow().last().map_or(0, |frame| frame.unsettled))
}

thread_local! {
    /// The functions of the rules being judged on this thread, one frame per judgement (a host's
    /// function may itself run a rule, judged in a frame of its own).
    static FRAMES: RefCell<Vec<Frame>> = const { RefCell::new(Vec::new()) };
}

/// Starts a judgement's frame of functions.
pub fn open_frame() {
    FRAMES.with(|f| f.borrow_mut().push(Frame::default()));
}

/// Ends the judgement's frame.
pub fn close_frame() {
    FRAMES.with(|f| {
        f.borrow_mut().pop();
    });
}

/// Starts a reading of the rule: nothing is pending yet, nothing asked in order.
pub fn start_reading() {
    FRAMES.with(|f| {
        if let Some(frame) = f.borrow_mut().last_mut() {
            frame.pending = false;
            frame.in_order = false;
            frame.outcome = None;
            frame.writes.start_reading();
        }
    });
}

/// Whether this reading asked for a value read in order ([`HostCall::want_in_order`]): a reading
/// that moves on by one value of a list the rule declares settles once the list is read, so the
/// judgement does not count it against its rounds (finding 5460).
pub fn asked_in_order() -> bool {
    FRAMES.with(|f| f.borrow().last().is_some_and(|frame| frame.in_order))
}

/// Marks this reading as waiting for an answer the host has not given.
fn mark_pending() {
    FRAMES.with(|f| {
        if let Some(frame) = f.borrow_mut().last_mut() {
            frame.wait();
        }
    });
}

fn set_pending(pending: bool) {
    FRAMES.with(|f| {
        if let Some(frame) = f.borrow_mut().last_mut() {
            frame.pending = pending;
        }
    });
}

/// The readings of elements that do not depend on one another (each document a condition judges,
/// each value a reader hands a caller's function): each is read as the reading stood before the
/// first, so an answer the host has not given for one element does not keep the next from asking
/// for its own, and every value a round needs is asked in one call (finding 4991). Within one
/// element the mark still holds: a value read after an answer not given yet is not handed on
/// (finding 4696). Once they are read (when this is dropped), the reading waits if any of them did.
pub(crate) struct Apart {
    before: bool,
    any: bool,
}

impl Apart {
    pub(crate) fn begin() -> Apart {
        Apart {
            before: pending(),
            any: false,
        }
    }

    /// Before each element.
    pub(crate) fn next(&mut self) {
        self.any |= pending();
        set_pending(self.before);
    }
}

impl Drop for Apart {
    fn drop(&mut self) {
        let any = self.any || pending();
        set_pending(self.before || any);
    }
}

/// Whether this reading already ends in an [`Outcome`] (finding 5849).
pub(crate) fn ends() -> bool {
    FRAMES.with(|f| {
        f.borrow()
            .last()
            .is_some_and(|frame| frame.outcome.is_some())
    })
}

/// Whether this reading waits for an answer the host has not given.
pub(crate) fn pending() -> bool {
    FRAMES.with(|f| f.borrow().last().is_some_and(|frame| frame.pending))
}

/// Each function of this frame with what its readers wanted and the host has not answered.
pub fn take_wanted() -> Vec<(std::rc::Rc<HostCall>, Vec<Value>)> {
    FRAMES.with(|f| {
        f.borrow()
            .last()
            .map(|frame| {
                frame
                    .calls
                    .iter()
                    .filter_map(|c| {
                        let w = c.wanted.borrow_mut().take();
                        (!w.is_empty()).then(|| (std::rc::Rc::clone(c), w))
                    })
                    .collect()
            })
            .unwrap_or_default()
    })
}

/// A predicate with the elements its readers wanted and the host has not judged, each with how its
/// reader asks it.
pub type WantedPred = (std::rc::Rc<HostPred>, Vec<(Reading, String)>);

/// Each predicate of this frame with the elements its readers wanted ([`WantedPred`]).
pub fn take_wanted_preds() -> Vec<WantedPred> {
    FRAMES.with(|f| {
        f.borrow()
            .last()
            .map(|frame| {
                frame
                    .preds
                    .iter()
                    .filter_map(|p| {
                        let w = p.wanted.borrow_mut().take();
                        (!w.is_empty()).then(|| (std::rc::Rc::clone(p), w))
                    })
                    .collect()
            })
            .unwrap_or_default()
    })
}

/// How the host is asked about a predicate's elements: by their views, or, for a document
/// predicate, by the documents' paths (`memo`: the predicate of an `inDocuments` lift, which the
/// host keeps per document as that lift's memo does; `refuses`: that lift's `test()` refuses a
/// cause, so no document after the first that gives one is asked, finding 5849).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Views,
    Documents { memo: bool, refuses: bool },
}

/// A hand-written predicate's answers in one judgement, by how the context asks it ([`Reading`])
/// and element (its view's text, or a document's path): asked only about the elements the rule
/// reaches, in as many readings as the rule needs (an element a predicate inside `and`/`or`/`not`
/// or a lift reaches only once another predicate has answered), so it is handed exactly the
/// elements eess-md hands it, as the context that reads it asks it (finding 5713).
#[derive(Debug)]
pub struct HostPred {
    id: u64,
    asked: Asked,
    answers: RefCell<HashMap<(&'static str, String), Answer>>,
    wanted: RefCell<Wanted<(Reading, String)>>,
}

impl HostPred {
    /// The predicate `id` of the judgement on this thread, asked as `asked`.
    pub fn registered(id: u64, asked: Asked) -> std::rc::Rc<HostPred> {
        let fresh = || {
            std::rc::Rc::new(HostPred {
                id,
                asked,
                answers: RefCell::new(HashMap::new()),
                wanted: RefCell::new(Wanted::default()),
            })
        };
        FRAMES.with(|f| {
            let mut frames = f.borrow_mut();
            match frames.last_mut() {
                Some(frame) => {
                    if let Some(p) = frame.preds.iter().find(|p| p.id == id && p.asked == asked) {
                        return std::rc::Rc::clone(p);
                    }
                    let p = fresh();
                    frame.preds.push(std::rc::Rc::clone(&p));
                    p
                }
                None => fresh(),
            }
        })
    }

    /// The host's answer for `key`, if it was asked as the context asks it, as that context
    /// reads it ([`read`]).
    pub fn known(&self, key: &str) -> Option<M> {
        self.known_as_given(key).map(read)
    }

    /// The host's answer for `key`, if it was asked as the context asks it ([`current_reading`]),
    /// as the host gave it: for a reader that keeps it for that context to read later.
    pub fn known_as_given(&self, key: &str) -> Option<Answer> {
        let asked = current_reading().asked();
        self.answers
            .borrow()
            .get(&(asked, key.to_string()))
            .cloned()
    }

    /// The host's answer for `key`; else `None`, and `key` is noted as wanted, with how the
    /// context asks it: the rule is read again once the host has answered (`judge::judge_with`).
    /// A reading that already ends (a refusal, a throw, or one that waits for the writes its
    /// refusal makes) asks nothing more: stock stops there (finding 5849).
    pub fn want(&self, key: &str) -> Option<M> {
        let known = self.known(key);
        if known.is_none() {
            mark_pending();
            if ends() {
                return known;
            }
            let reading = current_reading();
            self.wanted
                .borrow_mut()
                .note(&format!("{}\u{0}{key}", reading.asked()), || {
                    (reading, key.to_string())
                });
        }
        known
    }

    /// Asks the host about each wanted element, one call for each way they are asked.
    pub fn fill_wanted(
        &self,
        host: Option<&Host>,
        wanted: &[(Reading, String)],
    ) -> Result<(), RunError> {
        let mut readings: Vec<Reading> = Vec::new();
        for (r, _) in wanted {
            if !readings.iter().any(|k| k.asked() == r.asked()) {
                readings.push(*r);
            }
        }
        for r in readings {
            let keys: Vec<String> = wanted
                .iter()
                .filter(|(k, _)| k.asked() == r.asked())
                .map(|(_, key)| key.clone())
                .collect();
            self.fill(host, r, &keys)?;
        }
        Ok(())
    }

    /// Asks the host, in one call, about each of `keys` not asked yet as `how` asks it.
    pub fn fill(&self, host: Option<&Host>, how: Reading, keys: &[String]) -> Result<(), RunError> {
        if how == Reading::Unsaid {
            return Err(RunError::Unsupported(UNSAID.into()));
        }
        let asked = how.asked();
        let mut fresh: Vec<&String> = Vec::new();
        {
            let answers = self.answers.borrow();
            let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
            for k in keys {
                if !answers.contains_key(&(asked, k.clone())) && seen.insert(k) {
                    fresh.push(k);
                }
            }
        }
        if fresh.is_empty() {
            return Ok(());
        }
        let host = host.ok_or(RunError::Unsupported(
            "a hand-written predicate, and no host to evaluate it".into(),
        ))?;
        let values: Vec<Answer> = match self.asked {
            Asked::Documents { memo, refuses } => {
                let paths: Vec<String> = fresh.iter().map(|k| (*k).clone()).collect();
                host.test_documents(self.id, &paths, (memo, refuses), how)
                    .map_err(RunError::Unsupported)?
            }
            Asked::Views => {
                // A key is a view's JSON text; one that is not names nothing the host can find.
                // The texts are sent as they are, not read into values and written again.
                let read: Vec<bool> = fresh
                    .iter()
                    .map(|k| serde_json::from_str::<Value>(k).is_ok())
                    .collect();
                let asked: Vec<&str> = fresh
                    .iter()
                    .zip(&read)
                    .filter(|&(_, &ok)| ok)
                    .map(|(k, _)| k.as_str())
                    .collect();
                let mut said = host
                    .test_judged_texts(self.id, &asked, how)
                    .map_err(RunError::Unsupported)?
                    .into_iter();
                read.iter()
                    .map(|&ok| match ok {
                        true => said.next().flatten().unwrap_or(Answer::M(M::Throws)),
                        false => Answer::M(M::Throws),
                    })
                    .collect()
            }
        };
        let mut answers = self.answers.borrow_mut();
        for (k, m) in fresh.into_iter().zip(values) {
            answers.insert((asked, k.clone()), m);
        }
        Ok(())
    }
}

impl HostCall {
    pub fn new(id: u64) -> Self {
        HostCall {
            id,
            memo: RefCell::new(HashMap::new()),
            wanted: RefCell::new(Wanted::default()),
        }
    }

    /// The function `id` of the judgement on this thread: one object per function for the whole
    /// judgement, so what the host answered stays known when the rule is read again.
    pub fn registered(id: u64) -> std::rc::Rc<HostCall> {
        FRAMES.with(|f| {
            let mut frames = f.borrow_mut();
            match frames.last_mut() {
                Some(frame) => {
                    if let Some(c) = frame.calls.iter().find(|c| c.id == id) {
                        return std::rc::Rc::clone(c);
                    }
                    let c = std::rc::Rc::new(HostCall::new(id));
                    frame.calls.push(std::rc::Rc::clone(&c));
                    c
                }
                None => std::rc::Rc::new(HostCall::new(id)),
            }
        })
    }

    /// What the function returned for `arg`, if the host was asked; else `None`, and `arg` is noted
    /// as wanted: the judgement asks the host for every wanted argument and reads the rule again
    /// (`judge::judge_with`), so a reader whose arguments depend on what it read needs no host of
    /// its own.
    pub fn want(&self, arg: &Value) -> Option<Value> {
        self.want_as_written(arg).map(plain)
    }

    /// [`HostCall::want`], what the function returned as the host wrote it
    /// ([`HostCall::known_as_written`]).
    pub fn want_as_written(&self, arg: &Value) -> Option<Value> {
        let text = arg.to_string();
        let known = self.memo.borrow().get(&text).cloned();
        if known.is_none() {
            mark_pending();
            self.wanted.borrow_mut().note(&text, || arg.clone());
        }
        known
    }

    /// [`HostCall::want_as_written`] for a value eess-md hands the function only once it has the
    /// answers for every value before it, and not at all after one it refuses (`agreeWithFolder`'s
    /// declared values): its reader asks one such value per reading, in order, and the reading
    /// that asks it is not counted against the judgement's rounds (finding 5460).
    pub fn want_in_order(&self, arg: &Value) -> Option<Value> {
        let known = self.want_as_written(arg);
        if known.is_none() {
            FRAMES.with(|f| {
                if let Some(frame) = f.borrow_mut().last_mut() {
                    frame.in_order = true;
                }
            });
        }
        known
    }

    /// [`HostCall::want`] for a function of several arguments: they are asked as one call.
    pub fn want_args(&self, args: &[Value]) -> Option<Value> {
        self.want(&json!({ "$args": args }))
    }

    /// Asks the host about every argument not yet asked, in one call.
    pub fn prefetch(&self, host: Option<&Host>, args: &[Value]) -> Result<(), RunError> {
        let mut fresh: Vec<(String, Value)> = Vec::new();
        {
            let memo = self.memo.borrow();
            let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
            for a in args {
                let k = a.to_string();
                if !memo.contains_key(&k) && !seen.contains(&k) {
                    seen.insert(k.clone());
                    fresh.push((k, a.clone()));
                }
            }
        }
        if fresh.is_empty() {
            return Ok(());
        }
        let host = host.ok_or(RunError::Unsupported(
            "a hand-written function, and no host to call it".into(),
        ))?;
        // An argument list (`want_args`) is one call of several arguments.
        let calls: Vec<Vec<Value>> = fresh
            .iter()
            .map(|(_, a)| match a.get("$args").and_then(Value::as_array) {
                Some(args) => args.clone(),
                None => vec![a.clone()],
            })
            .collect();
        let values = host.apply(self.id, &calls).map_err(RunError::Unsupported)?;
        let mut memo = self.memo.borrow_mut();
        for ((k, _), v) in fresh.into_iter().zip(values) {
            memo.insert(k, v);
        }
        Ok(())
    }

    /// [`HostCall::prefetch`] for arguments given as their JSON texts (each as `to_string` writes
    /// its value), none of them an argument list: nothing is written again.
    pub fn prefetch_texts(&self, host: Option<&Host>, args: &[&str]) -> Result<(), RunError> {
        let mut fresh: Vec<&str> = Vec::new();
        {
            let memo = self.memo.borrow();
            let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
            for a in args {
                if !memo.contains_key(*a) && seen.insert(a) {
                    fresh.push(a);
                }
            }
        }
        if fresh.is_empty() {
            return Ok(());
        }
        let host = host.ok_or(RunError::Unsupported(
            "a hand-written function, and no host to call it".into(),
        ))?;
        let values = host
            .apply_texts(self.id, &fresh)
            .map_err(RunError::Unsupported)?;
        let mut memo = self.memo.borrow_mut();
        for (k, v) in fresh.into_iter().zip(values) {
            memo.insert(k.to_string(), v);
        }
        Ok(())
    }

    /// What the function returned for the argument whose JSON text is `arg`, if it was asked.
    pub fn known_text(&self, arg: &str) -> Option<Value> {
        self.memo.borrow().get(arg).cloned().map(plain)
    }

    /// What the function returned for `arg`, asking the host if need be.
    pub fn call(&self, host: Option<&Host>, arg: &Value) -> Result<Value, RunError> {
        if let Some(v) = self.memo.borrow().get(&arg.to_string()) {
            return Ok(plain(v.clone()));
        }
        self.prefetch(host, std::slice::from_ref(arg))?;
        Ok(self
            .memo
            .borrow()
            .get(&arg.to_string())
            .cloned()
            .map_or(Value::Null, plain))
    }

    /// What the function returned for `arg`, if it was asked.
    pub fn known(&self, arg: &Value) -> Option<Value> {
        self.known_as_written(arg).map(plain)
    }

    /// What the function returned for `arg`, if it was asked, as the host wrote it: `undefined`,
    /// a number JSON cannot hold and a `null` the host did not tag each kept apart (finding 4992).
    pub fn known_as_written(&self, arg: &Value) -> Option<Value> {
        self.memo.borrow().get(&arg.to_string()).cloned()
    }
}

impl Host<'_, '_> {
    /// `evaluate` over the selected elements (named by their refs): the condition's findings.
    ///
    /// Called once per judgement, and only on the selection eess-md hands it: not while this
    /// reading of the rule waits for another answer (it is read again, and its selection may
    /// change), and not again when the rule is read again (its answer is kept).
    pub fn evaluate(&self, id: u64, elements: &[Value], ctx: &Ctx) -> Result<Vec<Found>, String> {
        if pending() {
            return Ok(Vec::new());
        }
        let request = json!({
            "call": "evaluate", "fn": id, "elements": elements, "context": context_json(ctx)
        })
        .to_string();
        let kept = FRAMES.with(|f| {
            f.borrow()
                .last()
                .and_then(|frame| frame.evaluated.get(&request).cloned())
        });
        let answer = match kept {
            Some(answer) => answer,
            None => {
                let answer = self.ask_text(&request)?;
                FRAMES.with(|f| {
                    if let Some(frame) = f.borrow_mut().last_mut() {
                        frame.evaluated.insert(request, answer.clone());
                    }
                });
                answer
            }
        };
        findings(&answer)
    }
}

/// The kernel's `ConditionContext` as a hand-written condition receives it.
pub fn context_json(ctx: &Ctx) -> Value {
    let mut m = serde_json::Map::new();
    m.insert("rule".into(), Value::String(ctx.rule.clone()));
    for (k, v) in [
        ("because", &ctx.because),
        ("ruleId", &ctx.rule_id),
        ("suggestion", &ctx.suggestion),
        ("docs", &ctx.docs),
    ] {
        if let Some(v) = v {
            m.insert(k.into(), Value::String(v.clone()));
        }
    }
    Value::Object(m)
}

/// The findings a host's condition returned, as this engine carries them, each with the keys of the
/// host's object (`keys`, in its order: JSON leaves out a key whose value is `undefined`; else the
/// keys the finding was sent with). A member the host holds (`{"$member"}`: an object, a function,
/// a symbol, a bigint, finding 5863) is the caller's own value: the finding keeps its four members
/// as written (`written`, as a cause's), and the host writes the held one where a reader does.
pub fn findings(answer: &Value) -> Result<Vec<Found>, String> {
    answer["violations"]
        .as_array()
        .ok_or("the host's evaluate answer has no violations")?
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let (v, written) = held_members(v);
            let violation: eess_kernel::Violation = serde_json::from_value(v.clone())
                .map_err(|e| format!("a finding the host returned is not one: {e}"))?;
            let mut f = Found::of(violation);
            f.written = written;
            f.fix = v.get("fix").filter(|x| !x.is_null()).cloned();
            f.given = match answer["keys"][i].as_array() {
                Some(keys) => Some(
                    keys.iter()
                        .filter_map(|k| k.as_str().map(str::to_string))
                        .collect(),
                ),
                None => v.as_object().map(|o| o.keys().cloned().collect()),
            };
            Ok(f)
        })
        .collect()
}

/// A condition's finding with the members the host holds (`{"$member"}`) as this engine's empty
/// text (`0` for `line`), and its `element`, `file`, `line` and `message` as written (a missing one
/// `null`, as a cause's), where it holds any (finding 5863).
fn held_members(v: &Value) -> (Value, Option<std::rc::Rc<serde_json::Map<String, Value>>>) {
    const MEMBERS: [&str; 4] = ["element", "file", "line", "message"];
    let holds = |k: &&str| v.get(*k).is_some_and(|m| m.get("$member").is_some());
    if !MEMBERS.iter().any(holds) {
        return (v.clone(), None);
    }
    let mut own = v.clone();
    let mut written = serde_json::Map::new();
    for key in MEMBERS {
        let given = v.get(key).cloned().unwrap_or(Value::Null);
        if given.get("$member").is_some()
            && let Some(o) = own.as_object_mut()
        {
            o.insert(
                key.to_string(),
                if key == "line" { json!(0) } else { json!("") },
            );
        }
        written.insert(key.to_string(), given);
    }
    (own, Some(std::rc::Rc::new(written)))
}

/// A hand-written predicate the host evaluates on a builder's elements (`rows()`, `taskItems()`):
/// its id in the plan, its description, and, once bound before the run, the host's answer for
/// every element the run can ask about, by the element's key.
pub struct HostTest<K> {
    pub id: u64,
    pub description: String,
    /// The globs the predicate declares, as a tree (`globNode`'s), for the selector diagnosis.
    pub globs: Option<crate::corpus_rule::GlobTree>,
    /// Its `originLabel`.
    pub origin: Option<String>,
    /// Whether it has `undecided` (the plan's `undecided`): a selection holding it is three-valued.
    pub undecided: bool,
    /// Whether its `undecided` is present, if not truthy (the plan's `undecided` is `false`), which
    /// a lift reads (`p.undecided === undefined`, finding 5714).
    pub defined: bool,
    /// The host's answers bound before the run, by how they were asked ([`Reading::asked`]) and
    /// key: a reader reads the answer asked as it asks (finding 5738).
    values: RefCell<HashMap<&'static str, HashMap<K, Answer>>>,
    /// Every element's view's text, by key, where the key is not the text ([`HostTest::offer`]).
    offered: RefCell<Option<HashMap<K, String>>>,
}

impl<K> std::fmt::Debug for HostTest<K> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} (host {})", self.description, self.id)
    }
}

impl<K: Eq + Hash> HostTest<K> {
    pub fn new(id: u64, description: String) -> Self {
        HostTest {
            id,
            description,
            globs: None,
            origin: None,
            undecided: false,
            defined: false,
            values: RefCell::new(HashMap::new()),
            offered: RefCell::new(None),
        }
    }

    /// The predicate a plan value names: its id, description, and the globs and origin label it
    /// declares (`globs`, `originLabel`: what eess-md's selector diagnosis reads of any predicate).
    pub fn of(v: &Value) -> Option<Self> {
        let (id, description) = reference(v)?;
        let mut h = HostTest::new(id, description);
        h.globs = v.get("globs").and_then(globs_of);
        h.origin = v
            .get("originLabel")
            .and_then(Value::as_str)
            .map(str::to_string);
        h.undecided = v.get("undecided") == Some(&Value::Bool(true));
        h.defined = v.get("undecided").is_some_and(Value::is_boolean);
        Some(h)
    }

    /// The predicate's answers in this judgement.
    fn answers(&self) -> std::rc::Rc<HostPred> {
        HostPred::registered(self.id, Asked::Views)
    }

    /// Asks the host, in one call, about each element not asked yet: `keys[i]` is the key of the
    /// element `views[i]` names.
    pub fn bind(&self, host: Option<&Host>, keys: Vec<K>, views: &[Value]) -> Result<(), RunError> {
        self.bind_texts(host, keys, views.iter().map(Value::to_string).collect())
    }

    /// [`HostTest::bind`] with each view's JSON text.
    pub fn bind_texts(
        &self,
        host: Option<&Host>,
        keys: Vec<K>,
        texts: Vec<String>,
    ) -> Result<(), RunError> {
        let answers = self.answers();
        let read = current_reading();
        answers.fill(host, read, &texts)?;
        // An element the predicate could not read leaves every combinator (`M::Throws`).
        self.values
            .borrow_mut()
            .entry(read.asked())
            .or_default()
            .extend(keys.into_iter().zip(&texts).map(|(k, t)| {
                let answer = answers.known_as_given(t);
                (k, answer.unwrap_or(Answer::M(M::Throws)))
            }));
        Ok(())
    }

    /// The host's answer for the element `key`, whose view's text `text` makes. An element not
    /// asked about yet is wanted, and leaves every combinator meanwhile: the rule is read again
    /// once the host has answered.
    pub fn judge_by(&self, key: &K, text: impl FnOnce() -> Option<String>) -> M {
        // Bound as this reader asks it (finding 5738); any other reading is asked when reached.
        let bound = self
            .values
            .borrow()
            .get(current_reading().asked())
            .and_then(|v| v.get(key).cloned());
        if let Some(answer) = bound {
            return read(answer);
        }
        match text() {
            Some(text) => self.answers().want(&text).unwrap_or(M::Pending),
            None => M::Throws,
        }
    }

    /// Every element's view's text, by its key, for a predicate the rule may hand any of them
    /// ([`HostTest::judge_offered`]).
    pub fn offer(&self, views: HashMap<K, String>) {
        self.offered.replace(Some(views));
    }

    /// [`HostTest::judge_by`] for an element whose view [`HostTest::offer`] holds.
    pub fn judge_offered(&self, key: &K) -> M {
        self.judge_by(key, || {
            self.offered
                .borrow()
                .as_ref()
                .and_then(|v| v.get(key).cloned())
        })
    }
}

impl HostTest<String> {
    /// [`HostTest::judge_by`] for an element whose key is its view's text.
    pub fn judge(&self, key: &String) -> M {
        self.judge_by(key, || Some(key.clone()))
    }
}

/// Whether the host function `v` names is a condition: what the host says it is (`"as"`: an object
/// with `test` is a predicate wherever it is given, as `satisfy()` dispatches), else what the
/// chain's phase reads it as.
pub fn is_condition(v: &Value, in_conditions: bool) -> bool {
    match v.get("as").and_then(Value::as_str) {
        Some("predicate") => false,
        Some("condition") => true,
        _ => in_conditions,
    }
}

/// Whether the predicate `preds[k]` can be handed `e`: eess's `membership` hands an element to the
/// predicates in order and stops at the first that leaves it out, so a later one never sees it. An
/// element an earlier predicate has not judged yet (an answer the host has not given) is not
/// reached yet.
pub fn reaches<E, L: Leaf<E>>(c: &MdCorpus, preds: &[Pred<L>], k: usize, e: &E) -> bool {
    let _reading = reading_of(preds.iter().any(Pred::can_be_undecided::<E>));
    reached(c, preds, k, e)
}

/// Whether no predicate before `preds[k]` leaves `e` out, read as the reading set now reads.
fn reached<E, L: Leaf<E>>(c: &MdCorpus, preds: &[Pred<L>], k: usize, e: &E) -> bool {
    preds[..k]
        .iter()
        .all(|p| !matches!(p.judge(c, e), M::No | M::Throws | M::Pending))
}

/// Binds each hand-written predicate of the rule's own list (the leaves `host_of` names) over the
/// elements of `elements` no earlier predicate leaves out (`reaches`), each named by its view
/// (`view`, whose text is also the key it is judged by), in one call each. Any other element it
/// is handed, and every element a predicate inside `and`/`or`/`not` or a lift is handed, is asked
/// about when the rule reaches it ([`HostTest::judge_by`]), so each is handed exactly what
/// eess-md hands it.
pub fn bind_views<E, L: Leaf<E>>(
    c: &MdCorpus,
    preds: &[Pred<L>],
    elements: &[E],
    host: Option<&Host>,
    host_of: impl Fn(&L) -> Option<&HostTest<String>>,
    view: impl Fn(&E) -> Value,
) -> Result<(), RunError> {
    bind_view_texts(c, preds, elements, host, host_of, |e| view(e).to_string())
}

/// [`bind_views`] with each element's view given as its text (`text`), for elements that hold it.
pub fn bind_view_texts<E, L: Leaf<E>>(
    c: &MdCorpus,
    preds: &[Pred<L>],
    elements: &[E],
    host: Option<&Host>,
    host_of: impl Fn(&L) -> Option<&HostTest<String>>,
    text: impl Fn(&E) -> String,
) -> Result<(), RunError> {
    // Asked as the selection reads its own predicates (`partition`, finding 5713).
    let _reading = reading_of(preds.iter().any(Pred::can_be_undecided::<E>));
    for (k, p) in preds.iter().enumerate() {
        let Some(h) = p.leaf().and_then(&host_of) else {
            continue;
        };
        // Each view as its text only: the text is the key and what the host is sent.
        let texts: Vec<String> = elements
            .iter()
            .filter(|e| reaches(c, preds, k, *e))
            .map(&text)
            .collect();
        h.bind_texts(host, texts.clone(), texts)?;
    }
    Ok(())
}

/// A plan value that names a host function: its id and description.
pub fn reference(v: &Value) -> Option<(u64, String)> {
    let id = v.get("host")?.as_u64()?;
    let description = v
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    Some((id, description))
}

/// A declared glob tree as a predicate carries it (`{ op, children }`, each child a tree, a glob
/// leaf `{ glob, … }`, or an opaque one).
pub fn globs_of(v: &Value) -> Option<crate::corpus_rule::GlobTree> {
    use crate::corpus_rule::{GlobChild, GlobTree};
    let o = v.as_object()?;
    let all = match o.get("op")?.as_str()? {
        "all" => true,
        "any" => false,
        _ => return None,
    };
    let children = o
        .get("children")?
        .as_array()?
        .iter()
        .map(|c| {
            if c.get("op").is_some() {
                globs_of(c).map_or(GlobChild::Opaque, GlobChild::Node)
            } else {
                match c.get("glob").and_then(Value::as_str) {
                    Some(g) => GlobChild::Site {
                        glob: g.to_string(),
                        positive: c.get("negated").and_then(Value::as_bool) != Some(true),
                    },
                    None => GlobChild::Opaque,
                }
            }
        })
        .collect();
    Some(GlobTree { all, children })
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_answers_of_another_kind;
#[cfg(test)]
mod tests_kept;
#[cfg(test)]
mod tests_looked;
#[cfg(test)]
mod tests_reads;
#[cfg(test)]
mod tests_row_function;
#[cfg(test)]
mod tests_stock_bugs;
mod writes;
pub use writes::{Wrote, door_texts, take_wanted_writes, write_member, write_wanted};
