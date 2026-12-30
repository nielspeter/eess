//! What the author of a rule wrote by hand (`satisfy()`; ADR-025 clause 6; plan 0686, task 58): a predicate or a condition that stays on
//! the host, and what it said of each function, or each call, of the project it was asked about.
//!
//! The call is the family's `test`, with the elements as records ([`crate::elements`]), for a host that is not eess-ts holds none of them:
//!
//!   {"call": "test", "fn": id, "elements": [<the record of the rule's subject>, …]}
//!       → {"values": [true | false | [<cause>, …], …]}   one value for each element, a cause where the function cannot judge it
//!       → {"threw": "<message>"}                         the function raised: the rule throws it
//!
//! A value that is missing, one too many, or none of the three refuses the rule: read as a "no", it would leave an element out unseen
//! (`eess_kernel::recorded_rule::admitted` reads it so, and is not used here).
use std::collections::{BTreeMap, HashMap};

use eess_kernel::recorded_rule::{Host, Stopped, ask_if};
use eess_kernel::undecided::Undecided;
use eess_kernel::words::Words;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::elements::{self, Function, Record};
use crate::facts::{Call, Def};
use crate::plan::Kind;
use crate::project::PyFile;

/// The step that takes such a function: a filter or a condition, by what it is given.
pub(crate) const SATISFY: &str = "satisfy";

/// How many elements one call asks of, so that neither side holds a project's records at once.
const AT_ONCE: usize = 2048;

/// A function the author wrote, as the plan names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    /// Its number on the host, in this request.
    pub id: u64,
    /// What a report calls it.
    pub description: String,
    /// What a finding says of an element that a condition's function answered `false` for; a predicate has none.
    pub each: Option<String>,
}

impl Written {
    /// Whether it selects or asserts.
    pub(crate) fn kind(&self) -> Kind {
        match self.each {
            None => Kind::Filter,
            Some(_) => Kind::Condition,
        }
    }

    /// What `satisfy()` was given, or why it is refused.
    pub(crate) fn read(args: &[Value], words: &Words) -> Result<Written, String> {
        let step = words.step(SATISFY);
        let [Value::Object(given)] = args else {
            return Err(format!(
                "{step}() takes one predicate or condition of your own; it was given {}",
                Value::from(args.to_vec())
            ));
        };
        let known = ["host", "as", "description", "each", "source"];
        if let Some(other) = given.keys().find(|key| !known.contains(&key.as_str())) {
            return Err(format!(
                "{step}() was given a function with `{other}`, which eess-py does not read"
            ));
        }
        let text = |key: &str| {
            let text = given.get(key).and_then(Value::as_str);
            text.filter(|text| !text.trim().is_empty())
        };
        let id = given.get("host").and_then(Value::as_u64).ok_or_else(|| {
            format!("{step}() takes a function by its number on the host (`host`)")
        })?;
        let description = text("description").ok_or_else(|| {
            format!("{step}() takes a function that says in words what it asks (`description`)")
        })?;
        let each = text("each").map(str::to_owned);
        match (given.get("as").and_then(Value::as_str), &each) {
            (Some("predicate"), None) | (Some("condition"), Some(_)) => {}
            (Some("condition"), None) => {
                return Err(format!(
                    "{step}() was given a condition over all that the rule selects (\"{description}\"), which eess-py does not judge yet: write one that judges one element at a time, with what a finding says of it (`each`)"
                ));
            }
            _ => {
                return Err(format!(
                    "{step}() takes a predicate, or a condition with what a finding says of an element (`as`, `each`)"
                ));
            }
        }
        Ok(Written {
            id,
            description: description.to_owned(),
            each,
        })
    }
}

/// What a function said of one element.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Said {
    Yes,
    No,
    /// It cannot judge it: each cause its author's own sentence, whole.
    Unknown(Vec<Undecided>),
}

/// An element of the project that an author's function is asked about: which of the rule's subject's it is, the same in each run that
/// judges its file, and the file it is in.
#[derive(Clone, Copy)]
pub(crate) struct About<'p> {
    pub nth: usize,
    pub file: &'p PyFile,
    pub what: Asked<'p>,
}

/// What it is: an element of a subject that has a record ([`crate::elements`]).
#[derive(Clone, Copy)]
pub(crate) enum Asked<'p> {
    Function(&'p Def),
    Call(&'p Call),
}

impl<'p> About<'p> {
    /// Its record, whose file a finding names `file` and has the text `source`. `None`, which no host reads as a record, where the
    /// facts are not of that text.
    fn record<'f>(&self, file: &'f str, source: &'f str) -> Option<Record<'f>>
    where
        'p: 'f,
    {
        let path = self.file.path.as_str();
        match self.what {
            Asked::Function(def) => Function::of(def, file, path).map(Record::Function),
            Asked::Call(call) => elements::Call::of(call, (file, path), source).map(Record::Call),
        }
    }

    /// What a refusal calls it.
    fn named(&self) -> String {
        match self.what {
            Asked::Function(def) => format!("`{}`", def.qualname),
            Asked::Call(call) => format!("the call at {}:{}", self.file.path, call.line),
        }
    }
}

/// A cause as a host writes it: the family's four members, and no other.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cause {
    file: String,
    line: u32,
    element: String,
    message: String,
}

/// What each function of the rule's author said, while the rule is judged: each is asked once of an element, however many runs of a
/// workspace judge it and wherever the function stands in the rule.
#[derive(Default)]
pub(crate) struct Answers {
    /// By the function's number, and then by which of the rule's subject's elements it was asked about ([`About::nth`]).
    said: BTreeMap<u64, HashMap<usize, Said>>,
}

impl Answers {
    /// What `written` said of the subject's element `nth`; nothing where it was not asked.
    pub(crate) fn of(&self, written: &Written, nth: usize) -> Option<&Said> {
        self.said.get(&written.id)?.get(&nth)
    }

    /// Asks `written` of each of `about` that it was not asked of before.
    pub(crate) fn ask(
        &mut self,
        host: &mut Option<&mut Host<'_>>,
        written: &Written,
        about: &[About<'_>],
        words: &Words,
    ) -> Result<(), Stopped> {
        let said = self.said.entry(written.id).or_default();
        let new: Vec<&About<'_>> = about
            .iter()
            .filter(|about| !said.contains_key(&about.nth))
            .collect();
        for asked in new.chunks(AT_ONCE) {
            // They stand in the order of the project's files, so what is of one file is read of it once.
            let files: Vec<(&[&About<'_>], String, &str)> = asked
                .chunk_by(|one, next| std::ptr::eq(one.file, next.file))
                .filter_map(|of_one| {
                    let file = of_one.first()?.file;
                    Some((of_one, file.named(), file.source().unwrap_or_default()))
                })
                .collect();
            let elements: Vec<Option<Record<'_>>> = files
                .iter()
                .flat_map(|(of_one, file, source)| {
                    of_one.iter().map(|about| about.record(file, source))
                })
                .collect();
            let call = json!({ "call": "test", "fn": written.id, "elements": elements });
            let answer = ask_if(host, call)?;
            let refused = |why: String| {
                Stopped::Refused(format!(
                    "{}(): what \"{}\" answered cannot be read: {why}",
                    words.step(SATISFY),
                    written.description
                ))
            };
            let values = answer.get("values").and_then(Value::as_array);
            let values = values.ok_or_else(|| refused("it holds no `values`".to_owned()))?;
            if values.len() != asked.len() {
                return Err(refused(format!(
                    "{} values for the {} elements it was asked about",
                    values.len(),
                    asked.len()
                )));
            }
            for (about, value) in asked.iter().zip(values) {
                let read = read(value).ok_or_else(|| {
                    refused(format!(
                        "{value} for {}, which is not true, false or why it cannot judge",
                        about.named()
                    ))
                })?;
                said.insert(about.nth, read);
            }
        }
        Ok(())
    }
}

/// A value of a host's answer: `None` for one that is none of the three.
fn read(value: &Value) -> Option<Said> {
    match value {
        Value::Bool(true) => Some(Said::Yes),
        Value::Bool(false) => Some(Said::No),
        Value::Array(causes) if !causes.is_empty() => {
            let causes = causes.iter().map(|cause| {
                let cause = Cause::deserialize(cause).ok()?;
                (!cause.message.trim().is_empty()).then_some(Undecided {
                    file: cause.file,
                    line: cause.line,
                    element: cause.element,
                    message: cause.message,
                    advice: None,
                })
            });
            causes.collect::<Option<Vec<_>>>().map(Said::Unknown)
        }
        _ => None,
    }
}
