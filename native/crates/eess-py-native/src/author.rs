//! What the author of a rule wrote by hand (`satisfy()`; ADR-025 clause 6; plan 0686, task 58): a predicate or a condition that stays on
//! the host, and what it said of each function of the project it was asked about.
//!
//! The call is the family's `test`, with the elements as records ([`crate::elements`]), for a host that is not eess-ts holds none of them:
//!
//!   {"call": "test", "fn": id, "elements": [<Function>, …]}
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

use crate::elements::{ELEMENTS, Function};
use crate::facts::Def;
use crate::plan::Kind;
use crate::project::PyFile;

/// The step that takes such a function. It is in no table that the descriptions are held to until the Python builder writes it (task 117).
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
    /// What `satisfy()` was given on `subject`, and whether it selects or asserts; or why it is refused.
    pub(crate) fn read(
        subject: &str,
        args: &[Value],
        words: &Words,
    ) -> Result<(Kind, Written), String> {
        let step = words.step(SATISFY);
        let has_a_record: Vec<&str> = ELEMENTS.iter().filter_map(|def| def.subject).collect();
        if !has_a_record.contains(&subject) {
            let readers: Vec<String> = has_a_record
                .iter()
                .map(|subject| format!("{}()", words.step(subject)))
                .collect();
            return Err(format!(
                "{step}() reads on {}, not on {}()",
                readers.join(", "),
                words.step(subject)
            ));
        }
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
        let kind = match (given.get("as").and_then(Value::as_str), &each) {
            (Some("predicate"), None) => Kind::Filter,
            (Some("condition"), Some(_)) => Kind::Condition,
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
        };
        let description = description.to_owned();
        Ok((
            kind,
            Written {
                id,
                description,
                each,
            },
        ))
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

/// A function of the project that an author's is asked about, and the file it is in.
#[derive(Clone, Copy)]
pub(crate) struct About<'p> {
    pub def: &'p Def,
    pub file: &'p PyFile,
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
    /// By the function's number, and then by which function of the project it was asked about: its facts are one place in memory for as long
    /// as the project is borrowed.
    said: BTreeMap<u64, HashMap<*const Def, Said>>,
}

impl Answers {
    /// What `written` said of `def`; nothing where it was not asked.
    pub(crate) fn of(&self, written: &Written, def: &Def) -> Option<&Said> {
        self.said.get(&written.id)?.get(&std::ptr::from_ref(def))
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
            .filter(|about| !said.contains_key(&std::ptr::from_ref(about.def)))
            .collect();
        for asked in new.chunks(AT_ONCE) {
            let files: Vec<String> = asked.iter().map(|about| about.file.named()).collect();
            let elements: Vec<Option<Function<'_>>> = asked
                .iter()
                .zip(&files)
                .map(|(about, file)| Function::of(about.def, file, &about.file.path))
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
                        "{value} for `{}`, which is not true, false or why it cannot judge",
                        about.def.qualname
                    ))
                })?;
                said.insert(std::ptr::from_ref(about.def), read);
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
