//! `functions()` rules: their predicates and conditions as data, and how each is judged from the
//! facts `functions.rs` records.
use std::cell::Cell;

use serde_json::Value;

use crate::eval::{
    Context, PathGlob, args, code_lines_between, folder_glob, js_number, name, path_glob, steps,
};
use crate::functions::{FnMatcher, FunctionFact, PropValue, Prune, STUB_SOURCE, TextPat};
use crate::jsre::JsRegex;
use crate::match_identity::NodeKind;
use crate::project::File;

/// The body matchers every `functions()` rule in the run uses, each once.
#[derive(Default)]
pub struct Registry {
    keys: Vec<String>,
    pub list: Vec<FnMatcher>,
    /// How many type reads the rule holds ([`crate::type_reads`]): each is numbered for the host's
    /// checker by its place among them, its conditions first, then its predicates.
    pub(crate) types: u64,
    /// Whether a host's TypeScript checker answers type reads (a request with a host): without
    /// one, a condition or predicate that reads types is declined by name (decision 4344).
    pub checker: bool,
}

/// Where a matcher's matches are read from.
pub enum Source {
    /// A matcher's hits, and what kind of node each is.
    Hits(usize, NodeKind),
    /// The nth comment matcher: its lines are kept per function.
    Comments(usize),
    GlobalCall(String),
    FunctionConstructor,
    ConsoleAccess,
    ProcessEnv,
}

pub enum FnPred {
    NameMatching(JsRegex),
    NameStarts(String),
    NameEnds(String),
    Exported(bool),
    Scope(u8),
    Async(bool),
    Kind(Vec<u8>, bool),
    ParamCount(std::cmp::Ordering, u32),
    ParamNamed(String),
    Rest,
    Optional,
    ParamNameMatching(JsRegex),
    Complexity(u32),
    MoreLines(u32),
    /// `haveReturnType`, `haveParameterOfType`, `resolveFieldReturning`: what TypeScript's checker
    /// answers of the function's types ([`crate::type_reads`]).
    Typed(crate::type_reads::TypedPred),
}

pub enum FnCond {
    NotExist,
    /// One of eess-ts's structural conditions (`conditions/structural.ts`) handed to a
    /// `functions()` rule, which the host marks `structural` ([`NodeCond`]).
    Node(NodeCond),
    BeExported,
    BeAsync,
    NameMatching(JsRegex, String),
    InFile(PathGlob, String),
    InFolder(PathGlob, String),
    Contain(Source, String),
    NotContain(Source, String),
    UseInsteadOf {
        bad: Source,
        bad_text: String,
        good: Source,
        good_text: String,
    },
    NotEmpty,
    SilentCatch,
    MaxComplexity(u32),
    MaxLines(u32),
    MaxParams(u32),
    /// `haveReturnTypeMatching`, `acceptParameterOfType`, `notAcceptParameterOfType`,
    /// `followPattern`: each function's types, asked of TypeScript's own checker in the host
    /// (decision 4344, [`crate::type_reads`]), judged here.
    Typed(crate::type_reads::TypedCond),
}

/// eess-ts's structural conditions (`conditions/structural.ts`, exported from the root as
/// `notExist`, `beExported`, `conditionHaveNameMatching`, `conditionResideInFile` and
/// `conditionResideInFolder`; the function's own are `functionNotExist`, `functionBeExported`,
/// `functionHaveNameMatching` and the builder's `resideInFile`/`resideInFolder`) handed to a rule
/// whose elements are not ts-morph nodes: a `functions()` rule (also `within(…).functions()`), a
/// `calls()` rule or a `jsxElements()` rule. Each reads its element as a ts-morph node, which a
/// function, a call or a JSX element is not. The native release refuses such a rule by name, an
/// `ArchConfigError` whatever the rule selects (finding 5560, fixed in the native release); stock
/// 8595143 throws `node?.getKind is not a function` where it names an element or asks its kind,
/// and over none passes or gives the zero-subjects finding (findings 5513, 5561, 5605).
pub enum NodeCond {
    NotExist,
    BeExported,
    /// The pattern as shown.
    NameMatching(String),
    InFile(PathGlob, String),
    InFolder(PathGlob, String),
}

impl NodeCond {
    /// Refuses the rule ([`crate::rest::World::thrown`]): the condition by its name, and the
    /// function's own condition to use instead.
    pub(crate) fn refuse(&self, context: &Context) {
        let (subject, message) = match self {
            NodeCond::NotExist => (
                "notExist",
                "notExist() from @nielspeter/eess-ts is a condition on declarations (modules, classes, types): a functions(), calls() or jsxElements() rule cannot judge it. For functions, use functionNotExist().",
            ),
            NodeCond::BeExported => (
                "beExported",
                "beExported() from @nielspeter/eess-ts is a condition on declarations (modules, classes, types): a functions(), calls() or jsxElements() rule cannot judge it. For functions, use functionBeExported().",
            ),
            NodeCond::NameMatching(_) => (
                "conditionHaveNameMatching",
                "conditionHaveNameMatching() from @nielspeter/eess-ts is a condition on declarations (modules, classes, types): a functions(), calls() or jsxElements() rule cannot judge it. For functions, use functionHaveNameMatching().",
            ),
            NodeCond::InFile(..) => (
                "conditionResideInFile",
                "conditionResideInFile() from @nielspeter/eess-ts is a condition on declarations (modules, classes, types): a functions(), calls() or jsxElements() rule cannot judge it. For functions, use the rule's own .should().resideInFile().",
            ),
            NodeCond::InFolder(..) => (
                "conditionResideInFolder",
                "conditionResideInFolder() from @nielspeter/eess-ts is a condition on declarations (modules, classes, types): a functions(), calls() or jsxElements() rule cannot judge it. For functions, use the rule's own .should().resideInFolder().",
            ),
        };
        let _ = context.world.thrown.set(crate::rest::Thrown {
            name: "ArchConfigError",
            message,
            subject: Some(subject),
        });
    }

    /// The condition as the rule's sentence words it.
    pub(crate) fn describe(&self) -> String {
        match self {
            NodeCond::NotExist => "not exist".to_string(),
            NodeCond::BeExported => "be exported".to_string(),
            NodeCond::NameMatching(shown) => format!("have name matching {shown}"),
            NodeCond::InFile(_, glob) => format!("reside in file matching '{glob}'"),
            NodeCond::InFolder(_, glob) => format!("reside in folder matching '{glob}'"),
        }
    }
}

/// A structural condition as the host says it (`structural`), or `None` for any other step.
pub(crate) fn node_cond_of(step: &Value) -> Option<Result<NodeCond, String>> {
    if step.get("structural").and_then(Value::as_bool) != Some(true) {
        return None;
    }
    let a = args(step);
    let glob = |read: fn(&str) -> Result<PathGlob, String>| {
        let glob = a
            .first()
            .and_then(Value::as_str)
            .ok_or_else(|| "a glob was expected".to_string())?;
        Ok::<_, String>((read(glob)?, glob.to_string()))
    };
    let cond = match name(step) {
        "notExist" => Ok(NodeCond::NotExist),
        "beExported" => Ok(NodeCond::BeExported),
        "conditionHaveNameMatching" => a
            .first()
            .ok_or("a pattern was expected".to_string())
            .and_then(regex_of)
            .map(|(_, shown)| NodeCond::NameMatching(shown)),
        "conditionResideInFile" => glob(path_glob).map(|(g, shown)| NodeCond::InFile(g, shown)),
        "conditionResideInFolder" => {
            glob(folder_glob).map(|(g, shown)| NodeCond::InFolder(g, shown))
        }
        other => Err(format!("the structural condition `{other}` is not ported")),
    };
    Some(cond)
}

const NEEDS_TYPES: &str = "needs the type checker";

pub use crate::type_reads::TypeMatch;
use crate::type_reads::{PredKind, TypedPred};

impl Registry {
    /// A condition that reads types, numbered for the host's checker.
    fn typed(&mut self, cond: crate::type_reads::Cond) -> FnCond {
        let mut typed = crate::type_reads::TypedCond::new(cond);
        typed.read.id = self.types;
        self.types += 1;
        FnCond::Typed(typed)
    }
}

/// A condition's type matcher, its first argument.
fn type_matcher(a: &[Value], step: &Value) -> Result<TypeMatch, String> {
    TypeMatch::of(
        a.first()
            .ok_or_else(|| format!("{}() takes a type matcher", name(step)))?,
    )
}

fn typed_pred(name: &str, kind: PredKind) -> FnPred {
    FnPred::Typed(TypedPred::new(name, kind))
}

/// `RegExp | string` as eess-ts's type predicates read it (`new RegExp(text)`); a global or sticky
/// regular expression is declined by name ([`crate::type_reads::stateless_regex`]).
fn typed_regex(pattern: &Value, what: &str) -> Result<JsRegex, String> {
    if pattern.get("regex").is_some() {
        return crate::type_reads::stateless_regex(pattern, what);
    }
    regex_of(pattern).map(|(regex, _)| regex)
}

/// A pattern argument: a string, a regular expression, or eess-ts's own `STUB_PATTERNS`.
fn regex_of(value: &Value) -> Result<(JsRegex, String), String> {
    if let Some(text) = value.as_str() {
        // `new RegExp(text)`, shown as JavaScript shows it: an empty pattern as `(?:)`, and a
        // bare `/` escaped where it is not inside a character class.
        let mut shown = String::new();
        let (mut escaped, mut in_class) = (false, false);
        for c in text.chars() {
            if c == '/' && !escaped && !in_class {
                shown.push('\\');
            }
            if !escaped {
                in_class = if in_class { c != ']' } else { c == '[' };
            }
            escaped = c == '\\' && !escaped;
            shown.push(c);
        }
        if shown.is_empty() {
            shown.push_str("(?:)");
        }
        return Ok((JsRegex::new(text, "")?, format!("/{shown}/")));
    }
    if let Some(source) = value.get("regex").and_then(Value::as_str) {
        let flags = value.get("flags").and_then(Value::as_str).unwrap_or("");
        return Ok((JsRegex::new(source, flags)?, format!("/{source}/{flags}")));
    }
    if steps(value).and_then(|c| c.first()).map(name) == Some("STUB_PATTERNS") {
        return Ok((JsRegex::new(STUB_SOURCE, "")?, format!("/{STUB_SOURCE}/")));
    }
    Err("a pattern was expected".to_string())
}

/// `(pattern, how a description shows it, whether it is a plain string)`.
fn text_of(value: &Value) -> Result<(TextPat, String, bool), String> {
    if let Some(text) = value.as_str() {
        return Ok((TextPat::Exact(text.to_string()), format!("'{text}'"), true));
    }
    let (regex, shown) = regex_of(value)?;
    // `STUB_PATTERNS` is an alternation: no words.
    let words = value
        .get("regex")
        .and_then(Value::as_str)
        .map(|source| {
            crate::words::Words::of_regex(
                source,
                value.get("flags").and_then(Value::as_str).unwrap_or(""),
            )
        })
        .unwrap_or_default();
    Ok((TextPat::Regex(regex, words), shown, false))
}

/// How the search for an `expression()` pattern may skip spans: see `Prune`.
fn prune_of(pattern: &Value) -> Prune {
    match pattern.get("regex").and_then(Value::as_str) {
        None => Prune::Own,
        Some(source) => match crate::functions::without_assertions(source) {
            Some(looser) if looser == source => Prune::Own,
            Some(looser) => JsRegex::new(
                &looser,
                pattern.get("flags").and_then(Value::as_str).unwrap_or(""),
            )
            .map_or(Prune::Never, Prune::Looser),
            None => Prune::Never,
        },
    }
}

/// An `expression()` matcher's pattern, for the rule kinds that search a module or a class.
pub fn expression_pattern(pattern: &Value) -> Result<(TextPat, Prune), String> {
    let (text, _, _) = text_of(pattern)?;
    Ok((text, prune_of(pattern)))
}

fn number(value: Option<&Value>) -> Result<u32, String> {
    crate::eval::count_arg(value, "a number was expected")
}

fn kind_of(text: &str) -> Result<u8, String> {
    [
        "function",
        "method",
        "constructor",
        "getter",
        "setter",
        "property",
    ]
    .iter()
    .position(|k| *k == text)
    .map(|i| i as u8)
    .ok_or_else(|| format!("'{text}' is not a function kind"))
}

impl Registry {
    fn intern(&mut self, key: String, matcher: FnMatcher) -> Source {
        let index = match self.keys.iter().position(|k| *k == key) {
            Some(index) => index,
            None => {
                self.keys.push(key);
                self.list.push(matcher);
                self.list.len() - 1
            }
        };
        if matches!(self.list[index], FnMatcher::Comment(_)) {
            let slot = self.list[..index]
                .iter()
                .filter(|m| matches!(m, FnMatcher::Comment(_)))
                .count();
            return Source::Comments(slot);
        }
        Source::Hits(index, NodeKind::of_fn(&self.list[index]))
    }
    /// A matcher written in a rule, and the words eess-ts describes it with.
    pub fn matcher(&mut self, value: &Value) -> Result<(Source, String), String> {
        if value.get("opaque").is_some() {
            return Err("a matcher written as a function".to_string());
        }
        let chain = steps(value).ok_or("a matcher was expected")?;
        let step = chain.first().ok_or("a matcher with no calls")?;
        let a = args(step);
        let key = step.to_string();
        let first = || {
            a.first()
                .ok_or_else(|| "a matcher's pattern was expected".to_string())
        };
        let textual = |exact: &str, fuzzy: &str| -> Result<(TextPat, String), String> {
            let (pattern, shown, plain) = text_of(first()?)?;
            Ok((
                pattern,
                format!("{} {shown}", if plain { exact } else { fuzzy }),
            ))
        };
        let (matcher, description) = match name(step) {
            "call" => {
                let (p, d) = textual("call to", "call matching")?;
                (FnMatcher::Call(p), d)
            }
            "access" => {
                let (p, d) = textual("access to", "access matching")?;
                (FnMatcher::Access(p), d)
            }
            "newExpr" => {
                let (p, d) = textual("new", "new matching")?;
                (FnMatcher::New(p), d)
            }
            "expression" => {
                let (p, d) = textual("expression containing", "expression matching")?;
                (FnMatcher::Expression(p, prune_of(first()?)), d)
            }
            "comment" => {
                let (p, d) = textual("comment containing", "comment matching")?;
                (FnMatcher::Comment(p), d)
            }
            "jsxElement" => {
                let (pattern, shown, plain) = text_of(first()?)?;
                let description = if plain {
                    format!("JSX element <{}>", a[0].as_str().unwrap_or_default())
                } else {
                    format!("JSX element matching {shown}")
                };
                (FnMatcher::JsxElement(pattern), description)
            }
            "jsxText" => (FnMatcher::JsxText, "JSX text content".to_string()),
            "typeAssertion" => {
                let allow_const = a
                    .first()
                    .and_then(|o| o.get("allowConst"))
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                (
                    FnMatcher::TypeAssertion { allow_const },
                    "type assertion".to_string(),
                )
            }
            "nonNullAssertion" => (FnMatcher::NonNull, "non-null assertion".to_string()),
            "property" => {
                let (pattern, shown, _) = text_of(first()?)?;
                let (value, value_text) = match a.get(1) {
                    None | Some(Value::Null) => (None, String::new()),
                    Some(Value::Bool(b)) => (Some(PropValue::Bool(*b)), format!(" = {b}")),
                    Some(Value::Number(n)) => {
                        let n = n.as_f64().unwrap_or_default();
                        (Some(PropValue::Num(n)), format!(" = {}", js_number(n)))
                    }
                    Some(Value::String(s)) => (Some(PropValue::Str(s.clone())), format!(" = {s}")),
                    Some(other) => {
                        let (regex, shown) = regex_of(other)?;
                        (Some(PropValue::Regex(regex)), format!(" = {shown}"))
                    }
                };
                (
                    FnMatcher::Property(pattern, value),
                    format!("property {shown}{value_text}"),
                )
            }
            other => return Err(format!("matcher `{other}` is not ported")),
        };
        Ok((self.intern(key, matcher), description))
    }
}

/// A predicate over functions, or `None` when the step is not one of theirs.
pub fn pred_of(step: &Value) -> Option<Result<FnPred, String>> {
    let a = args(step);
    let text = |i: usize| {
        a.get(i)
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| "a string was expected".to_string())
    };
    let kinds = || {
        a.iter()
            .map(|k| kind_of(k.as_str().unwrap_or_default()))
            .collect::<Result<Vec<u8>, String>>()
    };
    use std::cmp::Ordering::{Equal, Greater, Less};
    Some(match name(step) {
        "haveNameMatching" => a
            .first()
            .ok_or("a pattern was expected".to_string())
            .and_then(regex_of)
            .map(|(r, _)| FnPred::NameMatching(r)),
        "haveNameStartingWith" => text(0).map(FnPred::NameStarts),
        "haveNameEndingWith" => text(0).map(FnPred::NameEnds),
        "areExported" => Ok(FnPred::Exported(true)),
        "areNotExported" => Ok(FnPred::Exported(false)),
        "arePublic" => Ok(FnPred::Scope(0)),
        "areProtected" => Ok(FnPred::Scope(1)),
        "arePrivate" => Ok(FnPred::Scope(2)),
        "areAsync" => Ok(FnPred::Async(true)),
        "areNotAsync" => Ok(FnPred::Async(false)),
        "areOfKind" => kinds().map(|k| FnPred::Kind(k, false)),
        "areNotOfKind" => kinds().map(|k| FnPred::Kind(k, true)),
        "haveParameterCount" => number(a.first()).map(|n| FnPred::ParamCount(Equal, n)),
        "haveParameterCountGreaterThan" => {
            number(a.first()).map(|n| FnPred::ParamCount(Greater, n))
        }
        "haveParameterCountLessThan" => number(a.first()).map(|n| FnPred::ParamCount(Less, n)),
        "haveParameterNamed" => text(0).map(FnPred::ParamNamed),
        "haveRestParameter" => Ok(FnPred::Rest),
        "haveOptionalParameter" => Ok(FnPred::Optional),
        "haveParameterNameMatching" => a
            .first()
            .ok_or("a pattern was expected".to_string())
            .and_then(regex_of)
            .map(|(r, _)| FnPred::ParamNameMatching(r)),
        "haveComplexity" => {
            number(a.first().and_then(|o| o.get("greaterThan"))).map(FnPred::Complexity)
        }
        "haveMoreFunctionLinesThan" => number(a.first()).map(FnPred::MoreLines),
        // Numbered, or declined where no checker answers, once the rule is read
        // (`type_reads::number_preds`).
        "haveReturnType" => a
            .first()
            .ok_or("haveReturnType() takes a pattern".to_string())
            .and_then(|p| typed_regex(p, "haveReturnType()"))
            .map(|r| typed_pred("haveReturnType", PredKind::ReturnText(r))),
        "haveParameterOfType" => {
            // `params[index]`: an index that is not a whole number from 0 reads no parameter.
            let at = a
                .first()
                .and_then(Value::as_f64)
                .ok_or_else(|| "haveParameterOfType() takes the parameter's index".to_string());
            at.and_then(|at| {
                let matcher = TypeMatch::of(
                    a.get(1)
                        .ok_or("haveParameterOfType() takes a type matcher")?,
                )?;
                let index =
                    (at >= 0.0 && at.fract() == 0.0 && at < 4_294_967_295.0).then_some(at as usize);
                Ok(typed_pred(
                    "haveParameterOfType",
                    PredKind::ParameterAt(index, matcher),
                ))
            })
        }
        // `resolvers()`' predicate, read as a `functions()` one (`graphql::resolvers_rule`).
        "resolveFieldReturning" => match a.first() {
            Some(Value::String(text)) => Ok(typed_pred(
                "resolveFieldReturning",
                PredKind::ReturnIncludes(text.clone()),
            )),
            Some(pattern) => typed_regex(pattern, "resolveFieldReturning()")
                .map(|r| typed_pred("resolveFieldReturning", PredKind::ReturnText(r))),
            None => Err("resolveFieldReturning() takes a pattern".to_string()),
        },
        _ => return None,
    })
}

/// The words eess-ts describes a function predicate with.
pub fn describe_pred(step: &Value) -> Option<String> {
    let a = args(step);
    let text = || a.first().and_then(Value::as_str).unwrap_or_default();
    let shown = || {
        a.first()
            .and_then(|v| regex_of(v).ok())
            .map(|(_, s)| s)
            .unwrap_or_default()
    };
    let n = || a.first().and_then(Value::as_u64).unwrap_or_default();
    let plural = |n: u64| if n == 1 { "" } else { "s" };
    let kinds = || {
        a.iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(", ")
    };
    Some(match name(step) {
        "haveNameMatching" => format!("have name matching {}", shown()),
        "haveNameStartingWith" => format!("have name starting with \"{}\"", text()),
        "haveNameEndingWith" => format!("have name ending with \"{}\"", text()),
        "areExported" => "are exported".to_string(),
        "areNotExported" => "are not exported".to_string(),
        "arePublic" => "are public".to_string(),
        "areProtected" => "are protected".to_string(),
        "arePrivate" => "are private".to_string(),
        "areAsync" => "are async".to_string(),
        "areNotAsync" => "are not async".to_string(),
        "areOfKind" => format!("are of kind {}", kinds()),
        "areNotOfKind" => format!("are not of kind {}", kinds()),
        "haveParameterCount" => format!("have {} parameter{}", n(), plural(n())),
        "haveParameterCountGreaterThan" => {
            format!("have more than {} parameter{}", n(), plural(n()))
        }
        "haveParameterCountLessThan" => format!("have fewer than {} parameter{}", n(), plural(n())),
        "haveParameterNamed" => format!("have a parameter named \"{}\"", text()),
        "haveRestParameter" => "have a rest parameter".to_string(),
        "haveOptionalParameter" => "have an optional or default-valued parameter".to_string(),
        "haveParameterNameMatching" => format!("have a parameter name matching {}", shown()),
        "haveComplexity" => format!(
            "have cyclomatic complexity > {}",
            a.first()
                .and_then(|o| o.get("greaterThan"))
                .and_then(Value::as_u64)
                .unwrap_or_default()
        ),
        "haveMoreFunctionLinesThan" => format!("have more than {} lines", n()),
        "haveReturnType" => format!("have return type matching {}", shown()),
        "haveParameterOfType" => format!(
            "have parameter at index {} with matching type",
            a.first()
                .and_then(Value::as_f64)
                .map(crate::eval::js_number)
                .unwrap_or_default()
        ),
        "resolveFieldReturning" => match a.first() {
            Some(Value::String(text)) => format!("resolve field returning \"{text}\""),
            _ => format!("resolve field returning {}", shown()),
        },
        _ => return None,
    })
}

/// A condition over functions, or `None` when the step is not one of theirs.
pub fn cond_of(step: &Value, registry: &mut Registry) -> Option<Result<FnCond, String>> {
    let a = args(step);
    let glob = || {
        a.first()
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| "a glob was expected".to_string())
    };
    let matcher = |registry: &mut Registry, i: usize| {
        a.get(i)
            .ok_or_else(|| "a matcher was expected".to_string())
            .and_then(|v| registry.matcher(v))
    };
    let not_contain = |source: Source, text: &str| Ok(FnCond::NotContain(source, text.to_string()));
    let hits = |registry: &mut Registry, key: &str, matcher: FnMatcher| {
        registry.intern(key.to_string(), matcher)
    };
    Some(match name(step) {
        "notExist" | "functionNotExist" => Ok(FnCond::NotExist),
        "beExported" | "functionBeExported" => Ok(FnCond::BeExported),
        "beAsync" | "functionBeAsync" => Ok(FnCond::BeAsync),
        "haveNameMatching" | "functionHaveNameMatching" => a
            .first()
            .ok_or("a pattern was expected".to_string())
            .and_then(regex_of)
            .map(|(r, shown)| FnCond::NameMatching(r, shown)),
        "resideInFile" => glob().and_then(|g| Ok(FnCond::InFile(path_glob(&g)?, g))),
        "resideInFolder" => glob().and_then(|g| Ok(FnCond::InFolder(folder_glob(&g)?, g))),
        "contain" | "functionContain" => matcher(registry, 0).map(|(s, d)| FnCond::Contain(s, d)),
        "notContain" | "functionNotContain" => {
            matcher(registry, 0).map(|(s, d)| FnCond::NotContain(s, d))
        }
        "useInsteadOf" | "functionUseInsteadOf" => {
            matcher(registry, 0).and_then(|(bad, bad_text)| {
                let (good, good_text) = matcher(registry, 1)?;
                Ok(FnCond::UseInsteadOf {
                    bad,
                    bad_text,
                    good,
                    good_text,
                })
            })
        }
        "notHaveEmptyBody" | "functionNotHaveEmptyBody" | "noEmptyBodies" => Ok(FnCond::NotEmpty),
        "noStubComments" => {
            let pattern = a
                .first()
                .cloned()
                .unwrap_or_else(|| serde_json::json!({ "chain": [{ "name": "STUB_PATTERNS" }] }));
            registry
                .matcher(
                    &serde_json::json!({ "chain": [{ "name": "comment", "args": [pattern] }] }),
                )
                .map(|(s, d)| FnCond::NotContain(s, d))
        }
        "mustCall" => a
            .first()
            .ok_or("a pattern was expected".to_string())
            .and_then(|pattern| {
                registry.matcher(
                    &serde_json::json!({ "chain": [{ "name": "call", "args": [pattern] }] }),
                )
            })
            .map(|(s, d)| FnCond::Contain(s, d)),
        "functionNoEval" => not_contain(Source::GlobalCall("eval".to_string()), "call to 'eval'"),
        "functionNoConsoleLog" => not_contain(
            Source::GlobalCall("console.log".to_string()),
            "call to 'console.log'",
        ),
        "functionNoFunctionConstructor" => {
            not_contain(Source::FunctionConstructor, "Function constructor")
        }
        "functionNoProcessEnv" => not_contain(Source::ProcessEnv, "access to 'process.env'"),
        "functionNoConsole" => not_contain(Source::ConsoleAccess, "access matching /^console\\./"),
        "functionNoJsonParse" => not_contain(
            hits(
                registry,
                "call JSON.parse",
                FnMatcher::Call(TextPat::Exact("JSON.parse".to_string())),
            ),
            "call to 'JSON.parse'",
        ),
        "functionNoGenericErrors" => not_contain(
            hits(
                registry,
                "new Error",
                FnMatcher::New(TextPat::Exact("Error".to_string())),
            ),
            "new 'Error'",
        ),
        "functionNoTypeErrors" => not_contain(
            hits(
                registry,
                "new TypeError",
                FnMatcher::New(TextPat::Exact("TypeError".to_string())),
            ),
            "new 'TypeError'",
        ),
        "functionNoTypeAssertions" => not_contain(
            hits(
                registry,
                "type assertion",
                FnMatcher::TypeAssertion { allow_const: true },
            ),
            "type assertion",
        ),
        "functionNoNonNullAssertions" => not_contain(
            hits(registry, "non-null", FnMatcher::NonNull),
            "non-null assertion",
        ),
        "functionNoSilentCatch" => Ok(FnCond::SilentCatch),
        "maxFunctionComplexity" => number(a.first()).map(FnCond::MaxComplexity),
        "maxFunctionLines" => number(a.first()).map(FnCond::MaxLines),
        "maxFunctionParameters" => number(a.first()).map(FnCond::MaxParams),
        "haveReturnTypeMatching"
        | "functionHaveReturnTypeMatching"
        | "acceptParameterOfType"
        | "functionAcceptParameterOfType"
        | "notAcceptParameterOfType"
        | "functionNotAcceptParameterOfType"
        | "followPattern"
            if !registry.checker =>
        {
            Err(format!("condition `{}` {NEEDS_TYPES}", name(step)))
        }
        "haveReturnTypeMatching" | "functionHaveReturnTypeMatching" => type_matcher(a, step)
            .map(|m| registry.typed(crate::type_reads::Cond::ReturnMatching(m))),
        "acceptParameterOfType" | "functionAcceptParameterOfType" => type_matcher(a, step)
            .map(|m| registry.typed(crate::type_reads::Cond::AcceptParameter(m))),
        "notAcceptParameterOfType" | "functionNotAcceptParameterOfType" => type_matcher(a, step)
            .map(|m| registry.typed(crate::type_reads::Cond::NotAcceptParameter(m))),
        "followPattern" => a
            .first()
            .ok_or_else(|| "followPattern() takes a pattern".to_string())
            .and_then(crate::type_reads::pattern_of)
            .map(|pattern| registry.typed(pattern)),
        "satisfy" | "withCondition" => {
            let Some(value) = a.first() else {
                return Some(Err("satisfy() takes a condition".to_string()));
            };
            if value.get("opaque").is_some() {
                return Some(Err("a condition written as a function".to_string()));
            }
            let Some(chain) = steps(value) else {
                return Some(Err("a condition was expected".to_string()));
            };
            let Some(first) = chain.first() else {
                return Some(Err("a condition with no calls".to_string()));
            };
            // A structural condition, as the host says it (`structural`): stock's recorder names
            // the function's `functionNotExist` `notExist` too, which is judged as it.
            return node_cond_of(first)
                .map(|node| node.map(FnCond::Node))
                .or_else(|| cond_of(first, registry));
        }
        _ => return None,
    })
}

/// The keys of eess-ts's object for a finding of `cond` ([`crate::shapes`]): a literal
/// (`function.ts`'s `functionCondition`, `body-analysis-function.ts`) with the identity of a match
/// spread on; `None`: `createViolation`'s (a metric, a silent catch).
pub fn shape_of(cond: &FnCond) -> Option<&'static [&'static str]> {
    match cond {
        FnCond::NotExist
        | FnCond::Node(_)
        | FnCond::BeExported
        | FnCond::BeAsync
        | FnCond::NameMatching(..)
        | FnCond::InFile(..)
        | FnCond::InFolder(..)
        | FnCond::Contain(..)
        | FnCond::NotContain(..)
        | FnCond::UseInsteadOf { .. }
        | FnCond::NotEmpty
        | FnCond::Typed(_) => Some(crate::shapes::SUBJECT),
        _ => None,
    }
}

pub fn describe_cond(cond: &FnCond) -> String {
    match cond {
        FnCond::Node(node) => node.describe(),
        FnCond::NotExist => "not exist".to_string(),
        FnCond::BeExported => "be exported".to_string(),
        FnCond::BeAsync => "be async".to_string(),
        FnCond::NameMatching(_, shown) => format!("have name matching {shown}"),
        FnCond::InFile(_, glob) => format!("reside in file matching '{glob}'"),
        FnCond::InFolder(_, glob) => format!("reside in folder matching '{glob}'"),
        FnCond::Contain(_, text) => format!("contain {text}"),
        FnCond::NotContain(_, text) => format!("not contain {text}"),
        FnCond::UseInsteadOf {
            bad_text,
            good_text,
            ..
        } => format!("use {good_text} instead of {bad_text}"),
        FnCond::NotEmpty => "not have an empty body".to_string(),
        FnCond::SilentCatch => {
            "not have silent catch blocks (catch must reference the error)".to_string()
        }
        FnCond::MaxComplexity(n) => format!("have cyclomatic complexity <= {n}"),
        FnCond::MaxLines(n) => format!("have no more than {n} code lines"),
        FnCond::MaxParams(n) => format!("have no more than {n} parameters"),
        FnCond::Typed(typed) => typed.describe(),
    }
}

pub struct Element<'p> {
    pub file: &'p File,
    pub function: &'p FunctionFact,
}

fn shown(function: &FunctionFact) -> &str {
    function.name.as_deref().unwrap_or("<anonymous>")
}

/// 1 + the decision points below the body: eess-ts's `cyclomaticComplexity(fn.getBody())`.
pub fn complexity(function: &FunctionFact, file: &File) -> u32 {
    let Some((start, end)) = function.body else {
        return 1;
    };
    let decisions = &file.facts.decisions;
    let from = decisions.partition_point(|d| d.0 < start);
    1 + decisions[from..]
        .iter()
        .take_while(|d| d.0 < end)
        .filter(|d| d.1 <= end && !(d.0 == start && d.1 == end))
        .count() as u32
}

pub fn lines(function: &FunctionFact, file: &File) -> u32 {
    code_lines_between(&file.facts.code_lines, function.line, function.end_line)
}

impl FnPred {
    pub fn holds(&self, function: &FunctionFact, file: &File) -> bool {
        match self {
            FnPred::NameMatching(regex) => {
                function.name.as_deref().is_some_and(|n| regex.is_match(n))
            }
            FnPred::NameStarts(prefix) => function
                .name
                .as_deref()
                .is_some_and(|n| n.starts_with(prefix.as_str())),
            FnPred::NameEnds(suffix) => function
                .name
                .as_deref()
                .is_some_and(|n| n.ends_with(suffix.as_str())),
            FnPred::Exported(wanted) => function.exported == *wanted,
            FnPred::Scope(wanted) => function.scope == *wanted,
            FnPred::Async(wanted) => function.is_async == *wanted,
            FnPred::Kind(kinds, negate) => kinds.contains(&function.kind) != *negate,
            FnPred::ParamCount(ordering, n) => (function.params.len() as u32).cmp(n) == *ordering,
            FnPred::ParamNamed(wanted) => function.params.iter().any(|p| p.name == *wanted),
            FnPred::Rest => function.params.iter().any(|p| p.rest),
            FnPred::Optional => function.params.iter().any(|p| p.optional),
            FnPred::ParamNameMatching(regex) => {
                function.params.iter().any(|p| regex.is_match(&p.name))
            }
            FnPred::Complexity(n) => complexity(function, file) > *n,
            FnPred::MoreLines(n) => lines(function, file) > *n,
            FnPred::Typed(typed) => typed.holds(&file.path, function),
        }
    }
}

/// One match: its kind's rank, its span, its line, and where it comes among the others.
type Found = (u8, u32, u32, u32, (u32, u32, u8));

/// Every match of a matcher that starts in `[from, to)`.
fn candidates(source: &Source, file: &File, from: u32, to: u32) -> Vec<Found> {
    let at = |rank: u8, s: &crate::reader::Site| {
        (rank, s.pos, s.end, s.line, (s.pos, u32::MAX - s.end, 0))
    };
    let facts = &file.facts;
    let within = |pos: u32| pos >= from && pos < to;
    match source {
        Source::Hits(index, _) => {
            let index = *index as u32;
            let hits = file.fn_hits();
            let first = hits.partition_point(|h| (h.matcher, h.start) < (index, from));
            hits[first..]
                .iter()
                .take_while(|h| h.matcher == index && h.start < to)
                .map(|h| (h.rank, h.start, h.end, h.line, h.order))
                .collect()
        }
        Source::Comments(_) => Vec::new(),
        Source::GlobalCall(wanted) => facts
            .calls
            .iter()
            .filter(|s| within(s.pos) && s.name == *wanted)
            .map(|s| at(0, s))
            .collect(),
        Source::FunctionConstructor => {
            let news = facts
                .new_globals
                .iter()
                .filter(|s| within(s.pos) && s.name == "Function")
                .map(|s| at(0, s));
            let calls = facts
                .calls
                .iter()
                .filter(|s| within(s.pos) && s.name == "Function")
                .map(|s| at(1, s));
            news.chain(calls).collect()
        }
        Source::ConsoleAccess => facts
            .reads
            .iter()
            .filter(|s| within(s.pos) && s.name.starts_with("console."))
            .map(|s| at(s.kind, s))
            .collect(),
        Source::ProcessEnv => facts
            .reads
            .iter()
            .filter(|s| within(s.pos) && s.name == "process.env")
            .map(|s| at(s.kind, s))
            .collect(),
    }
}

/// The lines of a matcher's matches in one function, in eess-ts's order: what lies below the
/// body, the body itself when it is an expression, then what each parameter runs.
pub(crate) fn matches(source: &Source, element: &Element) -> Vec<u32> {
    named_matches(source, element)
        .into_iter()
        .map(|(line, _)| line)
        .collect()
}

/// The kind of node a match of this source is, by its rank, where this engine can tell.
fn kind_name(source: &Source, rank: u8) -> Option<&'static str> {
    match source {
        Source::Hits(_, kind) => kind.name(rank),
        Source::GlobalCall(_) => Some("CallExpression"),
        Source::FunctionConstructor if rank == 0 => Some("NewExpression"),
        Source::FunctionConstructor => Some("CallExpression"),
        // `findMatchesByKind`: property accesses first, then element accesses.
        Source::ConsoleAccess | Source::ProcessEnv if rank == 0 => Some("PropertyAccessExpression"),
        Source::ConsoleAccess | Source::ProcessEnv => Some("ElementAccessExpression"),
        Source::Comments(_) => None,
    }
}

/// Each match's line and the name `identifyMatches` files it under (`getElementName` of the
/// matched node: the declarations around it, else its kind), in the order they are reported;
/// `None` where this engine cannot name the node.
pub(crate) fn named_matches(source: &Source, element: &Element) -> Vec<(u32, Option<String>)> {
    let function = element.function;
    let frames = &element.file.facts.rest.frames;
    if let Source::Comments(slot) = source {
        return function
            .comments
            .get(*slot)
            .into_iter()
            .flatten()
            .map(|&(line, start, _)| {
                // `searchFunctionBody` starts a trivia search at the function's own node (the
                // variable statement holding it): a comment is named by that node when it holds
                // the comment, else by the first node in it that does.
                let (root_start, root_end) = function.trivia_root;
                (
                    line,
                    crate::match_identity::comment_name_from_root(
                        &element.file.path,
                        &element.file.facts.source,
                        start,
                        root_start,
                        root_end,
                    ),
                )
            })
            .collect();
    }
    let Some(body) = function.body else {
        return Vec::new();
    };
    let named = |c: &Found| {
        use crate::match_identity::NodeKind;
        let name = match source {
            Source::Hits(_, NodeKind::Broad) => crate::match_identity::broad_match_name(
                &element.file.path,
                &element.file.facts.source,
                c.1,
                c.2,
            ),
            Source::Hits(_, NodeKind::Property) => crate::match_identity::property_match_name(
                &element.file.path,
                &element.file.facts.source,
                c.1,
                c.2,
            ),
            _ => crate::match_identity::scope_around(frames, c.1, c.2)
                .or_else(|| kind_name(source, c.0).map(str::to_string)),
        };
        (c.3, name)
    };
    let mut out = Vec::new();
    let mut search = |root: (u32, u32), root_first: bool, root_counts: bool| {
        let mut found = candidates(source, element.file, root.0, root.1);
        found.retain(|c| c.2 <= root.1);
        // By kind, then in document order with an enclosing node before what it encloses.
        found.sort_by_key(|c| (c.0, c.4));
        let is_root = |c: &Found| c.1 == root.0 && c.2 == root.1;
        if root_first && root_counts {
            out.extend(found.iter().filter(|c| is_root(c)).map(named));
        }
        out.extend(found.iter().filter(|c| !is_root(c)).map(named));
        if !root_first && root_counts {
            out.extend(found.iter().filter(|c| is_root(c)).map(named));
        }
    };
    search(body, false, !function.block);
    for code in &function.code {
        search(*code, true, true);
    }
    out
}

pub struct Emit<'e> {
    pub push: &'e mut dyn FnMut(&File, &str, u32, String),
    pub framed: &'e Cell<bool>,
    pub measured: &'e Cell<Option<u32>>,
    /// The identity of the next finding pushed (`ArchViolation.identity`).
    pub identity: &'e std::cell::RefCell<Option<String>>,
}

/// `metricViolation`'s identity of a function: its file, its name under the scope around it, and
/// the metric.
fn metric_identity(file: &File, function: &FunctionFact, metric: &str) -> String {
    let scope =
        crate::match_identity::scope_around(&file.facts.rest.frames, function.start, function.end);
    format!(
        "{}::{}::{metric}",
        file.path,
        crate::match_identity::metric_name(shown(function), scope.as_deref())
    )
}

pub(crate) fn judge(cond: &FnCond, elements: &[Element], context: &Context, emit: &mut Emit) {
    // Refused before the rule is judged (finding 5560).
    if let FnCond::Node(_) = cond {
        return;
    }
    emit.framed.set(matches!(
        cond,
        FnCond::SilentCatch | FnCond::MaxComplexity(_) | FnCond::MaxLines(_) | FnCond::MaxParams(_)
    ));
    for element in elements {
        if element.function.body.is_some()
            && matches!(
                cond,
                FnCond::Contain(..) | FnCond::NotContain(..) | FnCond::UseInsteadOf { .. }
            )
        {
            // A body is searched (its braces are nodes too): the matcher is asked.
            context
                .world
                .broad_asked
                .store(true, std::sync::atomic::Ordering::Relaxed);
        }
        match cond {
            FnCond::SilentCatch => silent_catches(element, emit),
            FnCond::MaxComplexity(_) | FnCond::MaxLines(_) | FnCond::MaxParams(_) => {
                metric(cond, element, emit);
            }
            _ => judge_one(cond, element, context, emit),
        }
    }
}

/// The folder of a path: everything before its last `/` (`resideInFolder`).
fn folder_of(path: &str) -> &str {
    &path[..path.rfind('/').unwrap_or(0)]
}

/// Whether a function's file matches `resideInFile`'s glob.
fn in_file(matcher: &PathGlob, element: &Element, context: &Context) -> bool {
    let path = &element.file.path;
    context.matches_path(matcher, path, path)
}

/// Whether a function's folder matches `resideInFolder`'s glob.
fn in_folder(matcher: &PathGlob, element: &Element, context: &Context) -> bool {
    let path = &element.file.path;
    context.matches_path(matcher, path, folder_of(path))
}

/// A condition other than a metric or `noSilentCatch` over one function.
fn judge_one(cond: &FnCond, element: &Element, context: &Context, emit: &mut Emit) {
    let (file, function) = (element.file, element.function);
    let name = shown(function);
    // A finding at a line: the function's, or a match's in its body (eess bug 0304).
    let mut say_at = |line: u32, message: String| (emit.push)(file, name, line, message);
    let at = function.line;
    match cond {
        FnCond::NotExist => say_at(at, format!("{name} should not exist")),
        // Answered by [`judge`] before any function is judged one by one.
        FnCond::Node(_) => {}
        FnCond::BeExported => {
            if !function.exported {
                say_at(at, format!("{name} is not exported"));
            }
        }
        FnCond::BeAsync => {
            if !function.is_async {
                say_at(at, format!("{name} is not async"));
            }
        }
        FnCond::NameMatching(regex, pattern) => {
            if !function.name.as_deref().is_some_and(|n| regex.is_match(n)) {
                say_at(
                    at,
                    format!("{name} does not have a name matching {pattern}"),
                );
            }
        }
        FnCond::InFile(matcher, glob) => {
            if !in_file(matcher, element, context) {
                say_at(
                    at,
                    format!(
                        "{name} resides in '{}' which does not match '{glob}'",
                        file.path
                    ),
                );
            }
        }
        FnCond::InFolder(matcher, glob) => {
            if !in_folder(matcher, element, context) {
                say_at(
                    at,
                    format!(
                        "{name} resides in folder '{}' which does not match '{glob}'",
                        folder_of(&file.path)
                    ),
                );
            }
        }
        FnCond::Contain(source, text) => {
            if matches(source, element).is_empty() {
                say_at(at, format!("{name} does not contain {text}"));
            }
        }
        FnCond::NotContain(source, text) => {
            let mut ids = crate::match_identity::Identities::new("function-body", &file.path, text);
            for (line, named) in named_matches(source, element) {
                *emit.identity.borrow_mut() = ids.next(named.as_deref());
                say_at(line, format!("{name} contains {text} at line {line}"));
            }
        }
        FnCond::UseInsteadOf {
            bad,
            bad_text,
            good,
            good_text,
        } => {
            let mut ids =
                crate::match_identity::Identities::new("function-body", &file.path, bad_text);
            for (line, named) in named_matches(bad, element) {
                *emit.identity.borrow_mut() = ids.next(named.as_deref());
                say_at(
                    line,
                    format!("{name} contains {bad_text} at line {line} — use {good_text} instead"),
                );
            }
            if matches(good, element).is_empty() {
                say_at(at, format!("{name} does not contain {good_text}"));
            }
        }
        FnCond::NotEmpty => {
            if function.empty {
                say_at(at, format!("{name} has an empty body"));
            }
        }
        FnCond::Typed(typed) => {
            typed.judge(&file.path, function, name, &mut |message| {
                say_at(at, message)
            });
        }
        FnCond::SilentCatch
        | FnCond::MaxComplexity(_)
        | FnCond::MaxLines(_)
        | FnCond::MaxParams(_) => {}
    }
}

/// `noSilentCatch()` over one function: each silent catch in its body (and the code beside it),
/// in source order, named by the declaration around it.
fn silent_catches(element: &Element, emit: &mut Emit) {
    let (file, function) = (element.file, element.function);
    let Some(body) = function.body else {
        return;
    };
    for root in std::iter::once(&body).chain(&function.code) {
        let mut found: Vec<&(crate::reader::Site, String)> = file
            .facts
            .silent_catches
            .iter()
            .filter(|(site, _)| site.pos >= root.0 && site.pos < root.1)
            .collect();
        found.sort_by_key(|(site, _)| site.pos);
        for (site, message) in found {
            (emit.push)(
                file,
                site.scope.as_deref().unwrap_or("CatchClause"),
                site.line,
                message.clone(),
            );
        }
    }
}

/// A metric's limit over one function: its complexity, code lines or parameters, measured.
fn metric(cond: &FnCond, element: &Element, emit: &mut Emit) {
    let (file, function) = (element.file, element.function);
    let (value, limit, metric) = match cond {
        FnCond::MaxComplexity(limit) => (complexity(function, file), *limit, "complexity"),
        FnCond::MaxLines(limit) => (lines(function, file), *limit, "lines"),
        FnCond::MaxParams(limit) => (function.params.len() as u32, *limit, "parameters"),
        _ => return,
    };
    if value <= limit {
        return;
    }
    let name = shown(function);
    let message = match cond {
        FnCond::MaxComplexity(_) => {
            format!("{name} has cyclomatic complexity {value} (max: {limit})")
        }
        FnCond::MaxLines(_) => format!("{name} has {value} code lines (max: {limit})"),
        _ => format!("{name} has {value} parameters (max: {limit}) — use an options object"),
    };
    emit.measured.set(Some(value));
    *emit.identity.borrow_mut() = Some(metric_identity(file, function, metric));
    (emit.push)(file, name, function.line, message);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn matcher(name: &str, args: Value) -> Value {
        json!({ "chain": [{ "name": name, "args": args }] })
    }

    #[test]
    fn each_return_type_condition_is_numbered_for_the_host_and_described_as_eess_ts_does() {
        let step =
            |name: &str| json!({ "name": name, "args": [matcher("exactly", json!(["void"]))] });
        // Without a host's checker, declined by name as before.
        let Some(Err(why)) = cond_of(&step("haveReturnTypeMatching"), &mut Registry::default())
        else {
            panic!("judged without a checker")
        };
        assert_eq!(
            why,
            "condition `haveReturnTypeMatching` needs the type checker"
        );
        let mut registry = Registry {
            checker: true,
            ..Registry::default()
        };
        let numbered: Vec<u64> = [
            "haveReturnTypeMatching",
            "functionHaveReturnTypeMatching",
            "acceptParameterOfType",
            "functionNotAcceptParameterOfType",
        ]
        .iter()
        .map(|n| match cond_of(&step(n), &mut registry) {
            Some(Ok(FnCond::Typed(t))) => t.read.id,
            _ => panic!("{n} is not a condition that reads types"),
        })
        .collect();
        assert_eq!(numbered, [0, 1, 2, 3]);
        // Every condition that reads types is declined by name without a checker.
        for n in [
            "acceptParameterOfType",
            "notAcceptParameterOfType",
            "followPattern",
        ] {
            let Some(Err(why)) = cond_of(&step(n), &mut Registry::default()) else {
                panic!("{n} judged without a checker")
            };
            assert_eq!(why, format!("condition `{n}` needs the type checker"));
        }
        let pattern = json!({ "name": "followPattern", "args": [{ "name": "paged", "returnShape": { "total": "number" } }] });
        let Some(Ok(follows)) = cond_of(&pattern, &mut registry) else {
            panic!("followPattern not read")
        };
        assert_eq!(describe_cond(&follows), "follow pattern \"paged\"");
        assert!(shape_of(&follows).is_some());
        let Some(Ok(cond)) = cond_of(&step("haveReturnTypeMatching"), &mut registry) else {
            panic!("not read")
        };
        assert_eq!(
            describe_cond(&cond),
            "have return type matching the expected type constraint"
        );
        assert!(matches!(
            cond_of(
                &json!({ "name": "haveReturnTypeMatching", "args": [] }),
                &mut registry
            ),
            Some(Err(_))
        ));
    }

    #[test]
    fn each_predicate_that_reads_types_is_read_and_described_as_eess_ts_does() {
        let pred = |name: &str, args: Value| json!({ "name": name, "args": args });
        let is_string = matcher("isString", json!([]));
        for (step, words) in [
            (
                pred("haveReturnType", json!(["Promise<number>"])),
                "have return type matching /Promise<number>/",
            ),
            (
                pred(
                    "haveReturnType",
                    json!([{ "regex": "field", "flags": "i" }]),
                ),
                "have return type matching /field/i",
            ),
            (
                pred("haveParameterOfType", json!([0, is_string.clone()])),
                "have parameter at index 0 with matching type",
            ),
            (
                pred("haveParameterOfType", json!([-1, is_string.clone()])),
                "have parameter at index -1 with matching type",
            ),
            (
                pred("resolveFieldReturning", json!(["User"])),
                "resolve field returning \"User\"",
            ),
            (
                pred(
                    "resolveFieldReturning",
                    json!([{ "regex": "User", "flags": "" }]),
                ),
                "resolve field returning /User/",
            ),
        ] {
            assert!(
                matches!(pred_of(&step), Some(Ok(FnPred::Typed(_)))),
                "{step}"
            );
            assert_eq!(describe_pred(&step).unwrap(), words);
        }
        for (step, says) in [
            (pred("haveReturnType", json!([])), "takes a pattern"),
            (
                pred("haveReturnType", json!([{ "regex": "x", "flags": "g" }])),
                "keeps its place",
            ),
            (
                pred("haveParameterOfType", json!(["0", is_string])),
                "index",
            ),
            (
                pred("haveParameterOfType", json!([0])),
                "takes a type matcher",
            ),
            (pred("resolveFieldReturning", json!([])), "takes a pattern"),
        ] {
            let Some(Err(why)) = pred_of(&step) else {
                panic!("{step} read")
            };
            assert!(why.contains(says), "{says}: {why}");
        }
    }
}
