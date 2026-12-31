//! `smells.inconsistentSiblings(p)`: files in one folder that mostly share a pattern, and the
//! ones that do not. eess-ts: `smells/inconsistent-siblings.ts`, `smells/sibling-files.ts`.
//!
//! `smells.duplicateBodies(p)`: function bodies whose syntax-kind sequences are alike, grouped and
//! reported (eess-ts: `smells/duplicate-bodies.ts`, `fingerprint.ts`, `similar-pairs.ts`,
//! `clusters.ts`, `variation.ts`, `duplicate-report.ts`). The kinds are TypeScript's, rebuilt by
//! [`crate::ts_kinds`].

use std::cmp::Ordering;

use serde_json::Value;

use crate::eval::{Context, Finding, Registry, Rule, Units};
use crate::fn_eval::{Element, Source};
use crate::project::File;

pub struct Siblings {
    pub pattern: Option<(Source, String)>,
    pub folders: Vec<String>,
    pub min_lines: u32,
    pub ignore_tests: bool,
    pub ignore_paths: Vec<String>,
    pub group_by_folder: bool,
    /// `inertEmitEnabled()`: whether `detect()` emits its inert finding (off in eess-ts, on for a
    /// subclass that overrides it, as the host answers it).
    pub inert_emit: bool,
}

const DEFAULT_MIN_LINES: u32 = 5;
const MAJORITY: f64 = 0.6;
const TESTS: [&str; 3] = ["**/*.test.ts", "**/*.spec.ts", "**/__tests__/**"];

fn name(step: &Value) -> &str {
    step.get("name").and_then(Value::as_str).unwrap_or_default()
}
fn args(step: &Value) -> &[Value] {
    step.get("args")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

pub fn parse(
    rule: &mut Rule,
    chain: &[Value],
    registry: &mut Registry,
) -> Result<Siblings, String> {
    let mut siblings = Siblings {
        pattern: None,
        folders: Vec::new(),
        min_lines: DEFAULT_MIN_LINES,
        ignore_tests: false,
        ignore_paths: Vec::new(),
        group_by_folder: false,
        inert_emit: false,
    };
    let texts = |a: &[Value]| {
        a.iter()
            .map(|v| {
                v.as_str()
                    .map(str::to_string)
                    .ok_or("a glob was expected".to_string())
            })
            .collect::<Result<Vec<_>, _>>()
    };
    for step in chain {
        let a = args(step);
        match name(step) {
            "forPattern" => {
                let matcher = a.first().ok_or("forPattern() takes a matcher")?;
                if matcher.get("opaque").is_some() {
                    return Err("a matcher written as a function".to_string());
                }
                siblings.pattern = Some(registry.functions.matcher(matcher)?);
            }
            "inFolder" => siblings.folders.extend(texts(a)?),
            "minLines" => {
                siblings.min_lines = crate::eval::count_arg(a.first(), "minLines() takes a count")?
            }
            "ignoreTests" => siblings.ignore_tests = true,
            "ignorePaths" => siblings.ignore_paths.extend(texts(a)?),
            "groupByFolder" => siblings.group_by_folder = true,
            "because" => rule.because = a.first().and_then(Value::as_str).map(str::to_string),
            "rule" => {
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
            "asSeverity" | "excluding" | "expectAllExcluded" => {
                crate::eval::step_for_any_builder(rule, step)?
            }
            other => {
                return Err(format!(
                    "`{other}` is not ported for smells.inconsistentSiblings()"
                ));
            }
        }
    }
    rule.sentence = format!(
        "Sibling files should consistently use {}",
        siblings
            .pattern
            .as_ref()
            .map_or("unknown pattern", |(_, d)| d.as_str())
    );
    Ok(siblings)
}

/// Each sibling folder's files split by whether they hold the pattern: `(folder, matching,
/// missing)`.
type Partitioned<'p> = Vec<(&'p str, Vec<&'p File>, Vec<&'p File>)>;

/// `inertAssessment()`: how many sibling files the detector examines and, with a pattern, each
/// folder's files split by it; `Err` where this engine cannot give eess-ts's answer.
fn assess<'p>(
    context: &Context<'p>,
    siblings: &Siblings,
) -> Result<(Units, Option<Partitioned<'p>>), String> {
    assess_gated(context, siblings, true)
}

/// `examinedUnits()` of an inconsistent-siblings detector: the sibling files it examines, none when
/// its `inFolder()` globs match no file (finding 4675).
pub(crate) fn examined(context: &Context, siblings: &Siblings) -> Result<usize, String> {
    assess_gated(context, siblings, false).map(|(examined, _)| examined.count)
}

/// [`assess`]; `gate`: refuse a discovery glob that matches nothing, whose diagnosis is not ported
/// (a count of the files examined needs none).
fn assess_gated<'p>(
    context: &Context<'p>,
    siblings: &Siblings,
    gate: bool,
) -> Result<(Units, Option<Partitioned<'p>>), String> {
    let files = &context.project.files;
    let globs = |list: &[String]| {
        list.iter()
            .map(|g| crate::eval::path_glob(g))
            .collect::<Result<Vec<_>, _>>()
    };
    let (folders, ignored) = (globs(&siblings.folders)?, globs(&siblings.ignore_paths)?);
    let tests = if siblings.ignore_tests {
        globs(&TESTS.map(str::to_string))?
    } else {
        Vec::new()
    };
    let any = |list: &[crate::eval::PathGlob], file: &File| {
        list.iter()
            .any(|g| context.matches_path(g, &file.path, &file.path))
    };
    // A discovery glob that matches nothing is reported by a diagnosis this engine has for selectors only.
    if gate && !folders.is_empty() && !files.is_empty() && !files.iter().any(|f| any(&folders, f)) {
        return Err(
            "an inFolder() glob that matches no file (the discovery diagnosis is not ported)"
                .to_string(),
        );
    }
    let mut groups: Vec<(&str, Vec<&File>)> = Vec::new();
    for file in files {
        if (!folders.is_empty() && !any(&folders, file)) || any(&ignored, file) || any(&tests, file)
        {
            continue;
        }
        let folder = &file.path[..file.path.rfind('/').unwrap_or(0)];
        let folder = if folder.is_empty() { "/" } else { folder };
        match groups.iter_mut().find(|(f, _)| *f == folder) {
            Some((_, list)) => list.push(file),
            None => groups.push((folder, vec![file])),
        }
    }
    groups.retain(|(_, list)| list.len() >= 2);
    let siblings_read = groups.iter().flat_map(|(_, list)| list.iter().copied());
    let examined = Units::of(siblings_read.clone().count(), siblings_read);
    let Some((source, _)) = &siblings.pattern else {
        return Ok((examined, None));
    };
    // A file holds the pattern when one of its functions of at least `minLines` lines does.
    let holds = |file: &File| {
        file.functions().iter().any(|function| {
            let Some((start, end)) = function.body else {
                return false;
            };
            let lines = file.facts.source[start as usize..end as usize]
                .matches('\n')
                .count() as u32
                + 1;
            lines >= siblings.min_lines
                && !crate::fn_eval::matches(source, &Element { file, function }).is_empty()
        })
    };
    let partitioned = groups
        .into_iter()
        .map(|(folder, list)| {
            let (matching, missing): (Vec<&File>, Vec<&File>) =
                list.into_iter().partition(|f| holds(f));
            (folder, matching, missing)
        })
        .collect();
    Ok((examined, Some(partitioned)))
}

/// `inertAdvice()`: what an inconsistent-siblings detector that cannot fire today is told, or
/// `""`: with no pattern, no file holding it, a folder within one edit of a majority, or the rule
/// declared empty.
pub(crate) fn inert_advice(
    context: &Context,
    rule: &Rule,
    siblings: &Siblings,
) -> Result<String, String> {
    let (_, Some(partitioned)) = assess(context, siblings)? else {
        return Ok(String::new());
    };
    let (mut matching, mut total, mut can_fire_soon) = (0, 0, false);
    for (_, holding, missing) in &partitioned {
        let (m, t) = (holding.len(), holding.len() + missing.len());
        matching += m;
        total += t;
        // `Math.ceil(MAJORITY_THRESHOLD * t) - m <= 1`
        if (MAJORITY * t as f64).ceil() - m as f64 <= 1.0 {
            can_fire_soon = true;
        }
    }
    if matching == 0 || can_fire_soon || rule.expect_empty {
        return Ok(String::new());
    }
    let description = siblings
        .pattern
        .as_ref()
        .map_or("unknown pattern", |(_, d)| d);
    Ok(format!(
        "This detector examined {total} sibling files, but only {matching} of them hold the pattern '{description}', and no folder is within an edit of a majority — so as written it cannot produce a finding today. It reports a file that diverges from what its siblings do; with no majority reachable by adopting files, there is no divergence to report. If this rule asserts a convention the codebase is still adopting, replace it with crossProject().side(...).beComplete(), which fails the day a file falls short — until adoption is complete, so expect that red. If the intent is to police divergence rather than the convention itself, widen the folder so a majority forms, or choose a pattern the sibling files already share."
    ))
}

/// `inertElement(scope)` (`sibling-files.ts`): the inert finding's element, which keeps two rules
/// with one pattern and different scopes apart.
pub(crate) fn inert_element(siblings: &Siblings) -> String {
    let sorted = |list: &[String]| {
        let mut list = list.to_vec();
        // `[...list].sort()`: by UTF-16 code unit.
        list.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
        list.join("|")
    };
    format!(
        "inert:{}:{}:{}:{}:{}",
        siblings
            .pattern
            .as_ref()
            .map_or("unknown pattern", |(_, d)| d.as_str()),
        sorted(&siblings.folders),
        sorted(&siblings.ignore_paths),
        siblings.ignore_tests,
        siblings.min_lines
    )
}

/// The detector's findings and how many sibling files it examined; `Err` where this engine
/// cannot give eess-ts's answer.
pub(crate) fn detect(
    context: &Context,
    rule: &Rule,
    siblings: &Siblings,
) -> Result<(Vec<Finding>, Units), String> {
    let (examined, partitioned) = assess(context, siblings)?;
    let (Some(partitioned), Some((_, description))) = (partitioned, &siblings.pattern) else {
        return Ok((Vec::new(), examined));
    };
    let mut reporting: Vec<(&str, usize, Vec<&File>)> = Vec::new();
    for (folder, matching, missing) in partitioned {
        let total = matching.len() + missing.len();
        if total == 0 || (matching.len() as f64) / (total as f64) < MAJORITY || missing.is_empty() {
            continue;
        }
        reporting.push((folder, matching.len(), missing));
    }
    if siblings.group_by_folder && reporting.len() > 1 {
        // By UTF-16 code unit, JavaScript's `<` (finding 6096): stock 8595143 sorts the folders with
        // `x.folder.localeCompare(y.folder)` (`smells/inconsistent-siblings.ts`), the order of the
        // machine's default locale and its ICU build (finding 3601).
        reporting.sort_by(|a, b| js_cmp(a.0, b.0));
    }
    let mut found = Vec::new();
    for (folder, matching, missing) in reporting {
        let total = matching + missing.len();
        for file in missing {
            let base = file.path.rsplit('/').next().unwrap_or(&file.path);
            found.push(Finding {
                rule: rule.sentence.clone(),
                rule_id: rule.id.clone(),
                severity: "error",
                element: base.to_string(),
                file: file.path.clone(),
                line: 1,
                kind: "violation",
                message: format!(
                    "{matching} of {total} files in {folder} use {description}, but {base} does not"
                ),
                because: rule.because.clone(),
                suggestion: None,
                docs: None,
                code_frame: None,
                measured: None,
                related_files: None,
                identity: Some(format!(
                    "inconsistent-sibling::{}::{description}",
                    file.path
                )),
                framed: false,
                keys: Some(crate::shapes::IDENTITY_AFTER_MESSAGE),
            });
        }
    }
    Ok((found, examined))
}

/// `narrowingHint()`: what the detector's own settings left out.
pub fn narrowing(siblings: &Siblings) -> String {
    let mut applied = vec![format!("minLines({})", siblings.min_lines)];
    if !siblings.folders.is_empty() {
        applied.push(format!("inFolder({})", siblings.folders.join(", ")));
    }
    if !siblings.ignore_paths.is_empty() {
        applied.push(format!("ignorePaths({})", siblings.ignore_paths.join(", ")));
    }
    if siblings.ignore_tests {
        applied.push("ignoreTests()".to_string());
    }
    if siblings.min_lines == DEFAULT_MIN_LINES {
        format!(
            "Its narrowing was: {} — minLines defaults to {DEFAULT_MIN_LINES}, a default you did not write.",
            applied.join(", ")
        )
    } else {
        format!("Its narrowing was: {}.", applied.join(", "))
    }
}

// ---- smells.duplicateBodies ------------------------------------------------------------------

pub struct Duplicates {
    pub folders: Vec<String>,
    pub min_lines: f64,
    pub ignore_tests: bool,
    pub ignore_paths: Vec<String>,
    pub group_by_folder: bool,
    pub min_similarity: f64,
    pub min_distinct: f64,
}

/// A number as JavaScript's `String(n)` writes it, where that is the shortest round trip; `None`
/// for the magnitudes JavaScript writes with an exponent.
fn js_number(n: f64) -> Option<String> {
    if !n.is_finite() {
        return None;
    }
    if n == 0.0 {
        return Some("0".to_string());
    }
    let magnitude = n.abs();
    if !(1e-6..1e21).contains(&magnitude) {
        return None;
    }
    Some(format!("{n}"))
}

pub fn parse_duplicates(rule: &mut Rule, chain: &[Value]) -> Result<Duplicates, String> {
    let mut d = Duplicates {
        folders: Vec::new(),
        min_lines: f64::from(DEFAULT_MIN_LINES),
        ignore_tests: false,
        ignore_paths: Vec::new(),
        group_by_folder: false,
        min_similarity: 0.85,
        min_distinct: 8.0,
    };
    let texts = |a: &[Value]| {
        a.iter()
            .map(|v| {
                v.as_str()
                    .map(str::to_string)
                    .ok_or("a glob was expected".to_string())
            })
            .collect::<Result<Vec<_>, _>>()
    };
    let number = |a: &[Value], what: &str| {
        a.first()
            .and_then(Value::as_f64)
            .ok_or(format!("{what}() takes a number"))
    };
    for step in chain {
        let a = args(step);
        match name(step) {
            "inFolder" => d.folders.extend(texts(a)?),
            "minLines" => d.min_lines = number(a, "minLines")?,
            "ignoreTests" => d.ignore_tests = true,
            "ignorePaths" => d.ignore_paths.extend(texts(a)?),
            "groupByFolder" => d.group_by_folder = true,
            "withMinSimilarity" => d.min_similarity = number(a, "withMinSimilarity")?,
            "minDistinctVocabulary" => d.min_distinct = number(a, "minDistinctVocabulary")?,
            "because" => rule.because = a.first().and_then(Value::as_str).map(str::to_string),
            "rule" => {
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
            "asSeverity" | "excluding" | "expectAllExcluded" => {
                crate::eval::step_for_any_builder(rule, step)?
            }
            other => {
                return Err(format!(
                    "`{other}` is not ported for smells.duplicateBodies()"
                ));
            }
        }
    }
    rule.sentence = describe_duplicates(&d)?;
    Ok(d)
}

/// `describe()`: the rule's sentence, naming every narrowing.
fn describe_duplicates(d: &Duplicates) -> Result<String, String> {
    let number = |n: f64| {
        js_number(n).ok_or(format!(
            "the number {n}, which JavaScript writes with an exponent"
        ))
    };
    let scope = if d.folders.is_empty() {
        "all files".to_string()
    } else {
        d.folders.join(", ")
    };
    let mut filters = vec![
        format!("minLines >= {}", number(d.min_lines)?),
        format!("minDistinctVocabulary >= {}", number(d.min_distinct)?),
    ];
    if !d.ignore_paths.is_empty() {
        filters.push(format!("ignoring {}", d.ignore_paths.join(", ")));
    }
    if d.ignore_tests {
        filters.push("ignoring tests".to_string());
    }
    Ok(format!(
        "No duplicate function bodies in {scope} (similarity >= {}, {})",
        number(d.min_similarity)?,
        filters.join(", ")
    ))
}

/// `narrowingHint()` of a duplicate-body detector.
pub fn duplicates_narrowing(d: &Duplicates) -> String {
    let lines = js_number(d.min_lines).unwrap_or_default();
    let mut applied = vec![format!("minLines({lines})")];
    if !d.folders.is_empty() {
        applied.push(format!("inFolder({})", d.folders.join(", ")));
    }
    if !d.ignore_paths.is_empty() {
        applied.push(format!("ignorePaths({})", d.ignore_paths.join(", ")));
    }
    if d.ignore_tests {
        applied.push("ignoreTests()".to_string());
    }
    if d.min_lines == f64::from(DEFAULT_MIN_LINES) {
        format!(
            "Its narrowing was: {} — minLines defaults to {DEFAULT_MIN_LINES}, a default you did not write.",
            applied.join(", ")
        )
    } else {
        format!("Its narrowing was: {}.", applied.join(", "))
    }
}

/// JavaScript's `<` on two strings: UTF-16 code units.
fn js_cmp(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// `Fingerprint`, as eess-ts builds it: each node's kind by TypeScript's number, its text where
/// the kind carries one, what each call calls, and how many distinct texts there are.
pub struct BuiltFingerprint {
    pub kinds: Vec<u16>,
    pub texts: Vec<Option<String>>,
    pub calls: Vec<String>,
    pub distinct_vocabulary: usize,
}

/// `buildFingerprint(body)` of the function body at `span` (bytes): `body.getDescendants()` as
/// `ts_kinds` rebuilds them. A call's callee is the node right after it in that walk.
pub fn build_fingerprint(
    path: &str,
    source: &str,
    span: (u32, u32),
) -> Result<BuiltFingerprint, String> {
    let rebuilt = crate::ts_kinds::file_bodies(path, source, Some(&[span]));
    let items = rebuilt
        .into_iter()
        .find(|(s, _)| *s == span)
        .ok_or("no function body at that span")?
        .1?;
    let text = |start: u32, end: u32| source.get(start as usize..end as usize).unwrap_or_default();
    let mut built = BuiltFingerprint {
        kinds: Vec::with_capacity(items.len()),
        texts: Vec::with_capacity(items.len()),
        calls: Vec::new(),
        distinct_vocabulary: 0,
    };
    let mut distinct: std::collections::HashSet<&str> = Default::default();
    for (i, &(kind, start, end)) in items.iter().enumerate() {
        built.kinds.push(
            crate::syntax_kinds::number(kind)
                .ok_or_else(|| format!("the kind {kind} has no TypeScript number here"))?,
        );
        if kind == "CallExpression" {
            let (_, from, to) = items
                .get(i + 1)
                .filter(|next| next.1 == start)
                .ok_or("a call whose callee is not the next node")?;
            // `getExpression().getText().replace(/\?\./g, '.')`
            built.calls.push(text(*from, *to).replace("?.", "."));
        }
        if TEXT_KINDS.contains(&kind) {
            let t = text(start, end);
            built.texts.push(Some(t.to_string()));
            distinct.insert(t);
        } else {
            built.texts.push(None);
        }
    }
    built.distinct_vocabulary = distinct.len();
    Ok(built)
}

/// `BodyPosition`: where a body sits, as a duplicate report orders bodies.
pub struct BodyPosition<'a> {
    pub file: &'a str,
    pub line: u64,
    pub name: Option<&'a str>,
}

/// `comparePositions`: by path (UTF-16 units), line, then name (`''` when absent).
fn compare_positions(a: &BodyPosition, b: &BodyPosition) -> Ordering {
    js_cmp(a.file, b.file)
        .then(a.line.cmp(&b.line))
        .then_with(|| js_cmp(a.name.unwrap_or_default(), b.name.unwrap_or_default()))
}

/// `anchorIndex(members)`: the first member in that order, the earliest of equals.
pub fn anchor_index(members: &[BodyPosition]) -> usize {
    let mut best = 0;
    for (i, member) in members.iter().enumerate().skip(1) {
        if compare_positions(member, &members[best]) == Ordering::Less {
            best = i;
        }
    }
    best
}

/// The kinds `Fingerprint.texts` keeps the text of.
const TEXT_KINDS: [&str; 5] = [
    "Identifier",
    "PrivateIdentifier",
    "StringLiteral",
    "NoSubstitutionTemplateLiteral",
    "NumericLiteral",
];

/// `buildFingerprint(body)`: the kinds, the texts where a kind carries one, and how many distinct
/// texts there are.
struct Fingerprint<'s> {
    kinds: Vec<u16>,
    texts: Vec<Option<&'s str>>,
    /// The distinct texts, each by a number standing for it, ascending.
    vocabulary: Vec<u32>,
    /// Where the body is one call of a function ([`call_site`]): the callee's text, and the
    /// distinct texts its interface fixes, by their numbers, ascending.
    call_site: Option<(&'s str, Vec<u32>)>,
}

/// Where a body is one call (`{ return f(…) }` or `{ f(…) }`): the callee's text, and the texts
/// the callee's interface fixes for every caller (finding 6096, eess bug 0229): the names in the
/// callee, the property names of the object literals in its arguments, and the parameter names of
/// the functions in them. With the caller's own parameters, which it passes on, and the language's
/// globals ([`GLOBALS`]), two call sites of one helper share those by construction, so they are no
/// evidence that the callers copy each other.
fn call_site<'s>(
    items: &[crate::ts_kinds::Item],
    source: &'s str,
) -> Option<(&'s str, Vec<&'s str>)> {
    let text = |start: u32, end: u32| source.get(start as usize..end as usize).unwrap_or_default();
    let list = items.iter().position(|item| item.0 == "SyntaxList")?;
    let statements = items[list];
    let statement = items.get(list + 1)?;
    if !matches!(statement.0, "ReturnStatement" | "ExpressionStatement")
        || text(statements.1, statements.2).trim() != text(statement.1, statement.2).trim()
    {
        return None;
    }
    let at = items
        .iter()
        .enumerate()
        .skip(list + 2)
        .find(|(_, item)| !item.0.ends_with("Keyword"))
        .map(|(at, _)| at)?;
    let call = items[at];
    let after = text(call.2, statement.2);
    if call.0 != "CallExpression"
        || !after
            .trim_matches(|c: char| c == ';' || c.is_whitespace())
            .is_empty()
    {
        return None;
    }
    let callee = items.get(at + 1).filter(|callee| callee.1 == call.1)?;
    let mut fixed = Vec::new();
    for (i, item) in items.iter().enumerate().skip(at + 1) {
        if item.1 >= call.2 {
            break;
        }
        if item.2 <= callee.2 && item.0 == "Identifier" {
            fixed.push(text(item.1, item.2));
        }
        let named = matches!(
            item.0,
            "PropertyAssignment"
                | "ShorthandPropertyAssignment"
                | "MethodDeclaration"
                | "Parameter"
        );
        if named
            && let Some(name) = items
                .get(i + 1)
                .filter(|name| name.1 == item.1 && TEXT_KINDS.contains(&name.0))
        {
            fixed.push(text(name.1, name.2));
        }
    }
    Some((text(callee.1, callee.2), fixed))
}

/// The language's own globals: two call sites that both convert with `String(…)` share it as they
/// share a keyword ([`call_site`]).
const GLOBALS: [&str; 18] = [
    "Array",
    "BigInt",
    "Boolean",
    "Date",
    "Error",
    "Infinity",
    "JSON",
    "Map",
    "Math",
    "NaN",
    "Number",
    "Object",
    "Promise",
    "RegExp",
    "Set",
    "String",
    "Symbol",
    "undefined",
];

/// One body the comparison receives.
struct Body<'p> {
    file: &'p File,
    function: &'p crate::functions::FunctionFact,
    span: (u32, u32),
}

impl Body<'_> {
    fn name(&self) -> &str {
        self.function.name.as_deref().unwrap_or("<anonymous>")
    }
}

struct Pair {
    a: usize,
    b: usize,
    similarity: f64,
}

/// `lcsLength`: the two-row longest common subsequence. (Clearing the row eess-ts clears is
/// left out: every cell of it but the first, which stays 0, is written before it is read.)
fn lcs_length(a: &[u16], b: &[u16]) -> usize {
    let n = b.len();
    let mut prev = vec![0u32; n + 1];
    let mut curr = vec![0u32; n + 1];
    for &x in a {
        let mut left = 0u32;
        for (j, &y) in b.iter().enumerate() {
            let value = if x == y {
                prev[j] + 1
            } else {
                prev[j + 1].max(left)
            };
            curr[j + 1] = value;
            left = value;
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[n] as usize
}

#[cfg(test)]
thread_local! {
    /// How many pairs this thread scored: the test that a pair the vocabulary floor rejects is
    /// never scored (`computeSimilarity` spied on in eess-ts's `duplicate-bodies.test.ts`).
    static SCORED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn similarity(a: &Fingerprint, b: &Fingerprint) -> f64 {
    #[cfg(test)]
    SCORED.with(|n| n.set(n.get() + 1));
    compute_similarity(&a.kinds, &b.kinds)
}

/// `computeSimilarity(a, b)` over two fingerprints' kinds: their longest common subsequence over
/// the longer; two empty bodies are alike, one empty body is like nothing.
pub fn compute_similarity(a: &[u16], b: &[u16]) -> f64 {
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    lcs_length(a, b) as f64 / a.len().max(b.len()) as f64
}

/// Whether `sharedVocabulary(a, b)` is above 0: the two share a distinct text.
fn share_vocabulary(a: &[u32], b: &[u32]) -> bool {
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            Ordering::Less => i += 1,
            Ordering::Greater => j += 1,
            Ordering::Equal => return true,
        }
    }
    false
}

/// `variationBetween(a, b)` rendered by `varianceSummary`.
fn variance_summary(a: &Fingerprint, b: &Fingerprint) -> Result<String, String> {
    render_variation(&variation_between(
        (&a.kinds, &a.texts),
        (&b.kinds, &b.texts),
    ))
}

/// `Variation`: the texts that differ where two bodies' kinds align, each pair once with how often.
pub struct Variation<'t> {
    /// `(from, to, occurrences)`, most frequent first, then by `from`'s UTF-16 code units.
    pub axes: Vec<(&'t str, &'t str, usize)>,
    pub shared_texts: usize,
    pub compared_texts: usize,
    /// The bodies are too large to align.
    pub skipped: bool,
}

/// `variationBetween(a, b)` over two bodies' kinds and texts.
pub fn variation_between<'t>(
    a: (&[u16], &[Option<&'t str>]),
    b: (&[u16], &[Option<&'t str>]),
) -> Variation<'t> {
    const MAX_ALIGN: usize = 1200;
    let (a_kinds, a_texts) = a;
    let (b_kinds, b_texts) = b;
    if a_kinds.len() > MAX_ALIGN || b_kinds.len() > MAX_ALIGN {
        return Variation {
            axes: Vec::new(),
            shared_texts: 0,
            compared_texts: 0,
            skipped: true,
        };
    }
    let (m, n) = (a_kinds.len(), b_kinds.len());
    let mut dp = vec![0i32; (m + 1) * (n + 1)];
    let at = |i: usize, j: usize| i * (n + 1) + j;
    for i in 1..=m {
        for j in 1..=n {
            dp[at(i, j)] = if a_kinds[i - 1] == b_kinds[j - 1] {
                dp[at(i - 1, j - 1)] + 1
            } else {
                dp[at(i - 1, j)].max(dp[at(i, j - 1)])
            };
        }
    }
    let mut aligned = Vec::new();
    let (mut i, mut j) = (m, n);
    while i > 0 && j > 0 {
        if a_kinds[i - 1] == b_kinds[j - 1] {
            aligned.push((i - 1, j - 1));
            i -= 1;
            j -= 1;
        } else if dp[at(i - 1, j)] >= dp[at(i, j - 1)] {
            i -= 1;
        } else {
            j -= 1;
        }
    }
    aligned.reverse();
    // In first-seen order, as a JavaScript `Map` iterates.
    let mut axes: Vec<(&str, &str, usize)> = Vec::new();
    let (mut shared_texts, mut compared_texts) = (0, 0);
    for (i, j) in aligned {
        let (ta, tb) = (
            a_texts.get(i).copied().flatten(),
            b_texts.get(j).copied().flatten(),
        );
        if ta.is_none() && tb.is_none() {
            continue;
        }
        compared_texts += 1;
        if ta == tb {
            shared_texts += 1;
            continue;
        }
        let (from, to) = (ta.unwrap_or(""), tb.unwrap_or(""));
        match axes.iter_mut().find(|x| x.0 == from && x.1 == to) {
            Some(x) => x.2 += 1,
            None => axes.push((from, to, 1)),
        }
    }
    // Most frequent first, then by `from`'s UTF-16 code units, JavaScript's `<` (finding 6096):
    // stock 8595143 breaks the tie with `x.from.localeCompare(y.from)` (`smells/variation.ts`), the
    // order of the machine's default locale and its ICU build (finding 3601).
    axes.sort_by(|x, y| y.2.cmp(&x.2).then_with(|| js_cmp(x.0, y.0)));
    Variation {
        axes,
        shared_texts,
        compared_texts,
        skipped: false,
    }
}

/// `varianceSummary`'s text for a variation.
pub fn render_variation(variation: &Variation) -> Result<String, String> {
    if variation.skipped {
        return Ok(" — too large to diff".to_string());
    }
    let axes = &variation.axes;
    if axes.is_empty() {
        return Ok(" — identical text: a literal copy".to_string());
    }
    let shown = axes
        .iter()
        .take(3)
        .map(|x| Ok(format!("{} -> {}", one_line(x.0)?, one_line(x.1)?)))
        .collect::<Result<Vec<_>, String>>()?
        .join(", ");
    let rest = axes.len() - axes.len().min(3);
    let noun = if axes.len() == 1 { "axis" } else { "axes" };
    let more = if rest > 0 {
        format!(", +{rest} more")
    } else {
        String::new()
    };
    Ok(format!(" — {} varying {noun}: {shown}{more}", axes.len()))
}

/// `oneLine(text)`: whitespace collapsed, then cut at 32 UTF-16 units.
fn one_line(text: &str) -> Result<String, String> {
    const MAX: usize = 32;
    let mut flat = String::new();
    let mut space = false;
    for c in text.chars() {
        if crate::ts_kinds::is_js_whitespace(c) {
            space = true;
        } else {
            if space && !flat.is_empty() {
                flat.push(' ');
            }
            space = false;
            flat.push(c);
        }
    }
    let units: Vec<u16> = flat.encode_utf16().collect();
    if units.len() <= MAX {
        return Ok(flat);
    }
    String::from_utf16(&units[..MAX - 1])
        .map(|cut| format!("{cut}…"))
        .map_err(|_| "an axis text cut inside a surrogate pair".to_string())
}

/// `path.dirname` of a POSIX path.
fn dirname(path: &str) -> &str {
    match path.rfind('/') {
        Some(0) => "/",
        Some(i) => &path[..i],
        None => ".",
    }
}

/// The pairs body `a` makes with the bodies after it, in order: `findSimilarPairs`' inner loop.
fn similar_to(a: usize, bodies: &[Body], prints: &[Fingerprint], d: &Duplicates) -> Vec<Pair> {
    let mut pairs = Vec::new();
    for b in a + 1..bodies.len() {
        let (fa, fb) = (&prints[a], &prints[b]);
        let (na, nb) = (fa.kinds.len(), fb.kinds.len());
        let (max, min) = (na.max(nb), na.min(nb));
        if max > 0 && (min as f64) / (max as f64) < d.min_similarity {
            continue;
        }
        let min_distinct = fa.vocabulary.len().min(fb.vocabulary.len());
        if (min_distinct as f64) < d.min_distinct {
            continue;
        }
        let (ba, bb) = (&bodies[a], &bodies[b]);
        if std::ptr::eq(ba.file, bb.file)
            && ((ba.span.0 <= bb.span.0 && ba.span.1 >= bb.span.1)
                || (bb.span.0 <= ba.span.0 && bb.span.1 >= ba.span.1))
        {
            continue;
        }
        if min_distinct > 0 && !share_vocabulary(&fa.vocabulary, &fb.vocabulary) {
            continue;
        }
        // Two call sites of one function that share only what its interface fixes are no copies
        // (finding 6096, eess bug 0229).
        if let (Some((ca, xa)), Some((cb, xb))) = (&fa.call_site, &fb.call_site)
            && ca == cb
        {
            let beyond = |v: &[u32]| -> Vec<u32> {
                v.iter()
                    .filter(|w| xa.binary_search(w).is_err() && xb.binary_search(w).is_err())
                    .copied()
                    .collect()
            };
            if !share_vocabulary(&beyond(&fa.vocabulary), &beyond(&fb.vocabulary)) {
                continue;
            }
        }
        let score = similarity(fa, fb);
        if score >= d.min_similarity {
            pairs.push(Pair {
                a,
                b,
                similarity: score,
            });
        }
    }
    pairs
}

/// The detector's findings and how many function bodies it examined; `Err` where this engine
/// cannot give eess-ts's answer.
pub(crate) fn detect_duplicates(
    context: &Context,
    rule: &Rule,
    d: &Duplicates,
) -> Result<(Vec<Finding>, Units), String> {
    let files = &context.project.files;
    let globs = |list: &[String]| {
        list.iter()
            .map(|g| crate::eval::path_glob(g))
            .collect::<Result<Vec<_>, _>>()
    };
    let (folders, ignored) = (globs(&d.folders)?, globs(&d.ignore_paths)?);
    let tests = if d.ignore_tests {
        globs(&TESTS.map(str::to_string))?
    } else {
        Vec::new()
    };
    let any = |list: &[crate::eval::PathGlob], file: &File| {
        list.iter()
            .any(|g| context.matches_path(g, &file.path, &file.path))
    };
    if !folders.is_empty() && !files.is_empty() && !files.iter().any(|f| any(&folders, f)) {
        return Ok((vec![dead_folders(context, rule, d)?], Units::default()));
    }
    // `collectFilteredFunctions()`: every function, object-literal ones included, whose body
    // has at least `minLines` lines.
    let mut bodies: Vec<Body> = Vec::new();
    for file in files {
        if (!folders.is_empty() && !any(&folders, file)) || any(&ignored, file) || any(&tests, file)
        {
            continue;
        }
        for function in file.functions() {
            let Some(span) = function.body else {
                continue;
            };
            let text = file
                .facts
                .source
                .get(span.0 as usize..span.1 as usize)
                .unwrap_or_default();
            let lines = (text.matches('\n').count() + 1) as f64;
            if lines >= d.min_lines {
                bodies.push(Body {
                    file,
                    function,
                    span,
                });
            }
        }
    }
    let examined = Units::of(bodies.len(), bodies.iter().map(|b| b.file));
    let prints = fingerprints(&bodies)?;
    // `findSimilarPairs`: each body against the ones after it, the rows in parallel and then
    // joined in order, so the pairs come in eess-ts's order.
    let at: Vec<usize> = (0..bodies.len()).collect();
    let rows: Vec<Vec<Pair>> = crate::pool::map(&at, |&a| similar_to(a, &bodies, &prints, d));
    let pairs: Vec<Pair> = rows.into_iter().flatten().collect();
    let clusters = clusters_of(&pairs, bodies.len());
    let reported = Reported {
        bodies: &bodies,
        pairs: &pairs,
        prints: &prints,
        rule,
    };
    Ok((reported.findings(&clusters, d.group_by_folder)?, examined))
}

/// The finding of each `inFolder()` glob that misreads the name of a folder of the project, whatever
/// the others match: the detector left that folder's files out, and beside a live glob nothing said
/// so (eess bug 1131). And of each glob that its braces make and that can match no path (eess bug 1225).
pub(crate) fn misread_folders(context: &Context, rule: &Rule, folders: &[String]) -> Vec<Finding> {
    let ground = context.world.ground();
    let kind = crate::vacuity::Kind::FilePath;
    let told = folders.iter().flat_map(|glob| {
        let misread = ground.misread_in_project(glob, kind);
        let misread = misread
            .map(|misread| misread.finding("A glob of inFolder()", crate::misread::ONE_GLOB_EACH));
        let halves = crate::vacuity::halves_at_fault(glob, kind).into_iter();
        let halves = halves.map(move |(half, advice)| {
            let of_what = format!("discovery glob inFolder(\"{glob}\")");
            let message = crate::vacuity::half_at_fault(&of_what, &half, advice);
            (message.clone(), message)
        });
        misread
            .into_iter()
            .chain(halves)
            .map(move |said| (glob, said))
    });
    let told = told.map(|(glob, (message, remedy))| {
        Finding::about_rule(
            rule,
            named(rule),
            glob.clone(),
            message,
            remedy,
            crate::shapes::VACUITY,
        )
    });
    told.collect()
}

/// `describeRule()`: the rule's id where it has one.
fn named(rule: &Rule) -> String {
    if rule.id == crate::eval::NO_ID {
        rule.sentence.clone()
    } else {
        rule.id.clone()
    }
}

/// The discovery-glob finding of an `inFolder()` glob that matches no file, where its cause is one
/// this engine words as eess-ts does.
fn dead_folders(context: &Context, rule: &Rule, d: &Duplicates) -> Result<Finding, String> {
    let cause = match d.folders.as_slice() {
        [glob] => crate::vacuity::absent_discovery(glob, context.world.ground()),
        _ => None,
    };
    let Some(cause) = cause else {
        return Err(
            "an inFolder() glob that matches no file (the discovery diagnosis is not ported for this cause)"
                .to_string(),
        );
    };
    let message = format!(
        "This rule's discovery glob inFolder(\"{}\") can never match anything in this project, so it discovers nothing to check and cannot fail — {cause}. Correct the glob, or remove the rule. {}",
        d.folders.join(", "),
        eess_kernel::violation::UNSUPPRESSABLE
    );
    Ok(Finding::about_rule(
        rule,
        named(rule),
        d.folders.join(", "),
        message.clone(),
        message,
        crate::shapes::VACUITY,
    ))
}

/// `fingerprintAll`: one reading of each file for the kinds of all its bodies (the bodies of one
/// file are consecutive).
fn fingerprints<'p>(bodies: &[Body<'p>]) -> Result<Vec<Fingerprint<'p>>, String> {
    let mut ids: std::collections::HashMap<&'static str, u16> = std::collections::HashMap::new();
    let mut words: std::collections::HashMap<&str, u32> = std::collections::HashMap::new();
    let mut prints: Vec<Fingerprint> = Vec::with_capacity(bodies.len());
    for of_file in bodies.chunk_by(|a, b| std::ptr::eq(a.file, b.file)) {
        let file = of_file[0].file;
        let spans: Vec<(u32, u32)> = of_file.iter().map(|b| b.span).collect();
        let source = &file.facts.source;
        let rebuilt = crate::ts_kinds::file_bodies(&file.path, source, Some(&spans));
        for body in of_file {
            let Some((_, items)) = rebuilt.iter().find(|(s, _)| *s == body.span) else {
                return Err(format!(
                    "a body in {} the syntax kinds were not rebuilt for",
                    file.path
                ));
            };
            let items = items.as_ref().map_err(|reason| {
                // A remedy of its own, as a file whose view is not built has (bugs 1133 and 1134).
                let fix = crate::host_view::remedy(reason, crate::host_view::LEAVE_OUT);
                let line = body.function.line;
                format!("{reason} ({}:{line})\nFix: {fix}", file.path)
            })?;
            let mut kinds = Vec::with_capacity(items.len());
            let mut texts = Vec::with_capacity(items.len());
            let mut vocabulary = Vec::new();
            for &(kind, start, end) in items {
                let next = ids.len() as u16;
                kinds.push(*ids.entry(kind).or_insert(next));
                if TEXT_KINDS.contains(&kind) {
                    let text = source.get(start as usize..end as usize).unwrap_or_default();
                    texts.push(Some(text));
                    let next = words.len() as u32;
                    vocabulary.push(*words.entry(text).or_insert(next));
                } else {
                    texts.push(None);
                }
            }
            vocabulary.sort_unstable();
            vocabulary.dedup();
            let call_site = call_site(items, source).map(|(callee, fixed)| {
                let own = body.function.params.iter().map(|p| p.name.as_str());
                let mut fixed: Vec<u32> = fixed
                    .into_iter()
                    .chain(own)
                    .chain(GLOBALS)
                    .filter_map(|text| words.get(text).copied())
                    .collect();
                fixed.sort_unstable();
                fixed.dedup();
                (callee, fixed)
            });
            prints.push(Fingerprint {
                kinds,
                texts,
                vocabulary,
                call_site,
            });
        }
    }
    Ok(prints)
}

/// A connected set of similar bodies.
struct Cluster {
    root: usize,
    /// The bodies, in first-seen order.
    members: Vec<usize>,
    /// The pairs that joined them, by number, in order.
    pairs: Vec<usize>,
}

/// `clusterPairs`: the connected components of `count` bodies under `pairs`, members and pairs in
/// first-seen order.
fn clusters_of(pairs: &[Pair], count: usize) -> Vec<Cluster> {
    let mut parent: Vec<usize> = (0..count).collect();
    fn find(parent: &mut [usize], x: usize) -> usize {
        let mut root = x;
        while parent[root] != root {
            root = parent[root];
        }
        let mut at = x;
        while parent[at] != root {
            let next = parent[at];
            parent[at] = root;
            at = next;
        }
        root
    }
    for p in pairs {
        let (ra, rb) = (find(&mut parent, p.a), find(&mut parent, p.b));
        if ra != rb {
            parent[ra] = rb;
        }
    }
    let mut clusters: Vec<Cluster> = Vec::new();
    let mut seen = vec![false; count];
    for (index, p) in pairs.iter().enumerate() {
        let root = find(&mut parent, p.a);
        let at = match clusters.iter().position(|c| c.root == root) {
            Some(at) => at,
            None => {
                clusters.push(Cluster {
                    root,
                    members: Vec::new(),
                    pairs: Vec::new(),
                });
                clusters.len() - 1
            }
        };
        let cluster = &mut clusters[at];
        cluster.pairs.push(index);
        for f in [p.a, p.b] {
            if !seen[f] {
                seen[f] = true;
                cluster.members.push(f);
            }
        }
    }
    clusters
}

/// What the duplicate findings are written from: the bodies, their fingerprints and the pairs.
struct Reported<'r, 'p> {
    bodies: &'r [Body<'p>],
    pairs: &'r [Pair],
    prints: &'r [Fingerprint<'p>],
    rule: &'r Rule,
}

impl Reported<'_, '_> {
    /// The total order of positions: path, line, then (`with_name`) name.
    fn compare(&self, x: usize, y: usize, with_name: bool) -> Ordering {
        let position = |i: usize| {
            let body = &self.bodies[i];
            (&body.file.path, body.function.line, body.name())
        };
        let (a, b) = (position(x), position(y));
        js_cmp(a.0, b.0).then(a.1.cmp(&b.1)).then_with(|| {
            if with_name {
                js_cmp(a.2, b.2)
            } else {
                Ordering::Equal
            }
        })
    }

    /// The member that comes first by path and line: a cluster's anchor, by its place in `members`.
    fn anchor_of(&self, members: &[usize]) -> usize {
        let mut best = 0;
        for k in 1..members.len() {
            if self.compare(members[k], members[best], false) == Ordering::Less {
                best = k;
            }
        }
        best
    }

    /// A cluster's rank: a pair of one name in two files above a pair in one file above any other.
    fn rank(&self, cluster: &Cluster) -> i32 {
        let bare = |i: usize| self.bodies[i].name().rsplit('.').next().unwrap_or_default();
        cluster
            .pairs
            .iter()
            .map(|&p| {
                let (a, b) = (self.pairs[p].a, self.pairs[p].b);
                let same_file = self.bodies[a].file.path == self.bodies[b].file.path;
                if !same_file && bare(a) == bare(b) {
                    3
                } else if same_file {
                    2
                } else {
                    1
                }
            })
            .max()
            .unwrap_or(0)
    }

    /// A pair's ends, the first by the total order first.
    fn oriented(&self, p: &Pair) -> (usize, usize) {
        if self.compare(p.a, p.b, true) != Ordering::Greater {
            (p.a, p.b)
        } else {
            (p.b, p.a)
        }
    }

    /// `name (path:line)`.
    fn locate(&self, i: usize) -> String {
        let body = &self.bodies[i];
        format!(
            "{} ({}:{})",
            body.name(),
            body.file.path,
            body.function.line
        )
    }

    /// `varianceSummary` of two bodies.
    fn variance(&self, a: usize, b: usize) -> Result<String, String> {
        variance_summary(&self.prints[a], &self.prints[b])
    }

    /// The finding about body `at`.
    fn finding(
        &self,
        at: usize,
        message: String,
        related: Option<Vec<String>>,
        identity: String,
    ) -> Finding {
        let body = &self.bodies[at];
        Finding {
            rule: self.rule.sentence.clone(),
            rule_id: self.rule.id.clone(),
            severity: "error",
            element: body.name().to_string(),
            file: body.file.path.clone(),
            line: body.function.line,
            kind: "violation",
            message,
            because: self.rule.because.clone(),
            suggestion: None,
            docs: None,
            code_frame: None,
            measured: None,
            related_files: related,
            identity: Some(identity),
            framed: false,
            keys: Some(crate::shapes::DUPLICATE),
        }
    }

    /// `orderedClusters`, then a finding for each pair of a cluster of two, and one for a larger
    /// cluster.
    fn findings(
        &self,
        clusters: &[Cluster],
        group_by_folder: bool,
    ) -> Result<Vec<Finding>, String> {
        let mut keyed: Vec<(&Cluster, &str, &str, i32)> = clusters
            .iter()
            .map(|c| {
                let anchor = &self.bodies[c.members[self.anchor_of(&c.members)]].file.path;
                (c, anchor.as_str(), dirname(anchor), self.rank(c))
            })
            .collect();
        keyed.sort_by(|x, y| {
            let primary = if group_by_folder {
                js_cmp(x.2, y.2)
            } else {
                y.3.cmp(&x.3)
            };
            primary.then_with(|| js_cmp(x.1, y.1))
        });
        let mut found = Vec::new();
        for (cluster, _, _, _) in keyed {
            if cluster.members.len() <= 2 {
                for &p in &cluster.pairs {
                    found.push(self.pair_finding(&self.pairs[p])?);
                }
            } else {
                found.push(self.cluster_finding(cluster)?);
            }
        }
        Ok(found)
    }

    /// Two similar bodies.
    fn pair_finding(&self, pair: &Pair) -> Result<Finding, String> {
        let (a, b) = self.oriented(pair);
        let (first, second) = (&self.bodies[a], &self.bodies[b]);
        let variance = self.variance(a, b)?;
        let message = format!(
            "{} ({}:{}) is {}% similar to {} ({}:{}){variance}",
            first.name(),
            first.file.path,
            first.function.line,
            pct(pair.similarity),
            second.name(),
            second.file.path,
            second.function.line
        );
        let mut keys = [
            format!("{}#{}", first.file.path, first.name()),
            format!("{}#{}", second.file.path, second.name()),
        ];
        keys.sort_by(|x, y| js_cmp(x, y));
        Ok(self.finding(
            a,
            message,
            other_files(&first.file.path, vec![&first.file.path, &second.file.path]),
            format!("duplicate-pair::{}", keys.join("::")),
        ))
    }

    /// Three or more similar bodies, said once at the first of them.
    fn cluster_finding(&self, cluster: &Cluster) -> Result<Finding, String> {
        let at = self.anchor_of(&cluster.members);
        let anchor = cluster.members[at];
        let mut others: Vec<usize> = cluster
            .members
            .iter()
            .enumerate()
            .filter(|(k, _)| *k != at)
            .map(|(_, m)| *m)
            .collect();
        others.sort_by(|x, y| self.compare(*x, *y, true));
        let shown = others
            .iter()
            .take(3)
            .map(|&m| self.locate(m))
            .collect::<Vec<_>>()
            .join(", ");
        let rest = others.len() - others.len().min(3);
        let peak = cluster
            .pairs
            .iter()
            .map(|&p| self.pairs[p].similarity)
            .fold(0.0, f64::max);
        let mut keys: Vec<String> = cluster
            .members
            .iter()
            .map(|&m| format!("{}#{}", self.bodies[m].file.path, self.bodies[m].name()))
            .collect();
        keys.sort_by(|x, y| js_cmp(x, y));
        // `representativePair`: the least pair by the same order, its ends oriented.
        let mut best: Option<(usize, usize)> = None;
        for &p in &cluster.pairs {
            let o = self.oriented(&self.pairs[p]);
            let less = match best {
                None => true,
                Some(b) => {
                    self.compare(o.0, b.0, true)
                        .then_with(|| self.compare(o.1, b.1, true))
                        == Ordering::Less
                }
            };
            if less {
                best = Some(o);
            }
        }
        let variance = match best {
            Some((a, b)) => self.variance(a, b)?,
            None => String::new(),
        };
        let more = if rest > 0 {
            format!(", +{rest} more")
        } else {
            String::new()
        };
        let message = format!(
            "{} is up to {}% similar to {} other bodies: {shown}{more}{variance}",
            self.locate(anchor),
            pct(peak),
            others.len()
        );
        let path = &self.bodies[anchor].file.path;
        Ok(self.finding(
            anchor,
            message,
            other_files(
                path,
                cluster
                    .members
                    .iter()
                    .map(|&m| self.bodies[m].file.path.as_str())
                    .collect(),
            ),
            format!("duplicate-cluster::{}", keys.join("::")),
        ))
    }
}

/// The files other than `own`, each once, by UTF-16 code unit; `None` where there are none.
fn other_files(own: &str, all: Vec<&str>) -> Option<Vec<String>> {
    let mut rest: Vec<&str> = Vec::new();
    for f in all {
        if f != own && !rest.contains(&f) {
            rest.push(f);
        }
    }
    rest.sort_by(|a, b| js_cmp(a, b));
    (!rest.is_empty()).then(|| rest.into_iter().map(str::to_string).collect::<Vec<_>>())
}

/// A similarity as a whole percentage, half rounded up (`Math.round`).
fn pct(s: f64) -> i64 {
    let v = s * 100.0;
    let floor = v.floor();
    (if v - floor >= 0.5 { floor + 1.0 } else { floor }) as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_as_javascript_writes_them() {
        assert_eq!(js_number(0.85).as_deref(), Some("0.85"));
        assert_eq!(js_number(5.0).as_deref(), Some("5"));
        assert_eq!(js_number(0.1 + 0.2).as_deref(), Some("0.30000000000000004"));
        assert_eq!(js_number(1e21), None);
    }

    /// Axes as often varied are ordered by their `from` text's UTF-16 code units, JavaScript's `<`,
    /// whatever the machine's locale (finding 6096): `B` before `a`, and `ä` after both, where stock
    /// 8595143's `localeCompare` puts `a` first under any locale, and `ä` by the locale's tailoring
    /// (finding 3601).
    #[test]
    fn axes_as_often_varied_are_in_code_unit_order() {
        let kinds = [1u16, 1, 1];
        let a = [Some("a"), Some("B"), Some("ä")];
        let b = [Some("x"), Some("y"), Some("z")];
        let variation = super::variation_between((&kinds, &a), (&kinds, &b));
        let from: Vec<&str> = variation.axes.iter().map(|x| x.0).collect();
        assert_eq!(from, ["B", "a", "ä"]);
    }

    /// The messages of the duplicate findings `duplicateBodies().minLines(2)` makes over one file,
    /// with `minDistinctVocabulary(floor)` where there is one (else its default, 8).
    fn duplicates_in(text: &str, floor: Option<u32>) -> Vec<String> {
        let held = serde_json::json!({ "held": {
            "tsConfigPath": "/tsconfig.json",
            "options": {},
            "files": [{ "path": "/src/calls.ts", "text": text }],
        } });
        let mut chain = vec![
            serde_json::json!({ "name": "smells", "from": "@nielspeter/eess-ts" }),
            serde_json::json!({ "name": "duplicateBodies", "args": [held] }),
            serde_json::json!({ "name": "minLines", "args": [2] }),
        ];
        if let Some(floor) = floor {
            chain.push(serde_json::json!({ "name": "minDistinctVocabulary", "args": [floor] }));
        }
        let plan = serde_json::json!({ "chain": chain });
        let mut registry = crate::eval::Registry::new(0);
        let rule = crate::eval::rule_of(
            "t/dup",
            &plan,
            &std::collections::HashMap::new(),
            &mut registry,
        )
        .unwrap();
        let project = crate::loading::load(&held, &crate::reader::Matchers::none(), "/").unwrap();
        let world = crate::rest::World::new(&project);
        let mut session = eess_kernel::session::Session::new("/");
        crate::eval::evaluate(
            &rule,
            &project,
            &world,
            &std::collections::HashMap::new(),
            &mut session,
        )
        .receipt
        .violations
        .into_iter()
        .map(|v| v.message)
        .collect()
    }

    /// Call sites of one helper that share nothing but its interface (its name, the property names
    /// of the object passed to it, the parameter names of the functions passed to it) are not
    /// copies (finding 6096, eess bug 0229: stock 8595143 reports them, their shared vocabulary
    /// being the helper's interface).
    #[test]
    fn call_sites_of_one_helper_sharing_only_its_interface_are_not_copies() {
        // `rules/metrics-function.ts` of eess 8595143, the bug's own case: the callers pass their
        // `threshold` on and convert with `String(…)`.
        let site = |name: &str, what: &str, measure: &str, part: &str| {
            format!(
                "export function {name}(threshold: number) {{\n  return functionCeiling(threshold, {{\n    description: `have {what} <= ${{String(threshold)}}`,\n    metric: '{what}',\n    measure: (fn) => {measure}(fn.{part}()),\n    message: (name, value) => `${{name}} has {what} ${{String(value)}} (max: ${{String(threshold)}})`,\n  }})\n}}\n"
            )
        };
        let text = [
            "type F = { getBody(): unknown; getNode(): unknown; getParameters(): unknown }\ndeclare function functionCeiling(t: number, s: object): unknown\ndeclare function cyclomaticComplexity(b: unknown): number\ndeclare function linesOfCode(b: unknown): number\ndeclare function parameterCount(b: unknown): number\n".to_string(),
            site("maxComplexity", "complexity", "cyclomaticComplexity", "getBody"),
            site("maxLines", "lines", "linesOfCode", "getNode"),
            site("maxParameters", "parameters", "parameterCount", "getParameters"),
        ]
        .concat();
        assert_eq!(duplicates_in(&text, None), Vec::<String>::new());
    }

    /// Call sites of one helper whose arguments repeat the same logic, a guard restating the kind
    /// the call already names, are still copies (eess bug 0229's second half).
    #[test]
    fn call_sites_of_one_helper_that_repeat_logic_in_their_arguments_are_copies() {
        let site = |name: &str, kind: &str| {
            format!(
                "export function {name}() {{\n  return matcherOf({{\n    kind: '{name}',\n    textOf: (node: N) => (Node.is{kind}(node) && !node.wasForgotten() ? normalizeText(node.getExpression().getText()).trim() : undefined),\n  }})\n}}\n"
            )
        };
        let text = [
            "type N = { wasForgotten(): boolean; getExpression(): { getText(): string } }\ndeclare const Node: { isCallExpression(n: N): boolean; isNewExpression(n: N): boolean }\ndeclare function matcherOf(s: object): unknown\ndeclare function normalizeText(t: string): string\n".to_string(),
            site("call", "CallExpression"),
            site("newExpr", "NewExpression"),
        ]
        .concat();
        assert_eq!(duplicates_in(&text, None).len(), 1);
    }

    /// `fast rejection actually rejects computeSimilarity — verified, not assumed` (plan 0103):
    /// a pair below `minDistinctVocabulary()` is rejected before its similarity is computed, and
    /// one at the floor is scored and pairs. Run on a pool of one thread, which this thread's
    /// count then sees whole.
    #[test]
    fn a_pair_below_the_vocabulary_floor_is_never_scored() {
        let body =
            "  const alpha = 1\n  const beta = 2\n  const gamma = alpha + beta\n  return gamma";
        let text =
            format!("export function f1() {{\n{body}\n}}\nexport function f2() {{\n{body}\n}}\n");
        let run = |floor: u32| {
            SCORED.with(|n| n.set(0));
            let found = duplicates_in(&text, Some(floor)).len();
            (found, SCORED.with(std::cell::Cell::get))
        };
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .build()
            .unwrap();
        let (below, scored_below) = pool.install(|| run(6));
        let (at, scored_at) = pool.install(|| run(5));
        assert_eq!((below, scored_below), (0, 0));
        assert!(at > 0);
        assert!(scored_at > 0);
    }
}
