//! `calls()`: the call model, its predicates, its conditions and the matchers they take.
//!
//! A call is read once, with the file, into a `CallFact`: where it is, the object and method
//! its callee names, and what each argument is. A condition that searches arguments or
//! callbacks parses the file again, on demand, for the files that hold a selected call.
use std::collections::{HashMap, HashSet};

use oxc_allocator::Allocator;
use oxc_ast::AstKind;
use oxc_ast::ast::*;
use oxc_ast_visit::Visit;
use oxc_span::{GetSpan, Span};
use serde_json::Value;

use crate::glob::Glob;
use crate::jsre::JsRegex;

// ─── The model ───────────────────────────────────────────────────────────────

pub enum ArgKind {
    /// A string literal, with its value.
    Str(String),
    /// A template literal with no substitution.
    Template,
    /// An object literal, with the names of its plain and shorthand properties.
    Object(Vec<String>),
    Other,
}

pub struct ArgFact {
    pub start: u32,
    pub end: u32,
    pub kind: ArgKind,
}

/// One call expression, as eess-ts's `ArchCall` holds it. Its object and method are spans of the
/// file's text, which the project holds anyway: a text each was two allocations a call, a tenth of
/// a held project (finding 4523).
pub struct CallFact {
    pub start: u32,
    pub end: u32,
    pub line: u32,
    /// The span of the text before the last `.name`, when the callee is a property access.
    object: Option<(u32, u32)>,
    /// The span of the property name, or of the whole callee when it is not a property access;
    /// `None` for `import(…)`, whose method is `import`.
    method: Option<(u32, u32)>,
    pub args: Box<[ArgFact]>,
}

impl CallFact {
    /// The text before the last `.name`, when the callee is a property access, in `source`, the
    /// text the call was read from.
    pub fn object<'s>(&self, source: &'s str) -> Option<&'s str> {
        self.object.map(|(s, e)| &source[s as usize..e as usize])
    }
    /// The property name, or the whole callee text when it is not a property access.
    pub fn method<'s>(&self, source: &'s str) -> &'s str {
        self.method
            .map_or("import", |(s, e)| &source[s as usize..e as usize])
    }
    pub fn name(&self, source: &str) -> String {
        match self.object(source) {
            Some(object) => format!("{object}.{}", self.method(source)),
            None => self.method(source).to_string(),
        }
    }
    /// What eess-ts's `ArchCall` answers of the call, as the host wraps the caller's node in it
    /// (finding 5630): `getObjectName()` (`null` for none), `getMethodName()`, and for each
    /// argument what `getName({ withArgument })` folds in, unelided and elided, or `null` where
    /// the argument is not a plain string.
    pub fn handed(&self, source: &str) -> Value {
        serde_json::json!({
            "object": self.object(source),
            "method": self.method(source),
            "args": self.folded_args(source),
        })
    }
    /// [`CallFact::handed`] as one entry of a flat list of calls after its span (`collectCallsOfFiles`
    /// and a call back's calls of a project the caller holds, findings 5725 and 5767): `object,
    /// method, n` and the `n` arguments, each `null`, a text written and elided alike, or both.
    pub fn write_flat(&self, out: &mut Vec<u8>, source: &str) -> Result<(), String> {
        use std::io::Write;
        let failed = |e: &dyn std::fmt::Display| e.to_string();
        let args = self.folded_args(source);
        serde_json::to_writer(&mut *out, &self.object(source)).map_err(|e| failed(&e))?;
        out.push(b',');
        serde_json::to_writer(&mut *out, self.method(source)).map_err(|e| failed(&e))?;
        write!(out, ",{}", args.len()).map_err(|e| failed(&e))?;
        for arg in &args {
            out.push(b',');
            match arg {
                None => out.extend_from_slice(b"null"),
                Some((written, elided)) if written == elided => {
                    serde_json::to_writer(&mut *out, written).map_err(|e| failed(&e))?;
                }
                Some(pair) => serde_json::to_writer(&mut *out, pair).map_err(|e| failed(&e))?,
            }
        }
        Ok(())
    }
    /// For each argument, what `getName({ withArgument })` folds in, unelided and elided, or
    /// `None` where the argument is not a plain string: [`CallFact::handed`]'s `args`.
    pub fn folded_args(&self, source: &str) -> Vec<Option<(String, String)>> {
        (0..self.args.len())
            .map(
                |i| match (self.folded(source, i, false), self.folded(source, i, true)) {
                    (Some(raw), Some(elided)) => Some((raw, elided)),
                    _ => None,
                },
            )
            .collect()
    }
    /// The text of argument `index` that `getName({ withArgument })` folds into the name, where it
    /// is a plain string: as written, or with its middle elided past 80 UTF-16 units.
    fn folded(&self, source: &str, index: usize, elide: bool) -> Option<String> {
        let arg = self.args.get(index)?;
        if !matches!(arg.kind, ArgKind::Str(_) | ArgKind::Template) {
            return None;
        }
        let raw = &source[arg.start as usize..arg.end as usize];
        let units: Vec<u16> = raw.encode_utf16().collect();
        if elide && units.len() > 80 {
            let head = String::from_utf16_lossy(&units[..38]);
            let tail = String::from_utf16_lossy(&units[units.len() - 38..]);
            return Some(format!("{head}…{tail}"));
        }
        Some(raw.to_string())
    }
    /// The name with the indexed argument folded in, when that argument is a plain string.
    pub fn identified(&self, source: &str, index: Option<usize>, elide: bool) -> String {
        let name = self.name(source);
        match index.and_then(|i| self.folded(source, i, elide)) {
            Some(folded) => format!("{name}({folded})"),
            None => name,
        }
    }
}

fn text_of(source: &str, span: Span) -> &str {
    &source[span.start as usize..span.end as usize]
}

fn at(span: Span) -> (u32, u32) {
    (span.start, span.end)
}

fn key_name(source: &str, key: &PropertyKey) -> String {
    let text = text_of(source, key.span());
    let plain = matches!(
        key,
        PropertyKey::StaticIdentifier(_)
            | PropertyKey::PrivateIdentifier(_)
            | PropertyKey::StaticStringLiteral(_)
            | PropertyKey::StaticNumericLiteral(_)
    );
    if plain {
        text.to_string()
    } else {
        format!("[{text}]")
    }
}

fn expression_kind(source: &str, expression: &Expression) -> ArgKind {
    match expression {
        Expression::StringLiteral(s) => {
            ArgKind::Str(s.value.as_str().unwrap_or_default().to_string())
        }
        Expression::TemplateLiteral(t) if t.expressions.is_empty() => ArgKind::Template,
        Expression::ObjectExpression(object) => ArgKind::Object(
            object
                .properties
                .iter()
                .filter_map(|p| match p {
                    ObjectPropertyKind::ObjectProperty(p)
                        if p.kind == PropertyKind::Init && !p.method =>
                    {
                        Some(key_name(source, &p.key))
                    }
                    _ => None,
                })
                .collect(),
        ),
        _ => ArgKind::Other,
    }
}

pub fn of_call(it: &CallExpression, source: &str, line: u32) -> CallFact {
    let (object, method) = match &it.callee {
        Expression::StaticMemberExpression(m) => (Some(at(m.object.span())), at(m.property.span)),
        Expression::PrivateFieldExpression(m) => (Some(at(m.object.span())), at(m.field.span)),
        other => (None, at(other.span())),
    };
    let args = it
        .arguments
        .iter()
        .map(|a| {
            let span = a.span();
            let kind = a
                .as_expression()
                .map_or(ArgKind::Other, |e| expression_kind(source, e));
            ArgFact {
                start: span.start,
                end: span.end,
                kind,
            }
        })
        .collect();
    CallFact {
        start: it.span.start,
        end: it.span.end,
        line,
        object,
        method: Some(method),
        args,
    }
}

/// `import('x')` is a call whose callee is the keyword.
pub fn of_import(it: &ImportExpression, source: &str, line: u32) -> CallFact {
    let args = std::iter::once(&it.source)
        .chain(it.options.iter())
        .map(|e| {
            let span = e.span();
            ArgFact {
                start: span.start,
                end: span.end,
                kind: expression_kind(source, e),
            }
        })
        .collect();
    CallFact {
        start: it.span.start,
        end: it.span.end,
        line,
        object: None,
        method: None,
        args,
    }
}

// ─── Recorded values ─────────────────────────────────────────────────────────

fn step_name(step: &Value) -> &str {
    step.get("name").and_then(Value::as_str).unwrap_or_default()
}
fn step_args(step: &Value) -> &[Value] {
    step.get("args")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// A pattern's source as `new RegExp(text).source` prints it.
fn regex_source(text: &str) -> String {
    if text.is_empty() {
        return "(?:)".to_string();
    }
    let mut out = String::new();
    let (mut escaped, mut in_class) = (false, false);
    for c in text.chars() {
        if escaped {
            escaped = false;
            out.push(c);
            continue;
        }
        match c {
            '\\' => escaped = true,
            '[' => in_class = true,
            ']' => in_class = false,
            '/' if !in_class => out.push('\\'),
            '\n' => {
                out.push_str("\\n");
                continue;
            }
            _ => {}
        }
        out.push(c);
    }
    out
}

/// A string to compare with, or a pattern to test.
pub enum Text {
    Exact(String),
    Pattern(JsRegex),
}

impl Text {
    fn is(&self, text: &str) -> bool {
        match self {
            Text::Exact(wanted) => wanted == text,
            Text::Pattern(regex) => regex.is_match(text),
        }
    }
    fn within(&self, text: &str) -> bool {
        match self {
            Text::Exact(wanted) => text.contains(wanted.as_str()),
            Text::Pattern(regex) => regex.is_match(text),
        }
    }
}

/// A recorded `string | RegExp`: the matcher, and the pattern as JavaScript prints it.
fn text_or_regex(value: Option<&Value>) -> Result<(Text, Option<String>, String), String> {
    let value = value.ok_or("a name or a pattern was expected")?;
    if let Some(text) = value.as_str() {
        return Ok((Text::Exact(text.to_string()), None, text.to_string()));
    }
    let source = value
        .get("regex")
        .and_then(Value::as_str)
        .ok_or("a name or a pattern was expected")?;
    let flags = value.get("flags").and_then(Value::as_str).unwrap_or("");
    if flags.contains('g') || flags.contains('y') {
        return Err(
            "a pattern with the g or y flag keeps state between tests in eess-ts; not ported"
                .to_string(),
        );
    }
    Ok((
        Text::Pattern(JsRegex::new(source, flags)?),
        Some(format!("/{source}/{flags}")),
        String::new(),
    ))
}

/// A recorded `string | RegExp` where a string is itself compiled as a pattern.
fn as_regex(value: Option<&Value>) -> Result<(JsRegex, String), String> {
    let (text, shown, raw) = text_or_regex(value)?;
    match text {
        Text::Pattern(regex) => Ok((regex, shown.unwrap_or_default())),
        Text::Exact(_) => Ok((JsRegex::new(&raw, "")?, format!("/{}/", regex_source(&raw)))),
    }
}

fn normalize(text: &str) -> std::borrow::Cow<'_, str> {
    if text.contains("?.") {
        std::borrow::Cow::Owned(text.replace("?.", "."))
    } else {
        std::borrow::Cow::Borrowed(text)
    }
}

// ─── Predicates ──────────────────────────────────────────────────────────────

pub enum CallPred {
    OnObject(String),
    Method(Text),
    ArgMatching(usize, JsRegex),
    StringArg(usize, Glob),
    Name(JsRegex),
    NameStarts(String),
    NameEnds(String),
}

fn index_of(value: Option<&Value>) -> Result<usize, String> {
    value
        .and_then(Value::as_u64)
        .map(|n| n as usize)
        .ok_or_else(|| "an argument index was expected".to_string())
}

/// A call predicate and the words the rule's sentence gives it, or `None` when the step is
/// not one of the call builder's own.
pub fn pred_of(step: &Value) -> Option<Result<(CallPred, String), String>> {
    let a = step_args(step);
    let string = |i: usize| {
        a.get(i)
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| "a string was expected".to_string())
    };
    Some((|| match step_name(step) {
        "onObject" => {
            let name = string(0)?;
            Ok((
                CallPred::OnObject(name.clone()),
                format!("on object '{name}'"),
            ))
        }
        "withMethod" => {
            let (text, shown, raw) = text_or_regex(a.first())?;
            let words = match shown {
                Some(pattern) => format!("with method matching {pattern}"),
                None => format!("with method '{raw}'"),
            };
            Ok((CallPred::Method(text), words))
        }
        "withArgMatching" => {
            let index = index_of(a.first())?;
            let (regex, shown) = as_regex(a.get(1))?;
            Ok((
                CallPred::ArgMatching(index, regex),
                format!("with argument {index} matching {shown}"),
            ))
        }
        "withStringArg" => {
            let index = index_of(a.first())?;
            let glob = string(1)?;
            Ok((
                CallPred::StringArg(index, Glob::literal(&glob)?),
                format!("with string argument {index} matching '{glob}'"),
            ))
        }
        "haveNameMatching" => {
            let (regex, shown) = as_regex(a.first())?;
            Ok((CallPred::Name(regex), format!("have name matching {shown}")))
        }
        "haveNameStartingWith" => {
            let prefix = string(0)?;
            Ok((
                CallPred::NameStarts(prefix.clone()),
                format!("have name starting with \"{prefix}\""),
            ))
        }
        "haveNameEndingWith" => {
            let suffix = string(0)?;
            Ok((
                CallPred::NameEnds(suffix.clone()),
                format!("have name ending with \"{suffix}\""),
            ))
        }
        _ => Err(String::new()),
    })())
    .filter(|result| !matches!(result, Err(reason) if reason.is_empty()))
}

pub fn holds(pred: &CallPred, call: &CallFact, source: &str) -> bool {
    match pred {
        CallPred::OnObject(name) => call.object(source).is_some_and(|object| normalize(object) == name.as_str()),
        CallPred::Method(text) => text.is(&normalize(call.method(source))),
        CallPred::ArgMatching(index, regex) => call.args.get(*index).is_some_and(|arg| regex.is_match(&source[arg.start as usize..arg.end as usize])),
        CallPred::StringArg(index, glob) => call.args.get(*index).is_some_and(|arg| matches!(&arg.kind, ArgKind::Str(value) if !value.is_empty() && glob.is_match(value))),
        CallPred::Name(regex) => regex.is_match(&call.name(source)),
        CallPred::NameStarts(prefix) => call.name(source).starts_with(prefix.as_str()),
        CallPred::NameEnds(suffix) => call.name(source).ends_with(suffix.as_str()),
    }
}

// ─── Matchers ────────────────────────────────────────────────────────────────

pub enum PropertyValue {
    Bool(bool),
    Number(f64),
    Str(String),
    Pattern(JsRegex),
}

pub enum Matcher {
    Call(Text),
    Access(Text),
    New(Text),
    Property {
        name: Text,
        value: Option<PropertyValue>,
    },
    TypeAssertion {
        allow_const: bool,
    },
    NonNull,
    JsxElement(Text),
    JsxText,
    /// `expression()`: every node's text, the innermost match kept.
    Expression(Text),
    /// `comment()`: the comments attached to the nodes searched.
    Comment(Text),
}

fn js_number(value: f64) -> String {
    if value.fract() == 0.0 && value.abs() < 1e21 {
        format!("{value:.0}")
    } else {
        format!("{value}")
    }
}

/// A recorded matcher and its description, as eess-ts words it.
pub fn matcher_of(value: &Value) -> Result<(Matcher, String), String> {
    if value.get("opaque").is_some() {
        return Err("a matcher written as a function".to_string());
    }
    let chain = value
        .get("chain")
        .and_then(Value::as_array)
        .ok_or("a matcher was expected")?;
    if chain.len() != 1 {
        return Err("a matcher built by a chain is not ported".to_string());
    }
    let step = &chain[0];
    let a = step_args(step);
    let worded = |exact: &str, fuzzy: &str| -> Result<(Text, String), String> {
        let (text, shown, raw) = text_or_regex(a.first())?;
        let words = match shown {
            Some(pattern) => format!("{fuzzy} {pattern}"),
            None => format!("{exact} '{raw}'"),
        };
        Ok((text, words))
    };
    match step_name(step) {
        "call" => worded("call to", "call matching").map(|(t, d)| (Matcher::Call(t), d)),
        "access" => worded("access to", "access matching").map(|(t, d)| (Matcher::Access(t), d)),
        "newExpr" => worded("new", "new matching").map(|(t, d)| (Matcher::New(t), d)),
        "expression" => worded("expression containing", "expression matching")
            .map(|(t, d)| (Matcher::Expression(t), d)),
        "comment" => {
            worded("comment containing", "comment matching").map(|(t, d)| (Matcher::Comment(t), d))
        }
        "jsxElement" => {
            let (text, shown, raw) = text_or_regex(a.first())?;
            let words = match shown {
                Some(pattern) => format!("JSX element matching {pattern}"),
                None => format!("JSX element <{raw}>"),
            };
            Ok((Matcher::JsxElement(text), words))
        }
        "jsxText" => Ok((Matcher::JsxText, "JSX text content".to_string())),
        "typeAssertion" => {
            let allow_const = a
                .first()
                .and_then(|o| o.get("allowConst"))
                .and_then(Value::as_bool)
                .unwrap_or(true);
            Ok((
                Matcher::TypeAssertion { allow_const },
                "type assertion".to_string(),
            ))
        }
        "nonNullAssertion" => Ok((Matcher::NonNull, "non-null assertion".to_string())),
        "property" => {
            let (name, shown, raw) = text_or_regex(a.first())?;
            let name_words = shown.unwrap_or_else(|| format!("'{raw}'"));
            let (value, value_words) = match a.get(1) {
                None | Some(Value::Null) => (None, String::new()),
                Some(Value::Bool(b)) => (Some(PropertyValue::Bool(*b)), format!(" = {b}")),
                Some(Value::Number(n)) => {
                    let n = n.as_f64().ok_or("a number was expected")?;
                    (
                        Some(PropertyValue::Number(n)),
                        format!(" = {}", js_number(n)),
                    )
                }
                Some(Value::String(s)) => (Some(PropertyValue::Str(s.clone())), format!(" = {s}")),
                Some(other) => {
                    let (regex, shown) = as_regex(Some(other))?;
                    (Some(PropertyValue::Pattern(regex)), format!(" = {shown}"))
                }
            };
            Ok((
                Matcher::Property { name, value },
                format!("property {name_words}{value_words}"),
            ))
        }
        other => Err(format!("matcher `{other}` is not ported")),
    }
}

// ─── Conditions ──────────────────────────────────────────────────────────────

pub enum CallCond {
    NotExist,
    /// `haveArgumentWithProperty` and, negated, `notHaveArgumentWithProperty`.
    Properties {
        names: Vec<String>,
        forbidden: bool,
    },
    /// The four `…Containing` conditions: over arguments or callbacks, required or forbidden.
    Containing {
        matcher: Box<Matcher>,
        described: String,
        callbacks: bool,
        forbidden: bool,
    },
    /// `…ArgumentContaining` with a hand-written matcher, its `matches` the host's (decision record
    /// 4340, [`crate::host_view::HostMatcher`]).
    HostContaining {
        matcher: crate::host_view::HostMatcher,
        described: String,
        forbidden: bool,
    },
}

/// A call condition and the words the rule's sentence gives it, or `None` when the step is
/// not a call condition.
pub fn cond_of(step: &Value) -> Option<Result<(CallCond, String), String>> {
    let a = step_args(step);
    let containing = |callbacks: bool, forbidden: bool| -> Result<(CallCond, String), String> {
        let value = a.first().ok_or("a matcher was expected")?;
        if let Some(host) = crate::host_view::HostMatcher::of(value) {
            if callbacks {
                return Err("a matcher written as a function, in a callback condition: the native view answers it in an argument condition only".to_string());
            }
            let (matcher, described) = host?;
            let words = format!(
                "{}have argument containing {described}",
                if forbidden { "not " } else { "" }
            );
            return Ok((
                CallCond::HostContaining {
                    matcher,
                    described,
                    forbidden,
                },
                words,
            ));
        }
        let (matcher, described) = matcher_of(value)?;
        let words = format!(
            "{}have {} containing {described}",
            if forbidden { "not " } else { "" },
            if callbacks { "callback" } else { "argument" }
        );
        Ok((
            CallCond::Containing {
                matcher: Box::new(matcher),
                described,
                callbacks,
                forbidden,
            },
            words,
        ))
    };
    let properties = |forbidden: bool| -> Result<(CallCond, String), String> {
        let names: Vec<String> = a
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect();
        if names.is_empty() || names.len() != a.len() {
            return Err("property names were expected".to_string());
        }
        let quoted = names
            .iter()
            .map(|n| format!("\"{n}\""))
            .collect::<Vec<_>>()
            .join(", ");
        let prefix = if forbidden { "not " } else { "" };
        let words = if names.len() == 1 {
            format!("{prefix}have argument with property {quoted}")
        } else {
            format!("{prefix}have argument with properties {quoted}")
        };
        Ok((CallCond::Properties { names, forbidden }, words))
    };
    Some(match step_name(step) {
        "callNotExist" => Ok((CallCond::NotExist, "not exist".to_string())),
        "haveArgumentWithProperty" => properties(false),
        "notHaveArgumentWithProperty" => properties(true),
        "haveArgumentContaining" | "callHaveArgumentContaining" => containing(false, false),
        "notHaveArgumentContaining" | "callNotHaveArgumentContaining" => containing(false, true),
        "haveCallbackContaining" | "callHaveCallbackContaining" => containing(true, false),
        "notHaveCallbackContaining" | "callNotHaveCallbackContaining" => containing(true, true),
        _ => return None,
    })
}

// ─── Searching a file for what a matcher matches ─────────────────────────────

/// A node a matcher matched. `rank` orders the kinds of a matcher that names several.
#[derive(Clone, Copy)]
struct Hit {
    start: u32,
    end: u32,
    line: u32,
    rank: u8,
}

/// A callback's body.
#[derive(Clone, Copy)]
struct Body {
    start: u32,
    end: u32,
    block: bool,
    /// The callback is itself an argument of the call, not reached through anything.
    is_arg: bool,
}

struct Pass<'s> {
    source: &'s str,
    line_starts: &'s [u32],
    matcher: &'s Matcher,
    wanted: &'s HashSet<(u32, u32)>,
    hits: Vec<Hit>,
    callbacks: HashMap<(u32, u32), Vec<Body>>,
    /// The spans of `{…}` children of a JSX element or fragment.
    jsx_children: HashSet<(u32, u32)>,
    /// Every node span, for the broad matcher, and the element lists that are nodes to eess-ts.
    spans: Vec<(u32, u32)>,
    lists: Vec<(u32, u32)>,
    /// The bodies whose own-line comments are nodes to eess-ts, and the text runs of JSX.
    containers: HashSet<(u32, u32)>,
    jsx_texts: Vec<(u32, u32)>,
}

fn through<'e, 'a>(mut expression: &'e Expression<'a>) -> &'e Expression<'a> {
    loop {
        expression = match expression {
            Expression::ParenthesizedExpression(e) => &e.expression,
            Expression::TSAsExpression(e) => &e.expression,
            Expression::TSTypeAssertion(e) => &e.expression,
            Expression::TSSatisfiesExpression(e) => &e.expression,
            Expression::TSNonNullExpression(e) => &e.expression,
            other => return other,
        };
    }
}

fn function_body(expression: &Expression, is_arg: bool) -> Option<Option<Body>> {
    match expression {
        Expression::ArrowFunctionExpression(f) => Some(Some(match &f.body {
            ArrowFunctionBody::FunctionBody(body) => Body {
                start: body.span.start,
                end: body.span.end,
                block: true,
                is_arg,
            },
            other => {
                let span = other.span();
                Body {
                    start: span.start,
                    end: span.end,
                    block: false,
                    is_arg,
                }
            }
        })),
        Expression::FunctionExpression(f) => Some(f.body.as_ref().map(|body| Body {
            start: body.span.start,
            end: body.span.end,
            block: true,
            is_arg,
        })),
        _ => None,
    }
}

fn object_callbacks(
    object: &ObjectExpression,
    depth: u32,
    wrapped_path: bool,
    plain: &mut Vec<Body>,
    wrapped: &mut Vec<Body>,
) {
    if depth >= 3 {
        return;
    }
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            continue;
        };
        if property.kind != PropertyKind::Init || property.shorthand {
            continue;
        }
        if property.method {
            if let Some(Some(body)) = function_body(&property.value, false) {
                if wrapped_path {
                    wrapped.push(body)
                } else {
                    plain.push(body)
                }
            }
            continue;
        }
        let value = through(&property.value);
        let behind = wrapped_path || !std::ptr::eq(value, &property.value);
        if let Some(body) = function_body(value, false) {
            if let Some(body) = body {
                if behind {
                    wrapped.push(body)
                } else {
                    plain.push(body)
                }
            }
        } else if let Expression::ObjectExpression(inner) = value {
            object_callbacks(inner, depth + 1, behind, plain, wrapped);
        }
    }
}

/// The bodies of the callbacks a call passes, in the order eess-ts searches them.
fn callback_bodies(call: &CallExpression) -> Vec<Body> {
    let (mut plain, mut wrapped) = (Vec::new(), Vec::new());
    for argument in &call.arguments {
        let Some(raw) = argument.as_expression() else {
            continue;
        };
        let value = through(raw);
        let behind = !std::ptr::eq(value, raw);
        if let Some(body) = function_body(value, !behind) {
            if let Some(body) = body {
                if behind {
                    wrapped.push(body)
                } else {
                    plain.push(body)
                }
            }
        } else if let Expression::ObjectExpression(object) = value {
            object_callbacks(object, 0, behind, &mut plain, &mut wrapped);
        }
    }
    let mut ordered: Vec<Body> = plain.iter().filter(|b| b.is_arg).copied().collect();
    ordered.extend(plain.iter().filter(|b| !b.is_arg));
    ordered.extend(wrapped);
    ordered
}

impl Pass<'_> {
    fn text(&self, span: Span) -> &str {
        text_of(self.source, span)
    }
    fn line(&self, offset: u32) -> u32 {
        self.line_starts.partition_point(|&start| start <= offset) as u32
    }
    fn hit(&mut self, span: Span, rank: u8) {
        self.hit_at(span.start, span.end, rank);
    }
    fn hit_at(&mut self, start: u32, end: u32, rank: u8) {
        let line = self.line(start);
        self.hits.push(Hit {
            start,
            end,
            line,
            rank,
        });
    }
    fn property_matches(
        &self,
        it: &ObjectProperty,
        name: &Text,
        value: &Option<PropertyValue>,
    ) -> bool {
        if it.kind != PropertyKind::Init || it.method || it.shorthand {
            return false;
        }
        let key = match &it.key {
            PropertyKey::StaticStringLiteral(s) => s.value.as_str().unwrap_or_default().to_string(),
            PropertyKey::StaticIdentifier(_)
            | PropertyKey::PrivateIdentifier(_)
            | PropertyKey::StaticNumericLiteral(_) => self.text(it.key.span()).to_string(),
            _ => return false,
        };
        if !name.is(&key) {
            return false;
        }
        match value {
            None => true,
            Some(PropertyValue::Bool(wanted)) => {
                matches!(&it.value, Expression::BooleanLiteral(b) if b.value == *wanted)
            }
            Some(PropertyValue::Number(wanted)) => {
                matches!(&it.value, Expression::NumericLiteral(n) if n.value == *wanted)
            }
            Some(PropertyValue::Str(wanted)) => {
                matches!(&it.value, Expression::StringLiteral(s) if s.value.as_str() == Some(wanted.as_str()))
            }
            Some(PropertyValue::Pattern(regex)) => regex.is_match(self.text(it.value.span())),
        }
    }
}

impl Pass<'_> {
    /// What an `expression()` matcher reads of a node besides whether it matches: its span, whether
    /// it holds statements or members, whether it is JSX text, and the first and last of each list
    /// it holds.
    fn note_shape(&mut self, kind: AstKind) {
        let span = kind.span();
        // A parameter list with its parentheses, a type with its colon and a template's text
        // without its delimiters are no nodes to eess-ts.
        if !matches!(
            kind,
            AstKind::FormalParameters(_)
                | AstKind::TSTypeAnnotation(_)
                | AstKind::TemplateElement(_)
        ) {
            self.spans.push((span.start, span.end));
        }
        let mut list = |first: Option<Span>, last: Option<Span>| {
            if let (Some(first), Some(last)) = (first, last) {
                self.lists.push((first.start, last.end));
            }
        };
        if matches!(
            kind,
            AstKind::Program(_)
                | AstKind::FunctionBody(_)
                | AstKind::BlockStatement(_)
                | AstKind::ClassBody(_)
                | AstKind::ObjectExpression(_)
                | AstKind::TSInterfaceBody(_)
                | AstKind::TSEnumBody(_)
                | AstKind::SwitchCase(_)
                | AstKind::TSModuleBlock(_)
                | AstKind::TSTypeLiteral(_)
                | AstKind::StaticBlock(_)
        ) {
            self.containers.insert((span.start, span.end));
        }
        if let AstKind::JSXText(_) = kind {
            self.jsx_texts.push((span.start, span.end));
        }
        match kind {
            AstKind::CallExpression(it) => list(
                it.arguments.first().map(GetSpan::span),
                it.arguments.last().map(GetSpan::span),
            ),
            AstKind::NewExpression(it) => list(
                it.arguments.first().map(GetSpan::span),
                it.arguments.last().map(GetSpan::span),
            ),
            AstKind::ArrayExpression(it) => list(
                it.elements.first().map(GetSpan::span),
                it.elements.last().map(GetSpan::span),
            ),
            AstKind::ObjectExpression(it) => list(
                it.properties.first().map(GetSpan::span),
                it.properties.last().map(GetSpan::span),
            ),
            AstKind::FormalParameters(it) => list(
                it.items.first().map(|p| p.span),
                it.rest
                    .as_ref()
                    .map(|r| r.span)
                    .or(it.items.last().map(|p| p.span)),
            ),
            AstKind::FunctionBody(it) => list(
                it.statements.first().map(GetSpan::span),
                it.statements.last().map(GetSpan::span),
            ),
            AstKind::BlockStatement(it) => list(
                it.body.first().map(GetSpan::span),
                it.body.last().map(GetSpan::span),
            ),
            _ => {}
        }
    }

    /// A node the matcher looks for, as a hit at its rank; a call asked about keeps its callbacks.
    fn match_node(&mut self, kind: AstKind) {
        match kind {
            AstKind::CallExpression(it) => {
                if self.wanted.contains(&(it.span.start, it.span.end)) {
                    self.callbacks
                        .insert((it.span.start, it.span.end), callback_bodies(it));
                }
                if let Matcher::Call(text) = self.matcher
                    && text.is(&normalize(self.text(it.callee.span())))
                {
                    self.hit(it.span, 0);
                }
            }
            AstKind::ImportExpression(it) => {
                if matches!(self.matcher, Matcher::Call(text) if text.is("import")) {
                    self.hit(it.span, 0);
                }
            }
            AstKind::StaticMemberExpression(_) | AstKind::PrivateFieldExpression(_) => {
                let span = kind.span();
                if matches!(self.matcher, Matcher::Access(text) if text.is(&normalize(self.text(span))))
                {
                    self.hit(span, 0);
                }
            }
            AstKind::NewExpression(it) => {
                if matches!(self.matcher, Matcher::New(text) if text.is(self.text(it.callee.span())))
                {
                    self.hit(it.span, 0);
                }
            }
            AstKind::ObjectProperty(it) => {
                if let Matcher::Property { name, value } = self.matcher
                    && self.property_matches(it, name, value)
                {
                    self.hit(it.span, 0);
                }
            }
            AstKind::TSAsExpression(it) => {
                if let Matcher::TypeAssertion { allow_const } = self.matcher {
                    let is_const = matches!(&it.type_annotation, TSType::TSTypeReference(r) if matches!(&r.type_name, TSTypeName::IdentifierReference(id) if id.name.as_str() == "const"));
                    if !(*allow_const && is_const) {
                        self.hit(it.span, 0);
                    }
                }
            }
            AstKind::TSTypeAssertion(it) => {
                if matches!(self.matcher, Matcher::TypeAssertion { .. }) {
                    self.hit(it.span, 1);
                }
            }
            AstKind::TSNonNullExpression(it) => {
                if matches!(self.matcher, Matcher::NonNull) {
                    self.hit(it.span, 0);
                }
            }
            _ => self.match_jsx(kind),
        }
    }

    /// A JSX node the matcher looks for: an element by its name, a member expression, or a text
    /// (JSX text, or a container a plain string fills).
    fn match_jsx(&mut self, kind: AstKind) {
        match kind {
            AstKind::JSXMemberExpression(it) => {
                if matches!(self.matcher, Matcher::Access(text) if text.is(self.text(it.span))) {
                    self.hit(it.span, 0);
                }
            }
            AstKind::JSXElement(it) => {
                if let Matcher::JsxElement(text) = self.matcher
                    && text.is(self.text(it.opening_element.name.span()))
                {
                    self.hit(it.span, u8::from(it.closing_element.is_none()));
                }
                if matches!(self.matcher, Matcher::JsxText) {
                    self.note_jsx_children(&it.children);
                }
            }
            AstKind::JSXFragment(it) => {
                if matches!(self.matcher, Matcher::JsxText) {
                    self.note_jsx_children(&it.children);
                }
            }
            AstKind::JSXText(it) => {
                if matches!(self.matcher, Matcher::JsxText) {
                    let raw = self.text(it.span);
                    let trimmed = raw.trim_start();
                    if !trimmed.is_empty() {
                        let start = it.span.start + (raw.len() - trimmed.len()) as u32;
                        self.hit_at(start, it.span.end, 0);
                    }
                }
            }
            AstKind::JSXExpressionContainer(it)
                if matches!(self.matcher, Matcher::JsxText)
                    && self.jsx_children.contains(&(it.span.start, it.span.end)) =>
            {
                let plain = match &it.expression {
                    JSXExpression::StringLiteral(_) => true,
                    JSXExpression::TemplateLiteral(t) => t.expressions.is_empty(),
                    _ => false,
                };
                if plain {
                    self.hit(it.span, 1);
                }
            }
            _ => {}
        }
    }

    /// The expression containers among a JSX element's or fragment's children: the ones a JSX
    /// text matcher reads.
    fn note_jsx_children(&mut self, children: &[JSXChild]) {
        for child in children {
            if let JSXChild::ExpressionContainer(c) = child {
                self.jsx_children.insert((c.span.start, c.span.end));
            }
        }
    }
}

impl<'a> Visit<'a> for Pass<'_> {
    fn enter_node(&mut self, kind: AstKind<'a>) {
        if matches!(self.matcher, Matcher::Expression(_)) {
            self.note_shape(kind);
        }
        self.match_node(kind);
    }
}

/// What a search of one file found: the matches, and the callbacks of the calls asked about.
pub struct Searched {
    /// The matches, by rank, each rank in source order.
    hits: Vec<Hit>,
    callbacks: HashMap<(u32, u32), Vec<Body>>,
    broad: Option<BroadIndex>,
}

/// Where a condition looks: a span, and whether it is a block (searched below itself only).
struct Root {
    start: u32,
    end: u32,
    block: bool,
}

impl Searched {
    /// The matches strictly inside a root, in the order eess-ts lists them, and the root's
    /// own match if it is one.
    fn hits_under(&self, root: &Root) -> (Vec<&Hit>, Option<&Hit>) {
        let from = self.hits.partition_point(|h| h.start < root.start);
        let mut inside: Vec<&Hit> = Vec::new();
        let mut own = None;
        for hit in self.hits[from..]
            .iter()
            .take_while(|h| h.start < root.end.max(root.start + 1))
        {
            if hit.end > root.end {
                continue;
            }
            if hit.start == root.start && hit.end == root.end {
                if !root.block {
                    own = Some(hit);
                }
                continue;
            }
            inside.push(hit);
        }
        inside.sort_by_key(|h| h.rank);
        (inside, own)
    }
}

pub fn search(
    path: &str,
    source: &str,
    matcher: &Matcher,
    wanted: &HashSet<(u32, u32)>,
) -> Searched {
    let mut line_starts = vec![0u32];
    line_starts.extend(
        source
            .bytes()
            .enumerate()
            .filter(|(_, b)| *b == b'\n')
            .map(|(i, _)| i as u32 + 1),
    );
    let allocator = Allocator::default();
    let mut pass = Pass {
        source,
        line_starts: &line_starts,
        matcher,
        wanted,
        hits: Vec::new(),
        callbacks: HashMap::new(),
        jsx_children: HashSet::new(),
        spans: Vec::new(),
        lists: Vec::new(),
        containers: HashSet::new(),
        jsx_texts: Vec::new(),
    };
    if matches!(matcher, Matcher::Expression(_) | Matcher::Comment(_)) {
        let (parsed, tokens) = crate::reader::json::parse_with_tokens(&allocator, source, path);
        pass.visit_program(&parsed.program);
        let mut tokens: Vec<(u32, u32)> = tokens.into_iter().filter(|(s, e)| e > s).collect();
        // `</` is one token to eess-ts.
        let mut joined: Vec<(u32, u32)> = Vec::with_capacity(tokens.len());
        for token in tokens.drain(..) {
            match joined.last_mut() {
                Some(last)
                    if last.1 == token.0
                        && &source[last.0 as usize..last.1 as usize] == "<"
                        && &source[token.0 as usize..token.1 as usize] == "/" =>
                {
                    last.1 = token.1
                }
                _ => joined.push(token),
            }
        }
        let mut tokens = joined;
        let comments: Vec<(u32, u32)> = parsed
            .program
            .comments
            .iter()
            .map(|c| (c.span.start, c.span.end))
            .collect();
        let mut spans = std::mem::take(&mut pass.spans);
        // A run of JSX text starts at its first character that is not white space.
        let texts: HashSet<(u32, u32)> = pass.jsx_texts.iter().copied().collect();
        let trimmed = |(start, end): (u32, u32)| {
            let raw = &source[start as usize..end as usize];
            (start + (raw.len() - raw.trim_start().len()) as u32, end)
        };
        for token in tokens.iter_mut().filter(|t| texts.contains(t)) {
            *token = trimmed(*token);
        }
        tokens.retain(|(s, e)| e > s);
        for span in spans.iter_mut().filter(|s| texts.contains(s)) {
            *span = trimmed(*span);
        }
        spans.retain(|(s, e)| e > s);
        // A list of elements is a node of its own to eess-ts, ending after a trailing comma.
        let mut braced: HashSet<(u32, u32)> = HashSet::new();
        for (start, end) in std::mem::take(&mut pass.lists) {
            let next = tokens.partition_point(|t| t.0 < end);
            let end = match tokens.get(next) {
                Some(t) if &source[t.0 as usize..t.1 as usize] == "," => t.1,
                _ => end,
            };
            // A list written between braces holds statements or members: a body.
            let before = tokens.partition_point(|t| t.0 < start);
            if before > 0
                && &source[tokens[before - 1].0 as usize..tokens[before - 1].1 as usize] == "{"
            {
                pass.containers.insert((start, end));
                braced.insert((start, end));
            }
            spans.push((start, end));
        }
        spans.sort_by_key(|s| (s.0, std::cmp::Reverse(s.1)));
        // A comment alone at the start of its line, directly in a body, is a node to eess-ts.
        let bytes = source.as_bytes();
        let mut open: Vec<(u32, u32)> = Vec::new();
        let mut next_span = 0;
        let mut comment_nodes: Vec<(u32, u32)> = Vec::new();
        let mut after_list: HashMap<(u32, u32), (u32, u32)> = HashMap::new();
        for &(start, end) in &comments {
            while next_span < spans.len() && spans[next_span].0 <= start {
                while open.last().is_some_and(|o| o.1 <= spans[next_span].0) {
                    open.pop();
                }
                open.push(spans[next_span]);
                next_span += 1;
            }
            while open.last().is_some_and(|o| o.1 <= start) {
                open.pop();
            }
            let line_start = bytes[..start as usize]
                .iter()
                .rposition(|b| *b == b'\n')
                .map_or(0, |i| i + 1);
            let first_on_line = bytes[line_start..start as usize]
                .iter()
                .all(u8::is_ascii_whitespace);
            let alone = bytes[end as usize..]
                .iter()
                .take_while(|b| **b != b'\n')
                .all(u8::is_ascii_whitespace)
                || source[end as usize..]
                    .trim_start_matches([' ', '\t'])
                    .starts_with("/*")
                || source[end as usize..]
                    .trim_start_matches([' ', '\t'])
                    .starts_with("//");
            let body = open
                .last()
                .filter(|o| o.1 >= end && pass.containers.contains(o));
            if first_on_line
                && alone
                && let Some(body) = body
            {
                if let Some(list) = list_it_leads(&spans, &braced, (start, end), *body) {
                    after_list.insert((start, end), list);
                }
                comment_nodes.push((start, end));
            }
        }
        spans.extend(comment_nodes);
        spans.sort_by_key(|s| (s.0, std::cmp::Reverse(s.1)));
        let callbacks = std::mem::take(&mut pass.callbacks);
        return Searched {
            hits: Vec::new(),
            callbacks,
            broad: Some(BroadIndex {
                line_starts,
                spans,
                tokens,
                comments,
                after_list,
            }),
        };
    }
    let parsed = crate::reader::json::parse(&allocator, source, path);
    pass.visit_program(&parsed.program);
    let mut hits = std::mem::take(&mut pass.hits);
    hits.sort_by_key(|h| (h.start, std::cmp::Reverse(h.end)));
    Searched {
        hits,
        callbacks: std::mem::take(&mut pass.callbacks),
        broad: None,
    }
}

/// A node's start and end.
type Spanned = (u32, u32);

/// The list a comment node leads, where eess-ts walks that list before the comment.
///
/// A comment alone on its line before a body's first statement or member is a child of the body's
/// list, and the list, a node of its own, starts at its first element: after the comment. eess-ts
/// walks a node before its children, so a match on the list comes before a match on the comment
/// (`findMatchesBroad` keeps walk order). Only while the list's span is its own: where an element
/// has the same span, the match kept of that tie is the last walked (bug 0322), the element, which
/// comes after the comment as the source does.
fn list_it_leads(
    spans: &[Spanned],
    braced: &HashSet<Spanned>,
    comment: Spanned,
    body: Spanned,
) -> Option<Spanned> {
    let next = spans.partition_point(|s| s.0 < comment.1);
    let list = *spans.get(next)?;
    let alone = spans.get(next + 1) != Some(&list);
    (braced.contains(&list) && list.1 <= body.1 && alone).then_some(list)
}

/// What the broad matchers need of a file: every node span, every token, every comment.
pub struct BroadIndex {
    line_starts: Vec<u32>,
    spans: Vec<(u32, u32)>,
    tokens: Vec<(u32, u32)>,
    comments: Vec<(u32, u32)>,
    /// The comment nodes eess-ts walks after the list they lead, each with that list.
    after_list: HashMap<Spanned, Spanned>,
}

impl BroadIndex {
    fn line(&self, offset: u32) -> u32 {
        self.line_starts.partition_point(|&start| start <= offset) as u32
    }
    /// `expression()`: the innermost spans under a root whose text matches, in source order;
    /// the root itself only when nothing inside it matched.
    fn expression(
        &self,
        source: &str,
        text: &Text,
        root: &Root,
    ) -> (Vec<Spanned>, Option<Spanned>) {
        let mut candidates: Vec<(u32, u32)> = Vec::new();
        let within = |s: u32, e: u32| {
            s >= root.start && e <= root.end && !(s == root.start && e == root.end)
        };
        let from = self.spans.partition_point(|s| s.0 < root.start);
        candidates.extend(
            self.spans[from..]
                .iter()
                .take_while(|s| s.0 < root.end)
                .filter(|s| within(s.0, s.1)),
        );
        let from = self.tokens.partition_point(|s| s.0 < root.start);
        candidates.extend(
            self.tokens[from..]
                .iter()
                .take_while(|s| s.0 < root.end)
                .filter(|s| within(s.0, s.1)),
        );
        candidates.sort_by_key(|s| (s.0, std::cmp::Reverse(s.1)));
        candidates.dedup();
        let matching: Vec<(u32, u32)> = candidates
            .into_iter()
            .filter(|s| text.within(&source[s.0 as usize..s.1 as usize]))
            .collect();
        // Innermost only: a span with another matching span inside it is left out.
        let mut kept = Vec::new();
        for (i, m) in matching.iter().enumerate() {
            let holds_another = matching
                .iter()
                .enumerate()
                .any(|(j, o)| j != i && o.0 >= m.0 && o.1 <= m.1);
            if !holds_another {
                kept.push(*m);
            }
        }
        // In eess-ts's walk order: a comment leading a list right after the list.
        if !self.after_list.is_empty() {
            kept.sort_by_key(|s| match self.after_list.get(s) {
                Some(list) => (list.0, std::cmp::Reverse(list.1), true),
                None => (s.0, std::cmp::Reverse(s.1), false),
            });
        }
        let own = (!root.block
            && kept.is_empty()
            && text.within(&source[root.start as usize..root.end as usize]))
        .then_some((root.start, root.end));
        (kept, own)
    }
    /// The end of the token before `offset`, where a node starting there has its trivia begin.
    fn full_start(&self, offset: u32) -> u32 {
        let at = self.tokens.partition_point(|t| t.0 < offset);
        if at == 0 { 0 } else { self.tokens[at - 1].1 }
    }
    /// `comment()`: the comments attached to a root or to anything in it, in source order, by
    /// where each starts.
    fn comments(&self, source: &str, text: &Text, root: &Root) -> Vec<u32> {
        let bytes = source.as_bytes();
        let mut found: Vec<u32> = Vec::new();
        let from = self.tokens.partition_point(|t| t.0 < root.start);
        for token in self.tokens[from..].iter().take_while(|t| t.0 < root.end) {
            // Leading: the comments before the token, after the first line break since the
            // token before it (all of them at the top of the file).
            let pos = self.full_start(token.0);
            let mut collecting = pos == 0;
            let mut at = pos;
            let first = self.comments.partition_point(|c| c.0 < pos);
            for comment in self.comments[first..].iter().take_while(|c| c.0 < token.0) {
                if bytes[at as usize..comment.0 as usize]
                    .iter()
                    .any(|b| *b == b'\n' || *b == b'\r')
                {
                    collecting = true;
                }
                if collecting {
                    found.push(comment.0);
                }
                at = comment.1;
            }
            // Trailing: the comments after the token on its own line.
            let mut at = token.1;
            let first = self.comments.partition_point(|c| c.0 < token.1);
            for comment in &self.comments[first..] {
                let between = &bytes[at as usize..comment.0 as usize];
                if between
                    .iter()
                    .any(|b| !matches!(b, b' ' | b'\t' | 0x0b | 0x0c))
                {
                    break;
                }
                found.push(comment.0);
                at = comment.1;
            }
        }
        found.sort_unstable();
        found.dedup();
        found
            .into_iter()
            .filter(|&start| {
                let end = self.comments[self.comments.partition_point(|c| c.0 < start)].1;
                text.within(&source[start as usize..end as usize])
            })
            .collect()
    }
}

// ─── Judging ─────────────────────────────────────────────────────────────────

/// A finding about a call, before the rule's own fields are added.
pub struct Reported {
    pub element: String,
    pub line: u32,
    pub message: String,
    /// What a baseline knows the finding by, where eess-ts gives it one (`identifyMatches`).
    pub identity: Option<String>,
}

impl Matcher {
    /// What kind of node a match is, by its rank, where this engine tells it apart.
    fn kind(&self) -> crate::match_identity::NodeKind {
        use crate::match_identity::NodeKind;
        match self {
            Matcher::Call(_) => NodeKind::Call,
            Matcher::Access(_) => NodeKind::Access,
            Matcher::New(_) => NodeKind::New,
            Matcher::TypeAssertion { .. } => NodeKind::TypeAssertion,
            Matcher::NonNull => NodeKind::NonNull,
            Matcher::JsxElement(_) => NodeKind::Jsx,
            Matcher::JsxText => NodeKind::JsxText,
            Matcher::Property { .. } | Matcher::Expression(_) | Matcher::Comment(_) => {
                NodeKind::Unknown
            }
        }
    }
}

/// Judge one condition over the selected calls of one file, in order.
pub fn judge(
    cond: &CallCond,
    path: &str,
    source: &str,
    calls: &[&CallFact],
    identify: Option<usize>,
    asked: &std::sync::atomic::AtomicBool,
    frames: &[crate::rest::FrameSpan],
) -> Vec<Reported> {
    let mut out = Vec::new();
    let mut report = |call: &CallFact, message: String, identity: Option<String>| {
        out.push(Reported {
            element: call.identified(source, identify, false),
            line: call.line,
            message,
            identity,
        })
    };
    match cond {
        CallCond::NotExist => {
            for call in calls {
                report(
                    call,
                    format!(
                        "{} should not exist",
                        call.identified(source, identify, true)
                    ),
                    None,
                );
            }
        }
        CallCond::Properties { names, forbidden } => {
            let quoted = names
                .iter()
                .map(|n| format!("\"{n}\""))
                .collect::<Vec<_>>()
                .join(", ");
            for call in calls {
                let shown = call.identified(source, identify, true);
                let objects = call.args.iter().filter_map(|a| match &a.kind {
                    ArgKind::Object(properties) => Some(properties),
                    _ => None,
                });
                if *forbidden {
                    for properties in objects {
                        for name in names.iter().filter(|n| properties.contains(n)) {
                            report(
                                call,
                                format!("{shown} argument has forbidden property \"{name}\""),
                                None,
                            );
                        }
                    }
                } else if !objects.into_iter().any(|properties| {
                    !properties.is_empty() && names.iter().all(|n| properties.contains(n))
                }) {
                    report(
                        call,
                        format!("{shown} has no argument with properties {quoted}"),
                        None,
                    );
                }
            }
        }
        CallCond::HostContaining {
            matcher,
            described,
            forbidden,
        } => {
            // The candidates were named from this text's walk; it builds again as it did then.
            let Ok(tree) = crate::ts_kinds::file_tree(path, source) else {
                return out;
            };
            // `getStartLineNumber()`: TypeScript's line breaks are `\r\n`, `\n`, `\r`, U+2028, U+2029.
            let line = |i: usize| {
                let at = (tree.nodes[i].start as usize).min(source.len());
                let before = source.get(..at).unwrap_or_default();
                before
                    .char_indices()
                    .filter(|&(k, c)| {
                        matches!(c, '\n' | '\u{2028}' | '\u{2029}')
                            || (c == '\r' && before.as_bytes().get(k + 1) != Some(&b'\n'))
                    })
                    .count() as u32
                    + 1
            };
            for call in calls {
                if !call.args.is_empty() {
                    asked.store(true, std::sync::atomic::Ordering::Relaxed);
                }
                let found: Vec<(Vec<usize>, Option<usize>)> = call
                    .args
                    .iter()
                    .filter_map(|a| {
                        crate::host_view::candidates(&tree, &matcher.kinds, a.start, a.end)
                    })
                    .map(|(inner, own)| {
                        (
                            inner
                                .into_iter()
                                .filter(|&i| matcher.holds(path, i))
                                .collect(),
                            own.filter(|&i| matcher.holds(path, i)),
                        )
                    })
                    .collect();
                let shown = call.identified(source, identify, true);
                if *forbidden {
                    let element = call.identified(source, identify, false);
                    let scope = format!("{element} :: {described}");
                    let mut ids =
                        crate::match_identity::Identities::new("call-argument", path, &scope);
                    for i in found
                        .iter()
                        .flat_map(|(inner, _)| inner.iter().copied())
                        .chain(found.iter().filter_map(|(_, own)| *own))
                    {
                        let identity = ids.next(Some(&tree.element_name(i)));
                        report(
                            call,
                            format!("{shown} argument contains {described} at line {}", line(i)),
                            identity,
                        );
                    }
                } else if !found
                    .iter()
                    .any(|(inner, own)| !inner.is_empty() || own.is_some())
                {
                    report(
                        call,
                        format!("{shown} has no argument containing {described}"),
                        None,
                    );
                }
            }
        }
        CallCond::Containing {
            matcher,
            described,
            callbacks,
            forbidden,
        } => {
            let wanted: HashSet<(u32, u32)> = if *callbacks {
                calls.iter().map(|c| (c.start, c.end)).collect()
            } else {
                HashSet::new()
            };
            let searched = search(path, source, matcher, &wanted);
            // The matches under a root, in eess-ts's order, each by its line and the node
            // `getElementName` names it by (`identifyMatches`): a broad match by its node (the
            // root itself when it is the match), a comment by the node it is trivia of in a
            // search from the root, a property by its `PropertyAssignment`, any other match by
            // the declarations around it, else its kind. `None` where this engine cannot name it.
            let kind = matcher.kind();
            let named_hit = |hit: &Hit| match matcher.as_ref() {
                Matcher::Property { .. } => {
                    crate::match_identity::property_match_name(path, source, hit.start, hit.end)
                }
                _ => crate::match_identity::scope_around(frames, hit.start, hit.end)
                    .or_else(|| kind.name(hit.rank).map(str::to_string)),
            };
            type Named = (u32, Option<String>);
            let located = |root: &Root, named: bool| -> (Vec<Named>, Option<Named>) {
                let name = |f: &dyn Fn() -> Option<String>| if named { f() } else { None };
                match (matcher.as_ref(), &searched.broad) {
                    (Matcher::Expression(text), Some(index)) => {
                        let (inside, own) = index.expression(source, text, root);
                        (
                            inside
                                .iter()
                                .map(|&(s, e)| {
                                    let n = name(&|| {
                                        crate::match_identity::broad_match_name(path, source, s, e)
                                    });
                                    (index.line(s), n)
                                })
                                .collect(),
                            own.map(|(s, e)| {
                                let n =
                                    name(&|| crate::match_identity::root_name(path, source, s, e));
                                (index.line(s), n)
                            }),
                        )
                    }
                    (Matcher::Comment(text), Some(index)) => (
                        index
                            .comments(source, text, root)
                            .into_iter()
                            .map(|c| {
                                let n = name(&|| {
                                    crate::match_identity::comment_name_from_root(
                                        path, source, c, root.start, root.end,
                                    )
                                });
                                (index.line(c), n)
                            })
                            .collect(),
                        None,
                    ),
                    _ => {
                        let (inside, own) = searched.hits_under(root);
                        (
                            inside
                                .into_iter()
                                .map(|h| (h.line, name(&|| named_hit(h))))
                                .collect(),
                            own.map(|h| (h.line, name(&|| named_hit(h)))),
                        )
                    }
                }
            };
            for call in calls {
                let roots: Vec<Root> = if *callbacks {
                    searched
                        .callbacks
                        .get(&(call.start, call.end))
                        .map_or(Vec::new(), |bodies| {
                            bodies
                                .iter()
                                .map(|b| Root {
                                    start: b.start,
                                    end: b.end,
                                    block: b.block,
                                })
                                .collect()
                        })
                } else {
                    call.args
                        .iter()
                        .map(|a| Root {
                            start: a.start,
                            end: a.end,
                            block: false,
                        })
                        .collect()
                };
                if !roots.is_empty() {
                    // Each root is tested, or searched below: the matcher is asked.
                    asked.store(true, std::sync::atomic::Ordering::Relaxed);
                }
                let shown = call.identified(source, identify, true);
                if *forbidden {
                    let found: Vec<(Vec<Named>, Option<Named>)> =
                        roots.iter().map(|r| located(r, true)).collect();
                    let verb = if *callbacks {
                        "has callback containing"
                    } else {
                        "argument contains"
                    };
                    // `identifyMatches('call-callback' | 'call-argument', …)`: each match by its
                    // name, under the call's name and the matcher, numbered across all the call's
                    // roots.
                    let element = call.identified(source, identify, false);
                    let scope = format!("{element} :: {described}");
                    let mut ids = crate::match_identity::Identities::new(
                        if *callbacks {
                            "call-callback"
                        } else {
                            "call-argument"
                        },
                        path,
                        &scope,
                    );
                    for (line, named) in found
                        .iter()
                        .flat_map(|(inside, _)| inside.iter())
                        .chain(found.iter().filter_map(|(_, own)| own.as_ref()))
                    {
                        let identity = ids.next(named.as_deref());
                        report(
                            call,
                            format!("{shown} {verb} {described} at line {line}"),
                            identity,
                        );
                    }
                } else {
                    let any = roots.iter().any(|root| {
                        let (inside, own) = located(root, false);
                        !inside.is_empty() || own.is_some()
                    });
                    if !any {
                        let words = if *callbacks {
                            "does not have a callback containing"
                        } else {
                            "has no argument containing"
                        };
                        report(call, format!("{shown} {words} {described}"), None);
                    }
                }
            }
        }
    }
    out
}
