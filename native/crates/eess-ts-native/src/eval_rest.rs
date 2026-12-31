//! The predicates and conditions beyond the first 22: the rest of `modules()` and `classes()`,
//! and `slices()`, `jsxElements()`, `types()` and `tsconfig()`.
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};

use serde_json::Value;

use crate::element_reads::{ElementRead, Of};
use crate::eval::{
    Body, Context, Finding, PathGlob, Registry, Rule, Units, args, base_name, glob_args, name,
    path_glob, quoted, steps, targets, under, verb,
};
use crate::jsre::JsRegex;
use crate::match_identity::{Identities, NodeKind};
use crate::project::File;
use crate::reader::Match;
use crate::rest::{Builtin, TextTest, ValueTest};
use crate::type_reads::TypeMatch;

/// One subject of a rule, inside its file.
#[derive(Clone, Copy)]
pub enum El {
    Module,
    Class(usize),
    Type(usize),
    Jsx(usize),
}

pub struct Pattern {
    regex: JsRegex,
    /// As `String(regex)` prints it.
    shown: String,
}

/// A pattern argument: a regular expression, or a string `new RegExp()` is given.
fn pattern(value: Option<&Value>) -> Result<Pattern, String> {
    let value = value.ok_or("a pattern was expected")?;
    if let Some(text) = value.as_str() {
        let source = if text.is_empty() {
            "(?:)".to_string()
        } else {
            text.replace('/', "\\/")
        };
        return Ok(Pattern {
            regex: JsRegex::new(text, "")?,
            shown: format!("/{source}/"),
        });
    }
    let source = value
        .get("regex")
        .and_then(Value::as_str)
        .ok_or("a pattern was expected")?;
    let flags = value.get("flags").and_then(Value::as_str).unwrap_or("");
    Ok(Pattern {
        regex: JsRegex::new(source, flags)?,
        shown: format!("/{source}/{flags}"),
    })
}

fn text_arg(a: &[Value], i: usize) -> Result<String, String> {
    a.get(i)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| "a string was expected".to_string())
}

fn strings(a: &[Value]) -> Vec<String> {
    a.iter()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect()
}

/// A text or a pattern, as a matcher function or an attribute test takes one.
fn text_test(value: Option<&Value>) -> Result<(TextTest, Option<String>), String> {
    let value = value.ok_or("a name or a pattern was expected")?;
    if let Some(text) = value.as_str() {
        return Ok((TextTest::Exact(text.to_string()), None));
    }
    let p = pattern(Some(value))?;
    Ok((TextTest::Regex(p.regex), Some(p.shown)))
}

/// One of eess-ts's matcher functions and how it words itself.
pub fn builtin_of(step: &Value) -> Result<(Builtin, String), String> {
    let a = args(step);
    let worded = |exact: &str, fuzzy: &str| -> Result<(TextTest, String), String> {
        let (test, shown) = text_test(a.first())?;
        let description = match (&test, shown) {
            (TextTest::Exact(text), _) => format!("{exact} '{text}'"),
            (_, Some(shown)) => format!("{fuzzy} {shown}"),
            _ => String::new(),
        };
        Ok((test, description))
    };
    match name(step) {
        "call" => worded("call to", "call matching").map(|(t, d)| (Builtin::Call(t), d)),
        "access" => worded("access to", "access matching").map(|(t, d)| (Builtin::Access(t), d)),
        "newExpr" => worded("new", "new matching").map(|(t, d)| (Builtin::New(t), d)),
        "expression" => {
            let (test, shown) = text_test(a.first())?;
            // The node set and the search for the innermost matches are the ones `functions()` uses.
            let (pattern, prune) =
                crate::fn_eval::expression_pattern(a.first().ok_or("a pattern was expected")?)?;
            let description = match (test, shown) {
                (TextTest::Exact(text), _) => format!("expression containing '{text}'"),
                (_, shown) => format!("expression matching {}", shown.unwrap_or_default()),
            };
            Ok((Builtin::Expression(pattern, prune), description))
        }
        "comment" => {
            let (test, shown) = text_test(a.first())?;
            Ok(match (test, shown) {
                (TextTest::Exact(text), _) => {
                    let description = format!("comment containing '{text}'");
                    (Builtin::Comment(TextTest::Contains(text)), description)
                }
                (test, shown) => (
                    Builtin::Comment(test),
                    format!("comment matching {}", shown.unwrap_or_default()),
                ),
            })
        }
        "property" => {
            let (test, shown) = text_test(a.first())?;
            let name_shown = match (&test, shown) {
                (TextTest::Exact(text), _) => format!("'{text}'"),
                (_, shown) => shown.unwrap_or_default(),
            };
            let (value, value_shown) = match a.get(1) {
                None | Some(Value::Null) => (None, String::new()),
                Some(Value::Bool(b)) => (Some(ValueTest::Bool(*b)), format!(" = {b}")),
                Some(Value::Number(n)) => {
                    let n = n.as_f64().unwrap_or_default();
                    (
                        Some(ValueTest::Number(n)),
                        format!(" = {}", crate::eval::js_number(n)),
                    )
                }
                Some(Value::String(s)) => (Some(ValueTest::Text(s.clone())), format!(" = {s}")),
                Some(other) => {
                    let p = pattern(Some(other))?;
                    (Some(ValueTest::Regex(p.regex)), format!(" = {}", p.shown))
                }
            };
            Ok((
                Builtin::Property { name: test, value },
                format!("property {name_shown}{value_shown}"),
            ))
        }
        "jsxElement" => {
            let (test, shown) = text_test(a.first())?;
            let description = match (&test, shown) {
                (TextTest::Exact(text), _) => format!("JSX element <{text}>"),
                (_, shown) => format!("JSX element matching {}", shown.unwrap_or_default()),
            };
            Ok((Builtin::JsxElement(test), description))
        }
        "jsxText" => Ok((Builtin::JsxText, "JSX text content".to_string())),
        "typeAssertion" => {
            let allow_const = a
                .first()
                .and_then(|o| o.get("allowConst"))
                .and_then(Value::as_bool)
                .unwrap_or(true);
            Ok((
                Builtin::TypeAssertion { allow_const },
                "type assertion".to_string(),
            ))
        }
        "nonNullAssertion" => Ok((Builtin::NonNull, "non-null assertion".to_string())),
        other => Err(format!("matcher `{other}` is not ported")),
    }
}

// ─── Type matchers: over what TypeScript's checker answers ──────────────────

/// A condition or predicate's type matcher, as the plan records it ([`TypeMatch::of`]).
fn type_matcher(value: Option<&Value>) -> Result<TypeMatch, String> {
    let value = value.ok_or("a type matcher was expected")?;
    if steps(value).is_some_and(Vec::is_empty) {
        return Err("a type matcher with no calls".to_string());
    }
    TypeMatch::of(value)
}

// ─── Predicates ──────────────────────────────────────────────────────────────

pub enum AttrTest {
    Exact(String),
    Regex(JsRegex),
}

impl AttrTest {
    fn holds(&self, value: &str) -> bool {
        match self {
            AttrTest::Exact(wanted) => value == wanted,
            AttrTest::Regex(regex) => regex.is_match(value),
        }
    }
}

fn attr_test(value: Option<&Value>) -> Result<(AttrTest, String), String> {
    let value = value.ok_or("an attribute value was expected")?;
    if let Some(text) = value.as_str() {
        return Ok((AttrTest::Exact(text.to_string()), format!("\"{text}\"")));
    }
    let p = pattern(Some(value))?;
    Ok((AttrTest::Regex(p.regex), p.shown))
}

pub enum RestPred {
    /// A method, constructor or accessor (not a property holding a function) above a complexity.
    MemberComplexity(u32),
    /// More methods than this, as `getMethods()` counts them.
    MoreMethods(u32),
    /// More code lines than this (`haveMoreLinesThan`: `linesOfCode(cls)`, as `maxClassLines` counts).
    MoreLines(u32),
    PathMatching(PathGlob),
    ModuleName(JsRegex),
    ExportsSymbol(String),
    Name(JsRegex),
    NameStarts(String),
    NameEnds(String),
    Exported(bool),
    Extends(String),
    Implements(String),
    Decorator(String),
    DecoratorMatching(JsRegex),
    Abstract,
    MethodNamed(String),
    MethodMatching(JsRegex),
    PropertyNamed(String),
    Html(Vec<String>),
    Components(Vec<String>),
    WithAttribute(String),
    WithAttributeMatching(String, AttrTest),
    Interfaces,
    Aliases,
    /// `haveProperty(name)`: the checker's `getType().getProperty(name)`.
    TypeProperty(String, ElementRead),
    /// `havePropertyOfType(name, matcher)`: that property's type at the type.
    TypePropertyOfType(String, TypeMatch, ElementRead),
    /// `extendType(name)`: the clause's pattern, the word's, and what the checker resolves.
    ExtendType(String, JsRegex, JsRegex, ElementRead),
}

impl RestPred {
    /// The read of TypeScript's checker this predicate judges with, if any.
    pub(crate) fn element_read(&self) -> Option<&ElementRead> {
        match self {
            RestPred::TypeProperty(_, read)
            | RestPred::TypePropertyOfType(_, _, read)
            | RestPred::ExtendType(_, _, _, read) => Some(read),
            _ => None,
        }
    }
}

pub fn pred_of(head: &str, step: &Value) -> Result<(RestPred, String), String> {
    let a = args(step);
    let named = head != "modules";
    Ok(match (name(step), head) {
        ("havePathMatching", "modules") => (
            RestPred::PathMatching(path_glob(&text_arg(a, 0)?)?),
            format!("have path matching \"{}\"", text_arg(a, 0)?),
        ),
        ("haveNameMatching", "modules") => {
            let p = pattern(a.first())?;
            (
                RestPred::ModuleName(p.regex),
                format!("have name matching {}", p.shown),
            )
        }
        ("exportSymbolNamed", "modules") => (
            RestPred::ExportsSymbol(text_arg(a, 0)?),
            format!("export symbol named \"{}\"", text_arg(a, 0)?),
        ),
        ("haveNameMatching", _) if named => {
            let p = pattern(a.first())?;
            (
                RestPred::Name(p.regex),
                format!("have name matching {}", p.shown),
            )
        }
        ("haveNameStartingWith", _) if named => (
            RestPred::NameStarts(text_arg(a, 0)?),
            format!("have name starting with \"{}\"", text_arg(a, 0)?),
        ),
        ("haveNameEndingWith", _) if named => (
            RestPred::NameEnds(text_arg(a, 0)?),
            format!("have name ending with \"{}\"", text_arg(a, 0)?),
        ),
        ("areExported", "classes" | "types") => {
            (RestPred::Exported(true), "are exported".to_string())
        }
        ("areNotExported", "classes" | "types") => {
            (RestPred::Exported(false), "are not exported".to_string())
        }
        ("extend", "classes") => (
            RestPred::Extends(text_arg(a, 0)?),
            format!("extend \"{}\"", text_arg(a, 0)?),
        ),
        ("implement", "classes") => (
            RestPred::Implements(text_arg(a, 0)?),
            format!("implement \"{}\"", text_arg(a, 0)?),
        ),
        ("haveDecorator", "classes") => (
            RestPred::Decorator(text_arg(a, 0)?),
            format!("have decorator @{}", text_arg(a, 0)?),
        ),
        ("haveDecoratorMatching", "classes") => {
            let p = pattern(a.first())?;
            (
                RestPred::DecoratorMatching(p.regex),
                format!("have decorator matching {}", p.shown),
            )
        }
        ("areAbstract", "classes") => (RestPred::Abstract, "are abstract".to_string()),
        ("haveCyclomaticComplexity", "classes") => {
            let limit = crate::eval::count_arg(
                a.first().and_then(|o| o.get("greaterThan")),
                "haveCyclomaticComplexity() takes { greaterThan }",
            )?;
            (
                RestPred::MemberComplexity(limit),
                format!("have a method with cyclomatic complexity > {limit}"),
            )
        }
        ("haveMoreMethodsThan", "classes") => {
            let limit = crate::eval::count_arg(a.first(), "a count was expected")?;
            (
                RestPred::MoreMethods(limit),
                format!("have more than {limit} methods"),
            )
        }
        ("haveMoreLinesThan", "classes") => {
            let limit = crate::eval::count_arg(a.first(), "a count was expected")?;
            (
                RestPred::MoreLines(limit),
                format!("have more than {limit} lines"),
            )
        }
        ("haveMethodNamed" | "classHaveMethodNamed", "classes") => (
            RestPred::MethodNamed(text_arg(a, 0)?),
            format!("have method named \"{}\"", text_arg(a, 0)?),
        ),
        ("haveMethodMatching", "classes") => {
            let p = pattern(a.first())?;
            (
                RestPred::MethodMatching(p.regex),
                format!("have method matching {}", p.shown),
            )
        }
        ("havePropertyNamed", "classes") => (
            RestPred::PropertyNamed(text_arg(a, 0)?),
            format!("have property named \"{}\"", text_arg(a, 0)?),
        ),
        ("areHtmlElements", "jsxElements") => {
            let tags = strings(a);
            if tags.is_empty() {
                return Err(
                    "areHtmlElements() with no tag is a configuration error in eess-ts".to_string(),
                );
            }
            let wording = if tags.len() <= 5 {
                format!("are <{}> elements", tags.join(">, <"))
            } else {
                format!(
                    "are <{}> and {} more HTML elements",
                    tags[..5].join(">, <"),
                    tags.len() - 5
                )
            };
            (RestPred::Html(tags), wording)
        }
        ("areComponents", "jsxElements") => {
            let names = strings(a);
            let wording = match names.len() {
                0 => "are component elements".to_string(),
                1 => format!("are <{}> components", names[0]),
                _ => format!("are <{}> components", names.join(">, <")),
            };
            (RestPred::Components(names), wording)
        }
        ("withAttribute" | "jsxWithAttribute", "jsxElements") => (
            RestPred::WithAttribute(text_arg(a, 0)?),
            format!("have attribute \"{}\"", text_arg(a, 0)?),
        ),
        ("withAttributeMatching" | "jsxWithAttributeMatching", "jsxElements") => {
            let (test, shown) = attr_test(a.get(1))?;
            let attribute = text_arg(a, 0)?;
            let wording = format!("have attribute \"{attribute}\" matching {shown}");
            (RestPred::WithAttributeMatching(attribute, test), wording)
        }
        ("areInterfaces", "types") => (RestPred::Interfaces, "are interfaces".to_string()),
        ("areTypeAliases", "types") => (RestPred::Aliases, "are type aliases".to_string()),
        ("haveProperty", "types") => {
            let property = text_arg(a, 0)?;
            let read = ElementRead::predicate(name(step), Of::Property(property.clone()), 0);
            let wording = format!("have property \"{property}\"");
            (RestPred::TypeProperty(property, read), wording)
        }
        ("havePropertyOfType", "types") => {
            let property = text_arg(a, 0)?;
            let matcher = type_matcher(a.get(1))?;
            let read = crate::element_reads::read_for(
                name(step),
                Of::Property(property.clone()),
                Some(&matcher),
                true,
            );
            let wording = format!("have property \"{property}\" of matching type");
            (
                RestPred::TypePropertyOfType(property, matcher, read),
                wording,
            )
        }
        ("extendType", "types") => {
            let wanted = text_arg(a, 0)?;
            let escaped = escape_regex(&wanted);
            let clause = JsRegex::new(&format!("^{escaped}(\\b|$|<)"), "")?;
            let word = JsRegex::new(&format!("\\b{escaped}\\b"), "")?;
            let wording = format!("extend type \"{wanted}\"");
            let read = ElementRead::predicate(name(step), Of::Heritage, 0);
            (RestPred::ExtendType(wanted, clause, word, read), wording)
        }
        (other, _) => return Err(format!("predicate `{other}` is not ported for {head}()")),
    })
}

fn escape_regex(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if ".*+?^${}()|[]\\".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// The name a subject carries, as `getName()` gives it.
fn subject_name(file: &File, el: El) -> Option<&str> {
    match el {
        El::Module => None,
        El::Class(i) => file.facts.classes[i].name.as_deref(),
        El::Type(i) => Some(&file.facts.rest.types[i].name),
        El::Jsx(i) => Some(&file.facts.rest.jsx[i].name),
    }
}

fn is_html(tag: &str) -> bool {
    if tag.contains('.') {
        return false;
    }
    tag.chars()
        .next()
        .is_some_and(|c| c.to_lowercase().collect::<String>() == c.to_string())
}

/// ts-morph's `isExported()`: the `export` keyword, or a name the file exports that is the
/// declaration's symbol. Another declaration's own `export` (a const beside an interface of its
/// name, which share one symbol here) exports that declaration alone.
fn exported(file: &File, symbol: Option<u32>, keyword: bool) -> bool {
    keyword
        || symbol.is_some_and(|s| {
            file.facts
                .exports
                .iter()
                .any(|e| e.local == Some(s) && !e.declaration)
                || file.facts.assigned_exports.contains(&s)
        })
}

fn decorator_names(file: &File, decorator: &(String, Option<String>)) -> Vec<String> {
    let mut names = vec![decorator.0.clone()];
    if let Some(local) = &decorator.1
        && let Some(import) = file.facts.rest.imports.iter().find(|i| &i.local == local)
        && let Some(imported) = &import.imported
        && imported != local
        && imported != "default"
    {
        names.push(imported.clone());
    }
    names
}

/// What eess-ts throws reading the class chain of a class outside TypeScript's program
/// (`extendsByName`, `implementsByName`: `getBaseClass()` asks the checker for its type, finding
/// 5704).
const HERITAGE_OUTSIDE_PROGRAM: crate::rest::Thrown = crate::rest::Thrown {
    name: "TypeError",
    message: "Cannot read properties of undefined (reading 'flags')",
    subject: None,
};

pub(crate) fn holds(context: &Context, pred: &RestPred, file: &File, el: El) -> bool {
    let at = || context.world.at(&file.path);
    match pred {
        RestPred::PathMatching(glob) => context.matches_path(glob, &file.path, &file.path),
        RestPred::ModuleName(regex) => regex.is_match(base_name(&file.path)),
        RestPred::ExportsSymbol(wanted) => {
            let Some(at) = at() else { return false };
            let mut names = Vec::new();
            context
                .world
                .export_names(&at, &mut HashSet::new(), &mut names);
            names.iter().any(|n| n == wanted)
        }
        RestPred::Name(regex) => subject_name(file, el).is_some_and(|n| regex.is_match(n)),
        RestPred::NameStarts(prefix) => {
            subject_name(file, el).is_some_and(|n| n.starts_with(prefix.as_str()))
        }
        RestPred::NameEnds(suffix) => {
            subject_name(file, el).is_some_and(|n| n.ends_with(suffix.as_str()))
        }
        RestPred::Exported(wanted) => {
            let is = match el {
                El::Class(i) => exported(
                    file,
                    file.facts.classes[i].extra.symbol,
                    file.facts.classes[i].extra.export_keyword,
                ),
                El::Type(i) => exported(
                    file,
                    Some(file.facts.rest.types[i].symbol),
                    file.facts.rest.types[i].export_keyword,
                ),
                _ => false,
            };
            is == *wanted
        }
        RestPred::Extends(_) | RestPred::Implements(_)
            if matches!(el, El::Class(_))
                && context.throws_outside_program(&file.path, Some(HERITAGE_OUTSIDE_PROGRAM)) =>
        {
            false
        }
        RestPred::Extends(wanted) => match (el, at()) {
            (El::Class(i), Some(at)) => context.world.extends(&at, i, wanted),
            _ => false,
        },
        RestPred::Implements(wanted) => match (el, at()) {
            (El::Class(i), Some(at)) => context.world.implements(&at, i, wanted),
            _ => false,
        },
        RestPred::Decorator(wanted) => match el {
            El::Class(i) => file.facts.classes[i]
                .extra
                .decorators
                .iter()
                .any(|d| decorator_names(file, d).iter().any(|n| n == wanted)),
            _ => false,
        },
        RestPred::DecoratorMatching(regex) => match el {
            El::Class(i) => file.facts.classes[i]
                .extra
                .decorators
                .iter()
                .any(|d| decorator_names(file, d).iter().any(|n| regex.is_match(n))),
            _ => false,
        },
        RestPred::Abstract => matches!(el, El::Class(i) if file.facts.classes[i].extra.is_abstract),
        RestPred::MemberComplexity(limit) => {
            matches!(el, El::Class(i) if file.facts.classes[i].members.iter().any(|m| m.rank < 4 && m.complexity > *limit))
        }
        RestPred::MoreMethods(limit) => {
            matches!(el, El::Class(i) if file.facts.classes[i].methods > *limit)
        }
        RestPred::MoreLines(limit) => {
            matches!(el, El::Class(i) if {
                let class = &file.facts.classes[i];
                crate::eval::code_lines_between(&file.facts.code_lines, class.line, class.end_line) > *limit
            })
        }
        RestPred::MethodNamed(wanted) => {
            matches!(el, El::Class(i) if file.facts.classes[i].method_list.iter().any(|m| &m.name == wanted))
        }
        RestPred::MethodMatching(regex) => {
            matches!(el, El::Class(i) if file.facts.classes[i].method_list.iter().any(|m| regex.is_match(&m.name)))
        }
        RestPred::PropertyNamed(wanted) => {
            matches!(el, El::Class(i) if file.facts.classes[i].extra.properties.iter().any(|p| p == wanted))
        }
        RestPred::Html(tags) => {
            matches!(el, El::Jsx(i) if is_html(&file.facts.rest.jsx[i].name) && tags.contains(&file.facts.rest.jsx[i].name))
        }
        RestPred::Components(names) => {
            matches!(el, El::Jsx(i) if !is_html(&file.facts.rest.jsx[i].name) && (names.is_empty() || names.contains(&file.facts.rest.jsx[i].name)))
        }
        RestPred::WithAttribute(wanted) => {
            matches!(el, El::Jsx(i) if file.facts.rest.jsx[i].attributes.iter().any(|(n, _)| n == wanted))
        }
        RestPred::WithAttributeMatching(wanted, test) => match el {
            El::Jsx(i) => file.facts.rest.jsx[i]
                .attributes
                .iter()
                .find(|(n, _)| n == wanted)
                .and_then(|(_, v)| v.as_deref())
                .is_some_and(|v| test.holds(v)),
            _ => false,
        },
        RestPred::Interfaces => matches!(el, El::Type(i) if file.facts.rest.types[i].interface),
        RestPred::Aliases => matches!(el, El::Type(i) if !file.facts.rest.types[i].interface),
        // What TypeScript's checker answered (finding 4682): unanswered, each holds for every type,
        // as only the judgement that names the candidates sees it.
        RestPred::TypeProperty(_, read) => match el {
            El::Type(i) => read.holds(&file.path, i, |a| {
                matches!(a, crate::element_reads::Answer::Property(Some(_)))
            }),
            _ => false,
        },
        RestPred::TypePropertyOfType(_, matcher, read) => match el {
            El::Type(i) => read.holds(&file.path, i, |a| {
                matches!(a, crate::element_reads::Answer::Property(Some(t)) if matcher.holds(t))
            }),
            _ => false,
        },
        RestPred::ExtendType(wanted, clause, word, read) => match el {
            El::Type(i) => read.holds(&file.path, i, |a| {
                matches!(a, crate::element_reads::Answer::Heritage(h)
                    if crate::element_reads::extends(h, wanted, clause, word))
            }),
            _ => false,
        },
    }
}

// ─── Conditions ──────────────────────────────────────────────────────────────

/// What a security rule looks for in a class: a global, however it is reached.
pub enum GlobalSource {
    Call(&'static str),
    FunctionConstructor,
    ProcessEnv,
    Console,
}

/// The sites inside a class's code, in `searchClassBody`'s order: region by region, and in a
/// region every node of the matcher's first kind before any of its second.
fn class_sites<'f>(
    file: &'f File,
    class: usize,
    sites: Vec<(u8, &'f crate::reader::Site)>,
) -> Vec<&'f crate::reader::Site> {
    let mut out: Vec<&crate::reader::Site> = Vec::new();
    for region in &file.facts.classes[class].extra.regions {
        let mut found: Vec<&(u8, &crate::reader::Site)> = sites
            .iter()
            .filter(|(_, s)| s.pos >= region.start && s.end <= region.end && s.end >= s.pos)
            .collect();
        found.sort_by_key(|(rank, s)| (*rank, s.pos));
        for (_, site) in found {
            if !out.iter().any(|seen| std::ptr::eq(*seen, *site)) {
                out.push(site);
            }
        }
    }
    out
}

pub enum RestCond {
    ResideInFile(String, PathGlob),
    ResideInFolder(String, PathGlob),
    NameMatching(Pattern),
    BeExported,
    NotExist,
    TypeImportsOnly {
        globs: Vec<String>,
        matchers: Vec<crate::eval::Target>,
    },
    NoAliasedImports,
    DefaultExport(bool),
    MaxExports(u32),
    Contain {
        matcher: usize,
        description: String,
        scoped: bool,
        /// What kind of node a match is.
        kind: NodeKind,
    },
    NotContain {
        matcher: usize,
        description: String,
        scoped: bool,
        /// What kind of node a match is, for its identity.
        kind: NodeKind,
    },
    /// `classContain(m)` and `classNotContain(m)` with a matcher written by hand: searched by the
    /// engine, `m` asked by the host ([`crate::host_view::HostSearch`]). `negated`: the not-contain.
    /// `module`: a module's `contain(m)` / `notContain(m)`, which searches the whole file
    /// (finding 4790).
    HostContain {
        search: crate::host_view::HostSearch,
        description: String,
        negated: bool,
        module: bool,
    },
    UseInsteadOf {
        bad: usize,
        bad_description: String,
        bad_kind: NodeKind,
        good: usize,
        good_description: String,
        scoped: bool,
    },
    Extend(String),
    Implement(String),
    HaveMethod(String),
    NoMethodMatching(Pattern),
    /// `classNotContain` of a matcher that reads a global by its binding (`noEval`, `noProcessEnv` …).
    ClassGlobal(GlobalSource, &'static str),
    /// `noSilentCatch()` of the error rules, over a class's code.
    ClassSilentCatch,
    NotEmptyBody,
    /// `mustMatchName(regex)` of `rules/naming`.
    MustMatchName(Pattern),
    /// `mustNotEndWith(suffix)` of `rules/naming`.
    MustNotEndWith(String),
    /// `noAnyProperties()` of `rules/typescript`: each property declaration typed `any`.
    NoAnyProperties,
    /// The conditions of `conditions/members.ts`, over the checker's `getType().getProperties()`.
    HaveProperties(Vec<String>, ElementRead),
    NotHaveProperties(Vec<String>, ElementRead),
    PropertyMatching(Pattern, ElementRead),
    NotPropertyMatching(Pattern, ElementRead),
    ReadonlyProperties(ElementRead),
    MaxProperties(u32, ElementRead),
    /// Over each parameter's type of a class's constructors, methods and set accessors.
    AcceptParameter(TypeMatch, ElementRead),
    NotAcceptParameter(TypeMatch, ElementRead),
    /// `havePropertyType(name, matcher)`: that property's type at the type.
    PropertyType(String, TypeMatch, ElementRead),
    HaveAttribute(String),
    NotHaveAttribute(String),
    HaveAttributeMatching(String, AttrTest, String),
    NotHaveAttributeMatching(String, AttrTest, String),
}

/// A matcher's index, its description, and what kind of node its matches are.
fn matcher_index(
    value: Option<&Value>,
    sidecar: &HashMap<String, usize>,
    registry: &mut Registry,
) -> Result<(usize, String, NodeKind), String> {
    let (body, description) =
        crate::eval::matcher_of(value.ok_or("a matcher was expected")?, sidecar, registry)?;
    match body {
        Body::Matcher(index, kind) => Ok((index, description, kind)),
        _ => Err("a matcher with no data form".to_string()),
    }
}

pub fn cond_of(
    head: &str,
    step: &Value,
    sidecar: &HashMap<String, usize>,
    registry: &mut Registry,
) -> Result<RestCond, String> {
    let a = args(step);
    let scoped = a.iter().skip(1).any(|o| {
        o.get("scopeToModule")
            .and_then(Value::as_bool)
            .unwrap_or(false)
    });
    let element = head != "modules";
    // A read of TypeScript's checker, named by the condition that asks it.
    let properties = || ElementRead::condition(name(step), Of::Properties, 0);
    let typed = |of: Of, matcher: &TypeMatch| {
        crate::element_reads::read_for(name(step), of, Some(matcher), false)
    };
    Ok(match (name(step), head) {
        ("resideInFile" | "conditionResideInFile", _) => {
            RestCond::ResideInFile(text_arg(a, 0)?, path_glob(&text_arg(a, 0)?)?)
        }
        ("resideInFolder" | "conditionResideInFolder", _) => {
            RestCond::ResideInFolder(text_arg(a, 0)?, crate::eval::folder_glob(&text_arg(a, 0)?)?)
        }
        ("haveNameMatching" | "conditionHaveNameMatching", "classes" | "types")
        // The structural ones handed to `modules()` by `satisfy` read a module as the node it is:
        // named by its kind, `SourceFile`, and never exported (finding 5605).
        | ("conditionHaveNameMatching", "modules") => RestCond::NameMatching(pattern(a.first())?),
        ("beExported", "classes" | "types" | "modules") => RestCond::BeExported,
        ("notExist" | "jsxNotExist", _) if element => RestCond::NotExist,
        ("onlyHaveTypeImportsFrom", "modules") => {
            let (globs, _) = glob_args(a);
            RestCond::TypeImportsOnly {
                matchers: targets(&globs)?,
                globs,
            }
        }
        ("notHaveAliasedImports", "modules") => RestCond::NoAliasedImports,
        ("notHaveDefaultExport", "modules") => RestCond::DefaultExport(false),
        ("haveDefaultExport", "modules") => RestCond::DefaultExport(true),
        ("haveMaxExports", "modules") => {
            RestCond::MaxExports(crate::eval::count_arg(a.first(), "a count was expected")?)
        }
        ("contain" | "classContain" | "notContain" | "classNotContain", "classes")
            if a.first().is_some_and(|v| v.get("host").is_some()) =>
        {
            let (search, description) =
                crate::host_view::HostSearch::of(&a[0]).ok_or("a matcher was expected")??;
            RestCond::HostContain {
                search,
                description,
                negated: name(step).to_ascii_lowercase().contains("not"),
                module: false,
            }
        }
        ("contain" | "moduleContain" | "notContain" | "moduleNotContain", "modules")
            if a.first().is_some_and(|v| v.get("host").is_some()) =>
        {
            if scoped {
                return Err("a matcher written by hand with `scopeToModule`: the native engine searches the whole file only".to_string());
            }
            let (search, description) = crate::host_view::HostSearch::of_module(&a[0])
                .ok_or("a matcher was expected")??;
            RestCond::HostContain {
                search,
                description,
                negated: name(step).to_ascii_lowercase().contains("not"),
                module: true,
            }
        }
        ("contain" | "moduleContain", "modules") | ("contain" | "classContain", "classes") => {
            let (matcher, description, kind) = matcher_index(a.first(), sidecar, registry)?;
            RestCond::Contain {
                matcher,
                description,
                scoped,
                kind,
            }
        }
        ("notContain" | "moduleNotContain", "modules")
        | ("notContain" | "classNotContain", "classes") => {
            let (matcher, description, kind) = matcher_index(a.first(), sidecar, registry)?;
            RestCond::NotContain {
                matcher,
                description,
                scoped,
                kind,
            }
        }
        ("useInsteadOf" | "moduleUseInsteadOf", "modules")
        | ("useInsteadOf" | "classUseInsteadOf", "classes") => {
            let (bad, bad_description, bad_kind) = matcher_index(a.first(), sidecar, registry)?;
            let (good, good_description, _) = matcher_index(a.get(1), sidecar, registry)?;
            let scoped = a.iter().skip(2).any(|o| {
                o.get("scopeToModule")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
            });
            RestCond::UseInsteadOf {
                bad,
                bad_description,
                bad_kind,
                good,
                good_description,
                scoped,
            }
        }
        ("classMustCall", "classes") => {
            let call = serde_json::json!({ "chain": [{ "name": "call", "args": [a.first().cloned().unwrap_or(Value::Null)] }] });
            let (matcher, description, kind) = matcher_index(Some(&call), sidecar, registry)?;
            RestCond::Contain {
                matcher,
                description,
                scoped,
                kind,
            }
        }
        ("noEval", "classes") => {
            RestCond::ClassGlobal(GlobalSource::Call("eval"), "call to 'eval'")
        }
        ("noConsoleLog", "classes") => {
            RestCond::ClassGlobal(GlobalSource::Call("console.log"), "call to 'console.log'")
        }
        ("noFunctionConstructor", "classes") => {
            RestCond::ClassGlobal(GlobalSource::FunctionConstructor, "Function constructor")
        }
        ("noProcessEnv", "classes") => {
            RestCond::ClassGlobal(GlobalSource::ProcessEnv, "access to 'process.env'")
        }
        ("noConsole", "classes") => {
            RestCond::ClassGlobal(GlobalSource::Console, "access matching /^console\\./")
        }
        ("noSilentCatch", "classes") => RestCond::ClassSilentCatch,
        // `noGenericErrors()` is `classNotContain(newExpr('Error'))` (eess-ts `rules/errors.ts`),
        // `noTypeAssertions()` `classNotContain(typeAssertion())` (`rules/typescript.ts`), and so
        // on: each read as that condition, from the one place that says so (finding 0204).
        (
            "noGenericErrors"
            | "noTypeErrors"
            | "noTypeAssertions"
            | "noNonNullAssertions"
            | "noJsonParse",
            "classes",
        ) => {
            let made = crate::elements_only::expanded(step)
                .ok_or_else(|| format!("{}() takes no argument", name(step)))?;
            return cond_of(head, &made, sidecar, registry);
        }
        ("extend" | "shouldExtend", "classes") => RestCond::Extend(text_arg(a, 0)?),
        ("implement" | "shouldImplement", "classes") => RestCond::Implement(text_arg(a, 0)?),
        ("haveMethodNamed" | "shouldHaveMethodNamed", "classes") => {
            RestCond::HaveMethod(text_arg(a, 0)?)
        }
        ("shouldNotHaveMethodMatching", "classes") => {
            RestCond::NoMethodMatching(pattern(a.first())?)
        }
        ("notHaveEmptyBody" | "classNotHaveEmptyBody", "classes") => RestCond::NotEmptyBody,
        // Rule functions, handed to `satisfy()` (no builder has a method of these names).
        ("mustMatchName", "classes") if a.first().is_some_and(|v| v.get("regex").is_some()) => {
            RestCond::MustMatchName(pattern(a.first())?)
        }
        ("mustNotEndWith", "classes") if a.first().is_some_and(Value::is_string) => {
            RestCond::MustNotEndWith(text_arg(a, 0)?)
        }
        ("noAnyProperties", "classes") if a.is_empty() => RestCond::NoAnyProperties,
        // `notHavePropertyNamed` of `conditions/members` is the class builder's
        // `shouldNotHavePropertyNamed`; the builder has no method of that name.
        ("notHavePropertyNamed", "classes") if step.get("from").is_some() => {
            RestCond::NotHaveProperties(strings(a), properties())
        }
        ("shouldHavePropertyNamed" | "conditionHavePropertyNamed", "classes")
        | ("havePropertyNamed" | "conditionHavePropertyNamed", "types") => {
            RestCond::HaveProperties(strings(a), properties())
        }
        ("shouldNotHavePropertyNamed" | "conditionNotHavePropertyNamed", "classes")
        | ("notHavePropertyNamed" | "conditionNotHavePropertyNamed", "types") => {
            RestCond::NotHaveProperties(strings(a), properties())
        }
        ("havePropertyMatching" | "conditionHavePropertyMatching", "classes" | "types") => {
            RestCond::PropertyMatching(pattern(a.first())?, properties())
        }
        ("notHavePropertyMatching" | "conditionNotHavePropertyMatching", "classes" | "types") => {
            RestCond::NotPropertyMatching(pattern(a.first())?, properties())
        }
        ("haveOnlyReadonlyProperties", "classes" | "types") => {
            RestCond::ReadonlyProperties(properties())
        }
        ("maxProperties", "classes" | "types") => RestCond::MaxProperties(
            crate::eval::count_arg(a.first(), "a count was expected")?,
            properties(),
        ),
        ("acceptParameterOfType" | "classAcceptParameterOfType", "classes") => {
            let matcher = type_matcher(a.first())?;
            let read = typed(Of::Parameters, &matcher);
            RestCond::AcceptParameter(matcher, read)
        }
        ("notAcceptParameterOfType" | "classNotAcceptParameterOfType", "classes") => {
            let matcher = type_matcher(a.first())?;
            let read = typed(Of::Parameters, &matcher);
            RestCond::NotAcceptParameter(matcher, read)
        }
        ("havePropertyType", "types") => {
            let property = text_arg(a, 0)?;
            let matcher = type_matcher(a.get(1))?;
            let read = typed(Of::Property(property.clone()), &matcher);
            RestCond::PropertyType(property, matcher, read)
        }
        ("haveAttribute" | "jsxHaveAttribute", "jsxElements") => {
            RestCond::HaveAttribute(text_arg(a, 0)?)
        }
        ("notHaveAttribute" | "jsxNotHaveAttribute", "jsxElements") => {
            RestCond::NotHaveAttribute(text_arg(a, 0)?)
        }
        ("haveAttributeMatching" | "jsxHaveAttributeMatching", "jsxElements") => {
            let (test, shown) = attr_test(a.get(1))?;
            RestCond::HaveAttributeMatching(text_arg(a, 0)?, test, shown)
        }
        ("notHaveAttributeMatching" | "jsxNotHaveAttributeMatching", "jsxElements") => {
            let (test, shown) = attr_test(a.get(1))?;
            RestCond::NotHaveAttributeMatching(text_arg(a, 0)?, test, shown)
        }
        (other, _) => return Err(format!("condition `{other}` is not ported for {head}()")),
    })
}

impl RestCond {
    pub fn asserts_cardinality(&self) -> bool {
        matches!(self, RestCond::NotExist)
    }
    /// The read of TypeScript's checker this condition judges with, if any.
    pub(crate) fn element_read(&self) -> Option<&ElementRead> {
        match self {
            RestCond::HaveProperties(_, read)
            | RestCond::NotHaveProperties(_, read)
            | RestCond::PropertyMatching(_, read)
            | RestCond::NotPropertyMatching(_, read)
            | RestCond::ReadonlyProperties(read)
            | RestCond::MaxProperties(_, read)
            | RestCond::AcceptParameter(_, read)
            | RestCond::NotAcceptParameter(_, read)
            | RestCond::PropertyType(_, _, read) => Some(read),
            _ => None,
        }
    }
    /// Whether a finding of this condition shows the source around its line.
    /// The keys of eess-ts's object for a finding of this condition over `head`'s subjects
    /// ([`crate::shapes`]); `None`: `createViolation`'s (a class's, an interface's, an element's).
    pub fn shape(&self, head: &str) -> Option<&'static [&'static str]> {
        use crate::shapes::{IDENTITY_AFTER_MESSAGE, IDENTITY_FIRST, MAX_EXPORTS, SUBJECT};
        if head != "modules" {
            return None;
        }
        match self {
            RestCond::NoAliasedImports => Some(IDENTITY_FIRST),
            RestCond::MaxExports(_) => Some(MAX_EXPORTS),
            RestCond::NotContain { .. }
            | RestCond::UseInsteadOf { .. }
            | RestCond::HostContain { negated: true, .. } => Some(IDENTITY_AFTER_MESSAGE),
            RestCond::TypeImportsOnly { .. }
            | RestCond::DefaultExport(_)
            | RestCond::Contain { .. }
            | RestCond::HostContain { negated: false, .. } => Some(SUBJECT),
            _ => None,
        }
    }
    pub fn framed(&self) -> bool {
        !matches!(
            self,
            RestCond::TypeImportsOnly { .. }
                | RestCond::NoAliasedImports
                | RestCond::DefaultExport(_)
                | RestCond::MaxExports(_)
        )
    }
    pub fn describe(&self) -> String {
        let list = |names: &[String]| {
            names
                .iter()
                .map(|n| format!("\"{n}\""))
                .collect::<Vec<_>>()
                .join(", ")
        };
        match self {
            RestCond::ResideInFile(glob, _) => format!("reside in file matching '{glob}'"),
            RestCond::ResideInFolder(glob, _) => format!("reside in folder matching '{glob}'"),
            RestCond::NameMatching(p) => format!("have name matching {}", p.shown),
            RestCond::BeExported => "be exported".to_string(),
            RestCond::NotExist => "not exist".to_string(),
            RestCond::TypeImportsOnly { globs, .. } => {
                format!("only have type imports from {}", quoted(globs))
            }
            RestCond::NoAliasedImports => "not have aliased imports".to_string(),
            RestCond::DefaultExport(false) => "not have a default export".to_string(),
            RestCond::DefaultExport(true) => "have a default export".to_string(),
            RestCond::MaxExports(max) => format!("have at most {max} export(s)"),
            RestCond::Contain { description, .. } => format!("contain {description}"),
            RestCond::NotContain { description, .. } => format!("not contain {description}"),
            RestCond::HostContain {
                description,
                negated,
                ..
            } => format!(
                "{}contain {description}",
                if *negated { "not " } else { "" }
            ),
            RestCond::ClassGlobal(_, description) => format!("not contain {description}"),
            RestCond::ClassSilentCatch => {
                "not have silent catch blocks (catch must reference the error)".to_string()
            }
            RestCond::UseInsteadOf {
                bad_description,
                good_description,
                ..
            } => format!("use {good_description} instead of {bad_description}"),
            RestCond::Extend(n) => format!("extend \"{n}\""),
            RestCond::Implement(n) => format!("implement \"{n}\""),
            RestCond::HaveMethod(n) => format!("have method named \"{n}\""),
            RestCond::NoMethodMatching(p) => format!("not have methods matching {}", p.shown),
            RestCond::NotEmptyBody => "not have an empty body".to_string(),
            RestCond::MustMatchName(p) => format!("have name matching {}", p.shown),
            RestCond::MustNotEndWith(suffix) => format!("not have name ending with \"{suffix}\""),
            RestCond::NoAnyProperties => "have no properties typed as any".to_string(),
            RestCond::HaveProperties(names, _) => {
                format!("have properties named {}", list(names))
            }
            RestCond::NotHaveProperties(names, _) => {
                format!("not have properties named {}", list(names))
            }
            RestCond::PropertyMatching(p, _) => format!("have a property matching {}", p.shown),
            RestCond::NotPropertyMatching(p, _) => {
                format!("not have properties matching {}", p.shown)
            }
            RestCond::ReadonlyProperties(_) => "have only readonly properties".to_string(),
            RestCond::MaxProperties(max, _) => format!("have at most {max} properties"),
            RestCond::AcceptParameter(..) => "accept parameter of matching type".to_string(),
            RestCond::NotAcceptParameter(..) => "not accept parameter of matching type".to_string(),
            RestCond::PropertyType(n, ..) => format!("have property \"{n}\" with matching type"),
            RestCond::HaveAttribute(n) => format!("have attribute \"{n}\""),
            RestCond::NotHaveAttribute(n) => format!("not have attribute \"{n}\""),
            RestCond::HaveAttributeMatching(n, _, shown) => {
                format!("have attribute \"{n}\" matching {shown}")
            }
            RestCond::NotHaveAttributeMatching(n, _, shown) => {
                format!("not have attribute \"{n}\" matching {shown}")
            }
        }
    }
}

/// The matches of one matcher inside a span, in the order eess-ts lists them.
fn inside(file: &File, matcher: usize, start: u32, end: u32) -> Vec<&Match> {
    let mut found: Vec<&Match> = file
        .matches()
        .iter()
        .filter(|m| m.matcher == matcher && m.start >= start && m.end <= end)
        .collect();
    found.sort_by_key(|m| (m.rank, m.walk_order()));
    found
}

/// The matches of one matcher in a search from the root spanning `start` to `end`: inside it, and
/// for a comment matcher the comments the root holds itself (`triviaMatches` asks the root first:
/// its leading ranges from its full start and its trailing ranges from its end, finding 4050), in
/// the order eess-ts lists them.
fn from_root(file: &File, matcher: usize, start: u32, end: u32) -> Vec<&Match> {
    let mut found = inside(file, matcher, start, end);
    let (comments, shebang_end) = file.comments();
    let comment = |m: &&Match| m.matcher == matcher && m.trivia;
    if !file.matches().iter().any(|m| comment(&m)) {
        return found;
    }
    let trivia = crate::ts_kinds::Trivia {
        source: &file.facts.source,
        comments,
        shebang_end: *shebang_end,
    };
    let own = trivia.own(start, end);
    found.extend(
        file.matches()
            .iter()
            .filter(comment)
            .filter(|m| own.contains(&m.start)),
    );
    found.sort_by_key(|m| (m.rank, m.walk_order()));
    found
}

/// Where a match was searched from, which names a comment match: the node it is trivia of is
/// the first of the search's walk that holds it (`triviaMatches`).
#[derive(Clone, Copy)]
enum SearchedFrom {
    /// The whole file (`searchModuleBody`).
    File,
    /// A narrower root, by its span: a module statement or initializer under `scopeToModule`, a
    /// class member's body, an initializer, a decorator's expression.
    Root(u32, u32),
    /// A class member's parameter list (`parameterListComments`).
    ParameterList,
}

/// `getElementName` of a matched node: the declarations around it, else its kind; `None` for a
/// node whose kind this engine does not tell apart outside every declaration.
///
/// A broad, a property and a comment match are named off the file's walk as ts-morph's
/// (`ts_kinds::file_tree`): a comment by the node it is trivia of in the search that found it
/// (`from`).
fn match_name(
    path: &str,
    source: &str,
    found: &Match,
    kind: NodeKind,
    from: SearchedFrom,
) -> Option<String> {
    use crate::match_identity as m;
    match (kind, from) {
        (NodeKind::Broad, _) => {
            return m::matched_node_name(path, source, found.start, found.end, found.node);
        }
        (NodeKind::Property, _) => {
            return m::property_match_name(path, source, found.start, found.end);
        }
        (NodeKind::Comment, SearchedFrom::File) => {
            return m::comment_owner_name(path, source, found.start);
        }
        (NodeKind::Comment, SearchedFrom::Root(start, end)) => {
            return m::comment_name_from_root(path, source, found.start, start, end);
        }
        (NodeKind::Comment, SearchedFrom::ParameterList) => {
            return m::in_parameter_list(path, source, found.start)
                .then(|| m::comment_owner_name(path, source, found.start))
                .flatten();
        }
        _ => {}
    }
    found.scope.clone().or_else(|| {
        (!found.trivia)
            .then(|| kind.name(found.rank))
            .flatten()
            .map(str::to_string)
    })
}

/// A module's matches: the whole file, or only what runs when the module loads.
fn module_matches(file: &File, matcher: usize, scoped: bool) -> Vec<&Match> {
    module_matches_from(file, matcher, scoped)
        .into_iter()
        .map(|(m, _)| m)
        .collect()
}

/// `module_matches`, each with the search that found it.
fn module_matches_from(file: &File, matcher: usize, scoped: bool) -> Vec<(&Match, SearchedFrom)> {
    if !scoped {
        return file
            .matches()
            .iter()
            .filter(|m| m.matcher == matcher)
            .map(|m| (m, SearchedFrom::File))
            .collect();
    }
    let mut out = Vec::new();
    for statement in &file.facts.rest.top {
        match statement.kind {
            0 => {}
            2 => {
                for (start, end) in &statement.initialisers {
                    let found = from_root(file, matcher, *start, *end);
                    let (roots, rest): (Vec<&Match>, Vec<&Match>) = found
                        .into_iter()
                        .partition(|m| m.start == *start && m.end == *end);
                    let from = SearchedFrom::Root(*start, *end);
                    out.extend(rest.into_iter().map(|m| (m, from)));
                    out.extend(roots.into_iter().map(|m| (m, from)));
                }
            }
            _ => {
                let from = SearchedFrom::Root(statement.start, statement.end);
                out.extend(
                    from_root(file, matcher, statement.start, statement.end)
                        .into_iter()
                        .map(|m| (m, from)),
                );
            }
        }
    }
    out
}

/// eess-ts's `searchClassBody(cls, matcher, reach)` and `findMatchesInCode(block, matcher)`, for a
/// file read with that one matcher (`reader::Matchers::builtins`, matcher 0): the matches in the
/// class's code (`all_code`: `'all-code'`, else `'member-code'`), or between `start` and `end`
/// (bytes), in eess-ts's order.
pub fn search_class_body(file: &File, class: usize, all_code: bool) -> Vec<&Match> {
    class_matches(file, class, 0, all_code)
        .into_iter()
        .map(|(m, _)| m)
        .collect()
}
pub fn matches_between(file: &File, start: u32, end: u32) -> Vec<&Match> {
    inside(file, 0, start, end)
}

/// `searchClassBody`: the matches in a class's code, region by region, each with the search that
/// found it.
fn class_matches(
    file: &File,
    class: usize,
    matcher: usize,
    all_code: bool,
) -> Vec<(&Match, SearchedFrom)> {
    let mut out: Vec<(&Match, SearchedFrom)> = Vec::new();
    for region in &file.facts.classes[class].extra.regions {
        if region.wiring && !all_code {
            continue;
        }
        let from = SearchedFrom::Root(region.start, region.end);
        let found = from_root(file, matcher, region.start, region.end);
        if region.expression {
            let (roots, rest): (Vec<&Match>, Vec<&Match>) = found
                .into_iter()
                .partition(|m| m.start == region.start && m.end == region.end);
            out.extend(roots.into_iter().map(|m| (m, from)));
            out.extend(rest.into_iter().map(|m| (m, from)));
        } else {
            out.extend(
                found
                    .into_iter()
                    .filter(|m| !(m.start == region.start && m.end == region.end))
                    .map(|m| (m, from)),
            );
        }
    }
    // A comment placed in a member's parameter list that nothing above found, in position order.
    let extra = &file.facts.classes[class].extra;
    let mut listed: Vec<&Match> = file
        .matches()
        .iter()
        .filter(|m| m.matcher == matcher && m.trivia)
        .filter(|m| {
            extra
                .parameter_lists
                .iter()
                .any(|(open, close)| m.start >= *open && m.start < *close)
        })
        .filter(|m| {
            all_code
                || !extra
                    .parameter_wiring
                    .iter()
                    .any(|(start, end)| m.start >= *start && m.start < *end)
        })
        .filter(|m| !out.iter().any(|(found, _)| found.start == m.start))
        .collect();
    listed.sort_by_key(|m| m.start);
    out.extend(listed.into_iter().map(|m| (m, SearchedFrom::ParameterList)));
    out
}

/// A subject's name, line and where it is, as `createViolation` reads them.
fn subject(file: &File, el: El) -> (String, u32) {
    match el {
        El::Module => ("SourceFile".to_string(), file.facts.rest.start_line),
        El::Class(i) => {
            let class = &file.facts.classes[i];
            (
                class
                    .name
                    .clone()
                    .or_else(|| class.extra.scope.clone())
                    .unwrap_or_else(|| "ClassDeclaration".to_string()),
                class.line,
            )
        }
        El::Type(i) => (
            file.facts.rest.types[i].name.clone(),
            file.facts.rest.types[i].line,
        ),
        El::Jsx(i) => (
            format!("<{}>", file.facts.rest.jsx[i].name),
            file.facts.rest.jsx[i].line,
        ),
    }
}

/// Whether a body condition searches any code of this subject, which asks its matcher: a class's
/// code (all of it, or what its members run), a module's whole text, or under `scopeToModule` what
/// runs when it loads.
fn searches_code(file: &File, el: El, scoped: bool, all_code: bool) -> bool {
    match el {
        El::Class(i) => file.facts.classes[i]
            .extra
            .regions
            .iter()
            .any(|r| all_code || !r.wiring),
        El::Module if scoped => file
            .facts
            .rest
            .top
            .iter()
            .any(|s| s.kind == 1 || (s.kind == 2 && !s.initialisers.is_empty())),
        El::Module => true,
        _ => false,
    }
}

/// `cls.getName() ?? '<anonymous>'`.
fn class_name(file: &File, el: El) -> &str {
    match el {
        El::Class(i) => file.facts.classes[i]
            .name
            .as_deref()
            .unwrap_or("<anonymous>"),
        _ => "<anonymous>",
    }
}

/// The 1-based line of a byte offset, lines ending at `\n` (as the reader counts them).
fn line_of(source: &str, offset: u32) -> u32 {
    let end = (offset as usize).min(source.len());
    source.as_bytes()[..end]
        .iter()
        .filter(|b| **b == b'\n')
        .count() as u32
        + 1
}

/// Library types of every `lib` setting that are never `any` (ES5's own, and `Record`), when the
/// file neither declares nor imports the name.
const LIBRARY_TYPES: [&str; 11] = [
    "Array",
    "ReadonlyArray",
    "Record",
    "Date",
    "RegExp",
    "Error",
    "Function",
    "Object",
    "String",
    "Number",
    "Boolean",
];

/// `prop.getType().getText() === 'any'` of one declaration, read from its declared form: `Err`
/// says why only the checker can tell.
fn property_any(
    context: &Context,
    file: &File,
    property: &crate::rest::DeclaredProperty,
) -> Result<bool, &'static str> {
    use crate::rest::AnyNess;
    match &property.any {
        AnyNess::Any => Ok(true),
        AnyNess::NotAny => Ok(false),
        AnyNess::Unknown(why) => Err(why),
        AnyNess::Names(names) => {
            let at = context
                .world
                .at(&file.path)
                .ok_or("a file this engine cannot place")?;
            for name in names {
                match context.world.follow(&at, name, crate::rest::Meaning::Type) {
                    Some(found)
                        if found.class().is_some()
                            || found
                                .at
                                .facts()
                                .rest
                                .declared(found.symbol)
                                .all(|t| t.interface) => {}
                    Some(_) => {
                        return Err(
                            "a property typed by an alias, which only the checker resolves",
                        );
                    }
                    None if name.path.is_empty()
                        && name.root.as_deref().is_some_and(|root| {
                            LIBRARY_TYPES.contains(&root)
                                && !file.facts.rest.imports.iter().any(|i| i.local == root)
                        }) => {}
                    None => {
                        return Err(
                            "a property typed by a name this engine cannot follow (the checker types an unresolved name `any`)",
                        );
                    }
                }
            }
            Ok(false)
        }
    }
}

/// Whether a class has a property whose declared form does not tell `noAnyProperties()` whether
/// the checker types it `any`.
pub(crate) fn properties_undecided(context: &Context, file: &File, class: usize) -> bool {
    file.facts.classes[class]
        .extra
        .declared
        .iter()
        .any(|p| property_any(context, file, p).is_err())
}

/// The reason no answer is given for `noAnyProperties()` over these classes: a property whose
/// type only the checker can tell.
pub(crate) fn any_undecided(context: &Context, classes: &[(&File, usize)]) -> Option<String> {
    classes.iter().find_map(|(file, i)| {
        file.facts.classes[*i]
            .extra
            .declared
            .iter()
            .find_map(|p| property_any(context, file, p).err())
            .map(|why| format!("noAnyProperties(): {why}"))
    })
}

fn el_of(head: &str, index: usize) -> El {
    match head {
        "classes" => El::Class(index),
        "types" => El::Type(index),
        "jsxElements" => El::Jsx(index),
        _ => El::Module,
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "the evaluator hands a condition everything it reads, one argument each"
)]
pub(crate) fn judge(
    context: &Context,
    rule: &Rule,
    cond: &RestCond,
    selected: &[(&File, Vec<usize>)],
    framed: &Cell<bool>,
    measured: &Cell<Option<u32>>,
    remedy: &RefCell<Option<String>>,
    identity: &RefCell<Option<String>>,
    push: &mut dyn FnMut(&File, &str, u32, String),
) {
    let _ = framed;
    // `recordEdgeCoverage` of `onlyHaveTypeImportsFrom`: the imports and re-exports it saw, and of
    // those the ones its globs name, over the subjects it was handed.
    if let RestCond::TypeImportsOnly { matchers, .. } = cond
        && !selected.is_empty()
    {
        let (mut seen, mut tested) = (0u64, 0u64);
        for (file, _) in selected {
            for edge in file
                .edges
                .iter()
                .filter(|e| e.kind == "import" || e.kind == "reexport")
            {
                seen += 1;
                if context.target(&file.path, edge, matchers).is_some() {
                    tested += 1;
                }
            }
        }
        context
            .world
            .coverage
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(eess_kernel::session::EdgeCoverage {
                rule: rule.sentence.clone(),
                subjects: selected.len() as u64,
                edges: tested,
                reason: if seen > 0 {
                    eess_kernel::session::UntestedReason::NoneMatched
                } else {
                    eess_kernel::session::UntestedReason::NoEdges
                },
            });
    }
    for (file, picks) in selected {
        let file = *file;
        let base = base_name(&file.path);
        for &index in picks {
            let el = el_of(&rule.head, index);
            let (shown, line) = subject(file, el);
            let at = || context.world.at(&file.path);
            // The element's number in its file, which a read of the checker answers by.
            let element = match el {
                El::Class(i) | El::Type(i) => Some(i),
                _ => None,
            };
            let searched = match cond {
                RestCond::Contain { scoped, .. } => searches_code(file, el, *scoped, false),
                RestCond::NotContain { scoped, .. } | RestCond::UseInsteadOf { scoped, .. } => {
                    searches_code(file, el, *scoped, true)
                }
                _ => false,
            };
            if searched {
                context
                    .world
                    .broad_asked
                    .store(true, std::sync::atomic::Ordering::Relaxed);
            }
            match cond {
                RestCond::ResideInFile(glob, matcher) => {
                    if !context.matches_path(matcher, &file.path, &file.path) {
                        push(
                            file,
                            &shown,
                            line,
                            format!(
                                "{shown} resides in '{}' which does not match '{glob}'",
                                file.path
                            ),
                        );
                    }
                }
                RestCond::ResideInFolder(glob, matcher) => {
                    let folder = &file.path[..file.path.rfind('/').unwrap_or(0)];
                    if !context.matches_path(matcher, &file.path, folder) {
                        push(
                            file,
                            &shown,
                            line,
                            format!(
                                "{shown} resides in folder '{folder}' which does not match '{glob}'"
                            ),
                        );
                    }
                }
                RestCond::NameMatching(p) => {
                    if !p.regex.is_match(&shown) {
                        push(
                            file,
                            &shown,
                            line,
                            format!("{shown} does not have a name matching {}", p.shown),
                        );
                    }
                }
                RestCond::BeExported => {
                    let is = match el {
                        El::Class(i) => exported(
                            file,
                            file.facts.classes[i].extra.symbol,
                            file.facts.classes[i].extra.export_keyword,
                        ),
                        El::Type(i) => exported(
                            file,
                            Some(file.facts.rest.types[i].symbol),
                            file.facts.rest.types[i].export_keyword,
                        ),
                        _ => false,
                    };
                    if !is {
                        push(file, &shown, line, format!("{shown} is not exported"));
                    }
                }
                RestCond::NotExist => push(file, &shown, line, format!("{shown} should not exist")),
                RestCond::TypeImportsOnly { globs: _, matchers } => {
                    for edge in file
                        .edges
                        .iter()
                        .filter(|e| e.kind == "import" || e.kind == "reexport")
                    {
                        let Some(hit) = context.target(&file.path, edge, matchers) else {
                            continue;
                        };
                        let candidates = context.candidates(&file.path, edge);
                        if edge.type_only {
                            continue;
                        }
                        let (phrase, noun) = if edge.kind == "import" {
                            ("a value import from", "import")
                        } else {
                            ("a runtime re-export of", "re-export")
                        };
                        if edge.kind == "reexport" {
                            *remedy.borrow_mut() = Some(if edge.names.is_empty() {
                                "Change it to `export type * from …`, which erases the dependency. Note this removes the runtime re-exports too — check no consumer imports any of them as a value.".to_string()
                            } else {
                                "Change it to `export type { … } from …`, which erases the dependency but also removes a runtime export — check no consumer imports it as a value. If one does, re-export it from a module this rule permits, or stop re-exporting it here.".to_string()
                            });
                        }
                        *identity.borrow_mut() =
                            Some(crate::eval::edge_identity(&file.path, edge, &candidates[0]));
                        push(
                            file,
                            base,
                            edge.line,
                            format!(
                                "{base} has {phrase} \"{hit}\" which should be a type-only {noun}"
                            ),
                        );
                    }
                }
                RestCond::NoAliasedImports => {
                    for alias in &file.facts.rest.aliased {
                        // `importViolation`'s identity: the file, then what makes this specifier itself.
                        *identity.borrow_mut() = Some(format!(
                            "{}::aliased::{}::{}",
                            file.path, alias.name, alias.alias
                        ));
                        push(
                            file,
                            base,
                            alias.line,
                            format!("{base} aliases \"{}\" as \"{}\"", alias.name, alias.alias),
                        );
                    }
                }
                RestCond::DefaultExport(wanted) => {
                    let has = file.facts.exports.iter().any(|e| e.name == "default")
                        || file
                            .facts
                            .names_without_export(false)
                            .any(|(name, _)| name == "default");
                    if has && !wanted {
                        push(file, base, 1, format!("{base} has a default export"));
                    } else if !has && *wanted {
                        push(
                            file,
                            base,
                            1,
                            format!("{base} does not have a default export"),
                        );
                    }
                }
                RestCond::MaxExports(max) => {
                    let mut names = Vec::new();
                    if let Some(at) = at() {
                        context
                            .world
                            .export_names(&at, &mut HashSet::new(), &mut names);
                    }
                    let count = names.iter().filter(|n| *n != "default").count() as u32;
                    if count > *max {
                        measured.set(Some(count));
                        // Built by hand in `exports.ts`: no node to name, so the file is the subject.
                        *identity.borrow_mut() =
                            Some(format!("{}::{base}::named-exports", file.path));
                        push(
                            file,
                            base,
                            1,
                            format!(
                                "{base} has {count} named export(s), exceeding the limit of {max}"
                            ),
                        );
                    }
                }
                RestCond::Contain {
                    matcher,
                    description,
                    scoped,
                    ..
                } => match el {
                    El::Class(i) => {
                        if class_matches(file, i, *matcher, false).is_empty() {
                            push(
                                file,
                                &shown,
                                line,
                                format!("{shown} does not contain {description}"),
                            );
                        }
                    }
                    _ => {
                        if module_matches(file, *matcher, *scoped).is_empty() {
                            framed.set(false);
                            push(
                                file,
                                base,
                                1,
                                format!("{base} does not contain {description}"),
                            );
                        }
                    }
                },
                RestCond::HostContain {
                    search,
                    description,
                    negated,
                    module: true,
                } => {
                    // `moduleNotContain`: a finding per match, named by the declaration around it
                    // (the file where none is); `moduleContain`: the file, where nothing matched.
                    // A file with no walk is not reached: the rule was declined by why before it
                    // was judged (`eval::host_search_candidates`).
                    if let Some(tree) = crate::match_identity::walk(&file.path, &file.facts.source)
                    {
                        let found = search.module_found(&file.path, &tree);
                        framed.set(false);
                        if *negated {
                            let mut ids = Identities::new("module-body", &file.path, description);
                            for f in found {
                                let at = f.comment.unwrap_or(tree.nodes[f.node].start);
                                let line =
                                    file.facts.source[..at as usize].matches('\n').count() + 1;
                                let scope = tree.enclosing_scope(f.node);
                                let scope = scope.as_deref().unwrap_or(base);
                                *identity.borrow_mut() = ids.next(Some(&tree.element_name(f.node)));
                                push(
                                    file,
                                    scope,
                                    line as u32,
                                    format!("{scope} contains {description} at line {line}"),
                                );
                            }
                        } else if found.is_empty() {
                            push(
                                file,
                                base,
                                1,
                                format!("{base} does not contain {description}"),
                            );
                        }
                    }
                }
                RestCond::HostContain {
                    search,
                    description,
                    negated,
                    module: false,
                } => {
                    if let El::Class(i) = el {
                        let found = crate::match_identity::walk(&file.path, &file.facts.source)
                            .ok_or_else(|| format!("the native view of {} is not built", file.path))
                            .and_then(|tree| {
                                search
                                    .found(
                                        &file.path,
                                        &tree,
                                        &file.facts.classes[i].extra,
                                        *negated,
                                    )
                                    .map(|found| (tree, found))
                            });
                        match found {
                            // Not reached: the same walk and regions named the candidates the host
                            // answered, and where they could not, the rule was declined by why
                            // before it was judged (`eval::host_search_candidates`).
                            Err(_) => {}
                            Ok((tree, found)) if *negated => {
                                let mut ids =
                                    Identities::new("class-body", &file.path, description);
                                for f in found {
                                    let at = f.comment.unwrap_or(tree.nodes[f.node].start);
                                    // The finding is the class's, at the match's line (eess
                                    // bug 0304: stock 8595143 anchors it at the class's line,
                                    // with the match's in the message, finding 4971).
                                    let matched =
                                        file.facts.source[..at as usize].matches('\n').count() + 1;
                                    *identity.borrow_mut() =
                                        ids.next(Some(&tree.element_name(f.node)));
                                    push(
                                        file,
                                        &shown,
                                        matched as u32,
                                        format!("{shown} contains {description} at line {matched}"),
                                    );
                                }
                            }
                            Ok((_, found)) => {
                                if found.is_empty() {
                                    push(
                                        file,
                                        &shown,
                                        line,
                                        format!("{shown} does not contain {description}"),
                                    );
                                }
                            }
                        }
                    }
                }
                RestCond::NotContain {
                    matcher,
                    description,
                    scoped,
                    kind,
                } => match el {
                    El::Class(i) => {
                        let mut ids = Identities::new("class-body", &file.path, description);
                        for (found, from) in class_matches(file, i, *matcher, true) {
                            *identity.borrow_mut() = ids.next(
                                match_name(&file.path, &file.facts.source, found, *kind, from)
                                    .as_deref(),
                            );
                            // At the match's line (eess bug 0304).
                            push(
                                file,
                                &shown,
                                found.line,
                                format!("{shown} contains {description} at line {}", found.line),
                            );
                        }
                    }
                    _ => {
                        framed.set(false);
                        let mut ids = Identities::new("module-body", &file.path, description);
                        for (found, from) in module_matches_from(file, *matcher, *scoped) {
                            let scope = found.scope.as_deref().unwrap_or(base);
                            *identity.borrow_mut() = ids.next(
                                match_name(&file.path, &file.facts.source, found, *kind, from)
                                    .as_deref(),
                            );
                            push(
                                file,
                                scope,
                                found.line,
                                format!("{scope} contains {description} at line {}", found.line),
                            );
                        }
                    }
                },
                RestCond::ClassGlobal(source, description) => {
                    if let El::Class(i) = el {
                        let facts = &file.facts;
                        let sites: Vec<(u8, &crate::reader::Site)> = match source {
                            GlobalSource::Call(wanted) => facts
                                .calls
                                .iter()
                                .filter(|s| s.name == *wanted)
                                .map(|s| (0, s))
                                .collect(),
                            GlobalSource::FunctionConstructor => facts
                                .new_globals
                                .iter()
                                .filter(|s| s.name == "Function")
                                .map(|s| (0, s))
                                .chain(
                                    facts
                                        .calls
                                        .iter()
                                        .filter(|s| s.name == "Function")
                                        .map(|s| (1, s)),
                                )
                                .collect(),
                            GlobalSource::ProcessEnv => facts
                                .reads
                                .iter()
                                .filter(|s| s.name == "process.env")
                                .map(|s| (s.kind, s))
                                .collect(),
                            GlobalSource::Console => facts
                                .reads
                                .iter()
                                .filter(|s| s.name.starts_with("console."))
                                .map(|s| (s.kind, s))
                                .collect(),
                        };
                        let mut ids = Identities::new("class-body", &file.path, description);
                        for found in class_sites(file, i, sites) {
                            *identity.borrow_mut() = ids.next(found.scope.as_deref());
                            // At the match's line (eess bug 0304).
                            push(
                                file,
                                &shown,
                                found.line,
                                format!("{shown} contains {description} at line {}", found.line),
                            );
                        }
                    }
                }
                RestCond::ClassSilentCatch => {
                    if let El::Class(i) = el {
                        let sites: Vec<(u8, &crate::reader::Site)> = file
                            .facts
                            .silent_catches
                            .iter()
                            .map(|(s, _)| (0, s))
                            .collect();
                        for found in class_sites(file, i, sites) {
                            let message = file
                                .facts
                                .silent_catches
                                .iter()
                                .find(|(s, _)| std::ptr::eq(s, found))
                                .map(|(_, m)| m.clone())
                                .unwrap_or_default();
                            push(
                                file,
                                found.scope.as_deref().unwrap_or(&shown),
                                found.line,
                                message,
                            );
                        }
                    }
                }
                RestCond::UseInsteadOf {
                    bad,
                    bad_description,
                    bad_kind,
                    good,
                    good_description,
                    scoped,
                } => match el {
                    El::Class(i) => {
                        let mut ids = Identities::new("class-body", &file.path, bad_description);
                        for (found, from) in class_matches(file, i, *bad, true) {
                            *identity.borrow_mut() = ids.next(
                                match_name(&file.path, &file.facts.source, found, *bad_kind, from)
                                    .as_deref(),
                            );
                            // At the match's line (eess bug 0304).
                            push(
                                file,
                                &shown,
                                found.line,
                                format!(
                                    "{shown} contains {bad_description} at line {} — use {good_description} instead",
                                    found.line
                                ),
                            );
                        }
                        if class_matches(file, i, *good, false).is_empty() {
                            push(
                                file,
                                &shown,
                                line,
                                format!("{shown} does not contain {good_description}"),
                            );
                        }
                    }
                    _ => {
                        framed.set(false);
                        let mut ids = Identities::new("module-body", &file.path, bad_description);
                        for (found, from) in module_matches_from(file, *bad, *scoped) {
                            let scope = found.scope.as_deref().unwrap_or(base);
                            *identity.borrow_mut() = ids.next(
                                match_name(&file.path, &file.facts.source, found, *bad_kind, from)
                                    .as_deref(),
                            );
                            push(
                                file,
                                scope,
                                found.line,
                                format!(
                                    "{scope} contains {bad_description} at line {} — use {good_description} instead",
                                    found.line
                                ),
                            );
                        }
                        if module_matches(file, *good, *scoped).is_empty() {
                            push(
                                file,
                                base,
                                1,
                                format!("{base} does not contain {good_description}"),
                            );
                        }
                    }
                },
                RestCond::Extend(_) | RestCond::Implement(_)
                    if matches!(el, El::Class(_))
                        && context
                            .throws_outside_program(&file.path, Some(HERITAGE_OUTSIDE_PROGRAM)) => {
                }
                RestCond::Extend(wanted) => {
                    if let (El::Class(i), Some(at)) = (el, at())
                        && !context.world.extends(&at, i, wanted)
                    {
                        push(
                            file,
                            &shown,
                            line,
                            format!("{shown} does not extend \"{wanted}\""),
                        );
                    }
                }
                RestCond::Implement(wanted) => {
                    if let (El::Class(i), Some(at)) = (el, at())
                        && !context.world.implements(&at, i, wanted)
                    {
                        push(
                            file,
                            &shown,
                            line,
                            format!("{shown} does not implement \"{wanted}\""),
                        );
                    }
                }
                RestCond::HaveMethod(wanted) => {
                    if let El::Class(i) = el
                        && !file.facts.classes[i]
                            .method_list
                            .iter()
                            .any(|m| &m.name == wanted)
                    {
                        push(
                            file,
                            &shown,
                            line,
                            format!("{shown} does not have method \"{wanted}\""),
                        );
                    }
                }
                RestCond::NoMethodMatching(p) => {
                    if let El::Class(i) = el {
                        let matching: Vec<&str> = file.facts.classes[i]
                            .method_list
                            .iter()
                            .filter(|m| p.regex.is_match(&m.name))
                            .map(|m| m.name.as_str())
                            .collect();
                        if !matching.is_empty() {
                            push(
                                file,
                                &shown,
                                line,
                                format!(
                                    "{shown} has methods matching {}: {}",
                                    p.shown,
                                    matching.join(", ")
                                ),
                            );
                        }
                    }
                }
                RestCond::MustMatchName(p) => {
                    let name = class_name(file, el);
                    if !p.regex.is_match(name) {
                        push(
                            file,
                            &shown,
                            line,
                            format!("{name} does not match naming convention {}", p.shown),
                        );
                    }
                }
                RestCond::MustNotEndWith(suffix) => {
                    let name = class_name(file, el);
                    if name.ends_with(suffix.as_str()) {
                        push(
                            file,
                            &shown,
                            line,
                            format!("{name} should not end with \"{suffix}\""),
                        );
                    }
                }
                RestCond::NoAnyProperties => {
                    if let El::Class(i) = el {
                        // What the host's checker answered for a class the declared form does not
                        // tell: `getType().getText()` of each of `getProperties()`.
                        let checked = rule
                            .property_types
                            .get()
                            .and_then(|a| a.get(&(file.path.clone(), i)));
                        for (j, property) in file.facts.classes[i].extra.declared.iter().enumerate()
                        {
                            let any = match property_any(context, file, property) {
                                Ok(any) => any,
                                Err(_) => checked
                                    .and_then(|texts| texts.get(j))
                                    .is_some_and(|text| text == "any"),
                            };
                            if any {
                                push(
                                    file,
                                    &property.name,
                                    line_of(&file.facts.source, property.start),
                                    format!(
                                        "{shown}.{} is typed as 'any' — use a specific type or 'unknown'",
                                        property.name
                                    ),
                                );
                            }
                        }
                    }
                }
                RestCond::NotEmptyBody => {
                    if let El::Class(i) = el
                        && file.facts.classes[i].extra.member_count == 0
                    {
                        push(
                            file,
                            &shown,
                            line,
                            format!("{shown} has an empty body (zero members)"),
                        );
                    }
                }
                RestCond::HaveProperties(_, read)
                | RestCond::NotHaveProperties(_, read)
                | RestCond::PropertyMatching(_, read)
                | RestCond::NotPropertyMatching(_, read)
                | RestCond::ReadonlyProperties(read)
                | RestCond::MaxProperties(_, read) => {
                    // `getType().getProperties()`, as TypeScript's checker answered it.
                    let props = element.and_then(|k| read.properties(&file.path, k));
                    let Some(props) = props else {
                        let not_asked = crate::element_reads::NOT_ASKED;
                        push(file, &shown, line, format!("{shown}: {not_asked}"));
                        framed.set(cond.framed());
                        continue;
                    };
                    members_judged(cond, props, &shown, &mut |message| {
                        push(file, &shown, line, message);
                    });
                    let count = u32::try_from(props.len()).unwrap_or(u32::MAX);
                    if let RestCond::MaxProperties(max, _) = cond
                        && count > *max
                    {
                        measured.set(Some(count));
                        // `getElementName`, under the scope around the class (a type is top-level).
                        let around = match el {
                            El::Class(i) => file.facts.classes[i].extra.scope.as_deref(),
                            _ => None,
                        };
                        *identity.borrow_mut() = Some(format!(
                            "{}::{}::properties",
                            file.path,
                            crate::match_identity::metric_name(&shown, around)
                        ));
                        push(
                            file,
                            &shown,
                            line,
                            format!("{shown} has {count} properties, max allowed is {max}"),
                        );
                    }
                }
                RestCond::AcceptParameter(matcher, read)
                | RestCond::NotAcceptParameter(matcher, read) => {
                    let Some(params) = element.and_then(|k| read.parameters(&file.path, k)) else {
                        let not_asked = crate::element_reads::NOT_ASKED;
                        push(file, &shown, line, format!("{shown}: {not_asked}"));
                        framed.set(cond.framed());
                        continue;
                    };
                    if matches!(cond, RestCond::AcceptParameter(..)) {
                        if !params.iter().any(|p| matcher.holds(&p.of)) {
                            push(
                                file,
                                &shown,
                                line,
                                format!("{shown} has no parameter with matching type"),
                            );
                        }
                    } else {
                        for p in params.iter().filter(|p| matcher.holds(&p.of)) {
                            push(
                                file,
                                &shown,
                                line,
                                format!(
                                    "{shown}.{} parameter \"{}\" has type \"{}\"",
                                    p.member, p.name, p.of.text
                                ),
                            );
                        }
                    }
                }
                RestCond::PropertyType(wanted, matcher, read) => {
                    let Some(property) = element.and_then(|k| read.property(&file.path, k)) else {
                        let not_asked = crate::element_reads::NOT_ASKED;
                        push(file, &shown, line, format!("{shown}: {not_asked}"));
                        framed.set(cond.framed());
                        continue;
                    };
                    // A type without the property is not a violation (`haveProperty()` selects).
                    if let Some(t) = property
                        && !matcher.holds(t)
                    {
                        push(
                            file,
                            &shown,
                            line,
                            format!(
                                "property \"{wanted}\" has type '{}' which does not match the expected type constraint",
                                t.non_nullable.text
                            ),
                        );
                    }
                }
                RestCond::HaveAttribute(wanted) => {
                    if let El::Jsx(i) = el
                        && !file.facts.rest.jsx[i]
                            .attributes
                            .iter()
                            .any(|(n, _)| n == wanted)
                    {
                        push(
                            file,
                            &shown,
                            line,
                            format!("{shown} is missing required attribute \"{wanted}\""),
                        );
                    }
                }
                RestCond::NotHaveAttribute(wanted) => {
                    if let El::Jsx(i) = el
                        && file.facts.rest.jsx[i]
                            .attributes
                            .iter()
                            .any(|(n, _)| n == wanted)
                    {
                        push(
                            file,
                            &shown,
                            line,
                            format!("{shown} should not have attribute \"{wanted}\""),
                        );
                    }
                }
                RestCond::HaveAttributeMatching(wanted, test, value_shown) => {
                    if let El::Jsx(i) = el {
                        match file.facts.rest.jsx[i]
                            .attributes
                            .iter()
                            .find(|(n, _)| n == wanted)
                        {
                            None => push(
                                file,
                                &shown,
                                line,
                                format!("{shown} is missing attribute \"{wanted}\""),
                            ),
                            Some((_, None)) => push(
                                file,
                                &shown,
                                line,
                                format!(
                                    "{shown} attribute \"{wanted}\" is valueless, expected a value matching {value_shown}"
                                ),
                            ),
                            Some((_, Some(value))) => {
                                if !test.holds(value) {
                                    push(
                                        file,
                                        &shown,
                                        line,
                                        format!(
                                            "{shown} attribute \"{wanted}\" value \"{value}\" does not match {value_shown}"
                                        ),
                                    );
                                }
                            }
                        }
                    }
                }
                RestCond::NotHaveAttributeMatching(wanted, test, value_shown) => {
                    if let El::Jsx(i) = el
                        && let Some((_, Some(value))) = file.facts.rest.jsx[i]
                            .attributes
                            .iter()
                            .find(|(n, _)| n == wanted)
                        && test.holds(value)
                    {
                        push(
                            file,
                            &shown,
                            line,
                            format!(
                                "{shown} should not have attribute \"{wanted}\" matching {value_shown}"
                            ),
                        );
                    }
                }
            }
            framed.set(cond.framed());
        }
    }
    let _ = (under, verb);
}

/// The conditions of `conditions/members.ts` but `maxProperties` (a metric, judged where it
/// sets its measure), each over the properties TypeScript's checker answered, in their order.
fn members_judged(
    cond: &RestCond,
    props: &[crate::element_reads::Prop],
    shown: &str,
    say: &mut dyn FnMut(String),
) {
    match cond {
        RestCond::HaveProperties(names, _) => {
            for wanted in names
                .iter()
                .filter(|w| !props.iter().any(|p| &p.name == *w))
            {
                say(format!("{shown} is missing required property \"{wanted}\""));
            }
        }
        RestCond::NotHaveProperties(names, _) => {
            for p in props.iter().filter(|p| names.contains(&p.name)) {
                say(format!("{shown} has forbidden property \"{}\"", p.name));
            }
        }
        RestCond::PropertyMatching(pattern, _) => {
            if !props.iter().any(|p| pattern.regex.is_match(&p.name)) {
                say(format!(
                    "{shown} has no property matching {}",
                    pattern.shown
                ));
            }
        }
        RestCond::NotPropertyMatching(pattern, _) => {
            for p in props.iter().filter(|p| pattern.regex.is_match(&p.name)) {
                say(format!(
                    "{shown} has property \"{}\" matching {}",
                    p.name, pattern.shown
                ));
            }
        }
        RestCond::ReadonlyProperties(_) => {
            for p in props.iter().filter(|p| !p.readonly) {
                say(format!("{shown} has mutable property \"{}\"", p.name));
            }
        }
        _ => {}
    }
}

// ─── Rules judged whole: slices and tsconfig ─────────────────────────────────

pub enum SliceCond {
    Cycles {
        ignore_type: bool,
    },
    Layers {
        layers: Vec<String>,
        ignore_type: bool,
    },
    NotDependOn {
        names: Vec<String>,
        ignore_type: bool,
    },
}

impl SliceCond {
    /// The slices that it names.
    pub(crate) fn names(&self) -> &[String] {
        match self {
            SliceCond::Cycles { .. } => &[],
            SliceCond::Layers { layers, .. } => layers,
            SliceCond::NotDependOn { names, .. } => names,
        }
    }
}

pub enum Discovery {
    Matching(String),
    Assigned(Vec<(String, String)>),
}

pub enum Whole {
    /// No discovery: the rule never said `matching()` or `assignedFrom()`.
    Slices {
        discovery: Option<Discovery>,
        conds: Vec<SliceCond>,
    },
    Tsconfig {
        requirements: Vec<(String, Value)>,
    },
    /// `crossLayer(p).layer(…).layer(…).mapping(fn).forEachPair().should(condition)`.
    CrossLayer {
        layers: Vec<(String, String)>,
        mapping: Mapping,
        cond: PairCond,
    },
}

/// A cross-layer rule's `mapping(fn)`: one that is the same for every pair of files (`() => true`,
/// `() => false`, known by its text), or the caller's function, called back for each pair.
pub enum Mapping {
    All(bool),
    Host(HostPairs),
}

/// A mapping the caller wrote: the pairs of files (left, right) it kept, once the host answered.
pub struct HostPairs {
    pub id: u64,
    answers: std::sync::OnceLock<std::collections::HashSet<(String, String)>>,
}

impl HostPairs {
    pub fn new(id: u64) -> Self {
        HostPairs {
            id,
            answers: std::sync::OnceLock::new(),
        }
    }
    /// Whether the host has answered for this rule.
    pub fn answered(&self) -> bool {
        self.answers.get().is_some()
    }
    /// What the host answered, set once.
    pub fn set(&self, kept: std::collections::HashSet<(String, String)>) -> Result<(), String> {
        self.answers
            .set(kept)
            .map_err(|_| "a mapping answered twice".to_string())
    }
    fn keeps(&self, left: &str, right: &str) -> bool {
        self.answers
            .get()
            .is_some_and(|kept| kept.contains(&(left.to_string(), right.to_string())))
    }
}

/// `emptyLayerFinding`'s message and remedy for a layer of `count` that matched no file.
pub(crate) fn empty_layer_texts(name: &str, pattern: &str, count: usize) -> (String, String) {
    let drop = if count >= 3 {
        format!(
            " Or drop the layer: {} would remain, still a valid chain.",
            count - 1
        )
    } else {
        format!(
            " Dropping the layer is not available here — a chain needs two, and this one has {count}. Delete the rule instead if the layer should not exist."
        )
    };
    (
        format!(
            "Layer \"{name}\" matched 0 files — a pairing over an empty layer enforces nothing. Fix the layer glob."
        ),
        format!(
            "Fix the .layer(\"{name}\", \"{pattern}\") glob so it matches at least one file.{drop} Until then every pair through this layer is unchecked, so the rule reports nothing whether the code complies or not. {}",
            eess_kernel::violation::UNSUPPRESSABLE
        ),
    )
}

/// A pair condition. The two that take functions are judged only where no pair reaches them.
pub enum PairCond {
    MatchingCounterpart,
    /// `haveConsistentExports(extractLeft, extractRight)`: its description; the extractors are functions.
    NeedsPairs(String),
    /// `haveConsistentExports(extractLeft, extractRight)` with each extractor the caller's, called
    /// back for the files of the pairs: each file's symbols, as a key function's keys.
    ConsistentExports {
        left: crate::host_view::HostKey,
        right: crate::host_view::HostKey,
    },
    /// A pair condition the caller's function judges (`satisfyPairCondition(description, fn)`, or
    /// one written whole): its `evaluate(pairs, context)` called back. `owns_empty`: it diagnoses
    /// its own empty layers (`satisfyPairCondition`'s, eess-ts's `ownsEmptyDiscovery`); one that
    /// does not has its layers' globs gated by the rule first (plan 0081).
    Host {
        id: u64,
        description: String,
        owns_empty: bool,
        /// `satisfyPairCondition(description, fn)`: its empty layers are the engine's findings (as
        /// eess-ts's own `evaluate` gave them), and only its pairs are handed to the caller's `fn`.
        engine_empty: bool,
    },
}

/// A glob of a slice or cross-layer rule, while the rule is judged: `whole_of` compiled each one
/// when it read the rule, and declined the rule if one did not compile.
fn judged_glob(text: &str) -> PathGlob {
    #[expect(
        clippy::expect_used,
        reason = "whole_of declined the rule if this glob did not compile; path_glob is deterministic"
    )]
    path_glob(text).expect("whole_of compiled this glob")
}

pub fn whole_of(rule: &mut Rule, chain: &[Value]) -> Result<(), String> {
    let tsconfig = rule.head == "tsconfig";
    let cross = rule.head == "crossLayer";
    let mut layers: Vec<(String, String)> = Vec::new();
    let mut mapping: Option<Mapping> = None;
    let mut pair_cond: Option<PairCond> = None;
    let mut discovery = None;
    let mut conds = Vec::new();
    let mut requirements: Vec<(String, Value)> = Vec::new();
    for step in chain {
        let a = args(step);
        match (name(step), tsconfig) {
            ("layer", false) if cross => {
                let (layer, glob) = (text_arg(a, 0)?, text_arg(a, 1)?);
                path_glob(&glob)?;
                layers.push((layer, glob));
            }
            ("mapping", false) if cross => {
                // The caller's function, called back for each pair of files.
                if let Some(id) = a
                    .first()
                    .and_then(|f| f.get("host"))
                    .and_then(Value::as_u64)
                {
                    mapping = Some(Mapping::Host(HostPairs::new(id)));
                    continue;
                }
                // The mapping is a function. The two that are the same for every pair of files
                // are known by their exact text; any other text is not judged.
                let source = a
                    .first()
                    .and_then(|f| f.get("source"))
                    .and_then(Value::as_str)
                    .ok_or("a mapping written as a function, with no source recorded")?;
                mapping = Some(Mapping::All(match source.trim() {
                    "() => true" => true,
                    "() => false" => false,
                    _ => return Err("a mapping written as a function".to_string()),
                }));
            }
            ("forEachPair", false) if cross => {}
            ("should", false) if cross => {
                let value = a.first().ok_or("should() takes a pair condition")?;
                if let Some(id) = value.get("host").and_then(Value::as_u64) {
                    // A condition that does not say what an empty layer means has its layers'
                    // globs gated as eess-ts's rule gates them (`ownsDiscoveryDiagnosis()`).
                    let description = value["description"].as_str().unwrap_or("").to_string();
                    pair_cond = Some(PairCond::Host {
                        id,
                        description,
                        owns_empty: value["ownsEmpty"].as_bool() == Some(true),
                        engine_empty: value["emptyByEngine"].as_bool() == Some(true),
                    });
                    continue;
                }
                if value.get("opaque").is_some() {
                    return Err("a pair condition written as a function".to_string());
                }
                let first = steps(value)
                    .ok_or("a pair condition was expected")?
                    .first()
                    .ok_or("a pair condition with no calls")?;
                let host_of = |i: usize| {
                    args(first)
                        .get(i)
                        .and_then(|f| f.get("host"))
                        .and_then(Value::as_u64)
                };
                pair_cond = Some(match name(first) {
                    // The layers it may be handed are read only when the rule's own are fewer than
                    // two, which a chain never gives it.
                    "haveMatchingCounterpart" => PairCond::MatchingCounterpart,
                    "haveConsistentExports" => match (host_of(0), host_of(1)) {
                        (Some(left), Some(right)) => PairCond::ConsistentExports {
                            left: crate::host_view::HostKey::new(left),
                            right: crate::host_view::HostKey::new(right),
                        },
                        _ => PairCond::NeedsPairs(
                            "have consistent exports between paired layers".to_string(),
                        ),
                    },
                    "satisfyPairCondition" => PairCond::NeedsPairs(text_arg(args(first), 0)?),
                    other => return Err(format!("pair condition `{other}` is not ported")),
                });
            }
            ("should" | "andShould", false) => {}
            ("asSeverity" | "excluding" | "expectAllExcluded", _) => {
                crate::eval::step_for_any_builder(rule, step)?
            }
            ("expectMissing", false) => rule.declares_missing(step)?,
            ("because", _) => rule.because = a.first().and_then(Value::as_str).map(str::to_string),
            ("rule", _) => {
                let text = |key: &str| {
                    a.first()
                        .and_then(|o| o.get(key))
                        .and_then(Value::as_str)
                        .map(str::to_string)
                };
                rule.because = text("because").or(rule.because.take());
                rule.suggestion = text("suggestion");
                rule.docs = text("docs");
                // `.rule({ imperative })`, the instruction `describeRule()` gives (finding 5941).
                rule.imperative = text("imperative");
            }
            ("matching", false) => {
                let glob = text_arg(a, 0)?;
                let (full, base) = matching_glob(&glob);
                if !base.is_empty() {
                    path_glob(&full)?;
                }
                discovery = Some(Discovery::Matching(glob));
            }
            ("assignedFrom", false) => {
                let entries = a
                    .first()
                    .and_then(Value::as_object)
                    .ok_or("assignedFrom() takes a definition")?;
                let entries: Vec<(String, String)> = entries
                    .iter()
                    .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                    .collect();
                for (_, glob) in &entries {
                    path_glob(glob)?;
                }
                discovery = Some(Discovery::Assigned(entries));
            }
            ("beFreeOfCycles", false) => conds.push(SliceCond::Cycles {
                ignore_type: a
                    .first()
                    .and_then(|o| o.get("ignoreTypeImports"))
                    .and_then(Value::as_bool)
                    .unwrap_or(true),
            }),
            ("respectLayerOrder", false) => {
                let (layers, ignore_type) = glob_args(a);
                conds.push(SliceCond::Layers {
                    layers,
                    ignore_type,
                });
            }
            ("notDependOn", false) => {
                let (names, ignore_type) = glob_args(a);
                conds.push(SliceCond::NotDependOn { names, ignore_type });
            }
            ("requires", true) => {
                for (key, value) in a
                    .first()
                    .and_then(Value::as_object)
                    .ok_or("requires() takes compiler options")?
                {
                    requirements.retain(|(k, _)| k != key);
                    requirements.push((key.clone(), value.clone()));
                }
            }
            (other, _) => return Err(format!("`{other}` is not ported for {}()", rule.head)),
        }
    }
    if cross {
        if layers.len() < 2 {
            return Err("crossLayer() with fewer than two layers".to_string());
        }
        let cond = pair_cond.ok_or("a cross-layer rule with no condition")?;
        let description = match &cond {
            PairCond::MatchingCounterpart => "have a matching counterpart in the paired layer",
            PairCond::ConsistentExports { .. } => "have consistent exports between paired layers",
            PairCond::NeedsPairs(description) | PairCond::Host { description, .. } => {
                description.as_str()
            }
        };
        rule.sentence = format!(
            "cross-layer [{}] should {description}",
            layers
                .iter()
                .map(|(n, _)| n.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        );
        rule.whole = Some(Whole::CrossLayer {
            layers,
            mapping: mapping.ok_or("a cross-layer rule with no mapping")?,
            cond,
        });
        return Ok(());
    }
    if tsconfig {
        rule.sentence = "tsconfig compiler options must satisfy requirements".to_string();
        rule.whole = Some(Whole::Tsconfig { requirements });
        return Ok(());
    }
    rule.whole = Some(Whole::Slices { discovery, conds });
    Ok(())
}

/// `parseMatchingGlob`: the glob that finds the files, and the prefix a slice's name follows.
pub(crate) fn matching_glob(glob: &str) -> (String, String) {
    let mut normalized = glob;
    while normalized.starts_with("./") || normalized.starts_with("**/") {
        normalized = normalized
            .strip_prefix("./")
            .or_else(|| normalized.strip_prefix("**/"))
            .unwrap_or(normalized);
    }
    let wild = |segment: &str| segment.contains('*') || segment.contains('?');
    let mut normalized = normalized.to_string();
    if normalized.ends_with('/') {
        let without = normalized[..normalized.len() - 1].to_string();
        normalized = if without.split('/').any(wild) {
            without
        } else {
            format!("{normalized}*")
        };
    }
    let segments: Vec<&str> = normalized.split('/').filter(|s| !s.is_empty()).collect();
    let prefix: &[&str] = match segments.iter().position(|s| wild(s)) {
        Some(i) => &segments[..i],
        None => &segments[..segments.len().saturating_sub(1)],
    };
    let base = if prefix.is_empty() {
        String::new()
    } else {
        format!("{}/", prefix.join("/"))
    };
    let full = format!(
        "{}*/**",
        if normalized.starts_with('/') {
            normalized.clone()
        } else {
            format!("**/{normalized}")
        }
    );
    (full, base)
}

pub(crate) struct Slice<'p> {
    pub(crate) name: String,
    pub(crate) files: Vec<&'p File>,
}

fn json_text(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_default()
}

const SLICES_PAGE: &str = "https://github.com/nielspeter/eess/blob/main/docs/slices.md";
const SLICE_TAIL: &str = "A slice rule that discovers nothing enforces nothing.";

fn empty_discovery(context: &Context, discovery: &Discovery) -> String {
    let files = &context.project.files;
    match discovery {
        Discovery::Matching(glob) => {
            let (_, prefix) = matching_glob(glob);
            if prefix.is_empty() {
                return format!(
                    "matching({}) has no literal directory prefix, so there is nothing to locate in your file paths. It needs at least one plain directory segment before the wildcard, e.g. \"src/features/*\". {SLICE_TAIL}",
                    json_text(glob)
                );
            }
            if files.iter().any(|f| f.path.contains(&prefix)) {
                return format!(
                    "matching({}) resolved no slices even though the prefix {} does occur in this project's files, so the rest of the glob matched nothing. If a path segment contains \"(\", \")\", \"{{\", \"}}\" or \"!\", those are pattern syntax rather than literal characters here — match that level with \"*\" instead. {SLICE_TAIL}",
                    json_text(glob),
                    json_text(&prefix)
                );
            }
            format!(
                "matching({}) resolved no slices: the prefix {} was not found in any of this project's {} file paths. Compare it against a real path — the segment after the prefix names each slice (a directory when files are nested under it, otherwise each matching file name). {SLICE_TAIL}",
                json_text(glob),
                json_text(&prefix),
                files.len()
            )
        }
        Discovery::Assigned(entries) => {
            if entries.is_empty() {
                return format!(
                    "assignedFrom() was given no entries, so there are no slices to check. Pass at least one name-to-glob mapping, e.g. {{ services: \"**/src/services/**\" }}. {SLICE_TAIL}"
                );
            }
            let advice = [
                (
                    "dot-segment",
                    "a \"./\" segment never occurs in an absolute file path — remove it and anchor instead (\"./src/x/**\" -> \"**/src/x/**\")",
                ),
                (
                    "unanchored",
                    "these are matched against ABSOLUTE file paths, so a project-relative glob matches nothing — prefix these with \"**/\"",
                ),
                (
                    "no-match",
                    "these are anchored but matched no file. Common causes: the glob names a directory rather than the files inside it (append \"/**\"), a path segment is misspelled, or the directory holds no source files",
                ),
            ];
            #[expect(clippy::expect_used, reason = "a constant pattern that compiles")]
            let shared = JsRegex::new("shared", "i").expect("pattern");
            let mut clauses = Vec::new();
            for (fault, text) in advice {
                let group: Vec<&(String, String)> = entries
                    .iter()
                    .filter(|(_, glob)| judged_glob(glob).fault.unwrap_or("no-match") == fault)
                    .collect();
                if group.is_empty() {
                    continue;
                }
                let mut ordered: Vec<&(String, String)> = group
                    .iter()
                    .copied()
                    .filter(|(n, _)| shared.is_match(n))
                    .collect();
                ordered.extend(group.iter().copied().filter(|(n, _)| !shared.is_match(n)));
                let head: Vec<String> = ordered
                    .iter()
                    .take(4)
                    .map(|(n, g)| format!("{n}: {}", json_text(g)))
                    .collect();
                let rest = ordered.len().saturating_sub(4);
                let named = head.join(", ")
                    + &if rest > 0 {
                        format!(", and {rest} more")
                    } else {
                        String::new()
                    };
                clauses.push(format!("{text}: {named}"));
            }
            format!(
                "Every slice in assignedFrom(...) is empty. {}. {SLICE_TAIL}",
                clauses.join(". Separately, ")
            )
        }
    }
}

fn slice_edges(
    file: &File,
    cycles: bool,
    ignore_type: bool,
) -> impl Iterator<Item = &crate::project::ModuleEdge> {
    file.edges.iter().filter(move |e| {
        let counts = if cycles {
            e.kind == "import" || e.kind == "reexport"
        } else {
            e.kind != "require"
        };
        let erased = if cycles {
            e.erases_module_request
        } else {
            e.type_only
        };
        counts && !(ignore_type && erased)
    })
}

/// `tarjanSCC(nodeCount, edges)` (`helpers/tarjan.ts`): the strongly connected components of more
/// than one node, in the order Tarjan's walk closes them. A neighbour outside the graph is passed
/// over, as JavaScript reads an index past the array's end.
pub fn tarjan(count: usize, adjacency: &HashMap<usize, Vec<usize>>) -> Vec<Vec<usize>> {
    struct State<'a> {
        index: Vec<i64>,
        low: Vec<i64>,
        on: Vec<bool>,
        stack: Vec<usize>,
        next: i64,
        out: Vec<Vec<usize>>,
        adjacency: &'a HashMap<usize, Vec<usize>>,
    }
    fn connect(s: &mut State, v: usize) {
        s.index[v] = s.next;
        s.low[v] = s.next;
        s.next += 1;
        s.stack.push(v);
        s.on[v] = true;
        for &w in s.adjacency.get(&v).map_or(&[][..], Vec::as_slice) {
            if s.index.get(w) == Some(&-1) {
                connect(s, w);
                s.low[v] = s.low[v].min(s.low[w]);
            } else if s.on.get(w) == Some(&true) {
                s.low[v] = s.low[v].min(s.index[w]);
            }
        }
        if s.low[v] == s.index[v] {
            let mut scc = Vec::new();
            while let Some(w) = s.stack.pop() {
                s.on[w] = false;
                scc.push(w);
                if w == v {
                    break;
                }
            }
            if scc.len() > 1 {
                s.out.push(scc);
            }
        }
    }
    let mut state = State {
        index: vec![-1; count],
        low: vec![-1; count],
        on: vec![false; count],
        stack: Vec::new(),
        next: 0,
        out: Vec::new(),
        adjacency,
    };
    for v in 0..count {
        if state.index[v] == -1 {
            connect(&mut state, v);
        }
    }
    state.out
}

fn configuration(
    rule: &Rule,
    message: String,
    suggestion: Option<String>,
    docs: Option<String>,
) -> Finding {
    // `metaViolation`: a slice rule with no id is named `slices`, not by its sentence.
    let named = if rule.id == crate::eval::NO_ID {
        "slices".to_string()
    } else {
        rule.id.clone()
    };
    Finding {
        rule: named.clone(),
        rule_id: rule.id.clone(),
        severity: "error",
        element: named,
        file: String::new(),
        line: 0,
        kind: "configuration",
        message,
        because: rule.because.clone(),
        suggestion,
        docs,
        code_frame: None,
        measured: None,
        related_files: None,
        identity: None,
        framed: false,
        keys: Some(crate::shapes::SLICE_META),
    }
}

/// The slice pairs of an `assignedFrom` definition whose globs both match a file (eess bug 0685,
/// finding 6118): `(first, later, files, example)`, the first slice by key order the one that
/// holds the files, `later` the one whose glob matches them too and never sees them, `files` how
/// many, `example` the first of them in the project's order. In key order of the pair.
fn overlaps(context: &Context, entries: &[(String, String)]) -> Vec<(usize, usize, usize, String)> {
    let matchers: Vec<PathGlob> = entries.iter().map(|(_, glob)| judged_glob(glob)).collect();
    let mut pairs: Vec<(usize, usize, usize, String)> = Vec::new();
    for file in &context.project.files {
        let mut matched = matchers
            .iter()
            .enumerate()
            .filter(|(_, m)| context.matches_path(m, &file.path, &file.path))
            .map(|(i, _)| i);
        let Some(first) = matched.next() else {
            continue;
        };
        for later in matched {
            match pairs.iter_mut().find(|p| p.0 == first && p.1 == later) {
                Some(pair) => pair.2 += 1,
                None => pairs.push((first, later, 1, file.path.clone())),
            }
        }
    }
    pairs.sort_by_key(|p| (p.0, p.1));
    pairs
}

/// A file's path as an overlap names it: relative to the folder of the project's tsconfig where
/// the file sits under it, else as the project holds it.
fn shown_path<'a>(context: &Context, path: &'a str) -> std::borrow::Cow<'a, str> {
    let config = std::path::Path::new(&context.project.config_path);
    let Some(folder) = config.parent() else {
        return path.into();
    };
    let folder = if folder.is_absolute() {
        folder.to_path_buf()
    } else {
        match std::env::current_dir() {
            Ok(cwd) => cwd.join(folder),
            Err(_) => return path.into(),
        }
    };
    match std::path::Path::new(path).strip_prefix(&folder) {
        Ok(rest) if !rest.as_os_str().is_empty() => rest.to_string_lossy().into_owned().into(),
        _ => path.into(),
    }
}

/// The configuration finding of an `assignedFrom` definition whose globs overlap (eess bug 0685,
/// finding 6118): a file goes to the first slice whose glob matches it, so a later slice whose
/// glob matches it too never sees it, and a rule over that slice passes over its dependencies.
/// Reported whatever the keys' order, so the order never decides the verdict. `None` where every
/// file matches one glob at most.
fn overlap_finding(
    context: &Context,
    rule: &Rule,
    entries: &[(String, String)],
) -> Option<Finding> {
    let pairs = overlaps(context, entries);
    if pairs.is_empty() {
        return None;
    }
    let named: Vec<String> = pairs
        .iter()
        .take(4)
        .map(|(first, later, files, example)| {
            let (a, a_glob) = &entries[*first];
            let (b, b_glob) = &entries[*later];
            format!(
                "\"{b}\" ({}) matches {files} file{} that \"{a}\" ({}) holds, e.g. {}",
                json_text(b_glob),
                if *files == 1 { "" } else { "s" },
                json_text(a_glob),
                shown_path(context, example)
            )
        })
        .collect();
    let rest = pairs.len().saturating_sub(4);
    let more = if rest > 0 {
        format!("; and {rest} more pair{}", if rest == 1 { "" } else { "s" })
    } else {
        String::new()
    };
    Some(configuration(
        rule,
        format!(
            "assignedFrom(...) gives a file to more than one slice: a file belongs to the first slice whose glob matches it, so a later slice whose glob matches it too never holds it, and what the rule checks depends on the order of the keys. {}{more}.",
            named.join("; ")
        ),
        Some("Make the globs disjoint, so each file matches one slice's glob: narrow the broader glob (an extglob such as \"src/!(inner)/**\" leaves a folder out), or merge the two slices.".to_string()),
        Some("https://github.com/nielspeter/eess/blob/main/docs/slices.md".to_string()),
    ))
}

/// The finding, and what to do, of the glob of a slice or a layer that reads the name of a folder that
/// is there as syntax (eess bug 1142): it holds none of that folder's files, and a rule about it
/// passes over them. `of` is what the rule calls it. A slice has one glob, so a pattern that is
/// meant is written in another form, and not as two globs.
fn misread_glob(context: &Context, glob: &str, of: &str) -> Option<(String, String)> {
    let reading = crate::misread::Reading::of(glob)?;
    let file = crate::vacuity::Kind::FilePath;
    let misread = context.world.ground().misread_path(glob, &reading, file)?;
    Some(misread.finding(
        &format!("The glob of {of}"),
        "If the pattern is what you mean, write it in a form that is not that path's name (\"src/@(a|b)/**\" for \"src/(a|b)/**\").",
    ))
}

/// The slices a discovery finds in the project's files.
pub(crate) fn resolve_slices<'p>(context: &Context<'p>, discovery: &Discovery) -> Vec<Slice<'p>> {
    let files = &context.project.files;
    let mut slices: Vec<Slice> = Vec::new();
    match discovery {
        Discovery::Matching(glob) => {
            let (full, base) = matching_glob(glob);
            if !base.is_empty() {
                let matcher = judged_glob(&full);
                for file in files {
                    if !context.matches_path(&matcher, &file.path, &file.path) {
                        continue;
                    }
                    let Some(at) = file.path.find(&base) else {
                        continue;
                    };
                    let name = file.path[at + base.len()..]
                        .split('/')
                        .next()
                        .unwrap_or_default();
                    if name.is_empty() {
                        continue;
                    }
                    match slices.iter_mut().find(|s| s.name == name) {
                        Some(slice) => slice.files.push(file),
                        None => slices.push(Slice {
                            name: name.to_string(),
                            files: vec![file],
                        }),
                    }
                }
            }
        }
        Discovery::Assigned(entries) => {
            let matchers: Vec<PathGlob> =
                entries.iter().map(|(_, glob)| judged_glob(glob)).collect();
            slices = entries
                .iter()
                .map(|(name, _)| Slice {
                    name: name.clone(),
                    files: Vec::new(),
                })
                .collect();
            for file in files {
                if let Some(i) = matchers
                    .iter()
                    .position(|m| context.matches_path(m, &file.path, &file.path))
                {
                    slices[i].files.push(file);
                }
            }
        }
    }
    slices
}

/// `SliceRuleBuilder.assertionAdvice()`.
pub(crate) const SLICES_ADVICE: &str = "this rule has no condition, so it asserts nothing and can never fail. Add a condition after .should(), e.g. beFreeOfCycles(), respectLayerOrder(...) or notDependOn(...).";

/// `TsconfigBuilder.assertionAdvice()`.
pub(crate) const TSCONFIG_ADVICE: &str = "this rule has no requirements, so it asserts nothing and can never fail. Add .requires({...}) with at least one compiler option, or delete the rule.";

/// What a whole rule that asserts nothing is called and told: a slice rule with no condition, a
/// tsconfig rule with no requirement. `None` for a rule that asserts something.
pub(crate) fn whole_asserts_nothing(
    context: &Context,
    rule: &Rule,
) -> Option<(String, &'static str)> {
    match &rule.whole {
        Some(Whole::Slices { discovery, conds }) if conds.is_empty() => {
            let slices = discovery
                .as_ref()
                .map(|d| resolve_slices(context, d))
                .unwrap_or_default();
            let names: Vec<&str> = slices.iter().map(|s| s.name.as_str()).collect();
            Some((
                format!("slices [{}] should ", names.join(", ")),
                SLICES_ADVICE,
            ))
        }
        Some(Whole::Tsconfig { requirements }) if requirements.is_empty() => {
            Some((rule.sentence.clone(), TSCONFIG_ADVICE))
        }
        _ => None,
    }
}

/// The findings of a slice rule's own globs, said before all else: each slice whose glob misreads a
/// folder's name (eess bug 1142), and, of a rule with no file in any slice, that every one is
/// `empty`. Each empty slice is then named once, by its own cause: a misread one is left out of the
/// second, and the others are not, for once it is mended an empty slice among live ones is not said.
fn misread_slices(
    context: &Context,
    rule: &Rule,
    discovery: &Discovery,
    empty: bool,
) -> Vec<Finding> {
    let told = |message: String, remedy: String| {
        configuration(rule, message, Some(remedy), Some(SLICES_PAGE.to_string()))
    };
    let nothing = |discovery: &Discovery| {
        told(
            empty_discovery(context, discovery),
            "A slice rule that discovers nothing cannot enforce anything: correct the cause named in the message, or remove the rule.".to_string(),
        )
    };
    let Discovery::Assigned(entries) = discovery else {
        return empty.then(|| nothing(discovery)).into_iter().collect();
    };
    let mut found: Vec<Finding> = Vec::new();
    let mut others: Vec<(String, String)> = Vec::new();
    for (name, glob) in entries {
        match misread_glob(context, glob, &format!("slice {}", json_text(name))) {
            Some((message, remedy)) => found.push(told(message, remedy)),
            None => others.push((name.clone(), glob.clone())),
        }
    }
    if !empty {
        return found;
    }
    // One that is declared missing (plan 1248) is not misspelt, and is told no cause.
    let declared = others.len();
    others.retain(|(name, _)| !rule.says_missing(name));
    if found.is_empty() && others.is_empty() && declared > 0 {
        found.push(told(
            format!(
                "Every slice in assignedFrom(...) is declared missing, so there is nothing to compare. {SLICE_TAIL}"
            ),
            "Define a slice that has a file, or remove the rule until one of these does.".to_string(),
        ));
    } else if found.is_empty() || !others.is_empty() {
        found.push(nothing(&Discovery::Assigned(others)));
    }
    found
}

/// The findings of a slice rule's conditions that ask nothing, for want of a slice that `assignedFrom()`
/// defines (bug 1208): a name in `notDependOn()` that is none, and an order with fewer than two names that are one. The rule
/// holds both the list and the names. A condition with no name at all is `eval::asks_nothing`'s, whatever defines the slices. Of an order that names two or more slices, or each
/// that there is, nothing is said: a name that is not there is passed over, as `respectLayerOrder()` has always said of
/// itself, so one order may be kept for several packages, one with a single layer too. Nor of `matching()`: its slices are
/// the folders there are, and one that is not may be meant.
fn names_no_slice(rule: &Rule, discovery: &Discovery, conds: &[SliceCond]) -> Vec<Finding> {
    let Discovery::Assigned(entries) = discovery else {
        return Vec::new();
    };
    let listed = |names: &[&String]| {
        let quoted: Vec<String> = names.iter().map(|name| json_text(name)).collect();
        match quoted.split_last() {
            Some((last, before)) if !before.is_empty() => {
                format!("{} and {last}", before.join(", "))
            }
            _ => quoted.concat(),
        }
    };
    let defined: Vec<&String> = entries.iter().map(|(name, _)| name).collect();
    let defines = if defined.is_empty() {
        "no slice".to_string()
    } else {
        listed(&defined)
    };
    let mut found = Vec::new();
    for cond in conds {
        let (condition, names, of_order) = match cond {
            SliceCond::Layers { layers, .. } => ("respectLayerOrder()", layers, true),
            SliceCond::NotDependOn { names, .. } => ("notDependOn()", names, false),
            SliceCond::Cycles { .. } => continue,
        };
        let mut names: Vec<&String> = names.iter().collect();
        let mut seen = HashSet::new();
        names.retain(|name| seen.insert(*name));
        let (known, unknown): (Vec<&String>, Vec<&String>) =
            names.iter().partition(|name| defined.contains(name));
        let (said, remedy) = if unknown.is_empty()
            || (of_order && (known.len() > 1 || known.len() == defined.len()))
        {
            continue;
        } else {
            let (which, those) = if unknown.len() == 1 {
                ("which is no slice", "that name and what it was")
            } else {
                ("which are no slices", "those names and what they were")
            };
            let so = match known.as_slice() {
                _ if !of_order => {
                    format!("nothing is asked of {those} written for passes")
                }
                [] => "no slice is left of the order and nothing is compared".to_string(),
                left => format!(
                    "{} alone is left of the order and nothing is compared",
                    listed(left)
                ),
            };
            (
                format!(
                    "{condition} names {}, {which} of this rule: assignedFrom() defines {defines}, so {so}",
                    listed(&unknown),
                ),
                "Write the name as assignedFrom() has it, or define the slice there.",
            )
        };
        found.push(configuration(
            rule,
            format!(
                "{said}. {remedy} {}",
                eess_kernel::violation::UNSUPPRESSABLE
            ),
            Some(remedy.to_string()),
            Some(SLICES_PAGE.to_string()),
        ));
    }
    found
}

fn judge_slices(
    context: &Context,
    rule: &Rule,
    discovery: &Discovery,
    conds: &[SliceCond],
) -> Vec<Finding> {
    let slices = resolve_slices(context, discovery);
    // `examinedUnits()`: the slices that hold at least one file.
    let held = slices.iter().filter(|s| !s.files.is_empty());
    let files = slices.iter().flat_map(|s| s.files.iter().copied());
    WHOLE_EXAMINED.set(Units::of(held.count(), files));
    let empty = slices.iter().all(|s| s.files.is_empty());
    let mut found = misread_slices(context, rule, discovery, empty);
    found.extend(names_no_slice(rule, discovery, conds));
    if empty {
        return found;
    }
    let wording: Vec<String> = conds
        .iter()
        .map(|c| match c {
            SliceCond::Cycles { .. } => "be free of cycles".to_string(),
            SliceCond::Layers { layers, .. } => {
                format!("respect layer order [{}]", layers.join(" -> "))
            }
            SliceCond::NotDependOn { names, .. } => format!("not depend on [{}]", names.join(", ")),
        })
        .collect();
    let sentence = format!(
        "slices [{}] should {}",
        slices
            .iter()
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>()
            .join(", "),
        wording.join(" and ")
    );
    WHOLE_WORDS.with(|words| words.replace(Some(sentence.clone())));
    let mut owner: HashMap<&str, &str> = HashMap::new();
    for slice in &slices {
        for file in &slice.files {
            owner.insert(file.path.as_str(), slice.name.as_str());
        }
    }
    // Globs that overlap are reported first, whatever the condition finds (eess bug 0685).
    if let Discovery::Assigned(entries) = discovery {
        found.extend(overlap_finding(context, rule, entries));
    }
    // Each finding with its identity (`slice.ts`): a cycle by its edge, a dependency by its site.
    let mut push = |file: &str, element: &str, line: u32, message: String, identity: String| {
        found.push(Finding {
            rule: sentence.clone(),
            rule_id: rule.id.clone(),
            severity: "error",
            element: element.to_string(),
            file: file.to_string(),
            line,
            kind: "violation",
            message,
            because: rule.because.clone(),
            suggestion: rule.suggestion.clone(),
            docs: rule.docs.clone(),
            code_frame: None,
            measured: None,
            related_files: None,
            identity: Some(identity),
            framed: false,
            keys: Some(crate::shapes::IDENTITY_FIRST),
        });
    };
    for cond in conds {
        let (cycles, ignore_type) = match cond {
            SliceCond::Cycles { ignore_type } => (true, *ignore_type),
            SliceCond::Layers { ignore_type, .. } | SliceCond::NotDependOn { ignore_type, .. } => {
                (false, *ignore_type)
            }
        };
        // The slice graph: one edge per ordered pair, in the order first met.
        let mut edges: Vec<(&str, &str)> = Vec::new();
        for slice in &slices {
            for file in &slice.files {
                for edge in slice_edges(file, cycles, ignore_type) {
                    // A file of the project that TypeScript calls no module is one all the same (bug 1190).
                    let Some(target) = edge.path().and_then(|p| owner.get(p)) else {
                        continue;
                    };
                    if *target != slice.name && !edges.contains(&(slice.name.as_str(), *target)) {
                        edges.push((slice.name.as_str(), *target));
                    }
                }
            }
        }
        let details = |from: &str, to: &str| -> Vec<(&File, &crate::project::ModuleEdge)> {
            let Some(slice) = slices.iter().find(|s| s.name == from) else {
                return Vec::new();
            };
            let mut out = Vec::new();
            for file in &slice.files {
                for edge in slice_edges(file, cycles, ignore_type) {
                    if edge
                        .path()
                        .and_then(|p| owner.get(p))
                        .is_some_and(|t| *t == to)
                    {
                        out.push((*file, edge));
                    }
                }
            }
            out
        };
        match cond {
            SliceCond::Cycles { .. } => {
                let index: HashMap<&str, usize> = slices
                    .iter()
                    .enumerate()
                    .map(|(i, s)| (s.name.as_str(), i))
                    .collect();
                let mut adjacency: HashMap<usize, Vec<usize>> = HashMap::new();
                for (from, to) in &edges {
                    adjacency.entry(index[from]).or_default().push(index[to]);
                }
                for scc in tarjan(slices.len(), &adjacency) {
                    let mut members: Vec<&str> =
                        scc.iter().map(|&i| slices[i].name.as_str()).collect();
                    members.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
                    members.dedup();
                    let mut internal: Vec<(&str, &str)> = edges
                        .iter()
                        .copied()
                        .filter(|(f, t)| members.contains(f) && members.contains(t))
                        .collect();
                    internal.sort_by(|a, b| {
                        a.0.encode_utf16()
                            .cmp(b.0.encode_utf16())
                            .then(a.1.encode_utf16().cmp(b.1.encode_utf16()))
                    });
                    for (from, to) in internal {
                        let mut sites = details(from, to);
                        sites.sort_by(|a, b| {
                            a.0.path
                                .encode_utf16()
                                .cmp(b.0.path.encode_utf16())
                                .then(a.1.line.cmp(&b.1.line))
                        });
                        if let Some((file, edge)) = sites.first() {
                            push(
                                &file.path,
                                &format!("{from} -> {to}"),
                                edge.line,
                                format!(
                                    "Cycle detected: \"{from}\" {} \"{to}\" at {}:{}, part of a cycle with: {}",
                                    verb(edge.kind),
                                    base_name(&file.path),
                                    edge.line,
                                    members.join(", ")
                                ),
                                format!("cycle-edge::{from}->{to}"),
                            );
                        }
                    }
                }
            }
            SliceCond::Layers { layers, .. } => {
                for (from, to) in &edges {
                    let (Some(from_at), Some(to_at)) = (
                        layers.iter().position(|l| l == from),
                        layers.iter().position(|l| l == to),
                    ) else {
                        continue;
                    };
                    if to_at < from_at {
                        let allowed = layers[from_at + 1..].join(", ");
                        for (file, edge) in details(from, to) {
                            push(
                                &file.path,
                                base_name(&file.path),
                                edge.line,
                                format!(
                                    "Layer \"{from}\" {} higher layer \"{to}\" (allowed: {})",
                                    verb(edge.kind),
                                    if allowed.is_empty() { "none" } else { &allowed }
                                ),
                                site_identity(from, to, file, edge),
                            );
                        }
                    }
                }
            }
            SliceCond::NotDependOn { names, .. } => {
                for (from, to) in &edges {
                    if names.iter().any(|n| n == to) {
                        for (file, edge) in details(from, to) {
                            push(
                                &file.path,
                                base_name(&file.path),
                                edge.line,
                                format!(
                                    "Slice \"{from}\" {} forbidden slice \"{to}\"",
                                    verb(edge.kind)
                                ),
                                site_identity(from, to, file, edge),
                            );
                        }
                    }
                }
            }
        }
    }
    found
}

/// `siteIdentity` (`slice.ts`): the slice pair, then the file, the edge's kind, its specifier as
/// written and what tells it from its siblings (`edgeDiscriminator`). No line: it moves.
fn site_identity(from: &str, to: &str, file: &File, edge: &crate::project::ModuleEdge) -> String {
    format!(
        "{from}->{to}::{}::{}::{}::{}",
        file.path,
        edge.kind,
        edge.specifier,
        crate::eval::edge_discriminator(edge)
    )
}

fn enum_number(key: &str, text: &str) -> Option<i64> {
    let lower = text.to_lowercase();
    let table: &[(&str, i64)] = match key {
        "target" => &[
            ("es3", 0),
            ("es5", 1),
            ("es6", 2),
            ("es2015", 2),
            ("es2016", 3),
            ("es2017", 4),
            ("es2018", 5),
            ("es2019", 6),
            ("es2020", 7),
            ("es2021", 8),
            ("es2022", 9),
            ("es2023", 10),
            ("es2024", 11),
            ("esnext", 99),
        ],
        "module" => &[
            ("none", 0),
            ("commonjs", 1),
            ("amd", 2),
            ("umd", 3),
            ("system", 4),
            ("es6", 5),
            ("es2015", 5),
            ("es2020", 6),
            ("es2022", 7),
            ("esnext", 99),
            ("node16", 100),
            ("node18", 101),
            ("node20", 102),
            ("nodenext", 199),
            ("preserve", 200),
        ],
        "moduleResolution" => &[
            ("classic", 1),
            ("node", 2),
            ("node10", 2),
            ("node16", 3),
            ("nodenext", 99),
            ("bundler", 100),
        ],
        "jsx" => &[
            ("preserve", 1),
            ("react", 2),
            ("react-native", 3),
            ("react-jsx", 4),
            ("react-jsxdev", 5),
        ],
        "newLine" => &[("crlf", 0), ("lf", 1)],
        "moduleDetection" => &[("legacy", 1), ("auto", 2), ("force", 3)],
        _ => return None,
    };
    table
        .iter()
        .find(|(name, _)| *name == lower)
        .map(|(_, n)| *n)
}

fn enum_name(key: &str, value: i64) -> Option<&'static str> {
    let table: &[(i64, &str)] = match key {
        "target" => &[
            (0, "ES3"),
            (1, "ES5"),
            (2, "ES2015"),
            (3, "ES2016"),
            (4, "ES2017"),
            (5, "ES2018"),
            (6, "ES2019"),
            (7, "ES2020"),
            (8, "ES2021"),
            (9, "ES2022"),
            (10, "ES2023"),
            (11, "ES2024"),
            (99, "Latest"),
            (100, "JSON"),
        ],
        "module" => &[
            (0, "None"),
            (1, "CommonJS"),
            (2, "AMD"),
            (3, "UMD"),
            (4, "System"),
            (5, "ES2015"),
            (6, "ES2020"),
            (7, "ES2022"),
            (99, "ESNext"),
            (100, "Node16"),
            (101, "Node18"),
            (102, "Node20"),
            (199, "NodeNext"),
            (200, "Preserve"),
        ],
        "moduleResolution" => &[
            (1, "Classic"),
            (2, "Node10"),
            (3, "Node16"),
            (99, "NodeNext"),
            (100, "Bundler"),
        ],
        _ => return None,
    };
    table
        .iter()
        .find(|(n, _)| *n == value)
        .map(|(_, name)| *name)
}

const STRICT_FAMILY: [&str; 9] = [
    "alwaysStrict",
    "noImplicitAny",
    "noImplicitThis",
    "strictBindCallApply",
    "strictBuiltinIteratorReturn",
    "strictFunctionTypes",
    "strictNullChecks",
    "strictPropertyInitialization",
    "useUnknownInCatchVariables",
];

/// A compiler option as the loaded project holds it: names of enums as numbers, libraries as
/// file names, directories as absolute paths.
fn resolved_option(key: &str, value: &Value, dir: &str) -> Value {
    match (key, value) {
        (
            "target" | "module" | "moduleResolution" | "jsx" | "newLine" | "moduleDetection",
            Value::String(text),
        ) => enum_number(key, text).map_or(value.clone(), Value::from),
        ("lib", Value::Array(list)) => Value::Array(
            list.iter()
                .map(|v| match v.as_str() {
                    Some(name) => {
                        let lower = name.to_lowercase();
                        let lower = match lower.as_str() {
                            "es6" => "es2015",
                            "es7" => "es2016",
                            other => other,
                        }
                        .to_string();
                        Value::String(format!("lib.{lower}.d.ts"))
                    }
                    None => v.clone(),
                })
                .collect(),
        ),
        (
            "outDir" | "rootDir" | "baseUrl" | "declarationDir" | "outFile" | "tsBuildInfoFile",
            Value::String(path),
        ) => {
            if path.starts_with('/') {
                return value.clone();
            }
            let mut parts: Vec<&str> = dir.split('/').collect();
            for part in path.split('/') {
                match part {
                    "" | "." => {}
                    ".." => {
                        parts.pop();
                    }
                    other => parts.push(other),
                }
            }
            Value::String(parts.join("/"))
        }
        _ => value.clone(),
    }
}

fn shown_value(key: &str, value: Option<&Value>) -> String {
    match value {
        None => "(unset)".to_string(),
        Some(Value::Number(n)) => n.as_i64().and_then(|i| enum_name(key, i)).map_or_else(
            || crate::eval::js_number(n.as_f64().unwrap_or_default()),
            str::to_string,
        ),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::String(s)) => s.clone(),
        Some(other) => serde_json::to_string(other).unwrap_or_default(),
    }
}

fn values_equal(key: &str, a: &Value, b: &Value) -> bool {
    if (key == "lib" || key == "types") && a.is_array() && b.is_array() {
        let norm = |v: &Value| {
            let mut list: Vec<String> = v
                .as_array()
                .map(|l| l.iter().map(|x| x.to_string()).collect())
                .unwrap_or_default();
            list.sort();
            list
        };
        return norm(a) == norm(b);
    }
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .zip(y.iter())
                    .all(|((ka, va), (kb, vb))| ka == kb && values_equal("", va, vb))
        }
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len()
                && x.iter()
                    .zip(y.iter())
                    .all(|(va, vb)| values_equal("", va, vb))
        }
        _ => a == b,
    }
}

fn judge_tsconfig(
    context: &Context,
    rule: &Rule,
    requirements: &[(String, Value)],
) -> Vec<Finding> {
    let config = &context.project.config_path;
    let dir = &config[..config.rfind('/').unwrap_or(0)];
    // The project was loaded from this tsconfig; one that cannot be read again now fails the
    // rule with the reason, rather than being judged on no options.
    // A project the host holds: its ts-morph project's options, already resolved.
    let options: HashMap<String, Value> = if let Some(held) = &context.world.held_options {
        held.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
    } else {
        let written = match crate::tsconfig::options(config) {
            Ok(written) => written,
            Err(error) => return vec![configuration(rule, error, None, None)],
        };
        written
            .iter()
            .map(|(k, v)| (k.clone(), resolved_option(k, v, dir)))
            .collect()
    };
    let truthy = |v: Option<&Value>| match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64() != Some(0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    };
    let mut found = Vec::new();
    for (key, expected) in requirements {
        let family = STRICT_FAMILY.contains(&key.as_str());
        let actual: Option<Value> = if family {
            Some(Value::Bool(match options.get(key) {
                Some(explicit) => truthy(Some(explicit)),
                None => truthy(options.get("strict")),
            }))
        } else {
            options.get(key).cloned()
        };
        if actual
            .as_ref()
            .is_some_and(|a| values_equal(key, expected, a))
        {
            continue;
        }
        let literal = match expected {
            Value::Number(n) => n
                .as_i64()
                .and_then(|i| enum_name(key, i))
                .map_or_else(|| expected.to_string(), |name| format!("\"{name}\"")),
            other => serde_json::to_string(other).unwrap_or_default(),
        };
        let base = format!("Set \"{key}\": {literal} in compilerOptions.");
        let suggestion = if family && expected == &Value::Bool(true) {
            if truthy(options.get("strict")) && options.get(key) == Some(&Value::Bool(false)) {
                format!(
                    "Remove the explicit \"{key}\": false override — it disables a flag \"strict\" turns on."
                )
            } else {
                format!("{base} Or enable \"strict\".")
            }
        } else {
            base
        };
        found.push(Finding {
            rule: rule.sentence.clone(),
            rule_id: rule.id.clone(),
            severity: "error",
            element: key.clone(),
            file: config.clone(),
            line: 1,
            kind: "violation",
            message: format!(
                "compiler option \"{key}\": required {}, actual {}",
                shown_value(key, Some(expected)),
                shown_value(key, actual.as_ref())
            ),
            because: rule.because.clone(),
            suggestion: Some(suggestion),
            docs: rule.docs.clone(),
            code_frame: None,
            measured: None,
            related_files: None,
            identity: None,
            framed: false,
            keys: Some(crate::shapes::TSCONFIG),
        });
    }
    found
}

/// Whether `rule` is a slice rule, whose sentence [`slices_read`] writes from the slices found.
pub(crate) fn reads_slices(rule: &Rule) -> bool {
    matches!(rule.whole, Some(Whole::Slices { .. }))
}

/// A slice rule over a project as `SliceRuleBuilder` reads it before judging: its sentence
/// (`buildRuleDescription()`: the slices it resolves, by name, then its conditions' words, `should`
/// said even with none) and `examinedUnits()` (the slices that hold a file). `None`: not a slice rule.
pub(crate) fn slices_read(context: &Context, rule: &Rule) -> Option<(String, usize)> {
    let Some(Whole::Slices { discovery, conds }) = &rule.whole else {
        return None;
    };
    let slices = discovery
        .as_ref()
        .map(|d| resolve_slices(context, d))
        .unwrap_or_default();
    let names: Vec<&str> = slices.iter().map(|s| s.name.as_str()).collect();
    let examined = slices.iter().filter(|s| !s.files.is_empty()).count();
    Some((
        format!(
            "slices [{}] should {}",
            names.join(", "),
            slice_wording(conds).join(" and ")
        ),
        examined,
    ))
}

/// What a slice condition made by eess-ts's own function (`beFreeOfCycles()`,
/// `respectLayerOrder(…)`, `notDependOn(…)`) says of itself, its `description`, asked outside a
/// rule: a caller that reads a slice rule's conditions reads it (finding 5941). `None` for any other
/// step.
pub fn slice_condition_words(step: &Value) -> Option<String> {
    let a = args(step);
    let cond = match name(step) {
        "beFreeOfCycles" => SliceCond::Cycles { ignore_type: true },
        "respectLayerOrder" => {
            let (layers, ignore_type) = glob_args(a);
            SliceCond::Layers {
                layers,
                ignore_type,
            }
        }
        "notDependOn" => {
            let (names, ignore_type) = glob_args(a);
            SliceCond::NotDependOn { names, ignore_type }
        }
        _ => return None,
    };
    slice_wording(std::slice::from_ref(&cond)).pop()
}

/// Each slice condition's description.
fn slice_wording(conds: &[SliceCond]) -> Vec<String> {
    conds
        .iter()
        .map(|c| match c {
            SliceCond::Cycles { .. } => "be free of cycles".to_string(),
            SliceCond::Layers { layers, .. } => {
                format!("respect layer order [{}]", layers.join(" -> "))
            }
            SliceCond::NotDependOn { names, .. } => format!("not depend on [{}]", names.join(", ")),
        })
        .collect()
}

/// `buildRuleDescription()` of a slice rule over a project with no files: the slices are the
/// ones `assignedFrom` names (it makes one per key whether or not anything matched), else none.
pub fn empty_slice_sentence(rule: &Rule) -> Option<String> {
    let Some(Whole::Slices { discovery, conds }) = &rule.whole else {
        return None;
    };
    let names: Vec<&str> = match discovery {
        Some(Discovery::Assigned(entries)) => {
            entries.iter().map(|(name, _)| name.as_str()).collect()
        }
        _ => Vec::new(),
    };
    let wording: Vec<String> = conds
        .iter()
        .map(|c| match c {
            SliceCond::Cycles { .. } => "be free of cycles".to_string(),
            SliceCond::Layers { layers, .. } => {
                format!("respect layer order [{}]", layers.join(" -> "))
            }
            SliceCond::NotDependOn { names, .. } => format!("not depend on [{}]", names.join(", ")),
        })
        .collect();
    Some(format!(
        "slices [{}] should {}",
        names.join(", "),
        wording.join(" and ")
    ))
}

thread_local! {
    /// The units the whole rule just judged on this thread examined.
    static WHOLE_EXAMINED: RefCell<Units> = const { RefCell::new(Units { count: 0, files: None }) };
    /// And its words, where they name what was found: a slice rule's, for finding its slices again takes as long as the first time.
    static WHOLE_WORDS: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// What judging a whole rule found.
pub(crate) struct JudgedWhole {
    pub found: Vec<Finding>,
    /// The units it examined: slices that hold a file, or the compiler options a tsconfig rule requires, which are in none of the
    /// project's files.
    pub examined: Units,
    /// The rule in words, of one whose words name what was found.
    pub words: Option<String>,
}

/// A whole rule, judged.
pub(crate) fn judge_whole(context: &Context, rule: &Rule) -> JudgedWhole {
    let count = match &rule.whole {
        Some(Whole::Tsconfig { requirements }) => requirements.len(),
        _ => 0,
    };
    WHOLE_EXAMINED.set(Units::from(count));
    WHOLE_WORDS.take();
    let found = judge_whole_findings(context, rule);
    JudgedWhole {
        found,
        examined: WHOLE_EXAMINED.take(),
        words: WHOLE_WORDS.take(),
    }
}

/// The files of each layer of a `crossLayer()` rule, in the layers' order.
pub(crate) fn files_of_layers<'a>(
    context: &'a Context,
    layers: &[(String, String)],
) -> Vec<Vec<&'a File>> {
    let files_of = |(_, pattern): &(String, String)| {
        let matcher = judged_glob(pattern);
        let files = context.project.files.iter();
        files
            .filter(|f| context.matches_path(&matcher, &f.path, &f.path))
            .collect()
    };
    layers.iter().map(files_of).collect()
}

/// `PairFinalBuilder.collectViolations()`: the pairs `mapping(fn)` kept between consecutive layers
/// (each pair of files asked of the caller's function, called back, where it is one), then the
/// condition over them. A function the caller wrote is answered before the rule is judged: the
/// first judgement names what it asks (a `pairs` marker, an extractor's `key` markers), and the
/// rule is judged again with the host's answers ([`crate::eval::set_paired`], `set_keyed`).
fn judge_cross_layer(
    context: &Context,
    rule: &Rule,
    layers: &[(String, String)],
    mapping: &Mapping,
    cond: &PairCond,
) -> Vec<Finding> {
    let resolved = files_of_layers(context, layers);
    // `computePairs`: the Cartesian product of each two consecutive layers, left file by left file.
    let candidates: Vec<(usize, &File, &File)> = resolved
        .windows(2)
        .enumerate()
        .flat_map(|(i, w)| {
            w[0].iter()
                .flat_map(move |l| w[1].iter().map(move |r| (i, *l, *r)))
        })
        .collect();
    if let Mapping::Host(host) = mapping
        && !host.answered()
        && !candidates.is_empty()
    {
        let elements: Vec<Value> = candidates
            .iter()
            .flat_map(|(_, l, r)| {
                [
                    serde_json::json!({ "file": l.path }),
                    serde_json::json!({ "file": r.path }),
                ]
            })
            .collect();
        return vec![crate::eval::host_mark(
            rule,
            serde_json::json!({ "pairs": host.id, "elements": elements }),
        )];
    }
    let pairs: Vec<(usize, &File, &File)> = candidates
        .into_iter()
        .filter(|(_, l, r)| match mapping {
            Mapping::All(all) => *all,
            Mapping::Host(host) => host.keeps(&l.path, &r.path),
        })
        .collect();
    // `examinedUnits()`: the pairs.
    let files = pairs.iter().flat_map(|(_, left, right)| [*left, *right]);
    WHOLE_EXAMINED.set(Units::of(pairs.len(), files));
    let finding = |element: &str,
                   file: &str,
                   kind: &'static str,
                   message: String,
                   suggestion: Option<String>| Finding {
        rule: rule.sentence.clone(),
        rule_id: rule.id.clone(),
        severity: "error",
        element: element.to_string(),
        file: file.to_string(),
        line: 1,
        kind,
        message,
        because: rule.because.clone(),
        suggestion: suggestion.or_else(|| {
            if kind == "violation" {
                rule.suggestion.clone()
            } else {
                None
            }
        }),
        docs: if kind == "violation" {
            rule.docs.clone()
        } else {
            None
        },
        code_frame: None,
        measured: None,
        related_files: None,
        identity: None,
        framed: false,
        keys: Some(if kind == "violation" {
            crate::shapes::CROSS_LAYER
        } else {
            crate::shapes::CROSS_LAYER_EMPTY
        }),
    };
    let count = layers.len();
    // A layer whose glob misreads a folder's name says that, and not that it is empty: one cause.
    let mut misread = false;
    let empty: Vec<Finding> = layers
        .iter()
        .zip(&resolved)
        .filter_map(|((name, pattern), files)| {
            let said = misread_glob(context, pattern, &format!("layer {}", json_text(name)));
            misread |= said.is_some();
            let nothing = files.is_empty() && !rule.says_missing(name);
            let (message, suggestion) =
                said.or_else(|| nothing.then(|| empty_layer_texts(name, pattern, count)))?;
            Some(finding(
                name,
                "",
                "configuration",
                message,
                Some(suggestion),
            ))
        })
        .collect();
    // A condition the caller wrote judges the pairs whole, its own empty layers among them: handed
    // every file of the layers once, the pairs and the layers by those files' numbers.
    if let PairCond::Host {
        id, engine_empty, ..
    } = cond
    {
        if (*engine_empty || misread) && !empty.is_empty() {
            return empty;
        }
        let mut files: Vec<String> = Vec::new();
        let mut number = |path: &str| match files.iter().position(|f| f == path) {
            Some(at) => at,
            None => {
                files.push(path.to_string());
                files.len() - 1
            }
        };
        let layer_list: Vec<Value> = layers
            .iter()
            .zip(&resolved)
            .map(|((name, pattern), list)| {
                let numbers: Vec<usize> = list.iter().map(|f| number(&f.path)).collect();
                // With no file, and meant so: `satisfyPairCondition` asks what is wrong with one that is not (plan 1248).
                let missing = rule.says_missing(name);
                serde_json::json!({ "name": name, "pattern": pattern, "files": numbers, "missing": missing })
            })
            .collect();
        let pair_list: Vec<Value> = pairs
            .iter()
            .map(|(i, l, r)| {
                serde_json::json!([
                    number(&l.path),
                    number(&r.path),
                    layers[*i].0,
                    layers[*i + 1].0
                ])
            })
            .collect();
        let elements: Vec<Value> = files
            .iter()
            .map(|f| serde_json::json!({ "file": f }))
            .collect();
        return vec![crate::eval::host_mark(
            rule,
            serde_json::json!({ "fn": id, "elements": elements, "pairs": pair_list, "layers": layer_list }),
        )];
    }
    if !empty.is_empty() {
        return empty;
    }
    let base_of = |path: &str| path.rsplit('/').next().unwrap_or(path).to_string();
    let mut found = Vec::new();
    match cond {
        // Each left file with no pair in its window, in its layer's order (`setCorrespondence`).
        PairCond::MatchingCounterpart => {
            for (i, window) in resolved.windows(2).enumerate() {
                // With a layer that is declared missing there is nothing to compare.
                if window[1].is_empty() && rule.says_missing(&layers[i + 1].0) {
                    continue;
                }
                for file in &window[0] {
                    if pairs
                        .iter()
                        .any(|(at, l, _)| *at == i && l.path == file.path)
                    {
                        continue;
                    }
                    let base = base_of(&file.path);
                    found.push(finding(&base, &file.path, "violation", format!("File \"{base}\" in layer \"{}\" has no matching counterpart in layer \"{}\"", layers[i].0, layers[i + 1].0), None));
                }
            }
        }
        // Each symbol the left file's extractor gives that the right file's does not.
        PairCond::ConsistentExports { left, right } => {
            let unanswered: Vec<(&crate::host_view::HostKey, Vec<&str>)> = [
                (
                    left,
                    pairs
                        .iter()
                        .map(|(_, l, _)| l.path.as_str())
                        .collect::<Vec<_>>(),
                ),
                (
                    right,
                    pairs.iter().map(|(_, _, r)| r.path.as_str()).collect(),
                ),
            ]
            .into_iter()
            .filter(|(key, files)| !key.answered() && !files.is_empty())
            .collect();
            if !unanswered.is_empty() {
                return unanswered
                    .into_iter()
                    .map(|(key, files)| {
                        let elements: Vec<Value> = files
                            .iter()
                            .map(|f| serde_json::json!({ "file": f }))
                            .collect();
                        crate::eval::host_mark(
                            rule,
                            serde_json::json!({ "key": key.id, "elements": elements }),
                        )
                    })
                    .collect();
            }
            for (i, l, r) in &pairs {
                let right_symbols: std::collections::HashSet<String> = right
                    .keys(&r.path, crate::host_view::MODULE_KEY)
                    .into_iter()
                    .collect();
                let (left_base, right_base) = (base_of(&l.path), base_of(&r.path));
                for symbol in left.keys(&l.path, crate::host_view::MODULE_KEY) {
                    if !right_symbols.contains(&symbol) {
                        found.push(finding(&left_base, &l.path, "violation", format!("Symbol \"{symbol}\" in \"{left_base}\" ({}) has no counterpart in \"{right_base}\" ({})", layers[*i].0, layers[*i + 1].0), None));
                    }
                }
            }
        }
        PairCond::NeedsPairs(_) | PairCond::Host { .. } => {}
    }
    found
}

/// Why a whole rule cannot be judged on this project: a cross-layer condition that reads its
/// pairs through a function is judged only where an empty layer answers before any pair does.
pub(crate) fn needs_a_function(context: &Context, rule: &Rule) -> Option<String> {
    let Some(Whole::CrossLayer {
        layers,
        cond: PairCond::NeedsPairs(_),
        ..
    }) = &rule.whole
    else {
        return None;
    };
    let some_empty = layers.iter().any(|(name, pattern)| {
        if rule.says_missing(name) {
            return false;
        }
        let matcher = judged_glob(pattern);
        !context
            .project
            .files
            .iter()
            .any(|f| context.matches_path(&matcher, &f.path, &f.path))
    });
    (!some_empty).then(|| "a pair condition written as a function".to_string())
}

fn judge_whole_findings(context: &Context, rule: &Rule) -> Vec<Finding> {
    match &rule.whole {
        Some(Whole::CrossLayer { layers, mapping, cond }) => judge_cross_layer(context, rule, layers, mapping, cond),
        Some(Whole::Slices { discovery: Some(discovery), conds }) => judge_slices(context, rule, discovery, conds),
        Some(Whole::Slices { discovery: None, .. }) => vec![configuration(
            rule,
            "No slice source: call .matching(glob) or .assignedFrom(definition) before .should(). A slice rule that discovers nothing enforces nothing.".to_string(),
            Some("A slice rule that discovers nothing cannot enforce anything: correct the cause named in the message, or remove the rule.".to_string()),
            Some("https://github.com/nielspeter/eess/blob/main/docs/slices.md".to_string()),
        )],
        Some(Whole::Tsconfig { requirements }) => judge_tsconfig(context, rule, requirements),
        None => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn read(head: &str, step: &Value) -> Result<RestCond, String> {
        cond_of(head, step, &HashMap::new(), &mut Registry::new(0))
    }

    /// The fields of a `notContain` condition; `None` for anything else, a decline included.
    fn not_contain(cond: Result<RestCond, String>) -> Option<(usize, String, bool, NodeKind)> {
        match cond {
            Ok(RestCond::NotContain {
                matcher,
                description,
                scoped,
                kind,
            }) => Some((matcher, description, scoped, kind)),
            _ => None,
        }
    }

    /// Rule `plan`, named `id`, judged over the project `held` names.
    fn evaluated(id: &str, held: &Value, plan: &Value) -> crate::eval::Outcome {
        let mut registry = Registry::new(0);
        let rule = crate::eval::rule_of(id, plan, &HashMap::new(), &mut registry).unwrap();
        let project = crate::loading::load(held, &crate::reader::Matchers::none(), "/").unwrap();
        let world = crate::rest::World::new(&project);
        let mut session = eess_kernel::session::Session::new("/");
        crate::eval::evaluate(&rule, &project, &world, &HashMap::new(), &mut session)
    }

    /// `crossLayer()` over two layers of 400 files each judges every one of their 160,000 pairs
    /// (finding 6096, finding 0001: stock 8595143 spreads the pairs into one `push()`, which throws
    /// `Maximum call stack size exceeded` past about 125,000, and fails the whole rule file).
    #[test]
    fn cross_layer_judges_every_pair_of_two_large_layers() {
        let files: Vec<Value> = (0..400)
            .flat_map(|i| {
                [
                    json!({ "path": format!("/src/a/a{i}.ts"), "text": "export const x = 1\n" }),
                    json!({ "path": format!("/src/b/b{i}.ts"), "text": "export const y = 1\n" }),
                ]
            })
            .collect();
        let held =
            json!({ "held": { "tsConfigPath": "/tsconfig.json", "options": {}, "files": files } });
        let plan = json!({ "chain": [
            { "name": "crossLayer", "from": "@nielspeter/eess-ts", "args": [held] },
            { "name": "layer", "args": ["a", "**/a/**"] },
            { "name": "layer", "args": ["b", "**/b/**"] },
            { "name": "mapping", "args": [{ "opaque": "function", "source": "() => true" }] },
            { "name": "forEachPair", "args": [] },
            { "name": "should", "args": [{ "chain": [
                { "name": "haveMatchingCounterpart", "from": "@nielspeter/eess-ts", "args": [] },
            ] }] },
        ] });
        let outcome = evaluated("t/cross", &held, &plan);
        let examined = outcome.receipt.evidence.map(|e| e.examined);
        assert_eq!(examined, Some(160_000));
        assert!(outcome.receipt.violations.is_empty());
    }

    /// What the rule `plan` writes of itself finds over a project whose `src/(shop)/home.ts` imports
    /// `src/(staff)/rota.ts`: each message, and whether it is of the rule's own configuration.
    fn over_route_groups(entry: &str, steps: &Value) -> Vec<(bool, String)> {
        let held = json!({ "held": { "tsConfigPath": "/p/tsconfig.json", "options": {}, "files": [
            { "path": "/p/src/(shop)/home.ts", "text": "import { r } from '../(staff)/rota'\nexport const h = r\n" },
            { "path": "/p/src/(staff)/rota.ts", "text": "export const r = 1\n" },
            { "path": "/p/src/(a|b)/x.ts", "text": "export const x = 1\n" },
            { "path": "/p/src/a/y.ts", "text": "export const y = 1\n" },
        ] } });
        let mut chain =
            vec![json!({ "name": entry, "from": "@nielspeter/eess-ts", "args": [held] })];
        chain.extend(steps.as_array().unwrap().iter().cloned());
        evaluated("s", &held, &json!({ "chain": chain }))
            .receipt
            .violations
            .iter()
            .map(|v| (v.bypass_filters, v.message.clone()))
            .collect()
    }

    /// eess bug 1142: a slice whose glob reads the name of a folder as syntax held none of its files,
    /// and among live slices nothing said so. It is said once, in place of "every slice is empty"
    /// where that is what follows, and the live slices are judged beside it.
    #[test]
    fn a_slice_whose_glob_misreads_a_folder_s_name_is_said() {
        let over = |definition: Value| {
            over_route_groups(
                "slices",
                &json!([
                    { "name": "assignedFrom", "args": [definition] },
                    { "name": "should", "args": [] },
                    { "name": "notDependOn", "args": ["staff"] },
                ]),
            )
        };
        let (shop, staff) = ("src/\\(shop\\)/**", "src/\\(staff\\)/**");
        for definition in [
            json!({ "shop": shop, "staff": "src/(staff)/**" }),
            json!({ "staff": "src/(staff)/**" }),
        ] {
            let found = over(definition);
            assert_eq!(found.len(), 1, "{found:?}");
            assert!(found[0].0);
            for said in [
                r#"The glob of slice "staff" misses the path it is written like"#,
                r#"does not name "src/(staff)", which exists (1 path of that name is missed)"#,
                r#"write it in a form that is not that path's name"#,
                "This finding cannot be suppressed",
            ] {
                assert!(found[0].1.contains(said), "{}", found[0].1);
            }
        }
        // The import between two live slices is found beside the misread one.
        let beside = over(json!({ "shop": shop, "staff": staff, "other": "src/(shop)/**" }));
        let of_the_rule: Vec<bool> = beside.iter().map(|(rule, _)| *rule).collect();
        assert_eq!(of_the_rule, [true, false], "{beside:?}");
        assert!(over(json!({ "shop": shop, "staff": "src/(gone)/**" })).is_empty());
        let gone = over(json!({ "staff": "src/(gone)/**" }));
        assert!(
            gone[0]
                .1
                .contains("Every slice in assignedFrom(...) is empty")
        );
        // All empty, and one of them for another reason: it is named too, and by its own cause.
        let both = over(json!({ "staff": "src/(staff)/**", "shop": "src/shp/**" }));
        assert_eq!(both.len(), 2, "{both:?}");
        assert!(both[0].1.contains(r#"The glob of slice "staff""#));
        assert!(both[1].1.contains(r#"shop: "src/shp/**""#), "{}", both[1].1);
        assert!(!both[1].1.contains("staff"), "{}", both[1].1);
    }

    /// Bug 1208: what a condition says of a name that is no key of `assignedFrom()`'s map, once for each
    /// condition, and beside what the names that are right find; and of none at all.
    #[test]
    fn a_slice_condition_that_names_no_slice_of_its_rule_is_said() {
        let over = |grouping: Value, conditions: &[Value]| -> Vec<(bool, String)> {
            let mut steps = vec![grouping, json!({ "name": "should", "args": [] })];
            for (at, condition) in conditions.iter().enumerate() {
                if at > 0 {
                    steps.push(json!({ "name": "andShould", "args": [] }));
                }
                steps.push(condition.clone());
            }
            over_route_groups("slices", &json!(steps))
        };
        let by = |map: Value| json!({ "name": "assignedFrom", "args": [map] });
        let (shop, staff) = ("src/\\(shop\\)/**", "src/\\(staff\\)/**");
        let two = || by(json!({ "shop": shop, "staff": staff }));
        let step = |name: &str, args: Value| json!({ "name": name, "args": args });
        let own = |found: Vec<(bool, String)>| -> Vec<String> {
            assert!(found.iter().all(|(rule, _)| *rule), "{found:?}");
            found.into_iter().map(|(_, message)| message).collect()
        };
        for (condition, args) in [
            ("notDependOn", json!(["staf", "staf"])),
            (
                "notDependOn",
                json!([["staf"], { "ignoreTypeImports": true }]),
            ),
        ] {
            let found = own(over(two(), &[step(condition, args)]));
            assert_eq!(found.len(), 1, "{found:?}");
            assert!(found[0].starts_with(&format!(
                "{condition}() names \"staf\", which is no slice of this rule: assignedFrom() defines \"shop\" and \"staff\", so nothing is asked of that name"
            )), "{}", found[0]);
            assert!(found[0].contains("This finding cannot be suppressed"));
        }
        let found = over(
            two(),
            &[step("notDependOn", json!(["Shop", "staff", "shops"]))],
        );
        assert!(found[0].0 && !found[1].0 && found.len() == 2, "{found:?}");
        assert!(
            found[0]
                .1
                .contains("names \"Shop\" and \"shops\", which are no slices of this rule")
        );
        let both = [
            step("beFreeOfCycles", json!([])),
            step("notDependOn", json!(["x"])),
            step("respectLayerOrder", json!([])),
        ];
        let found = own(over(by(json!({ "shop": shop })), &both));
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(
            found[0].contains("assignedFrom() defines \"shop\", so"),
            "{}",
            found[0]
        );
        assert!(found[1].starts_with("respectLayerOrder() names no slice, so it asks nothing"));
        assert!(found[1].contains("Name the slices that it is about. Where the list is rightly empty, leave this condition out while it is, and the whole rule if it has no other."));
        // An order is asked with what is left of it: fewer than two names compare nothing.
        for (order, so) in [
            (
                json!(["shop", "staf"]),
                "\"shop\" alone is left of the order",
            ),
            (
                json!(["shop", "shop", "staf"]),
                "\"shop\" alone is left of the order",
            ),
            (json!(["shp", "staf"]), "no slice is left of the order"),
        ] {
            let found = own(over(two(), &[step("respectLayerOrder", order)]));
            assert!(
                found[0].contains(&format!(
                    "defines \"shop\" and \"staff\", so {so} and nothing is compared"
                )),
                "{found:?}"
            );
        }
        for order in [json!(["shop", "staf", "staff"]), json!(["shop"])] {
            let found = over(two(), &[step("respectLayerOrder", order)]);
            assert!(found.iter().all(|(own, _)| !own), "{found:?}");
        }
        // Two layers of the three there are, which are compared.
        let three = by(json!({ "shop": shop, "staff": staff, "gone": "src/gone/**" }));
        let order = json!(["shop", "staf", "staff"]);
        let found = over(three, &[step("respectLayerOrder", order)]);
        assert!(found.iter().all(|(own, _)| !own), "{found:?}");
        // The same order over a package with one layer, which it names.
        for order in [json!(["ui", "shop"]), json!(["ui", "shop", "shop"])] {
            let found = over(
                by(json!({ "shop": shop })),
                &[step("respectLayerOrder", order)],
            );
            assert!(found.iter().all(|(own, _)| !own), "{found:?}");
        }
        let other = by(json!({ "shop": shop }));
        let found = own(over(other, &[step("respectLayerOrder", json!(["ui"]))]));
        assert!(
            found[0].contains("so no slice is left of the order"),
            "{found:?}"
        );
        let none = own(over(by(json!({})), &[step("notDependOn", json!(["x"]))]));
        assert!(
            none.iter()
                .any(|m| m.contains("assignedFrom() defines no slice, so")),
            "{none:?}"
        );
        // A key whose slice is empty is defined; and the slices of `matching()` are the folders there are.
        let empty = by(json!({ "staff": staff, "gone": "src/gone/**" }));
        assert!(over(empty, &[step("notDependOn", json!(["gone"]))]).is_empty());
        let folders = step("matching", json!(["src/*/"]));
        assert!(over(folders, &[step("notDependOn", json!(["gone"]))]).is_empty());
    }

    /// `crossLayer(p).layer('shop', …).layer('staff', staff).mapping(() => true).forEachPair()
    /// .should(condition)` over [`over_route_groups`]' project.
    fn layer_rule_over_route_groups(staff: &str, condition: &Value) -> Vec<(bool, String)> {
        over_route_groups(
            "crossLayer",
            &json!([
                { "name": "layer", "args": ["shop", "src/\\(shop\\)/**"] },
                { "name": "layer", "args": ["staff", staff] },
                { "name": "mapping", "args": [{ "opaque": "function", "source": "() => true" }] },
                { "name": "forEachPair", "args": [] },
                { "name": "should", "args": [condition] },
            ]),
        )
    }

    /// The same of a cross-layer rule's layer, whose finding said only that it matched no file; and
    /// of one that matches some file and misses the folder it is written like.
    #[test]
    fn a_layer_whose_glob_misreads_a_folder_s_name_says_so_and_not_that_it_is_empty() {
        let counterpart = json!({ "chain": [
            { "name": "haveMatchingCounterpart", "from": "@nielspeter/eess-ts", "args": [] },
        ] });
        let over = |staff: &str| layer_rule_over_route_groups(staff, &counterpart);
        let found = over("src/(staff)/**");
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0]
                .1
                .contains(r#"The glob of layer "staff" misses the path"#)
        );
        assert!(over("src/\\(staff\\)/**").is_empty());
        let gone = over("src/(gone)/**");
        assert!(gone[0].1.contains(r#"Layer "staff" matched 0 files"#));
        // A layer that holds the files of `src/a` and misses the folder it is written like: a
        // condition of the caller's is not handed pairs with that folder left out.
        let handed = layer_rule_over_route_groups(
            "src/(a|b)/**",
            &json!({ "host": 1, "description": "the caller's", "ownsEmpty": true }),
        );
        assert_eq!(handed.len(), 1, "{handed:?}");
        assert!(
            handed[0]
                .1
                .contains(r#"does not name "src/(a|b)", which exists"#)
        );
    }

    /// The messages a `slices(p).assignedFrom(definition).should().respectLayerOrder('inner',
    /// 'all')` rule finds over `src/a/x.ts` importing `src/a/b/y.ts`, each with its kind (a
    /// configuration finding bypasses the filters).
    fn layer_rule_over(definition: &Value) -> Vec<(String, String)> {
        let held = json!({ "held": { "tsConfigPath": "/p/tsconfig.json", "options": {}, "files": [
            { "path": "/p/src/a/x.ts", "text": "import { y } from './b/y'\nexport const x = y\n" },
            { "path": "/p/src/a/b/y.ts", "text": "export const y = 1\n" },
        ] } });
        let plan = json!({ "chain": [
            { "name": "slices", "from": "@nielspeter/eess-ts", "args": [held] },
            { "name": "assignedFrom", "args": [definition] },
            { "name": "should", "args": [] },
            { "name": "respectLayerOrder", "args": ["inner", "all"] },
        ] });
        evaluated("s", &held, &plan)
            .receipt
            .violations
            .iter()
            .map(|v| {
                let kind = if v.bypass_filters {
                    "configuration"
                } else {
                    "violation"
                };
                (kind.to_string(), v.message.clone())
            })
            .collect()
    }

    /// Bug 1190: TypeScript gives an import of a file with no `import` and no `export` no module, and the
    /// rules that go from file to file see it all the same: each answers of `setup.ts` as it does once an
    /// `export {}` makes a module of it. The script that nothing imports is the one said to be imported by none.
    #[test]
    fn an_import_of_a_script_is_a_dependency_as_one_of_a_module_is() {
        for setup in ["console.log(1)\n", "console.log(1)\nexport {}\n"] {
            let texts = [
                (
                    "/p/src/ui/u.ts",
                    "import '../db/setup.js'\nexport const u = 1\n",
                ),
                ("/p/src/db/setup.ts", setup),
                ("/p/src/db/alone.ts", "console.log(2)\n"),
            ];
            let held = json!({ "held": { "tsConfigPath": "/p/tsconfig.json", "options": {},
                "files": texts.map(|(path, text)| json!({ "path": path, "text": text })) } });
            let found = |chain: Value| -> Vec<(String, u32, String)> {
                let outcome = evaluated("s", &held, &json!({ "chain": chain }));
                let all = outcome.receipt.violations.into_iter();
                all.map(|v| (v.file, v.line, v.message)).collect()
            };
            let u = |message: &str| ("/p/src/ui/u.ts".to_string(), 1, message.to_string());
            let of_slices = |condition: Value| {
                found(json!([
                    { "name": "slices", "from": "@nielspeter/eess-ts", "args": [held] },
                    { "name": "assignedFrom", "args": [{ "ui": "src/ui/**", "db": "src/db/**" }] },
                    { "name": "should", "args": [] },
                    condition,
                ]))
            };
            assert_eq!(
                of_slices(json!({ "name": "respectLayerOrder", "args": ["db", "ui"] })),
                [u(
                    "Layer \"ui\" imports higher layer \"db\" (allowed: none)"
                )],
                "{setup}"
            );
            assert_eq!(
                of_slices(json!({ "name": "notDependOn", "args": ["db"] })),
                [u("Slice \"ui\" imports forbidden slice \"db\"")],
                "{setup}"
            );
            let imported = found(json!([
                { "name": "modules", "from": "@nielspeter/eess-ts", "args": [held] },
                { "name": "that", "args": [] },
                { "name": "resideInFolder", "args": ["src/db/**"] },
                { "name": "should", "args": [] },
                { "name": "beImported", "args": [] },
            ]));
            let files: Vec<&str> = imported.iter().map(|(file, ..)| file.as_str()).collect();
            assert_eq!(files, ["/p/src/db/alone.ts"], "{setup}: {imported:?}");
        }
    }

    /// Eess bug 0685 (finding 6118): globs that give a file to two slices are reported in both
    /// key orders, so the order never decides the verdict; stock 8595143 passes the broad glob
    /// first, its inner slice silently empty, and reports the layer violation only the other way.
    #[test]
    fn overlapping_slice_globs_are_reported_in_either_key_order() {
        let overlap = "assignedFrom(...) gives a file to more than one slice";
        let broad_first = layer_rule_over(&json!({ "all": "**/src/**", "inner": "**/src/a/b/**" }));
        assert_eq!(broad_first.len(), 1, "{broad_first:?}");
        assert_eq!(broad_first[0].0, "configuration");
        assert!(broad_first[0].1.starts_with(overlap), "{broad_first:?}");
        assert!(
            broad_first[0].1.contains(
                "\"inner\" (\"**/src/a/b/**\") matches 1 file that \"all\" (\"**/src/**\") holds, e.g. src/a/b/y.ts"
            ),
            "{broad_first:?}"
        );
        let inner_first = layer_rule_over(&json!({ "inner": "**/src/a/b/**", "all": "**/src/**" }));
        assert_eq!(inner_first.len(), 2, "{inner_first:?}");
        assert_eq!(inner_first[0].0, "configuration");
        assert!(inner_first[0].1.starts_with(overlap), "{inner_first:?}");
        assert!(
            inner_first[0].1.contains(
                "\"all\" (\"**/src/**\") matches 1 file that \"inner\" (\"**/src/a/b/**\") holds"
            ),
            "{inner_first:?}"
        );
        assert_eq!(
            inner_first[1].1,
            "Layer \"all\" imports higher layer \"inner\" (allowed: none)"
        );
    }

    /// Disjoint globs read as before: no overlap finding, the layer violation alone; an extglob
    /// that leaves the inner folder out of the broad glob, as the finding's suggestion says, is
    /// disjoint.
    #[test]
    fn disjoint_slice_globs_report_no_overlap() {
        let disjoint = layer_rule_over(
            &json!({ "all": "**/src/!(a)/**", "rest": "**/src/a/*.ts", "inner": "**/src/a/b/**" }),
        );
        assert!(
            disjoint.iter().all(|(kind, _)| kind != "configuration"),
            "{disjoint:?}"
        );
        let named = layer_rule_over(&json!({ "inner": "**/src/a/b/**", "all": "**/src/a/*.ts" }));
        assert_eq!(
            named,
            vec![(
                "violation".to_string(),
                "Layer \"all\" imports higher layer \"inner\" (allowed: none)".to_string()
            )]
        );
    }

    // `noGenericErrors()` over `classes()` is the condition eess-ts writes it as,
    // `classNotContain(newExpr('Error'))` (finding 0204).
    #[test]
    fn no_generic_errors_on_classes_is_class_not_contain_of_new_error() {
        let ported = not_contain(read(
            "classes",
            &json!({ "name": "noGenericErrors", "from": "@nielspeter/eess-ts", "args": [] }),
        ));
        let written = not_contain(read(
            "classes",
            &json!({ "name": "classNotContain", "args": [
                { "chain": [{ "name": "newExpr", "from": "@nielspeter/eess-ts", "args": ["Error"] }] }
            ] }),
        ));
        assert!(ported.is_some());
        assert_eq!(ported, written);
        assert_eq!(
            ported.map(|(_, description, scoped, _)| (description, scoped)),
            Some(("new 'Error'".to_string(), false))
        );
    }

    #[test]
    fn no_generic_errors_with_an_argument_is_declined_by_name() {
        let refused = read(
            "classes",
            &json!({ "name": "noGenericErrors", "args": ["Error"] }),
        );
        assert_eq!(
            refused.err().as_deref(),
            Some("noGenericErrors() takes no argument")
        );
    }

    // Over modules the rule is `moduleNoGenericErrors()`; this name is the class rule's only.
    #[test]
    fn no_generic_errors_on_modules_is_not_this_condition() {
        let refused = read("modules", &json!({ "name": "noGenericErrors", "args": [] }));
        assert_eq!(
            refused.err().as_deref(),
            Some("condition `noGenericErrors` is not ported for modules()")
        );
        let step = json!({ "name": "noGenericErrors", "args": [] });
        assert_eq!(not_contain(read("modules", &step)), None);
    }

    /// A mapping the caller wrote is answered once: a second answer is refused, never merged.
    #[test]
    fn a_mapping_is_answered_once() {
        let pairs = HostPairs::new(3);
        assert!(!pairs.answered());
        let kept = std::collections::HashSet::from([("a.ts".to_string(), "b.ts".to_string())]);
        assert_eq!(pairs.set(kept.clone()), Ok(()));
        assert!(pairs.answered() && pairs.keeps("a.ts", "b.ts") && !pairs.keeps("b.ts", "a.ts"));
        assert_eq!(
            pairs.set(kept).err().as_deref(),
            Some("a mapping answered twice")
        );
    }
}
