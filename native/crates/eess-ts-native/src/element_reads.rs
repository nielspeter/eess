//! The type reads of eess-ts's `classes()` and `types()` conditions and predicates, answered by
//! TypeScript's own checker in the host (decision 4344, finding 4682), as [`crate::type_reads`]
//! answers `functions()`'. eess-ts reads these through ts-morph's checker: `getType()
//! .getProperties()` (`conditions/members.ts`: `havePropertyNamed`, `notHavePropertyNamed`,
//! `havePropertyMatching`, `notHavePropertyMatching`, `haveOnlyReadonlyProperties`,
//! `maxProperties`), `getProperty(name)` and its type at the element (`havePropertyType`, the
//! predicates `haveProperty` and `havePropertyOfType`), each parameter's `getType()` of a class's
//! constructors, methods and set accessors (`acceptParameterOfType`, `notAcceptParameterOfType`),
//! and the heritage the predicate `extendType` resolves. The host's checker answers the facts; the
//! engine judges, with no model of types of its own, and declines by name where no checker answers.
//!
//! The call (`eess-plan/1`, `eess-ts-host-call`), one per read of a rule:
//!
//!   {"call": "typeReads", "read": {"of", "property"?, "depth"}, "elements": [class or type…]}
//!       → {"results": [answer…]}, one per element:
//!         "typeProperties":  each of `getType().getProperties()`: `{"name", "readonly"}`, where
//!                            `readonly` is eess-ts's `isPropertyReadonly` (a declaration written
//!                            `readonly`, or the symbol's `CheckFlags.Readonly`)
//!         "propertyType":    `getType().getProperty(property)`'s type at the element
//!                            (`getTypeAtLocation`), as [`Facts`]; `null` where it has none
//!         "classParameters": each parameter of `getConstructors()`, `getMethods()` and
//!                            `getSetAccessors()`, in that order: `{"member", "name", "type"}`
//!                            (`member` is `constructor` or the member's `getName()`)
//!         "heritage":        an interface's `{"clauses": [clause…]}`, every `extends` clause its
//!                            chain reaches (`interfaceChainReaches`); an alias's `{"text":
//!                            getType().getText(), "intersection": [member…]}`, each type
//!                            reference of its type node's intersection (parentheses looked
//!                            through): `{"name": getTypeName().getText(), "symbol", "clauses"}`.
//!                            A clause is `{"text": getText(), "resolved": getType().getSymbol()
//!                            ?.getName()}`
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::jsre::JsRegex;
use crate::type_reads::{Facts, TypeMatch};

/// What a read asks of each class or type.
#[derive(Debug, Clone, PartialEq)]
pub enum Of {
    /// `getType().getProperties()`.
    Properties,
    /// `getType().getProperty(name)`, and its type at the element.
    Property(String),
    /// Each parameter's type of a class's constructors, methods and set accessors.
    Parameters,
    /// What `extendType` resolves.
    Heritage,
}

/// A property of an element's type, as eess-ts reads it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prop {
    pub name: String,
    pub readonly: bool,
}

/// A parameter of a class's member.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Param {
    pub member: String,
    pub name: String,
    #[serde(rename = "type")]
    pub of: Facts,
}

/// A heritage clause: its text, and the name of the symbol its type resolves to.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clause {
    pub text: String,
    pub resolved: Option<String>,
}

/// A type reference of an alias's intersection.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub name: String,
    pub symbol: Option<String>,
    pub clauses: Vec<Clause>,
}

/// What `extendType` reads of an interface or an alias.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Heritage {
    Interface {
        clauses: Vec<Clause>,
    },
    Alias {
        text: String,
        intersection: Vec<Part>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    Properties(Vec<Prop>),
    Property(Option<Facts>),
    Parameters(Vec<Param>),
    Heritage(Heritage),
}

/// What the host answered for a read: by file and the element's number in it.
pub type Answers = HashMap<(String, usize), Answer>;

/// One read of a rule: what it asks, numbered for the host, the method that asks it (for the
/// decline where no checker answers), and what the host answered, set once ([`ElementRead::set`]).
pub struct ElementRead {
    /// Its number for the host, given when the rule is read ([`ElementRead::number`]).
    id: AtomicU64,
    of: Of,
    depth: u32,
    method: String,
    predicate: bool,
    answers: OnceLock<Answers>,
}

/// Why an element is not judged: its read was not answered for it.
pub const NOT_ASKED: &str = "its types were not asked of TypeScript's checker, so it is not judged";

impl ElementRead {
    /// A condition's read.
    pub fn condition(method: &str, of: Of, depth: u32) -> ElementRead {
        ElementRead::new(method, of, depth, false)
    }
    /// A predicate's read.
    pub fn predicate(method: &str, of: Of, depth: u32) -> ElementRead {
        ElementRead::new(method, of, depth, true)
    }
    fn new(method: &str, of: Of, depth: u32, predicate: bool) -> ElementRead {
        ElementRead {
            id: AtomicU64::new(0),
            of,
            depth,
            method: method.to_string(),
            predicate,
            answers: OnceLock::new(),
        }
    }
    /// Its number for the host.
    pub fn id(&self) -> u64 {
        self.id.load(Ordering::Relaxed)
    }
    /// Numbered for the host, once, when the rule is read.
    pub(crate) fn number(&self, id: u64) {
        self.id.store(id, Ordering::Relaxed);
    }
    pub fn answered(&self) -> bool {
        self.answers.get().is_some()
    }
    pub fn is_predicate(&self) -> bool {
        self.predicate
    }
    /// Whether a predicate's or a condition's, as a decline names it.
    pub fn kind(&self) -> &'static str {
        if self.predicate {
            "predicate"
        } else {
            "condition"
        }
    }
    /// The method that reads it (`haveProperty`).
    pub fn method(&self) -> &str {
        &self.method
    }
    /// The rule's decline where no host's checker answers this read.
    pub fn decline(&self) -> String {
        format!("{} `{}` needs the type checker", self.kind(), self.method)
    }
    /// What the host answered, set once.
    pub(crate) fn set(&self, answers: Answers) -> Result<(), String> {
        self.answers
            .set(answers)
            .map_err(|_| "a type read answered twice".to_string())
    }
    /// The read as the host's call names it.
    fn read(&self) -> Value {
        match &self.of {
            Of::Properties => json!({ "of": "typeProperties", "depth": 0 }),
            Of::Property(name) => {
                json!({ "of": "propertyType", "property": name, "depth": self.depth })
            }
            Of::Parameters => json!({ "of": "classParameters", "depth": self.depth }),
            Of::Heritage => json!({ "of": "heritage", "depth": 0 }),
        }
    }
    /// The marker that names the elements this read is for.
    pub fn marker(&self, elements: &[Value]) -> Value {
        json!({ "reads": self.id(), "read": self.read(), "elements": elements })
    }
    /// What the host answered for an element; `None` where it was not asked.
    pub fn answer(&self, file: &str, index: usize) -> Option<&Answer> {
        self.answers.get()?.get(&(file.to_string(), index))
    }
    /// `getType().getProperties()` of an element, where answered.
    pub fn properties(&self, file: &str, index: usize) -> Option<&[Prop]> {
        match self.answer(file, index)? {
            Answer::Properties(list) => Some(list),
            _ => None,
        }
    }
    /// `getProperty(name)`'s type at an element: `Some(None)` where it has no such property.
    pub fn property(&self, file: &str, index: usize) -> Option<Option<&Facts>> {
        match self.answer(file, index)? {
            Answer::Property(facts) => Some(facts.as_ref()),
            _ => None,
        }
    }
    /// A class's parameters, where answered.
    pub fn parameters(&self, file: &str, index: usize) -> Option<&[Param]> {
        match self.answer(file, index)? {
            Answer::Parameters(list) => Some(list),
            _ => None,
        }
    }

    /// A predicate's answer for an element: unanswered, it holds for every element (only the
    /// judgement that names the candidates sees it so); answered, an element it was not asked of
    /// is not kept.
    pub fn holds(&self, file: &str, index: usize, test: impl FnOnce(&Answer) -> bool) -> bool {
        if !self.answered() {
            return true;
        }
        self.answer(file, index).is_some_and(test)
    }
}

/// `extendType(name)`'s test over what the checker answered (`predicates/type.ts`): an
/// interface's chain holds a clause whose text `clause` matches or that resolves to `wanted`; an
/// alias's printed type names it (`word`), or a member of its intersection is written as `wanted`,
/// resolves to it, or reaches such a clause.
pub fn extends(heritage: &Heritage, wanted: &str, clause: &JsRegex, word: &JsRegex) -> bool {
    let names = |c: &Clause| clause.is_match(&c.text) || c.resolved.as_deref() == Some(wanted);
    match heritage {
        Heritage::Interface { clauses } => clauses.iter().any(names),
        Heritage::Alias { text, intersection } => {
            word.is_match(text)
                || intersection.iter().any(|part| {
                    part.name == wanted
                        || part.symbol.as_deref() == Some(wanted)
                        || part.clauses.iter().any(names)
                })
        }
    }
}

/// A reads marker (`{"reads": id, "read", "elements"}`), asked of the host's TypeScript checker:
/// by file and element number, what it answered for each; `Err` is the rule's decline.
pub fn asked(
    marker: &str,
    ask: &mut crate::host_view::Asking<'_, '_>,
) -> Result<(u64, Answers), String> {
    // By span: the host's checker reads each in its own program, and no view is built or sent.
    let marker = with_parameters(marker, ask.source)?;
    let (id, of, asked) = crate::type_reads::marker_asked(&marker, "reads", true, ask)?;
    let mut kept: Answers = HashMap::new();
    for (e, result) in &asked {
        let read = if of == "classParameters" {
            parameters_typed(
                e["params"].as_array().map_or(&[][..], Vec::as_slice),
                result,
            )
        } else {
            answer_of(&of, result)
        }
        .map_err(|e| format!("a type read the host answered that is not one: {e}"))?;
        let index = e["class"]
            .as_u64()
            .or_else(|| e["type"].as_u64())
            .and_then(|k| usize::try_from(k).ok())
            .ok_or("a reads marker element that is neither a class nor a type")?;
        kept.insert(
            (e["file"].as_str().unwrap_or_default().to_string(), index),
            read,
        );
    }
    Ok((id, kept))
}

/// A `classParameters` marker with each class's parameters (`"params"`: `[member, name, start,
/// end]`, [`crate::class_params`]), which the engine chooses and names and the host's checker only
/// types by their spans (finding 5956's E16); another marker as it is.
fn with_parameters(
    marker: &str,
    source: &dyn Fn(&str) -> Option<String>,
) -> Result<String, String> {
    let mut call: Value = serde_json::from_str(marker).map_err(|e| e.to_string())?;
    if call["read"]["of"] != "classParameters" {
        return Ok(marker.to_string());
    }
    let mut texts: HashMap<String, String> = HashMap::new();
    for e in call["elements"].as_array_mut().into_iter().flatten() {
        let path = e["file"].as_str().unwrap_or_default().to_string();
        let end = e["span"][1]
            .as_u64()
            .and_then(|b| u32::try_from(b).ok())
            .ok_or_else(|| format!("{path}: a class element with no span"))?;
        if !texts.contains_key(&path) {
            let text =
                source(&path).ok_or_else(|| format!("{path}: a file the project does not hold"))?;
            texts.insert(path.clone(), text);
        }
        let text = texts.get(&path).map_or("", String::as_str);
        e["params"] = crate::class_params::sent(&path, text, end)?;
    }
    Ok(call.to_string())
}

/// A class's parameters as the engine named them (`"params"`), each with the type the host's
/// checker answered for it, in order.
pub(crate) fn parameters_typed(named: &[Value], result: &Value) -> Result<Answer, String> {
    let types = result
        .as_array()
        .ok_or("parameter types that are not a list")?;
    if types.len() != named.len() {
        return Err(format!(
            "{} parameter types for {} parameters",
            types.len(),
            named.len()
        ));
    }
    named
        .iter()
        .zip(types)
        .map(|(p, t)| {
            Ok(Param {
                member: p[0].as_str().unwrap_or_default().to_string(),
                name: p[1].as_str().unwrap_or_default().to_string(),
                of: Facts::deserialize(t).map_err(|e| e.to_string())?,
            })
        })
        .collect::<Result<Vec<_>, String>>()
        .map(Answer::Parameters)
}

/// One element's answer, read as the read asked it.
pub(crate) fn answer_of(of: &str, result: &Value) -> Result<Answer, String> {
    fn read<T: serde::de::DeserializeOwned>(v: &Value) -> Result<T, String> {
        T::deserialize(v).map_err(|e| e.to_string())
    }
    match of {
        "typeProperties" => read(result).map(Answer::Properties),
        "propertyType" => read(result).map(Answer::Property),
        "classParameters" => read(result).map(Answer::Parameters),
        "heritage" => read(result).map(Answer::Heritage),
        other => Err(format!("an answer to a read `{other}`")),
    }
}

/// The marker element of a class or a type: its number in the file and its span, by which the
/// host finds it.
pub fn element(file: &crate::project::File, head: &str, index: usize) -> Option<Value> {
    match head {
        "classes" => {
            let (start, end) = file.facts.classes.get(index)?.span;
            Some(json!({ "file": file.path, "class": index, "span": [start, end] }))
        }
        "types" => {
            let (start, end) = file.facts.rest.types.get(index)?.span;
            Some(json!({ "file": file.path, "type": index, "span": [start, end] }))
        }
        _ => None,
    }
}

/// A condition or predicate's read of `of`, as deep as `matcher` reads array element types.
pub fn read_for(method: &str, of: Of, matcher: Option<&TypeMatch>, predicate: bool) -> ElementRead {
    let depth = matcher.map_or(0, TypeMatch::depth);
    ElementRead::new(method, of, depth, predicate)
}

#[cfg(test)]
mod tests;
