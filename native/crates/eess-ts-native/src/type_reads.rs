//! The type reads of eess-ts's `functions()` conditions and predicates, answered by TypeScript's own
//! checker in the host (decision 4344, extended): `haveReturnTypeMatching`, `acceptParameterOfType`,
//! `notAcceptParameterOfType`, `followPattern`, `haveReturnType`, `haveParameterOfType` and
//! `resolvers()`' `resolveFieldReturning`. The engine names the functions a read is for; the host's
//! checker answers the facts of each type eess-ts reads there (its text, and what its type matchers
//! ask of its non-nullable type); the engine judges with them, as eess-ts's JavaScript does with
//! ts-morph's `Type`. No model of types of our own, and no verdict asked of the host.
//!
//! The call (`eess-plan/1`, `eess-ts-host-call`), one per read of a rule:
//!
//!   {"call": "typeReads", "read": {"of", "properties"?, "depth"}, "elements": [function…]}
//!       → {"results": [answer…]}, one per function:
//!         "return":      the function's `getReturnType()`, as [`Facts`]
//!         "parameters":  each of `getParameters()`: `{"name": getName(), "type": Facts}`
//!         "returnShape": `followPattern`'s read of the return type (a `Promise<T>` read as `T`):
//!                        per property named, `{"missing": true}` (no such property),
//!                        `{"undeclared": true}` (no declaration to read its type at), or
//!                        `{"type": Facts}` (`getTypeAtLocation` at that declaration)
//!
//! `depth` is how many array element types the matchers read under one another (`arrayOf`).
use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::eval::{Pred, args, name, steps};
use crate::functions::FunctionFact;
use crate::jsre::JsRegex;

/// What the host's checker answered of one type: `getText()`, and its `getNonNullableType()`'s
/// facts, which every type matcher reads.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Facts {
    pub text: String,
    pub non_nullable: NonNullable,
}

/// A non-nullable type's facts: its text, ts-morph's `isString()`, `isNumber()`, `isBoolean()`,
/// `isArray()`; for a union, how many members it has and how many are string or number literals;
/// a string literal's value; an array's element type, where a matcher reads it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NonNullable {
    pub text: String,
    pub string: bool,
    pub number: bool,
    pub boolean: bool,
    pub array: bool,
    pub union: Option<Union>,
    pub string_literal: Option<String>,
    pub element: Option<Box<Facts>>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Union {
    pub members: u32,
    pub literals: u32,
}

/// eess-ts's type matchers (`helpers/type-matchers.ts`), each over a type's facts.
pub enum TypeMatch {
    /// `matching(regex)`: `regex.test(getNonNullableType().getText())`.
    Matching(JsRegex),
    /// `exactly(text)`.
    Exactly(String),
    IsString,
    IsNumber,
    IsBoolean,
    /// `isUnionOfLiterals()`: a union of two or more members, each a string or number literal.
    UnionOfLiterals,
    /// `isStringLiteral(value?)`.
    StringLiteral(Option<String>),
    /// `arrayOf(m)`: an array whose element type `m` holds for.
    ArrayOf(Box<TypeMatch>),
    Not(Box<TypeMatch>),
    And(Vec<TypeMatch>),
    Or(Vec<TypeMatch>),
}

impl TypeMatch {
    /// A matcher as the plan records it; one written as a function is declined by name.
    pub fn of(value: &Value) -> Result<TypeMatch, String> {
        if value.get("opaque").is_some() {
            return Err("a type matcher written as a function".to_string());
        }
        let chain = steps(value).ok_or("a type matcher was expected")?;
        let step = chain.first().ok_or("a type matcher was expected")?;
        let a = args(step);
        let inner = || TypeMatch::of(a.first().ok_or("the matcher takes a matcher")?);
        let all = || a.iter().map(TypeMatch::of).collect::<Result<Vec<_>, _>>();
        match name(step) {
            "matching" => {
                let pattern = a.first().ok_or("matching() takes a regular expression")?;
                Ok(TypeMatch::Matching(stateless_regex(pattern, "matching()")?))
            }
            "exactly" => a
                .first()
                .and_then(Value::as_str)
                .map(|t| TypeMatch::Exactly(t.to_string()))
                .ok_or_else(|| {
                    "a string was expected: exactly() takes the type's text".to_string()
                }),
            "isString" => Ok(TypeMatch::IsString),
            "isNumber" => Ok(TypeMatch::IsNumber),
            "isBoolean" => Ok(TypeMatch::IsBoolean),
            "isUnionOfLiterals" => Ok(TypeMatch::UnionOfLiterals),
            "isStringLiteral" => match a.first() {
                None | Some(Value::Null) => Ok(TypeMatch::StringLiteral(None)),
                Some(Value::String(v)) => Ok(TypeMatch::StringLiteral(Some(v.clone()))),
                Some(_) => Err("isStringLiteral() takes the literal's text".to_string()),
            },
            "arrayOf" => Ok(TypeMatch::ArrayOf(Box::new(inner()?))),
            "not" => Ok(TypeMatch::Not(Box::new(inner()?))),
            "and" => all().map(TypeMatch::And),
            "or" => all().map(TypeMatch::Or),
            other => Err(format!("type matcher `{other}` is not ported")),
        }
    }

    /// Whether the matcher holds for a type with these facts.
    pub fn holds(&self, facts: &Facts) -> bool {
        let t = &facts.non_nullable;
        match self {
            TypeMatch::Matching(regex) => regex.is_match(&t.text),
            TypeMatch::Exactly(want) => *want == t.text,
            TypeMatch::IsString => t.string,
            TypeMatch::IsNumber => t.number,
            TypeMatch::IsBoolean => t.boolean,
            TypeMatch::UnionOfLiterals => t
                .union
                .as_ref()
                .is_some_and(|u| u.members >= 2 && u.literals == u.members),
            TypeMatch::StringLiteral(want) => t
                .string_literal
                .as_ref()
                .is_some_and(|v| want.as_ref().is_none_or(|w| w == v)),
            // The facts hold an array's element type as deep as the matchers read it ([`depth`]).
            TypeMatch::ArrayOf(inner) => {
                t.array && t.element.as_ref().is_some_and(|e| inner.holds(e))
            }
            TypeMatch::Not(inner) => !inner.holds(facts),
            TypeMatch::And(list) => list.iter().all(|m| m.holds(facts)),
            TypeMatch::Or(list) => list.iter().any(|m| m.holds(facts)),
        }
    }

    /// How many element types under one another the matcher reads.
    pub fn depth(&self) -> u32 {
        match self {
            TypeMatch::ArrayOf(inner) => 1 + inner.depth(),
            TypeMatch::Not(inner) => inner.depth(),
            TypeMatch::And(list) | TypeMatch::Or(list) => {
                list.iter().map(TypeMatch::depth).max().unwrap_or(0)
            }
            _ => 0,
        }
    }
}

/// A regular expression `test()` reads anew for each function: a global or sticky one keeps its
/// `lastIndex` from one to the next, which is declined by name.
pub fn stateless_regex(pattern: &Value, what: &str) -> Result<JsRegex, String> {
    let flags = pattern.get("flags").and_then(Value::as_str).unwrap_or("");
    if flags.contains('g') || flags.contains('y') {
        return Err(format!(
            "{what} with the flag `{flags}`: a global or sticky regular expression keeps its place between functions"
        ));
    }
    let source = pattern
        .get("regex")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{what} takes a regular expression"))?;
    JsRegex::new(source, flags)
}

/// Which types of a function a read asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum Of {
    Return,
    Parameters,
    /// `followPattern`: these properties of the return type, a `Promise<T>` read as `T`.
    ReturnShape(Vec<String>),
}

/// One read of a rule: what it asks, numbered for the host, and what the host answered, set once
/// before the rule is judged ([`set`]); what the engine answers itself, set where it names the
/// functions ([`TypeRead::answer_outside_program`]).
pub struct TypeRead {
    pub(crate) id: u64,
    of: Of,
    depth: u32,
    answers: OnceLock<Answers>,
    outside: OnceLock<Answers>,
}

impl TypeRead {
    pub fn new(of: Of, depth: u32) -> TypeRead {
        TypeRead {
            id: 0,
            of,
            depth,
            answers: OnceLock::new(),
            outside: OnceLock::new(),
        }
    }
    /// Whether the engine answers this read of a function outside TypeScript's program itself
    /// (finding 5716): its parameters' types, which the checker answers there without throwing.
    pub(crate) fn answered_outside_program(&self) -> bool {
        self.of == Of::Parameters
    }
    /// What TypeScript's checker answers for the parameters of `functions`, each in a file its
    /// program leaves out, kept the first time this read names them (finding 5716): the node has
    /// no symbol, so `getTypeAtLocation` gives the checker's error type, `any`, of every
    /// parameter, whatever is written there.
    pub(crate) fn answer_outside_program(&self, functions: &[(&str, &FunctionFact)]) {
        let mut answers: Answers = HashMap::new();
        for (file, function) in functions {
            let parameters = function
                .params
                .iter()
                .map(|p| (p.name.clone(), error_type()))
                .collect();
            answers.entry((*file).to_string()).or_default().insert(
                (function.start, function.end),
                Answer::Parameters(parameters),
            );
        }
        let _ = self.outside.set(answers);
    }
    /// Whether it reads each parameter's type (`getParameters()`).
    pub(crate) fn reads_parameters(&self) -> bool {
        self.of == Of::Parameters
    }
    pub fn answered(&self) -> bool {
        self.answers.get().is_some()
    }
    /// What the host answered, set once.
    pub(crate) fn set(&self, answers: Answers) -> Result<(), String> {
        self.answers
            .set(answers)
            .map_err(|_| "a type read answered twice".to_string())
    }
    /// The marker that names the functions this read is for.
    pub fn marker(&self, elements: Vec<Value>) -> Value {
        let mut read = json!({ "of": "return", "depth": self.depth });
        match &self.of {
            Of::Return => {}
            Of::Parameters => read["of"] = json!("parameters"),
            Of::ReturnShape(properties) => {
                read["of"] = json!("returnShape");
                read["properties"] = json!(properties);
            }
        }
        let mut marker = serde_json::Map::new();
        marker.insert("types".into(), json!(self.id));
        marker.insert("read".into(), read);
        marker.insert("elements".into(), Value::Array(elements));
        Value::Object(marker)
    }
    /// What the host answered for a function, or the engine where it answers it itself; `None`
    /// where it was not asked.
    fn answer(&self, file: &str, function: &FunctionFact) -> Option<&Answer> {
        let span = (function.start, function.end);
        self.answers
            .get()?
            .get(file)
            .and_then(|f| f.get(&span))
            .or_else(|| self.outside.get()?.get(file)?.get(&span))
    }
}

/// The facts of TypeScript's error type (`errorType`): `any`, also when not nullable, and nothing
/// else a matcher asks of it, as measured from stock eess 8595143's ts-morph (finding 5716).
fn error_type() -> Facts {
    Facts {
        text: "any".to_string(),
        non_nullable: NonNullable {
            text: "any".to_string(),
            string: false,
            number: false,
            boolean: false,
            array: false,
            union: None,
            string_literal: None,
            element: None,
        },
    }
}

/// A property `followPattern` reads.
#[derive(Debug, Clone, PartialEq)]
pub enum Property {
    Missing,
    Undeclared,
    Typed(Facts),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    Type(Facts),
    Parameters(Vec<(String, Facts)>),
    Shape(Vec<Property>),
}

/// What the host answered for a read: by file and function span.
pub type Answers = HashMap<String, HashMap<(u32, u32), Answer>>;

/// What eess-ts throws asking the checker for the return type of a function outside TypeScript's
/// program (`getSignature()`, finding 5704).
const RETURN_OUTSIDE_PROGRAM: crate::rest::Thrown = crate::rest::Thrown {
    name: "TypeError",
    message: "Cannot read properties of undefined (reading 'escapedName')",
    subject: None,
};

/// What `followPattern()` throws reading the return type it unwraps of a function outside
/// TypeScript's program (finding 5740, measured from stock eess 8595143).
const SHAPE_OUTSIDE_PROGRAM: crate::rest::Thrown = crate::rest::Thrown {
    name: "TypeError",
    message: "Cannot read properties of undefined (reading 'flags')",
    subject: None,
};

/// A condition that reads types.
pub enum Cond {
    /// `haveReturnTypeMatching(matcher)`.
    ReturnMatching(TypeMatch),
    /// `acceptParameterOfType(matcher)`: some parameter's type holds.
    AcceptParameter(TypeMatch),
    /// `notAcceptParameterOfType(matcher)`: a finding per parameter whose type holds.
    NotAcceptParameter(TypeMatch),
    /// `followPattern(definePattern(name, { returnShape }))`.
    Pattern {
        name: String,
        shape: Vec<(String, Constraint)>,
    },
}

/// A `returnShape` property's constraint.
pub enum Constraint {
    /// `'T[]'`: any array.
    AnyArray,
    /// Any other text: the non-nullable type's text, exactly.
    Text(String),
    /// A type matcher, shown as `<custom matcher>`.
    Matcher(TypeMatch),
}

pub struct TypedCond {
    pub(crate) read: TypeRead,
    cond: Cond,
}

/// A predicate that reads types.
pub enum PredKind {
    /// `haveReturnType(pattern)`: `regex.test(getReturnType().getText())`.
    ReturnText(JsRegex),
    /// `haveParameterOfType(index, matcher)`.
    ParameterAt(Option<usize>, TypeMatch),
    /// `resolveFieldReturning(text)`: the return type's text includes it.
    ReturnIncludes(String),
}

pub struct TypedPred {
    pub(crate) read: TypeRead,
    kind: PredKind,
    /// The predicate's name, for the decline where no checker answers.
    pub(crate) name: String,
}

impl TypedCond {
    pub fn new(cond: Cond) -> TypedCond {
        let (of, depth) = match &cond {
            Cond::ReturnMatching(m) => (Of::Return, m.depth()),
            Cond::AcceptParameter(m) | Cond::NotAcceptParameter(m) => (Of::Parameters, m.depth()),
            Cond::Pattern { shape, .. } => (
                Of::ReturnShape(shape.iter().map(|(p, _)| p.clone()).collect()),
                shape
                    .iter()
                    .map(|(_, c)| match c {
                        Constraint::Matcher(m) => m.depth(),
                        _ => 0,
                    })
                    .max()
                    .unwrap_or(0),
            ),
        };
        TypedCond {
            read: TypeRead::new(of, depth),
            cond,
        }
    }

    /// What eess-ts throws reading this condition's type of a function outside TypeScript's
    /// program, where that is measured: `haveReturnTypeMatching()`'s `getReturnType()` (finding
    /// 5704), `followPattern()`'s read of the return type it unwraps (finding 5740).
    pub(crate) fn thrown_outside_program(&self) -> Option<crate::rest::Thrown> {
        match self.cond {
            Cond::ReturnMatching(_) => Some(RETURN_OUTSIDE_PROGRAM),
            Cond::Pattern { .. } => Some(SHAPE_OUTSIDE_PROGRAM),
            Cond::AcceptParameter(_) | Cond::NotAcceptParameter(_) => None,
        }
    }

    pub fn describe(&self) -> String {
        match &self.cond {
            Cond::ReturnMatching(_) => {
                "have return type matching the expected type constraint".to_string()
            }
            Cond::AcceptParameter(_) => "accept parameter of matching type".to_string(),
            Cond::NotAcceptParameter(_) => "not accept parameter of matching type".to_string(),
            Cond::Pattern { name, .. } => format!("follow pattern \"{name}\""),
        }
    }

    /// The findings of one function, each as eess-ts words it; a function whose types were not
    /// asked stands as a finding that says so, never as a pass.
    pub fn judge(
        &self,
        file: &str,
        function: &FunctionFact,
        shown: &str,
        say: &mut dyn FnMut(String),
    ) {
        let Some(answer) = self.read.answer(file, function) else {
            say(format!(
                "{shown}: its types were not asked of TypeScript's checker, so it is not judged"
            ));
            return;
        };
        match (&self.cond, answer) {
            (Cond::ReturnMatching(m), Answer::Type(t)) => {
                if !m.holds(t) {
                    say(format!(
                        "{shown} has return type '{}' which does not match the expected type constraint",
                        t.text
                    ));
                }
            }
            (Cond::AcceptParameter(m), Answer::Parameters(params)) => {
                if !params.iter().any(|(_, t)| m.holds(t)) {
                    say(format!("{shown} has no parameter with matching type"));
                }
            }
            (Cond::NotAcceptParameter(m), Answer::Parameters(params)) => {
                for (param, t) in params.iter().filter(|(_, t)| m.holds(t)) {
                    say(format!(
                        "{shown} parameter \"{param}\" has type \"{}\"",
                        t.text
                    ));
                }
            }
            (Cond::Pattern { name, shape }, Answer::Shape(props)) => {
                let problems: Vec<String> = shape
                    .iter()
                    .zip(props)
                    .filter_map(|((prop, constraint), read)| match read {
                        Property::Missing => Some(format!("missing property \"{prop}\"")),
                        Property::Undeclared => {
                            Some(format!("property \"{prop}\" has no resolvable declaration"))
                        }
                        Property::Typed(t) => {
                            let (holds, expected) = match constraint {
                                Constraint::AnyArray => (t.non_nullable.array, "T[]"),
                                Constraint::Text(text) => {
                                    (t.non_nullable.text == *text, text.as_str())
                                }
                                Constraint::Matcher(m) => (m.holds(t), "<custom matcher>"),
                            };
                            (!holds).then(|| {
                                format!(
                                    "property \"{prop}\" has type '{}', expected '{expected}'",
                                    t.non_nullable.text
                                )
                            })
                        }
                    })
                    .collect();
                if !problems.is_empty() {
                    say(format!(
                        "\"{shown}\" does not follow pattern \"{name}\": {}",
                        problems.join("; ")
                    ));
                }
            }
            _ => say(format!(
                "{shown}: TypeScript's checker answered another read than the one asked, so it is not judged"
            )),
        }
    }
}

impl TypedPred {
    pub fn new(name: &str, kind: PredKind) -> TypedPred {
        let (of, depth) = match &kind {
            PredKind::ReturnText(_) | PredKind::ReturnIncludes(_) => (Of::Return, 0),
            PredKind::ParameterAt(_, m) => (Of::Parameters, m.depth()),
        };
        TypedPred {
            read: TypeRead::new(of, depth),
            kind,
            name: name.to_string(),
        }
    }

    /// What eess-ts throws reading this predicate's type of a function outside TypeScript's
    /// program, where that is measured (finding 5704): `haveReturnType()`'s `getReturnType()`.
    pub(crate) fn thrown_outside_program(&self) -> Option<crate::rest::Thrown> {
        matches!(self.kind, PredKind::ReturnText(_)).then_some(RETURN_OUTSIDE_PROGRAM)
    }

    /// Whether the predicate holds for a function. Unanswered, it holds for every function: only
    /// the judgement that names its candidates sees it so ([`waits`]).
    pub fn holds(&self, file: &str, function: &FunctionFact) -> bool {
        if !self.read.answered() {
            return true;
        }
        match (&self.kind, self.read.answer(file, function)) {
            (PredKind::ReturnText(regex), Some(Answer::Type(t))) => regex.is_match(&t.text),
            (PredKind::ReturnIncludes(text), Some(Answer::Type(t))) => {
                t.text.contains(text.as_str())
            }
            (PredKind::ParameterAt(at, m), Some(Answer::Parameters(params))) => at
                .and_then(|i| params.get(i))
                .is_some_and(|(_, t)| m.holds(t)),
            _ => false,
        }
    }
}

/// The rule's predicates that read types, wherever they stand in its selection.
pub(crate) fn preds(list: &[Pred]) -> Vec<&TypedPred> {
    fn walk<'r>(p: &'r Pred, out: &mut Vec<&'r TypedPred>) {
        match p {
            Pred::Fn(crate::fn_eval::FnPred::Typed(t)) => out.push(t),
            Pred::Not(inner) => walk(inner, out),
            Pred::Or(list) | Pred::And(list) => list.iter().for_each(|q| walk(q, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    list.iter().for_each(|p| walk(p, &mut out));
    out
}

/// Numbers the rule's type-reading predicates after its conditions (`next`), or declines the rule
/// by the first one's name where no host's checker answers them.
pub(crate) fn number_preds(list: &mut [Pred], next: &mut u64, checker: bool) -> Result<(), String> {
    fn walk(p: &mut Pred, next: &mut u64, checker: bool) -> Result<(), String> {
        match p {
            Pred::Fn(crate::fn_eval::FnPred::Typed(t)) => {
                if !checker {
                    return Err(format!("predicate `{}` needs the type checker", t.name));
                }
                t.read.id = *next;
                *next += 1;
            }
            Pred::Not(inner) => walk(inner, next, checker)?,
            Pred::Or(list) | Pred::And(list) => {
                for q in list {
                    walk(q, next, checker)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    for p in list {
        walk(p, next, checker)?;
    }
    Ok(())
}

/// Whether a predicate of the selection waits on the host's checker: it holds for every candidate
/// until answered, whatever stands around it (`not(…)`), so the candidates are every function the
/// rest of the selection keeps.
pub(crate) fn waits(pred: &Pred) -> bool {
    preds(std::slice::from_ref(pred))
        .iter()
        .any(|t| !t.read.answered())
}

/// A types marker (`{"types": id, "read", "elements"}`), asked of the host's TypeScript checker: by
/// file and function span, what it answered for each function; `Err` is the rule's decline.
pub fn asked(
    marker: &str,
    ask: &mut crate::host_view::Asking<'_, '_>,
) -> Result<(u64, Answers), String> {
    let (id, of, asked) = marker_asked(marker, "types", false, ask)?;
    let mut kept: Answers = HashMap::new();
    for (e, result) in &asked {
        let read = match e.get("params").and_then(Value::as_array) {
            Some(named) if of == "parameters" => parameters_named(named, result),
            _ => answer_of(&of, result),
        }
        .map_err(|e| format!("a type read the host answered that is not one: {e}"))?;
        let span = &e["function"];
        let (Some(start), Some(end)) = (span[0].as_u64(), span[1].as_u64()) else {
            return Err("a types marker element without its span".to_string());
        };
        kept.entry(e["file"].as_str().unwrap_or_default().to_string())
            .or_default()
            .insert((start as u32, end as u32), read);
    }
    Ok((id, kept))
}

/// A function's parameters as the engine named them (`[name, start, end]`), each with the type
/// the host's checker answered for its span, in order (finding 5983).
fn parameters_named(named: &[Value], result: &Value) -> Result<Answer, String> {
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
            let name = p[0].as_str().ok_or("a parameter without its name")?;
            let facts = Facts::deserialize(t).map_err(|e| e.to_string())?;
            Ok((name.to_string(), facts))
        })
        .collect::<Result<Vec<_>, String>>()
        .map(Answer::Parameters)
}

/// A marker's number, what it read, and each element it named with the host's result for it.
pub(crate) type MarkerAsked = (u64, String, Vec<(Value, Value)>);

/// A marker of a read of TypeScript's checker (`{key: id, "read", "elements"}`), asked of the host
/// as a `typeReads` call: its number, what it read (`read.of`), and each element it named with
/// the host's result for it (none asked where it names none); `by_span`: each element handed by
/// its span, with no view. `Err` is the rule's decline.
pub(crate) fn marker_asked(
    marker: &str,
    key: &str,
    by_span: bool,
    ask: &mut crate::host_view::Asking<'_, '_>,
) -> Result<MarkerAsked, String> {
    let mut call: Value = serde_json::from_str(marker).map_err(|e| e.to_string())?;
    let id = call[key]
        .as_u64()
        .ok_or_else(|| format!("a {key} marker without its number"))?;
    let of = call["read"]["of"].as_str().unwrap_or_default().to_string();
    let Value::Array(marked) = call["elements"].take() else {
        return Ok((id, of, Vec::new()));
    };
    if marked.is_empty() {
        return Ok((id, of, Vec::new()));
    }
    let (mut elements, files) = if by_span {
        (ask.spanned(&marked)?, crate::host_view::Written::default())
    } else {
        ask.handed(&marked)?
    };
    // The parameters the engine named, by their spans (`[…, start, end]`, UTF-16), which the
    // host's checker types (findings 5956's E16, 5983).
    for (h, e) in elements.iter_mut().zip(&marked) {
        let Some(named) = e.get("params").and_then(Value::as_array) else {
            continue;
        };
        let spans: Vec<Value> = named
            .iter()
            .filter_map(|p| {
                let p = p.as_array()?;
                Some(json!(p.get(p.len().checked_sub(2)?..)?))
            })
            .collect();
        if let Some(h) = h.as_object_mut() {
            h.insert("params".to_string(), Value::Array(spans));
        }
    }
    let request = json!({ "call": "typeReads", "read": call["read"], "elements": elements });
    let text = ask.ask(request, files)?;
    let mut answer: Value =
        serde_json::from_str(&text).map_err(|e| format!("the host's answer is not JSON: {e}"))?;
    if let Some(why) = answer.get("declined") {
        return Err(format!(
            "TypeScript's checker did not answer a type read: {}",
            why.as_str().unwrap_or_default()
        ));
    }
    if let Some(threw) = answer.get("threw") {
        return Err(format!(
            "asking TypeScript's checker for a type threw: {}",
            threw.as_str().unwrap_or_default()
        ));
    }
    match answer["results"].take() {
        Value::Array(results) if results.len() == marked.len() => {
            Ok((id, of, marked.into_iter().zip(results).collect()))
        }
        _ => Err("the host's answer has no result for each element".to_string()),
    }
}

/// One function's answer, read as the read asked it.
pub(crate) fn answer_of(of: &str, result: &Value) -> Result<Answer, String> {
    let facts = |v: &Value| Facts::deserialize(v).map_err(|e| e.to_string());
    match of {
        "return" => facts(result).map(Answer::Type),
        "parameters" => result
            .as_array()
            .ok_or("parameters that are not a list")?
            .iter()
            .map(|p| {
                let name = p["name"].as_str().ok_or("a parameter without its name")?;
                Ok((name.to_string(), facts(&p["type"])?))
            })
            .collect::<Result<Vec<_>, String>>()
            .map(Answer::Parameters),
        "returnShape" => result
            .as_array()
            .ok_or("properties that are not a list")?
            .iter()
            .map(|p| {
                if p["missing"] == json!(true) {
                    Ok(Property::Missing)
                } else if p["undeclared"] == json!(true) {
                    Ok(Property::Undeclared)
                } else {
                    facts(&p["type"]).map(Property::Typed)
                }
            })
            .collect::<Result<Vec<_>, String>>()
            .map(Answer::Shape),
        other => Err(format!("an answer to a read `{other}`")),
    }
}

/// `followPattern(pattern)`'s pattern: `definePattern(name, { returnShape })` as the plan records
/// it, or an `ArchPattern` written as data; its properties in the order `Object.entries` gives
/// them (an array index first, ascending, then the rest as written).
pub fn pattern_of(value: &Value) -> Result<Cond, String> {
    let (name, shape) = match steps(value).and_then(|c| c.first()) {
        Some(step) if name(step) == "definePattern" => {
            let a = args(step);
            (
                a.first().cloned().unwrap_or(Value::Null),
                a.get(1)
                    .and_then(|o| o.get("returnShape"))
                    .cloned()
                    .unwrap_or(Value::Null),
            )
        }
        Some(step) => {
            return Err(format!(
                "followPattern() over a pattern made by `{}`",
                name(step)
            ));
        }
        None if value.get("opaque").is_some() => {
            return Err("followPattern() over a pattern written as a function".to_string());
        }
        None => (
            value.get("name").cloned().unwrap_or(Value::Null),
            value.get("returnShape").cloned().unwrap_or(Value::Null),
        ),
    };
    let name = name
        .as_str()
        .ok_or("followPattern() over a pattern whose name is not text")?
        .to_string();
    let shape = shape
        .as_object()
        .ok_or("followPattern() over a pattern without a returnShape")?;
    let mut entries: Vec<(String, Constraint)> = shape
        .iter()
        .map(|(prop, c)| {
            let constraint = match c {
                Value::String(t) if t == "T[]" => Constraint::AnyArray,
                Value::String(t) => Constraint::Text(t.clone()),
                other => Constraint::Matcher(TypeMatch::of(other)?),
            };
            Ok((prop.clone(), constraint))
        })
        .collect::<Result<_, String>>()?;
    entries.sort_by_key(|(prop, _)| array_index(prop).map_or((1, 0), |i| (0, i)));
    Ok(Cond::Pattern {
        name,
        shape: entries,
    })
}

/// A property key JavaScript orders as an array index: a canonical integer below 2^32 - 1.
fn array_index(key: &str) -> Option<u64> {
    let n: u64 = key.parse().ok()?;
    (n.to_string() == key && n < u64::from(u32::MAX)).then_some(n)
}

#[cfg(test)]
mod tests;
