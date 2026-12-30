//! A condition or a predicate judged on exactly the elements given, as eess-ts's tests call them:
//! `condition.evaluate(elements, context)` and `predicate.test(element)`.
//!
//! The condition or predicate arrives as the recipe that made it (a step a builder also takes:
//! `onlyImportFrom('**/domain/**')`), each element as data (its file, kind, name, line and where it
//! starts), and the project it lives in. The recipe is read as a rule over the elements' kind
//! (`modules`, `classes`, `functions`, `calls`, `types`, `jsxElements`); the rule is then judged on
//! the given elements alone, with none of the gates a rule has about its selection. What this
//! engine cannot identify or read is declined by a named reason. See `native/conformance/SCHEMA.md`,
//! schema `eess-elements/1`.
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use serde_json::{Value, json};

use crate::eval::{self, NO_ID, Registry};
use crate::eval_rest::El;
use crate::project::{File, Project};

/// The subjects a rule is restricted to: `(file path, index of the subject among its kind in the file)`.
pub(crate) struct Only {
    /// Each file that holds a subject given, and the indexes of those subjects.
    picks: HashMap<String, HashSet<usize>>,
}

impl Only {
    /// The file holds a subject given (for `calls()`, whose subjects the file's calls are).
    pub(crate) fn file(&self, path: &str) -> bool {
        self.picks.contains_key(path)
    }
    pub(crate) fn pick(&self, path: &str, index: usize) -> bool {
        self.picks.get(path).is_some_and(|at| at.contains(&index))
    }
}

/// One subject a predicate is asked about.
pub(crate) enum Tested {
    El(El),
    /// The index in the file's `functions`.
    Function(usize),
    /// The index in the file's `call_list`.
    Call(usize),
}

/// What eess-ts answered, said by this engine.
#[derive(Debug, PartialEq)]
pub enum Answer {
    /// `evaluate`: the violations, each with the fields of `eess-ts check --format json` but
    /// `severity` (a condition's violation has none before a rule stamps it).
    Violations(Vec<Value>),
    /// `test`: whether the predicate holds.
    Value(bool),
    /// A comment matcher's `matchedTriviaPositions(node)`: where each comment that holds starts.
    Positions(Vec<u64>),
}

/// One recorded call, its paths already where the project is.
pub struct Call<'a> {
    /// `evaluate` or `test`.
    pub method: &'a str,
    /// The condition's or the predicate's recipe: `{ "chain": [Step] }`.
    pub plan: &'a Value,
    pub elements: &'a [Value],
    /// `evaluate`'s context: `{ rule, ruleId?, because?, suggestion?, docs?, identifyByArgument? }`.
    pub context: &'a Value,
    /// The tsconfig(s) of the elements' project, and whether it is a workspace.
    pub tsconfig: &'a [String],
    pub workspace: bool,
    /// A project the caller built by hand (in memory), as the host sends its texts
    /// (`held::load_with`'s value, finding 5204): read from them, never from the disk. Or one a
    /// rule named, by its number and version (`{"id", "version"}`), whose texts the host sent the
    /// handle once (`ViewedRead::receive`, finding 5616).
    pub held: Option<&'a Value>,
    /// The elements are views a rule's call back handed the caller (`"viewed": true`): of the
    /// project the engine read for that rule, which it judges them on while some link holds it
    /// (finding 5531).
    pub viewed: bool,
}

/// The elements' project: from the texts the host sent, else from the tsconfig(s) on the disk. A
/// recipe that reads with no matcher is judged on the project as the process shares it
/// (`loading::shared_of`): the read a rule judging now holds, when the caller asks from inside that
/// rule's call back, rather than a read of its own per call (finding 5531). Elements of a project
/// built by hand that a rule named are named by its version, read once per handle from the texts
/// the host sent it (finding 5616); views asked of a recipe that reads with matchers are read once
/// for those matchers and kept on the handle while the rule's shared read is the same (finding
/// 5617).
fn project_of(
    call: &Call,
    matchers: &crate::reader::Matchers,
    mut kept: Option<&mut ViewedRead>,
) -> Result<Arc<Project>, String> {
    // What a read made for a recipe is kept by: its matchers, which its recipe's plan makes.
    let read_for = if matchers.reads_nothing() {
        String::new()
    } else {
        call.plan.to_string()
    };
    if let Some(held) = call.held {
        let Some(name) = crate::held::reference(held) else {
            return crate::held::load_with(held, matchers).map(Arc::new);
        };
        let kept = kept
            .ok_or("a project built by hand named by its version, where no read of it is kept")?;
        let key = format!("held\u{0}{name}\u{0}{read_for}");
        if let Some(read) = kept.hit(&key, None) {
            return Ok(read);
        }
        // The version as this handle was sent it, else as a link of the process keeps it (finding
        // 5692): its read where the recipe reads with no matcher, else what was sent, read for them.
        let read = if let Some(sent) = kept.sent_of(&name) {
            Arc::new(crate::held::load_with(sent, matchers)?)
        } else {
            let (sent, read) = crate::held::shared(held)
                .ok_or("a project built by hand named by a version the handle was not sent")?;
            if read_for.is_empty() {
                read
            } else {
                Arc::new(crate::held::load_with(&sent, matchers)?)
            }
        };
        kept.keep(key, None, Arc::clone(&read), None);
        return Ok(read);
    }
    let mut paths = call.tsconfig.to_vec();
    if call.workspace {
        paths.sort();
    }
    // A handle checks the reads it hands its views once for each rule begun since it last did
    // (finding 5646): a file changed on the disk between two rules is read again for the later
    // rule's views, as the later rule reads it again; within one rule, its views' read is kept.
    let begun = kept.as_deref().map_or(0, ViewedRead::rules_begun);
    let check = kept.as_deref().is_some_and(|k| k.checked != begun);
    if call.viewed
        && matchers.reads_nothing()
        && let Some(read) = crate::loading::held_read(&paths, call.workspace, check)
    {
        if let Some(k) = kept.as_deref_mut() {
            k.checked = begun;
        }
        return Ok(ViewedRead::sharing(kept, read));
    }
    // Views asked of a recipe with matchers: the read made for them, while the rule's is the same.
    let keeping = kept
        .as_deref_mut()
        .filter(|_| call.viewed && !matchers.reads_nothing());
    let base = keeping
        .is_some()
        .then(|| crate::loading::held_read(&paths, call.workspace, false))
        .flatten();
    let key = format!(
        "disk\u{0}{}\u{0}{}\u{0}{read_for}",
        call.workspace,
        paths.join("\u{0}")
    );
    if let Some(read) = keeping.and_then(|k| k.hit(&key, base.as_ref())) {
        return Ok(read);
    }
    if paths.is_empty() {
        return Err("the elements name no project".to_string());
    }
    if matchers.reads_nothing() {
        let read = crate::loading::shared_of(paths, call.workspace)?;
        return Ok(match kept.filter(|_| call.viewed) {
            Some(kept) => {
                kept.checked = begun;
                ViewedRead::sharing(Some(kept), read)
            }
            None => read,
        });
    }
    let (read, fingerprint) = crate::loading::read(&paths, call.workspace, matchers)?;
    let read = Arc::new(read);
    if let Some(kept) = kept.filter(|_| call.viewed) {
        kept.keep(key, base.as_ref(), Arc::clone(&read), Some(fingerprint));
    }
    Ok(read)
}

/// The kind of rule an element is a subject of.
fn head_of(element: &Value) -> Result<&'static str, String> {
    if let Some(what) = element.get("opaque").and_then(Value::as_str) {
        return Err(format!(
            "an element that is not a node of a project ({what})"
        ));
    }
    match element.get("wrapper").and_then(Value::as_str) {
        Some("function") => return Ok("functions"),
        Some("call") => return Ok("calls"),
        Some("jsx") => return Ok("jsxElements"),
        Some(other) => return Err(format!("an element of eess-ts model `{other}`")),
        None => {}
    }
    match element["node"]["kind"].as_str().unwrap_or_default() {
        "SourceFile" => Ok("modules"),
        "ClassDeclaration" => Ok("classes"),
        "InterfaceDeclaration" | "TypeAliasDeclaration" => Ok("types"),
        // A function as ts-morph declares it (what an `ArchFunction` wraps): known by its name and line.
        "FunctionDeclaration" | "VariableDeclaration" => Ok("functions"),
        other => Err(format!("an element that is a bare `{other}` node")),
    }
}

/// UTF-16 offset (what ts-morph counts) to byte offset in `text`.
fn byte_offset(text: &str, utf16: u64) -> Option<usize> {
    let mut units = 0u64;
    for (at, ch) in text.char_indices() {
        if units == utf16 {
            return Some(at);
        }
        units += ch.len_utf16() as u64;
        if units > utf16 {
            return None;
        }
    }
    (units == utf16).then_some(text.len())
}

/// The file of the project a recorded node names.
fn file_of<'p>(project: &'p Project, node: &Value) -> Result<&'p File, String> {
    let path = node["file"].as_str().ok_or("an element names no file")?;
    project
        .files
        .iter()
        .find(|f| f.path == path)
        .ok_or_else(|| {
            format!("the element's file is not in the project as this engine loads it: {path}")
        })
}

/// The node a recorded element is; an element that is no node of a project (`opaque`) is refused.
fn node_of(element: &Value) -> Result<&Value, String> {
    if let Some(what) = element.get("opaque").and_then(Value::as_str) {
        return Err(format!(
            "an element that is not a node of a project ({what})"
        ));
    }
    Ok(&element["node"])
}

/// The one step a matcher's recipe is, made by one of eess-ts's functions.
fn matcher_step<'a>(call: &Call<'a>) -> Result<&'a Value, String> {
    call.plan
        .get("chain")
        .and_then(Value::as_array)
        .filter(|c| c.len() == 1)
        .and_then(|c| c.first())
        .ok_or_else(|| "a matcher not made by one eess-ts function".to_string())
}

/// The one subject of `head` in the project that the recorded element is: its file and index.
fn locate<'p>(
    project: &'p Project,
    head: &str,
    element: &Value,
) -> Result<(&'p File, usize), String> {
    let node = &element["node"];
    let file = file_of(project, node)?;
    let line = |v: &Value| v.as_u64().map(|n| n as u32);
    let only_one = |found: Vec<usize>, what: &str| match found.as_slice() {
        [one] => Ok((file, *one)),
        [] => Err(format!(
            "no {what} of the element's name at its line in this engine's reading"
        )),
        _ => Err(format!(
            "more than one {what} of the element's name at its line"
        )),
    };
    match head {
        "modules" => Ok((file, 0)),
        "classes" => {
            let name = node["name"].as_str();
            let at = line(&node["line"]);
            let found = (0..file.facts.classes.len())
                .filter(|&i| {
                    let class = &file.facts.classes[i];
                    class.name.as_deref() == name && Some(class.line) == at
                })
                .collect();
            only_one(found, "class")
        }
        "types" => {
            let name = node["name"].as_str();
            let at = line(&node["line"]);
            let found = (0..file.facts.rest.types.len())
                .filter(|&i| {
                    let t = &file.facts.rest.types[i];
                    Some(t.name.as_str()) == name && Some(t.line) == at
                })
                .collect();
            only_one(found, "type")
        }
        "functions" => {
            // An `ArchFunction` gives its own name and line; a bare declaration, the node's.
            let own = if element.get("wrapper").is_some() {
                element
            } else {
                node
            };
            let name = own["name"].as_str();
            let at = line(&own["line"]);
            let found = (0..file.functions().len())
                .filter(|&i| {
                    let f = &file.functions()[i];
                    f.name.as_deref() == name && Some(f.line) == at
                })
                .collect();
            only_one(found, "function")
        }
        "calls" => {
            let start = node["start"]
                .as_u64()
                .and_then(|s| byte_offset(&file.facts.source, s))
                .ok_or("the call's start is not a place in its file")?;
            let found = (0..file.facts.call_list.len())
                .filter(|&i| file.facts.call_list[i].start as usize == start)
                .collect();
            only_one(found, "call")
        }
        _ => {
            let name = element["name"].as_str();
            let at = line(&element["line"]);
            let found = (0..file.facts.rest.jsx.len())
                .filter(|&i| {
                    let j = &file.facts.rest.jsx[i];
                    Some(j.name.as_str()) == name && Some(j.line) == at
                })
                .collect();
            only_one(found, "JSX element")
        }
    }
}

/// The recipe as the steps of a rule over `head`.
fn rule_plan(head: &str, call: &Call) -> Result<Value, String> {
    let recipe = call
        .plan
        .get("chain")
        .and_then(Value::as_array)
        .ok_or("the condition or predicate was not recorded as data")?;
    let project = json!({ "chain": [{ "name": "project", "from": "@nielspeter/eess-ts", "args": [call.tsconfig.first()] }] });
    let mut chain = vec![json!({ "name": head, "args": [project] })];
    if call.method == "evaluate" {
        if head == "calls"
            && let Some(index) = call
                .context
                .get("identifyByArgument")
                .filter(|v| !v.is_null())
        {
            chain.push(json!({ "name": "identifiedByArg", "args": [index] }));
        }
        chain.push(json!({ "name": "should", "args": [] }));
    } else {
        chain.push(json!({ "name": "that", "args": [] }));
    }
    chain.extend(
        recipe
            .iter()
            .map(|step| expanded(step).unwrap_or_else(|| step.clone())),
    );
    Ok(json!({ "chain": chain }))
}

/// eess-ts's rule functions that return one condition of another, as their source writes them
/// (eess 8595143): `noTypeAssertions()` is `classNotContain(typeAssertion())` (`rules/typescript.ts`),
/// `noNonNullAssertions()` is `classNotContain(nonNullAssertion())` (same file), `noGenericErrors()`
/// and `noTypeErrors()` are `classNotContain(newExpr('Error'))` and `…('TypeError')`
/// (`rules/errors.ts`), `noJsonParse()` is `classNotContain(call('JSON.parse'))` (`rules/security.ts`).
pub(crate) fn expanded(step: &Value) -> Option<Value> {
    if !eval::args(step).is_empty() {
        return None;
    }
    let (matcher, text) = match eval::name(step) {
        "noTypeAssertions" => ("typeAssertion", None),
        "noNonNullAssertions" => ("nonNullAssertion", None),
        "noGenericErrors" => ("newExpr", Some("Error")),
        "noTypeErrors" => ("newExpr", Some("TypeError")),
        "noJsonParse" => ("call", Some("JSON.parse")),
        _ => return None,
    };
    let from = "@nielspeter/eess-ts";
    let made = json!({ "chain": [{ "name": matcher, "from": from, "args": text.into_iter().collect::<Vec<_>>() }] });
    Some(json!({ "name": "classNotContain", "from": from, "args": [made] }))
}

pub(crate) const HEADS: [&str; 6] = [
    "modules",
    "classes",
    "functions",
    "calls",
    "types",
    "jsxElements",
];

/// What a recipe says it is (finding 5204): a predicate's or a condition's `description` (the words
/// a rule reads off it, `call.method` being `test` or `evaluate`) or a matcher's (`matches`), with the
/// node kinds a matcher answers for (its `syntaxKinds`, by name; none for one that tests any node).
pub fn describe(call: &Call) -> Result<(String, Option<&'static [&'static str]>), String> {
    // A GraphQL schema token says its words without a rule (finding 5960).
    if let Some(step) = crate::graphql::asked::token(call.plan) {
        return Ok((crate::graphql::asked::words(step)?, None));
    }
    if call.method == "matches" {
        let step = matcher_step(call)?;
        let (_, description) = crate::eval_rest::builtin_of(step)?;
        return Ok((description, kinds_of(eval::name(step))));
    }
    // A slice condition is no element rule's: its words are the slice rule's (finding 5941).
    if call.method == "evaluate"
        && let Some(words) = one_step(call)
            .ok()
            .and_then(crate::eval_rest::slice_condition_words)
    {
        return Ok((words, None));
    }
    // Its words read no type: a recipe that reads one through the host's checker (`haveProperty`,
    // `haveReturnType`, `haveOnlyReadonlyProperties`, …) is read as a rule with a checker reads it,
    // and nothing is asked of one (finding 5501).
    let (_, rule, _) = rule_for(call, true)?;
    let (predicates, conditions) = rule.words();
    let words = if call.method == "test" {
        predicates
    } else {
        conditions
    };
    match words {
        [one] => Ok((one.clone(), None)),
        _ => Err(format!(
            "a recipe that reads as {} words, not one",
            words.len()
        )),
    }
}

/// The one step a token's recipe is: a predicate, a condition or a matcher made by one of eess-ts's
/// functions.
fn one_step<'a>(call: &Call<'a>) -> Result<&'a Value, String> {
    call.plan
        .get("chain")
        .and_then(Value::as_array)
        .filter(|c| c.len() == 1)
        .and_then(|c| c.first())
        .ok_or_else(|| "a token not made by one eess-ts function".to_string())
}

/// What a token declares of its globs (its `globs`, finding 5211): the tree eess-ts's function puts
/// on the predicate or condition it makes (`resideInFolder(glob)` a parent-dir site, …), the same
/// declaration `globs()` and `diagnose()` read off a rule's plan; `None` where it declares none.
pub fn declared_globs(call: &Call) -> Result<Option<Value>, String> {
    Ok(eval::queries::declared_globs(one_step(call)?))
}

/// What a matcher writes on stderr the first time its `matches` is called (finding 5211):
/// `expression()`'s broad-matcher warning, which eess-ts writes once per matcher.
pub fn warning(call: &Call) -> Option<String> {
    let step = one_step(call).ok()?;
    (call.method == "matches" && eval::name(step) == "expression")
        .then(|| eval::broad_warning(step))
        .flatten()
}

/// The comment ranges ts-morph gives a node (`getLeadingCommentRanges()` from its full start,
/// `getTrailingCommentRanges()` from its end), as `[pos, end)` in UTF-16 units: none for a source
/// file.
fn comment_ranges(text: &[u16], node: &Value) -> Result<Vec<(usize, usize)>, String> {
    let kind = node["kind"].as_str().unwrap_or_default();
    if kind == "SourceFile" {
        return Ok(Vec::new());
    }
    if kind == "SingleLineCommentTrivia" || kind == "MultiLineCommentTrivia" {
        return Err(format!("a comment node (`{kind}`) asked of its comments"));
    }
    let at = |key: &str| -> Result<usize, String> {
        node[key]
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .filter(|&n| n <= text.len())
            .ok_or_else(|| format!("the node's {key} is not a place in its file"))
    };
    let mut ranges = comments_at(text, at("pos")?, false);
    ranges.extend(comments_at(text, at("end")?, true));
    Ok(ranges)
}

/// TypeScript's `iterateCommentRanges` (`getLeadingCommentRanges` and `getTrailingCommentRanges`):
/// the comments from `pos`, over whitespace; trailing ones stop at the first line break, leading
/// ones are collected only after one (or from the file's start, past a shebang).
fn comments_at(text: &[u16], mut pos: usize, trailing: bool) -> Vec<(usize, usize)> {
    const LF: u16 = 0x0a;
    const CR: u16 = 0x0d;
    let line_break = |c: u16| matches!(c, LF | CR | 0x2028 | 0x2029);
    let white_single = |c: u16| {
        matches!(
            c,
            0x09 | 0x0b | 0x0c | 0x20 | 0x85 | 0xa0 | 0x1680 | 0x2000
                ..=0x200b | 0x202f | 0x205f | 0x3000 | 0xfeff
        )
    };
    let at = |i: usize| text.get(i).copied();
    let mut collecting = trailing;
    let mut out = Vec::new();
    if pos == 0 {
        collecting = true;
        // `getShebang`: `/^#!.*/`, to the first line terminator.
        if text.starts_with(&[u16::from(b'#'), u16::from(b'!')]) {
            pos = text
                .iter()
                .position(|&c| line_break(c))
                .unwrap_or(text.len());
        }
    }
    while let Some(ch) = at(pos) {
        match ch {
            CR | LF => {
                if ch == CR && at(pos + 1) == Some(LF) {
                    pos += 1;
                }
                pos += 1;
                if trailing {
                    break;
                }
                collecting = true;
            }
            0x09 | 0x0b | 0x0c | 0x20 => pos += 1,
            0x2f if matches!(at(pos + 1), Some(0x2f | 0x2a)) => {
                let start = pos;
                let line = at(pos + 1) == Some(0x2f);
                pos += 2;
                if line {
                    while let Some(c) = at(pos) {
                        if line_break(c) {
                            break;
                        }
                        pos += 1;
                    }
                } else {
                    while let Some(c) = at(pos) {
                        if c == 0x2a && at(pos + 1) == Some(0x2f) {
                            pos += 2;
                            break;
                        }
                        pos += 1;
                    }
                }
                if collecting {
                    out.push((start, pos));
                }
            }
            c if c > 0x7f && (white_single(c) || line_break(c)) => pos += 1,
            _ => break,
        }
    }
    out
}

/// A comment matcher (`comment(pattern)`) asked of one node by the caller: `matches(node)` (any of
/// the node's comments holds) and `matchedTriviaPositions(node)` (where each that holds starts), as
/// eess-ts's `comment()` answers them over ts-morph's comment ranges (finding 5211).
fn comment_answer(
    call: &Call,
    test: &crate::rest::TextTest,
    kept: Option<&mut ViewedRead>,
) -> Result<Answer, String> {
    let [element] = call.elements else {
        return Err(format!("{}() of other than one element", call.method));
    };
    let node = node_of(element)?;
    let project = project_of(call, &crate::reader::Matchers::builtins(Vec::new()), kept)?;
    let file = file_of(&project, node)?;
    let text: Vec<u16> = file.facts.source.encode_utf16().collect();
    let held: Vec<u64> = comment_ranges(&text, node)?
        .into_iter()
        .filter(|&(pos, end)| {
            text.get(pos..end)
                .is_some_and(|units| test.holds(&String::from_utf16_lossy(units)))
        })
        .map(|(pos, _)| pos as u64)
        .collect();
    Ok(if call.method == "trivia" {
        Answer::Positions(held)
    } else {
        Answer::Value(!held.is_empty())
    })
}

/// A type matcher the caller applies to a type itself (`isString()(type)`, finding 5206): the
/// matcher as the recipe made it, over the type's facts, which TypeScript's checker answers in the
/// host (`type_reads::Facts`, as a rule's type reads are answered).
pub fn type_matches(call: &Call, facts: &Value) -> Result<bool, String> {
    let matcher = crate::type_reads::TypeMatch::of(call.plan)?;
    let facts: crate::type_reads::Facts = serde_json::from_value(facts.clone())
        .map_err(|e| format!("a type's facts this engine does not read: {e}"))?;
    Ok(matcher.holds(&facts))
}

/// An identity predicate asked of an element the caller made of the one member it reads (finding
/// 5206): a `Named`'s name (`getName()`), an `Exportable`'s `isExported()`, sent as data
/// (`{"identity": {"name" | "exported"}}`). eess-ts's `haveNameMatching(pattern)` (a text read as
/// `new RegExp(text)`), `haveNameStartingWith(prefix)`, `haveNameEndingWith(suffix)` (a missing name
/// holds for none), `areExported()` and `areNotExported()`.
fn identity_test(call: &Call) -> Result<Answer, String> {
    let step = one_step(call)?;
    let named = eval::name(step);
    if call.method != "test" {
        return Err(format!(
            "`{named}()` asked to {} of an element that is not a node of a project",
            call.method
        ));
    }
    let [element] = call.elements else {
        return Err("test() of other than one element".to_string());
    };
    let facts = &element["identity"];
    let name = facts.get("name").and_then(Value::as_str);
    let text = |i: usize| {
        eval::args(step)
            .get(i)
            .and_then(Value::as_str)
            .ok_or_else(|| format!("`{named}()` takes a text"))
    };
    let exported = || {
        facts
            .get("exported")
            .and_then(Value::as_bool)
            .ok_or_else(|| format!("`{named}()` of an element that says nothing of its export"))
    };
    Ok(Answer::Value(match named {
        "haveNameMatching" => {
            let pattern = eval::args(step)
                .first()
                .ok_or("haveNameMatching() takes a pattern")?;
            let regex = match pattern.as_str() {
                Some(source) => crate::jsre::JsRegex::new(source, "")
                    .map_err(|e| format!("haveNameMatching(): {e}"))?,
                None => crate::type_reads::stateless_regex(pattern, "haveNameMatching()")?,
            };
            name.is_some_and(|n| regex.is_match(n))
        }
        "haveNameStartingWith" => name.is_some_and(|n| text(0).is_ok_and(|p| n.starts_with(p))),
        "haveNameEndingWith" => name.is_some_and(|n| text(0).is_ok_and(|s| n.ends_with(s))),
        "areExported" => exported()?,
        "areNotExported" => !exported()?,
        other => {
            return Err(format!(
                "`{other}()` asked of an element that is not a node of a project"
            ));
        }
    }))
}

/// What a pair condition said when the caller asked it of pairs itself.
pub enum Paired {
    /// Its findings, each as `evaluate()` returns it (a configuration finding with
    /// `"kind": "configuration"`, which the host marks `bypassFilters`).
    Found(Vec<Value>),
    /// `haveConsistentExports`: the layers are usable, and the caller's extractors are to be
    /// called on the pairs' files (`leftSymbols`, `rightSymbols` of each pair) before it judges.
    WantsSymbols,
}

/// A cross-layer pair condition asked by the caller (`condition.evaluate(pairs, context)`, finding
/// 5206), as eess-ts's `conditions/cross-layer.ts` answers it: the context's layers where it holds
/// two or more (`haveMatchingCounterpart(layers)` falls back on its own), a layer set of fewer than
/// two reported (`unusableLayersFinding`), then each empty layer (`emptyLayerFinding`), then the
/// condition's own judgement of the pairs. Each layer is `{name, pattern, files: [path…]}`, each pair
/// `{leftLayer, rightLayer, left, right}` (paths); `satisfyPairCondition` is judged no further, its
/// pairs being the caller's `fn`'s.
pub fn pairs(call: &Call, request: &Value) -> Result<Paired, String> {
    let named = eval::name(one_step(call)?).to_string();
    let layers_of = |v: &Value| -> Option<Vec<Layer>> {
        v.as_array()?
            .iter()
            .map(|l| {
                Some((
                    l["name"].as_str()?.to_string(),
                    l["pattern"].as_str()?.to_string(),
                    l["files"]
                        .as_array()?
                        .iter()
                        .map(|f| f.as_str().map(str::to_string))
                        .collect::<Option<Vec<_>>>()?,
                ))
            })
            .collect()
    };
    let given =
        layers_of(&request["layers"]).ok_or("layers that are not { name, pattern, files }")?;
    let layers = match named.as_str() {
        "haveMatchingCounterpart" if given.len() < 2 => match request.get("explicit") {
            Some(v) if !v.is_null() => {
                layers_of(v).ok_or("layers that are not { name, pattern, files }")?
            }
            _ => Vec::new(),
        },
        "haveMatchingCounterpart" | "haveConsistentExports" | "satisfyPairCondition" => given,
        other => return Err(format!("`{other}()` is not a pair condition")),
    };
    let context = call.context;
    if layers.len() < 2 {
        let count = layers.len();
        return Ok(Paired::Found(vec![pair_finding(
            context,
            "(layer set)",
            "",
            format!(
                "A pair condition was evaluated against {count} layer(s) — it needs two, so it judged nothing."
            ),
            Some(format!(
                "Build the rule through crossLayer(project).layer(...).layer(...).mapping(...), which guarantees at least two layers. If you are calling evaluate() directly, pass a PairConditionContext whose `layers` holds every layer the pairs were drawn from — with fewer than two there are no pairs to judge, so the condition reports nothing whether the code complies or not. {}",
                eess_kernel::violation::UNSUPPRESSABLE
            )),
            true,
        )]));
    }
    let empty: Vec<Value> = layers
        .iter()
        .filter(|(_, _, files)| files.is_empty())
        .map(|(name, pattern, _)| {
            let (message, suggestion) =
                crate::eval_rest::empty_layer_texts(name, pattern, layers.len());
            pair_finding(context, name, "", message, Some(suggestion), true)
        })
        .collect();
    if !empty.is_empty() || named == "satisfyPairCondition" {
        return Ok(Paired::Found(empty));
    }
    let pairs = request["pairs"].as_array().map_or(&[][..], Vec::as_slice);
    if named == "haveMatchingCounterpart" {
        return Ok(Paired::Found(counterparts_missing(
            &layers, pairs, context,
        )?));
    }
    // `haveConsistentExports`: each symbol the left file's extractor gives that the right's does not.
    if pairs
        .iter()
        .any(|p| p.get("leftSymbols").is_none() || p.get("rightSymbols").is_none())
    {
        return Ok(Paired::WantsSymbols);
    }
    Ok(Paired::Found(exports_missing(pairs, context)?))
}

/// A pair condition's layer: its name, its pattern and its files.
type Layer = (String, String, Vec<String>);

/// A text of a pair condition's context (`rule`, `because`, …).
fn context_text(context: &Value, k: &str) -> Option<String> {
    context.get(k).and_then(Value::as_str).map(str::to_string)
}

/// A pair's field (`left`, `right`, `leftLayer`, `rightLayer`).
fn pair_field(p: &Value, k: &str) -> Result<String, String> {
    p[k].as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("a pair without its {k}"))
}

/// A path's last segment.
fn base_name(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_string()
}

/// A pair condition's finding, as `evaluate()` returns it in `context`.
fn pair_finding(
    context: &Value,
    element: &str,
    file: &str,
    message: String,
    suggestion: Option<String>,
    configuration: bool,
) -> Value {
    let text = |k: &str| context_text(context, k);
    let mut f = serde_json::Map::new();
    f.insert("rule".into(), json!(text("rule").unwrap_or_default()));
    f.insert("element".into(), json!(element));
    f.insert("file".into(), json!(file));
    f.insert("line".into(), json!(1));
    f.insert("message".into(), Value::String(message));
    for (k, v) in [
        ("because", text("because")),
        ("ruleId", text("ruleId")),
        ("suggestion", suggestion),
    ] {
        if let Some(v) = v {
            f.insert(k.into(), json!(v));
        }
    }
    if configuration {
        f.insert("kind".into(), json!("configuration"));
    } else if let Some(docs) = text("docs") {
        f.insert("docs".into(), json!(docs));
    }
    Value::Object(f)
}

/// `haveMatchingCounterpart`: each file of a layer no pair matches to the next layer.
fn counterparts_missing(
    layers: &[Layer],
    pairs: &[Value],
    context: &Value,
) -> Result<Vec<Value>, String> {
    let mut found = Vec::new();
    for window in layers.windows(2) {
        let (left, right) = (&window[0], &window[1]);
        let mut matched = std::collections::HashSet::new();
        for p in pairs {
            if pair_field(p, "leftLayer")? == left.0 && pair_field(p, "rightLayer")? == right.0 {
                matched.insert(pair_field(p, "left")?);
            }
        }
        for file in left.2.iter().filter(|f| !matched.contains(*f)) {
            let b = base_name(file);
            found.push(pair_finding(
                context,
                &b,
                file,
                format!(
                    "File \"{b}\" in layer \"{}\" has no matching counterpart in layer \"{}\"",
                    left.0, right.0
                ),
                context_text(context, "suggestion"),
                false,
            ));
        }
    }
    Ok(found)
}

/// `haveConsistentExports`: each symbol the left file's extractor gives that the right's does not.
fn exports_missing(pairs: &[Value], context: &Value) -> Result<Vec<Value>, String> {
    let symbols = |v: &Value| -> Result<Vec<String>, String> {
        v.as_array()
            .ok_or("an extractor that did not give a list")?
            .iter()
            .map(|s| {
                s.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| "an extractor that gave a symbol that is not text".to_string())
            })
            .collect()
    };
    let mut found = Vec::new();
    for p in pairs {
        let (l, r) = (pair_field(p, "left")?, pair_field(p, "right")?);
        let right: std::collections::HashSet<String> =
            symbols(&p["rightSymbols"])?.into_iter().collect();
        for s in symbols(&p["leftSymbols"])?
            .into_iter()
            .filter(|s| !right.contains(s))
        {
            let (lb, rb) = (base_name(&l), base_name(&r));
            found.push(pair_finding(
                context,
                &lb,
                &l,
                format!(
                    "Symbol \"{s}\" in \"{lb}\" ({}) has no counterpart in \"{rb}\" ({})",
                    pair_field(p, "leftLayer")?,
                    pair_field(p, "rightLayer")?
                ),
                context_text(context, "suggestion"),
                false,
            ));
        }
    }
    Ok(found)
}

/// Whether an element is a bare ts-morph declaration (no eess-ts model around it).
fn bare(element: &Value) -> bool {
    element.get("wrapper").is_none()
        && ["FunctionDeclaration", "VariableDeclaration"]
            .contains(&element["node"]["kind"].as_str().unwrap_or_default())
}

/// eess-ts's generic structural conditions (`conditions/structural.ts`: `beExported()`,
/// `notExist()`, `haveNameMatching(regex)` as `conditionHaveNameMatching`) asked by the caller of
/// bare function or variable declarations (finding 5250): each violation `createViolation(node, …)`
/// writes, the node's name, its start line and the code frame around it. A declaration this
/// engine does not list as a function is declined by name.
fn bare_structural(call: &Call, kept: Option<&mut ViewedRead>) -> Result<Answer, String> {
    let step = one_step(call)?;
    let named = eval::name(step);
    let regex = match named {
        "conditionHaveNameMatching" => Some(crate::type_reads::stateless_regex(
            eval::args(step)
                .first()
                .ok_or("haveNameMatching() takes a pattern")?,
            "haveNameMatching()",
        )?),
        "beExported" | "notExist" => None,
        other => {
            return Err(format!(
                "a condition `{other}` on a bare declaration (not an ArchFunction)"
            ));
        }
    };
    if call.tsconfig.is_empty() && call.held.is_none() {
        return Err("the elements name no project".to_string());
    }
    let project = project_of(call, &crate::reader::Matchers::builtins(Vec::new()), kept)?;
    let text = |k: &str| call.context.get(k).and_then(Value::as_str);
    let mut found = Vec::new();
    for element in call.elements {
        let (file, index) = locate(&project, "functions", element)?;
        let function = file
            .functions()
            .get(index)
            .ok_or("no function of the declaration in this engine's reading")?;
        let name = element["node"]["name"]
            .as_str()
            .ok_or("a declaration without its name")?;
        let line = element["node"]["line"]
            .as_u64()
            .ok_or("a declaration without its line")?;
        let message = match (named, &regex) {
            ("beExported", _) => (!function.exported).then(|| format!("{name} is not exported")),
            ("notExist", _) => Some(format!("{name} should not exist")),
            (_, Some(regex)) => (!regex.is_match(name)).then(|| {
                let source = eval::args(step)[0]["regex"].as_str().unwrap_or_default();
                let flags = eval::args(step)[0]["flags"].as_str().unwrap_or_default();
                format!("{name} does not have a name matching /{source}/{flags}")
            }),
            _ => None,
        };
        let Some(message) = message else { continue };
        let frame = u32::try_from(line)
            .ok()
            .and_then(|l| eess_kernel::code_frame::code_frame(&file.facts.source, l));
        // In the shape of every other answer of `evaluate` (the JSON report's, without `severity`).
        found.push(json!({
            "rule": text("rule").unwrap_or_default(),
            "ruleId": text("ruleId"),
            "element": name,
            "file": file.path,
            "line": line,
            "kind": "violation",
            "message": message,
            "because": text("because"),
            "suggestion": text("suggestion"),
            "docs": text("docs"),
            "codeFrame": frame,
            "measured": null,
            "relatedFiles": null,
        }));
    }
    Ok(Answer::Violations(found))
}

/// The host's TypeScript checker, as the elements call reaches it: a call in, its answer out.
pub type Checker<'h> = dyn FnMut(Value) -> Result<Value, String> + 'h;

/// Judge one recorded call. `Err` says why this engine does not.
pub fn judge(call: &Call) -> Result<Answer, String> {
    judge_with(call, None)
}

/// The reads a handle's views were judged on, which it keeps until it is cleared: a rule whose
/// project the process does not share (one read with matchers) holds no read its views' tokens can
/// be judged on, so the first call's read is kept for the calls after it (finding 5531); the
/// versions of a project built by hand the host sent it, each read once (finding 5616); and the
/// reads a recipe's matchers needed, while the rule's shared read they were made beside is the same
/// (finding 5617). At most [`VIEWED_AT_MOST`] of each.
#[derive(Default)]
pub struct ViewedRead {
    shared: Option<Arc<Project>>,
    /// [`ViewedRead::rules_begun`] when the shared read its views were last handed was checked
    /// against the disk (finding 5646).
    checked: u64,
    /// Each version of a project built by hand the host sent, by its name (`held::version_key`).
    sent: Vec<(String, Value)>,
    reads: Vec<KeptRead>,
    /// What the last element's world read once, of the read it was judged on, while no rule has
    /// begun since (finding 5691): the next element's world over the same read takes it over.
    world: Option<KeptWorld>,
    /// The rules the last recipes asked were read into, while no rule has begun since (finding
    /// 5728): the next request of the same recipe judges on its rule. At most [`VIEWED_AT_MOST`].
    rules: Vec<KeptRule>,
    /// The rules begun on this handle alone, where it counts its own: a unit test's handle, which
    /// the tests beside it that begin rules must not reach (finding 5868). `None`: the process's
    /// count, [`RULES_BEGUN`].
    own_begun: Option<u64>,
}

/// A recipe read into a rule ([`read_rule`]), and what it was read from and when.
struct KeptRule {
    key: RuleKey,
    begun: u64,
    read: ReadRule,
}

/// What a recipe is read into a rule from ([`rule_for`], [`rule_plan`]): equal keys read the same
/// rule.
#[derive(PartialEq)]
struct RuleKey {
    head: &'static str,
    method: String,
    checker: bool,
    id: Option<String>,
    tsconfig: Option<String>,
    identify: Option<Value>,
    plan: Value,
}

impl RuleKey {
    fn of(call: &Call, head: &'static str, checker: bool) -> RuleKey {
        RuleKey {
            head,
            method: call.method.to_string(),
            checker,
            id: call
                .context
                .get("ruleId")
                .and_then(Value::as_str)
                .map(str::to_string),
            tsconfig: call.tsconfig.first().cloned(),
            identify: call.context.get("identifyByArgument").cloned(),
            plan: call.plan.clone(),
        }
    }
}

/// The rule's words a condition's `evaluate` sets, as the recipe was read.
struct Words {
    sentence: String,
    because: Option<String>,
    suggestion: Option<String>,
    docs: Option<String>,
}

impl Words {
    fn of(rule: &eval::Rule) -> Words {
        Words {
            sentence: rule.sentence.clone(),
            because: rule.because.clone(),
            suggestion: rule.suggestion.clone(),
            docs: rule.docs.clone(),
        }
    }

    /// `rule` as it was read: these words, and judged on every subject (`eval::restrict` undone).
    fn put_back(&self, rule: &mut eval::Rule) {
        rule.sentence.clone_from(&self.sentence);
        rule.because.clone_from(&self.because);
        rule.suggestion.clone_from(&self.suggestion);
        rule.docs.clone_from(&self.docs);
        rule.only = None;
    }
}

/// A recipe read into a rule: the kind of rule its elements are subjects of, the rule, and the
/// matchers its project is read with.
struct ReadRule {
    head: &'static str,
    rule: eval::Rule,
    matchers: crate::reader::Matchers,
    /// The fields a condition's `evaluate` sets on the rule ([`judged_on`], `eval::restrict`), as
    /// the recipe was read: put back before the rule is judged again.
    words: Words,
}

/// [`rule_for`] of `call`, taken from `kept` where the same recipe was read since the last rule
/// began (finding 5728): reading it took 11 to 47 µs a request. Give it back with
/// [`ViewedRead::keep_rule`].
fn read_rule(
    call: &Call,
    checker: bool,
    kept: Option<&mut ViewedRead>,
) -> Result<ReadRule, String> {
    let head = kind_of(call)?;
    if let (Some(kept), Some(head)) = (kept, head) {
        let key = RuleKey::of(call, head, checker);
        let begun = kept.rules_begun();
        kept.rules.retain(|r| r.begun == begun);
        if let Some(at) = kept.rules.iter().position(|r| r.key == key) {
            let mut read = kept.rules.remove(at).read;
            read.words.put_back(&mut read.rule);
            return Ok(read);
        }
    }
    let (head, rule, registry) = rule_for(call, checker)?;
    let mut matchers = crate::reader::Matchers::builtins(registry.builtins);
    matchers.2 = registry.functions.list;
    Ok(ReadRule {
        head,
        words: Words::of(&rule),
        rule,
        matchers,
    })
}

/// A world's [`crate::rest::WorldKept`], the read it was made over and
/// [`ViewedRead::rules_begun`] then.
struct KeptWorld {
    read: std::sync::Weak<Project>,
    begun: u64,
    kept: crate::rest::WorldKept,
}

/// How many versions and reads a handle keeps for its views: `or(a, b)` of two recipes with
/// matchers asks two reads by turns.
const VIEWED_AT_MOST: usize = 4;

/// A read made for views: its key (the project and the recipe's matchers), and the shared read of
/// the same tsconfigs some link held when it was made.
struct KeptRead {
    key: String,
    base: Option<std::sync::Weak<Project>>,
    read: Arc<Project>,
    /// A read of the disk: what it depended on, which it is used only while it holds (finding 5646,
    /// bug 0716); `None` for a version of a project built by hand.
    fingerprint: Option<Arc<crate::disk::Fingerprint>>,
    /// [`ViewedRead::rules_begun`] when its files were last checked.
    checked: u64,
}

/// How many rules have begun to be judged in this process (`rule`, `expand`, `check` and
/// `diagnose` requests, [`a_rule_begins`]): a read a handle keeps for views is checked against the
/// disk once for each (finding 5646), where a check per element would stat every file of the
/// project each time (806 files: 1,600 requests of a rule took 4 s more).
static RULES_BEGUN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// A rule begins to be judged: the reads kept for views are checked against the disk before they
/// are used again.
pub fn a_rule_begins() {
    RULES_BEGUN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

impl ViewedRead {
    /// How many rules have begun, as this handle reads it: the process's count, or its own where
    /// it counts its own (finding 5868).
    fn rules_begun(&self) -> u64 {
        self.own_begun
            .unwrap_or_else(|| RULES_BEGUN.load(std::sync::atomic::Ordering::Relaxed))
    }
    /// `read`, the shared read views were judged on, kept by `kept` (finding 5531).
    fn sharing(kept: Option<&mut ViewedRead>, read: Arc<Project>) -> Arc<Project> {
        if let Some(kept) = kept
            && kept.shared.as_ref().is_none_or(|k| !Arc::ptr_eq(k, &read))
        {
            kept.shared = Some(Arc::clone(&read));
        }
        read
    }

    /// The versions of projects built by hand a request's `heldProjects` sends (each `{"id",
    /// "version", "files", …}`), kept by their names.
    pub fn receive(&mut self, held_projects: Option<&Value>) {
        for sent in held_projects
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let Some(name) = crate::held::version_key(sent) else {
                continue;
            };
            self.sent.retain(|(n, _)| *n != name);
            if self.sent.len() >= VIEWED_AT_MOST {
                self.sent.remove(0);
            }
            self.sent.push((name, sent.clone()));
        }
    }

    /// `{"id", "version"}` of the version of a project built by hand `call` names by number that
    /// this handle was not sent (or no longer keeps): the host sends it again (`heldMissing`).
    /// A version some link of the process keeps (a rule's, whose call back is being answered) is
    /// not asked for: it is judged on that link's read ([`crate::held::shared`], finding 5692).
    pub fn missing(&self, call: &Call) -> Option<Value> {
        let held = call.held?;
        let name = crate::held::reference(held)?;
        (self.sent_of(&name).is_none() && crate::held::shared(held).is_none())
            .then(|| json!({ "id": held["id"], "version": held["version"] }))
    }

    fn sent_of(&self, name: &str) -> Option<&Value> {
        self.sent.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }

    /// The read kept as `key`, made beside the shared read `base` is now (both none, or the same),
    /// while its files are as it read them: one changed on the disk since is let go, so the
    /// project is read again (finding 5646).
    fn hit(&mut self, key: &str, base: Option<&Arc<Project>>) -> Option<Arc<Project>> {
        let at = self.reads.iter().position(|r| {
            r.key == key
                && match (&r.base, base) {
                    (None, None) => true,
                    (Some(was), Some(now)) => std::sync::Weak::ptr_eq(was, &Arc::downgrade(now)),
                    _ => false,
                }
        })?;
        // The most recently used last: the first is let go when one more is kept.
        let mut read = self.reads.remove(at);
        let begun = self.rules_begun();
        if read.checked != begun {
            if read.fingerprint.as_ref().is_some_and(|f| !f.holds()) {
                return None;
            }
            read.checked = begun;
        }
        let project = Arc::clone(&read.read);
        self.reads.push(read);
        Some(project)
    }

    /// A world over `read`, taking over what the last one kept where it was made over the same
    /// read and no rule has begun since: a file changed on the disk meanwhile is read again for the
    /// next rule, as the read itself is (finding 5646).
    fn world_of<'p>(
        kept: Option<&mut ViewedRead>,
        read: &'p Arc<Project>,
    ) -> crate::rest::World<'p> {
        let held = kept.and_then(|k| {
            let begun = k.rules_begun();
            k.world
                .take()
                .filter(|w| w.begun == begun && std::ptr::eq(w.read.as_ptr(), Arc::as_ptr(read)))
        });
        crate::rest::World::keeping(read, held.map(|w| w.kept))
    }

    /// What `world`, made over `read`, read once: kept for the next element's world.
    fn keep_world(kept: Option<&mut ViewedRead>, read: &Arc<Project>, world: crate::rest::World) {
        if let Some(k) = kept {
            k.world = Some(KeptWorld {
                read: Arc::downgrade(read),
                begun: k.rules_begun(),
                kept: world.kept(),
            });
        }
    }

    /// `read`, the rule `call`'s recipe was read into, kept for the next request of the same
    /// recipe: a rule that holds what a host answered or writes a warning once (`needs_host`, an
    /// `expression()` matcher) is read again for each, and so is a condition over functions, whose
    /// `evaluate` widens the functions it reads (`eval::restrict`).
    fn keep_rule(kept: Option<&mut ViewedRead>, call: &Call, checker: bool, read: ReadRule) {
        let Some(kept) = kept else {
            return;
        };
        if eval::needs_host(&read.rule)
            || eval::broad_count(&read.rule) > 0
            || (call.method == "evaluate" && read.head == "functions")
        {
            return;
        }
        let key = RuleKey::of(call, read.head, checker);
        kept.rules.retain(|r| r.key != key);
        if kept.rules.len() >= VIEWED_AT_MOST {
            kept.rules.remove(0);
        }
        let begun = kept.rules_begun();
        kept.rules.push(KeptRule { key, begun, read });
    }

    /// `read` kept as `key`, made beside `base`; `fingerprint`, what it depended on where it is a
    /// read of the disk.
    fn keep(
        &mut self,
        key: String,
        base: Option<&Arc<Project>>,
        read: Arc<Project>,
        fingerprint: Option<Arc<crate::disk::Fingerprint>>,
    ) {
        self.reads.retain(|r| r.key != key);
        if self.reads.len() >= VIEWED_AT_MOST {
            self.reads.remove(0);
        }
        let checked = self.rules_begun();
        self.reads.push(KeptRead {
            key,
            base: base.map(Arc::downgrade),
            read,
            fingerprint,
            checked,
        });
    }
}

/// [`judge_with`] on a handle that keeps `kept`.
pub fn judge_keeping(
    call: &Call,
    checker: Option<&mut Checker<'_>>,
    kept: &mut ViewedRead,
) -> Result<Answer, String> {
    judged(call, checker, Some(kept))
}

/// `predicate.test(element)` of each element given, as its own request (`"method": "test"` with
/// it alone, with a host) is judged on the read the handle keeps for it: one request for the elements
/// a rule's call back handed the caller, when the caller first asks the token of one of them
/// (finding 5647). The rule, the read and its world are made once; each element is located and
/// tested on its own. `None` for an element this engine does not judge here (its own request is
/// then asked, and answers as before); `Err` where none is judged here: a recipe that reads types
/// (its own request asks the host's checker), elements of more than one kind, or a read that fails.
pub fn test_each(call: &Call, kept: &mut ViewedRead) -> Result<Vec<Option<bool>>, String> {
    if call.method != "test" || call.elements.is_empty() {
        return Err("test() of each element is asked of a predicate and elements".to_string());
    }
    if call.elements.iter().any(|e| e.get("identity").is_some()) {
        return Err("an element of identity alone".to_string());
    }
    // As each element's own request reads it: with the host's checker.
    let read = read_rule(call, true, Some(kept))?;
    let (head, rule) = (read.head, &read.rule);
    let reads_types = crate::type_reads::preds(&rule.preds)
        .into_iter()
        .map(|t| &t.read)
        .chain(eval::typed_conds(rule).into_iter().map(|t| &t.read))
        .any(|r| !r.answered())
        || eval::element_reads(rule).into_iter().any(|r| !r.answered());
    if reads_types {
        return Err("a recipe that reads types, which the host's checker answers".to_string());
    }
    if call.tsconfig.is_empty() && call.held.is_none() {
        return Err("the elements name no project".to_string());
    }
    let project = project_of(call, &read.matchers, Some(kept))?;
    let world = ViewedRead::world_of(Some(kept), &project);
    let tested = tests_each(call, head, rule, &project, &world);
    ViewedRead::keep_world(Some(kept), &project, world);
    ViewedRead::keep_rule(Some(kept), call, true, read);
    tested
}

/// [`test_each`]'s tests of the elements, on `world`.
fn tests_each(
    call: &Call,
    head: &'static str,
    rule: &eval::Rule,
    project: &Project,
    world: &crate::rest::World,
) -> Result<Vec<Option<bool>>, String> {
    // What each element's own request asks of the project before it tests: the same for every
    // element but over classes, where it reads the class given.
    if head != "classes"
        && let Some(reason) = eval::cannot_judge_on(rule, project, world, None)
    {
        return Err(reason);
    }
    let test = eval::tests_on(rule, project, world);
    let tests = call
        .elements
        .iter()
        .map(|e| {
            let (file, index) = locate(project, head, e).ok()?;
            let one = [(file, index)];
            if head == "classes"
                && eval::cannot_judge_on(rule, project, world, Some(&one)).is_some()
            {
                return None;
            }
            Some(test(file, &tested(head, index)))
        })
        .collect();
    world.followed_all(Ok(tests))
}

/// [`judge`], with the host's TypeScript checker to answer the type reads of a predicate or a
/// condition over functions (`haveReturnType`, `haveParameterOfType`, `haveReturnTypeMatching`,
/// `acceptParameterOfType`, …; finding 5206): asked `{"call": "typeReads", "read", "elements":
/// [<index of the element given>…]}`, it answers `{"results": [answer…]}` of the very elements the
/// caller gave, as a rule's type reads are answered (`type_reads`).
pub fn judge_with(call: &Call, checker: Option<&mut Checker<'_>>) -> Result<Answer, String> {
    judged(call, checker, None)
}

fn judged(
    call: &Call,
    checker: Option<&mut Checker<'_>>,
    kept: Option<&mut ViewedRead>,
) -> Result<Answer, String> {
    // A GraphQL schema token is judged on the caller's schema elements, which no project holds:
    // their reads are the host's (finding 5960).
    if let Some(step) = crate::graphql::asked::token(call.plan) {
        return crate::graphql::asked::judge(call, step, checker);
    }
    if call.method == "matches" || call.method == "trivia" {
        return matcher_answer(call, kept);
    }
    if !["evaluate", "test"].contains(&call.method) {
        return Err(format!("`{}` is not replayed", call.method));
    }
    if !call.elements.is_empty() && call.elements.iter().all(|e| e.get("identity").is_some()) {
        return identity_test(call);
    }
    if call.method == "evaluate" && !call.elements.is_empty() && call.elements.iter().all(bare) {
        return bare_structural(call, kept);
    }
    let with_checker = checker.is_some();
    let mut kept = kept;
    let mut read = read_rule(call, with_checker, kept.as_deref_mut())?;
    if call.tsconfig.is_empty() && call.held.is_none() && !call.elements.is_empty() {
        return Err("the elements name no project".to_string());
    }
    if call.elements.is_empty() {
        // A condition this engine reads, on no element: nothing to report, and no project to load.
        return match call.method {
            "evaluate" => Ok(Answer::Violations(Vec::new())),
            _ => Err("test() of no element".to_string()),
        };
    }
    let project = project_of(call, &read.matchers, kept.as_deref_mut())?;
    let head = read.head;
    let located: Vec<(&File, usize)> = call
        .elements
        .iter()
        .map(|e| locate(&project, head, e))
        .collect::<Result<_, _>>()?;
    if let Some(checker) = checker {
        types_answered(&read.rule, &located, checker)?;
    }
    let world = ViewedRead::world_of(kept.as_deref_mut(), &project);
    let answer = judged_on(call, head, &mut read.rule, &project, &world, &located);
    ViewedRead::keep_world(kept.as_deref_mut(), &project, world);
    ViewedRead::keep_rule(kept, call, with_checker, read);
    answer
}

/// [`judged`]'s answer on the elements `located`, on `world`.
fn judged_on(
    call: &Call,
    head: &str,
    rule: &mut eval::Rule,
    project: &Project,
    world: &crate::rest::World,
    located: &[(&File, usize)],
) -> Result<Answer, String> {
    let classes = (head == "classes").then_some(located);
    if let Some(reason) = eval::cannot_judge_on(rule, project, world, classes) {
        return Err(reason);
    }
    if call.method == "test" {
        let (file, index) = located.first().ok_or("test() of no element")?;
        let test = eval::test_on(rule, project, world, file, &tested(head, *index));
        return world.followed_all(Ok(Answer::Value(test)));
    }
    let text = |key: &str| {
        call.context
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_string)
    };
    rule.sentence = text("rule").ok_or("a context with no rule")?;
    rule.because = text("because");
    rule.suggestion = text("suggestion");
    rule.docs = text("docs");
    let found = evaluated(rule, project, world, located);
    let violations = found.iter().map(violation_value).collect();
    world.followed_all(Ok(Answer::Violations(violations)))
}

/// The subject a predicate is asked about: the element at `index` among the subjects of `head` in
/// its file.
fn tested(head: &str, index: usize) -> Tested {
    match head {
        "functions" => Tested::Function(index),
        "calls" => Tested::Call(index),
        "classes" => Tested::El(El::Class(index)),
        "types" => Tested::El(El::Type(index)),
        "jsxElements" => Tested::El(El::Jsx(index)),
        _ => Tested::El(El::Module),
    }
}

/// A matcher's `matches(node)`, or a comment matcher's `matchedTriviaPositions(node)`.
fn matcher_answer(call: &Call, kept: Option<&mut ViewedRead>) -> Result<Answer, String> {
    let step = one_step(call)?;
    if eval::name(step) == "comment"
        && let (crate::rest::Builtin::Comment(test), _) = crate::eval_rest::builtin_of(step)?
    {
        return comment_answer(call, &test, kept);
    }
    if call.method == "trivia" {
        return Err(format!(
            "matchedTriviaPositions() of `{}`, which is no comment matcher",
            eval::name(step)
        ));
    }
    matches(call, kept)
}

/// A violation as a condition's `evaluate` answers it: its JSON report's fields but `severity`, and
/// what the report leaves out but the violation carries: a metric's unit and the identity a
/// baseline keys it by (finding 5210).
fn violation_value(v: &eess_kernel::violation::Violation) -> Value {
    let mut value = eess_kernel::format_json::json_violation(v);
    if let Some(o) = value.as_object_mut() {
        o.remove("severity");
        if let Some(unit) = &v.measured_unit {
            o.insert("measuredUnit".to_string(), Value::String(unit.clone()));
        }
        if let Some(identity) = &v.identity {
            o.insert("identity".to_string(), Value::String(identity.clone()));
        }
    }
    value
}

/// The kind of rule the call's elements are subjects of, the rule its recipe is a condition or a
/// predicate of, and the registry that numbers the rule's matchers. With no element, the recipe is
/// read over the first kind of rule that takes it (its answer is about no element).
fn rule_for(call: &Call, checker: bool) -> Result<(&'static str, eval::Rule, Registry), String> {
    let kind = kind_of(call)?;
    let id = call
        .context
        .get("ruleId")
        .and_then(Value::as_str)
        .unwrap_or(NO_ID);
    let sidecar: HashMap<String, usize> = HashMap::new();
    if let Some(head) = kind {
        let mut registry = Registry::new(0);
        registry.functions.checker = checker;
        let rule = eval::rule_of(id, &rule_plan(head, call)?, &sidecar, &mut registry)?;
        return Ok((head, rule, registry));
    }
    for head in HEADS {
        let mut tried = Registry::new(0);
        tried.functions.checker = checker;
        if let Ok(rule) = eval::rule_of(id, &rule_plan(head, call)?, &sidecar, &mut tried) {
            return Ok((head, rule, tried));
        }
    }
    Err("the recipe is not a condition of any rule over elements".to_string())
}

/// The kind of rule the call's elements are subjects of; `None` with no element.
fn kind_of(call: &Call) -> Result<Option<&'static str>, String> {
    let heads: Vec<&'static str> = call
        .elements
        .iter()
        .map(head_of)
        .collect::<Result<Vec<_>, _>>()?;
    if call.method == "evaluate"
        && let Some(bare) = call.elements.iter().find(|e| {
            e.get("wrapper").is_none()
                && ["FunctionDeclaration", "VariableDeclaration"]
                    .contains(&e["node"]["kind"].as_str().unwrap_or_default())
        })
    {
        // eess-ts's structural conditions report on a bare declaration as on any node (with its
        // code frame); this engine's conditions over functions report as `functions()` does.
        return Err(format!(
            "a condition on a bare `{}` node (not an ArchFunction)",
            bare["node"]["kind"].as_str().unwrap_or_default()
        ));
    }
    let mut kinds = heads;
    kinds.sort_unstable();
    kinds.dedup();
    if kinds.len() > 1 {
        return Err("elements of more than one kind in one call".to_string());
    }
    Ok(kinds.first().copied())
}

/// Each type read of the rule's predicates and conditions, asked of the host's checker for the
/// functions given and set as its answers, keyed as a rule's are (by file and function span).
fn types_answered(
    rule: &eval::Rule,
    located: &[(&File, usize)],
    checker: &mut Checker<'_>,
) -> Result<(), String> {
    let indices: Vec<Value> = (0..located.len()).map(|i| json!(i)).collect();
    let reads: Vec<&crate::type_reads::TypeRead> = crate::type_reads::preds(&rule.preds)
        .into_iter()
        .map(|t| &t.read)
        .chain(eval::typed_conds(rule).into_iter().map(|t| &t.read))
        .filter(|r| !r.answered())
        .collect();
    for read in reads {
        let (of, results) = checked(checker, &read.marker(indices.clone()), &indices)?;
        let mut answers: crate::type_reads::Answers = HashMap::new();
        for ((file, index), result) in located.iter().zip(&results) {
            let function = file
                .functions()
                .get(*index)
                .ok_or("a type read of an element that is not a function")?;
            let read = crate::type_reads::answer_of(&of, result)
                .map_err(|e| format!("a type read the host answered that is not one: {e}"))?;
            answers
                .entry(file.path.clone())
                .or_default()
                .insert((function.start, function.end), read);
        }
        eval::set_typed(rule, read.id, answers)?;
    }
    // The reads of a class or a type (finding 4682), keyed by file and the element's number. A
    // class's parameters are chosen and named here and typed by the host's checker by their spans
    // (`class_params`, finding 5983).
    for read in eval::element_reads(rule)
        .into_iter()
        .filter(|r| !r.answered())
    {
        let mut marker = read.marker(&indices);
        let named = if marker["read"]["of"] == "classParameters" {
            let named = located
                .iter()
                .map(|(file, index)| class_parameters(file, *index))
                .collect::<Result<Vec<_>, String>>()?;
            marker["params"] = named.iter().map(spans_of).collect();
            Some(named)
        } else {
            None
        };
        let (of, results) = checked(checker, &marker, &indices)?;
        let mut answers: crate::element_reads::Answers = HashMap::new();
        for (k, ((file, index), result)) in located.iter().zip(&results).enumerate() {
            let read = match named.as_ref().and_then(|n| n.get(k)) {
                Some(named) => crate::element_reads::parameters_typed(
                    named.as_array().map_or(&[][..], Vec::as_slice),
                    result,
                ),
                None => crate::element_reads::answer_of(&of, result),
            }
            .map_err(|e| format!("a type read the host answered that is not one: {e}"))?;
            answers.insert((file.path.clone(), *index), read);
        }
        eval::set_element_read(rule, read.id(), answers)?;
    }
    properties_answered(rule, located, &indices, checker)
}

/// The parameters of the `index`-th class of `file`, as the engine chooses and names them for the
/// host (`[member, name, start, end]`, [`crate::class_params::sent`]).
fn class_parameters(file: &File, index: usize) -> Result<Value, String> {
    let class = file
        .facts
        .classes
        .get(index)
        .ok_or("a parameter read of an element that is not a class")?;
    crate::class_params::sent(&file.path, &file.facts.source, class.span.1)
}

/// The spans (`[start, end]`) of parameters named `[member, name, start, end]`.
fn spans_of(named: &Value) -> Value {
    named
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .map(|p| json!([p[2], p[3]]))
        .collect()
}

/// `noAnyProperties()`'s property types of the classes given, where the rule waits on them: the
/// spans of each class's property declarations sent, each typed by the host's checker (finding
/// 5983), as a rule's are ([`crate::host_view::property_types`]).
fn properties_answered(
    rule: &eval::Rule,
    located: &[(&File, usize)],
    indices: &[Value],
    checker: &mut Checker<'_>,
) -> Result<(), String> {
    if !eval::waits_on_property_types(rule) {
        return Ok(());
    }
    let spans = located
        .iter()
        .map(|(file, index)| crate::class_params::property_spans(file, *index))
        .collect::<Result<Vec<_>, String>>()?;
    let marker = json!({ "read": { "of": "properties", "depth": 0 }, "props": spans });
    let (_, results) = checked(checker, &marker, indices)?;
    let mut kept = HashMap::new();
    for ((file, index), (result, sent)) in located.iter().zip(results.iter().zip(&spans)) {
        let texts = result
            .as_array()
            .and_then(|list| {
                list.iter()
                    .map(|t| t.as_str().map(str::to_string))
                    .collect::<Option<Vec<_>>>()
            })
            .ok_or("a class's property types that are not texts")?;
        let declared = sent.as_array().map_or(0, Vec::len);
        if texts.len() != declared {
            return Err(format!(
                "the host's checker answered {} property types for a class of {} that declares {declared}",
                texts.len(),
                file.path,
            ));
        }
        kept.insert((file.path.clone(), *index), texts);
    }
    eval::set_property_types(rule, kept)
}

/// A read's marker asked of the checker for the elements given (by their indices): what it read,
/// and the host's result for each element; a decline or a throw is the call's decline.
fn checked(
    checker: &mut Checker<'_>,
    marker: &Value,
    indices: &[Value],
) -> Result<(String, Vec<Value>), String> {
    let of = marker["read"]["of"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let mut call = json!({ "call": "typeReads", "read": marker["read"], "elements": indices });
    // What the engine sends with the elements for the host's checker to type, by spans.
    for key in ["params", "props"] {
        if let Some(spans) = marker.get(key) {
            call[key] = spans.clone();
        }
    }
    let mut answer = checker(call)?;
    if let Some(why) = answer.get("declined").and_then(Value::as_str) {
        return Err(format!(
            "TypeScript's checker did not answer a type read: {why}"
        ));
    }
    if let Some(threw) = answer.get("threw").and_then(Value::as_str) {
        return Err(format!(
            "asking TypeScript's checker for a type threw: {threw}"
        ));
    }
    match answer["results"].take() {
        Value::Array(results) if results.len() == indices.len() => Ok((of, results)),
        _ => Err("the host's answer has no result for each element".to_string()),
    }
}

/// `condition.evaluate(elements)`: the rule judged on exactly the elements located, before any
/// filter. eess-ts goes through the elements in the order given; this engine, in the project's
/// order: elements given in another order (or one twice) are judged one at a time, in the order
/// given.
fn evaluated(
    rule: &mut eval::Rule,
    project: &Project,
    world: &crate::rest::World,
    located: &[(&File, usize)],
) -> Vec<eess_kernel::violation::Violation> {
    let unused = if eval::needs_exports(rule) {
        crate::loading::unused_by_file(project)
    } else {
        HashMap::new()
    };
    let only = |given: &[(&File, usize)]| {
        let mut picks: HashMap<String, HashSet<usize>> = HashMap::new();
        for (f, i) in given {
            picks.entry(f.path.clone()).or_default().insert(*i);
        }
        Only { picks }
    };
    let place = |(file, index): &(&File, usize)| {
        let at = project.files.iter().position(|f| std::ptr::eq(f, *file));
        (at, *index)
    };
    let in_order = located.windows(2).all(|w| place(&w[0]) < place(&w[1]));
    if in_order {
        eval::restrict(rule, only(located));
        return eval::evaluate_only(rule, project, world, &unused);
    }
    let mut found = Vec::new();
    for one in located {
        eval::restrict(rule, only(std::slice::from_ref(one)));
        found.extend(eval::evaluate_only(rule, project, world, &unused));
    }
    found
}

/// The node kinds each of eess-ts's matcher functions answers for (its `syntaxKinds`): asked of a node
/// of any other kind, each returns `false` (its `matches` begins by checking the kind).
pub fn kinds_of(matcher: &str) -> Option<&'static [&'static str]> {
    Some(match matcher {
        "call" => &["CallExpression"],
        "access" => &["PropertyAccessExpression"],
        "newExpr" => &["NewExpression"],
        "property" => &["PropertyAssignment"],
        "jsxElement" => &["JsxElement", "JsxSelfClosingElement"],
        "jsxText" => &["JsxText", "JsxExpression"],
        "typeAssertion" => &["AsExpression", "TypeAssertionExpression"],
        "nonNullAssertion" => &["NonNullExpression"],
        _ => return None,
    })
}

/// `matcher.matches(node)`: whether the reader, running the matcher over the node's file, matches
/// that very node.
fn matches(call: &Call, kept: Option<&mut ViewedRead>) -> Result<Answer, String> {
    let step = matcher_step(call)?;
    let named = eval::name(step);
    let [element] = call.elements else {
        return Err("matches() of other than one element".to_string());
    };
    let node = node_of(element)?;
    // `expression(text)` asks only the node's text (`getText()`: from its start to its end) for the
    // text, or the regular expression; a node of any kind.
    let text_test = if named == "expression" {
        Some(match eval::args(step).first() {
            Some(Value::String(text)) => crate::rest::TextTest::Contains(text.clone()),
            Some(regex) if regex.get("regex").is_some() => {
                let flags = regex["flags"].as_str().unwrap_or_default();
                if flags.contains('g') || flags.contains('y') {
                    // `RegExp.test` with these flags starts where the last call stopped.
                    return Err("an `expression()` regex with the g or y flag".to_string());
                }
                crate::rest::TextTest::Regex(
                    crate::jsre::JsRegex::new(regex["regex"].as_str().unwrap_or_default(), flags)
                        .map_err(|e| format!("expression(): {e}"))?,
                )
            }
            _ => return Err("expression() of something not a text or a regex".to_string()),
        })
    } else {
        None
    };
    let kinds = match (&text_test, kinds_of(named)) {
        (Some(_), _) => &[][..],
        (None, Some(kinds)) => kinds,
        (None, None) => return Err(format!("matcher `{named}` asked of one node is not ported")),
    };
    let builtin = match &text_test {
        Some(_) => None,
        None => Some(crate::eval_rest::builtin_of(step)?.0),
    };
    if text_test.is_none() && !kinds.contains(&node["kind"].as_str().unwrap_or_default()) {
        return Ok(Answer::Value(false));
    }
    let project = project_of(
        call,
        &crate::reader::Matchers::builtins(builtin.into_iter().collect()),
        kept,
    )?;
    let file = file_of(&project, node)?;
    let place = |key: &str| {
        node[key]
            .as_u64()
            .and_then(|at| byte_offset(&file.facts.source, at))
            .ok_or_else(|| format!("the node's {key} is not a place in its file"))
    };
    let (start, end) = (place("start")?, place("end")?);
    if let Some(test) = &text_test {
        let text = file
            .facts
            .source
            .get(start..end)
            .ok_or("the node's span is not in its file")?;
        return Ok(Answer::Value(test.holds(text)));
    }
    Ok(Answer::Value(file.matches().iter().any(|m| {
        m.matcher == 0 && !m.trivia && m.start as usize == start && m.end as usize == end
    })))
}

#[cfg(test)]
mod tests {
    use super::{Call, byte_offset, describe, project_of};
    use serde_json::{Value, json};
    use std::sync::Arc;

    /// A handle that reads the rules begun on it alone, never the process's count (finding 5868):
    /// a test that begins a rule beside another test changes no read of the other's handle.
    fn counting_its_own_rules() -> super::ViewedRead {
        super::ViewedRead {
            own_begun: Some(0),
            ..Default::default()
        }
    }

    /// A rule begins on `kept`, a handle that counts its own ([`counting_its_own_rules`]).
    fn a_rule_begins_on(kept: &mut super::ViewedRead) {
        kept.own_begun = Some(kept.own_begun.unwrap() + 1);
    }

    #[test]
    fn a_handle_reads_the_rules_begun_in_the_process_unless_it_counts_its_own() {
        // Finding 5868: a handle the seam keeps reads the process's count, which `a_rule_begins`
        // raises (other tests may raise it too, never lower it); a test's handle reads only its own.
        let shared = super::ViewedRead::default();
        let mut own = counting_its_own_rules();
        let before = shared.rules_begun();
        super::a_rule_begins();
        assert!(shared.rules_begun() > before, "a rule begun in the process");
        assert_eq!(
            own.rules_begun(),
            0,
            "the process's rules reach a handle counting its own"
        );
        a_rule_begins_on(&mut own);
        assert_eq!(own.rules_begun(), 1);
    }

    /// What `describe` reads a one-step recipe as, asked as `method` (`test` or `evaluate`).
    fn described(method: &str, name: &str, args: Value) -> Result<String, String> {
        let plan =
            json!({ "chain": [{ "name": name, "from": "@nielspeter/eess-ts", "args": args }] });
        let call = Call {
            method,
            plan: &plan,
            elements: &[],
            context: &Value::Null,
            tsconfig: &[],
            workspace: false,
            held: None,
            viewed: false,
        };
        describe(&call).map(|(words, _)| words)
    }

    #[test]
    fn a_slice_condition_is_described_as_eess_ts_describes_it() {
        // Finding 5941: stock's words for each (`cases/host/eess-ts.json`,
        // `builder-state-a-caller-reads`); before the fix each was its function's name.
        let opts = json!({ "ignoreTypeImports": true });
        for (name, args, words) in [
            ("beFreeOfCycles", json!([]), "be free of cycles"),
            ("beFreeOfCycles", json!([opts]), "be free of cycles"),
            (
                "respectLayerOrder",
                json!(["a", "b"]),
                "respect layer order [a -> b]",
            ),
            (
                "respectLayerOrder",
                json!([["a", "b"], opts]),
                "respect layer order [a -> b]",
            ),
            ("notDependOn", json!(["b", "c"]), "not depend on [b, c]"),
            ("notDependOn", json!([["b"], opts]), "not depend on [b]"),
        ] {
            assert_eq!(
                described("evaluate", name, args),
                Ok(words.to_string()),
                "{name}"
            );
        }
    }

    #[test]
    fn a_recipe_that_reads_a_type_is_described_without_a_checker_to_ask() {
        // eess-ts's own words for each, as stock gives them (`cases/host/eess-ts.json`,
        // `tokens-that-read-a-type-outside-a-rule`): before finding 5501 each was refused as
        // needing the type checker, though describing it reads no type.
        let regex = json!({ "regex": "Promise", "flags": "" });
        for (method, name, args, words) in [
            (
                "test",
                "haveProperty",
                json!(["id"]),
                "have property \"id\"",
            ),
            (
                "test",
                "extendType",
                json!(["Base"]),
                "extend type \"Base\"",
            ),
            (
                "test",
                "haveReturnType",
                json!([regex]),
                "have return type matching /Promise/",
            ),
            (
                "evaluate",
                "haveOnlyReadonlyProperties",
                json!([]),
                "have only readonly properties",
            ),
            (
                "evaluate",
                "maxProperties",
                json!([2]),
                "have at most 2 properties",
            ),
        ] {
            assert_eq!(
                described(method, name, args),
                Ok(words.to_string()),
                "{name}"
            );
        }
    }

    #[test]
    fn a_token_asked_of_a_project_a_link_holds_is_judged_on_that_read() {
        // Finding 5531: a predicate asked from inside a rule's call back, once per element, read
        // the whole project again each time (806 files: 1,600 reads). A recipe with no matcher is
        // judged on the read the process shares, which the rule holds while it is judged.
        let dir = std::env::temp_dir().join(format!("eess-ts-5531-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("tsconfig.json"), r#"{"include": ["src"]}"#).unwrap();
        std::fs::write(dir.join("src/a.ts"), "export const a = 1\n").unwrap();
        let tsconfig = vec![dir.join("tsconfig.json").to_string_lossy().into_owned()];
        let plan = json!({ "chain": [{ "name": "resideInFile", "from": "@nielspeter/eess-ts", "args": ["**/a.ts"] }] });
        let call = Call {
            method: "test",
            plan: &plan,
            elements: &[],
            context: &Value::Null,
            tsconfig: &tsconfig,
            workspace: false,
            held: None,
            viewed: false,
        };
        let none = crate::reader::Matchers::none();
        // A read of files written less than two seconds before is never kept (bug 0716).
        crate::disk::settle();
        let held = project_of(&call, &none, None).unwrap();
        let again = project_of(&call, &none, None).unwrap();
        assert!(Arc::ptr_eq(&held, &again), "read again while one was held");
        // A file changed since the read: views a rule handed out are of the read it holds, judged
        // on it; elements of the caller's own are read again, as a rule's project is.
        std::fs::write(dir.join("src/a.ts"), "export const a = 12\n").unwrap();
        let viewed = project_of(
            &Call {
                viewed: true,
                ..call
            },
            &none,
            None,
        )
        .unwrap();
        assert!(Arc::ptr_eq(&held, &viewed), "views judged on another read");
        let changed = project_of(&call, &none, None).unwrap();
        assert!(
            !Arc::ptr_eq(&held, &changed),
            "a changed file not read again"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_handle_keeps_the_read_its_views_were_judged_on() {
        // Finding 5531: a rule read with matchers shares no read, so the first call of a token on
        // its views reads the project, and the handle keeps that read for the calls after it.
        let dir = std::env::temp_dir().join(format!("eess-ts-5531-kept-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("tsconfig.json"), r#"{"include": ["src"]}"#).unwrap();
        let file = dir.join("src/a.ts");
        std::fs::write(&file, "export const a = 1\n").unwrap();
        let tsconfig = vec![dir.join("tsconfig.json").to_string_lossy().into_owned()];
        let plan = json!({ "chain": [{ "name": "resideInFile", "from": "@nielspeter/eess-ts", "args": ["**/a.ts"] }] });
        let elements = [
            json!({ "node": { "kind": "SourceFile", "file": file.to_string_lossy(), "pos": 0, "start": 0, "end": 19, "line": 1 } }),
        ];
        let call = viewed_call("test", &plan, &elements, &tsconfig);
        let mut kept = counting_its_own_rules();
        let answer = super::judge_keeping(&call, None, &mut kept);
        assert!(matches!(answer, Ok(super::Answer::Value(true))));
        let read = crate::loading::held_read(&tsconfig, false, false);
        assert!(read.is_some(), "the read was not kept");
        assert!(super::judge_keeping(&call, None, &mut kept).is_ok());
        assert!(
            Arc::ptr_eq(&read.unwrap(), kept.shared.as_ref().unwrap()),
            "read again"
        );
        drop(kept);
        assert!(
            crate::loading::held_read(&tsconfig, false, false).is_none(),
            "kept after the handle let go"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `method` of `elements`, views a rule over the project of `tsconfig` handed out.
    fn viewed_call<'a>(
        method: &'a str,
        plan: &'a Value,
        elements: &'a [Value],
        tsconfig: &'a [String],
    ) -> Call<'a> {
        Call {
            method,
            plan,
            elements,
            context: &Value::Null,
            tsconfig,
            workspace: false,
            held: None,
            viewed: true,
        }
    }

    /// `resideInFile('**/a.ts')`'s plan, and `/m/src/a.ts` as a module element of a view.
    fn module_of_a() -> (Value, [Value; 1]) {
        (
            json!({ "chain": [{ "name": "resideInFile", "from": "@nielspeter/eess-ts", "args": ["**/a.ts"] }] }),
            [
                json!({ "node": { "kind": "SourceFile", "file": "/m/src/a.ts", "pos": 0, "start": 0, "end": 19, "line": 1 } }),
            ],
        )
    }

    /// A predicate's `test` of `elements`, of the project built by hand `held` names.
    fn held_test<'a>(plan: &'a Value, elements: &'a [Value], held: &'a Value) -> Call<'a> {
        Call {
            method: "test",
            plan,
            elements,
            context: &Value::Null,
            tsconfig: &[],
            workspace: false,
            held: Some(held),
            viewed: false,
        }
    }

    /// A version of a project built by hand of `/m/src/a.ts` alone, as `heldProjects` sends it.
    fn held_a(id: u64, version: u64) -> Value {
        json!({ "id": id, "version": version, "tsConfigPath": "/m/tsconfig.json",
            "options": {}, "files": [{ "path": "/m/src/a.ts", "text": "export const a = 1\n" }],
            "disk": false })
    }

    #[test]
    fn elements_of_a_project_built_by_hand_are_judged_on_the_version_the_handle_was_sent() {
        // Finding 5616: a token asked of the elements of a rule over a project built by hand was
        // sent every file's text with each element, and the project read again each time. The
        // elements name its version; the handle reads the texts the host sent it once, and asks
        // again for a version it was not sent.
        let (plan, elements) = module_of_a();
        let named = json!({ "id": 3, "version": 7 });
        let call = held_test(&plan, &elements, &named);
        let mut kept = counting_its_own_rules();
        assert_eq!(
            kept.missing(&call),
            Some(named.clone()),
            "a version not sent"
        );
        kept.receive(Some(&json!([held_a(3, 7)])));
        assert_eq!(kept.missing(&call), None);
        let none = crate::reader::Matchers::none();
        let read = project_of(&call, &none, Some(&mut kept)).unwrap();
        let again = project_of(&call, &none, Some(&mut kept)).unwrap();
        assert!(
            Arc::ptr_eq(&read, &again),
            "read again for the next element"
        );
        assert!(matches!(
            super::judge_keeping(&call, None, &mut kept),
            Ok(super::Answer::Value(true))
        ));
        let other = json!({ "id": 3, "version": 8 });
        assert_eq!(
            kept.missing(&Call {
                held: Some(&other),
                ..call
            }),
            Some(other.clone()),
            "another version answered from this one"
        );
    }

    /// A project of one file that calls `JSON.parse` (findings 5617, 5646): its folder, the file,
    /// its tsconfig, and `call('JSON.parse')`'s plan and the call as an element of a view.
    fn json_parse_project(
        name: &str,
    ) -> (
        std::path::PathBuf,
        std::path::PathBuf,
        Vec<String>,
        Value,
        [Value; 1],
    ) {
        let dir = std::env::temp_dir().join(format!("eess-ts-{name}-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("tsconfig.json"), r#"{"include": ["src"]}"#).unwrap();
        let file = dir.join("src/a.ts");
        std::fs::write(&file, "export const v = JSON.parse('1')\n").unwrap();
        let tsconfig = vec![dir.join("tsconfig.json").to_string_lossy().into_owned()];
        let plan = json!({ "chain": [{ "name": "call", "from": "@nielspeter/eess-ts", "args": ["JSON.parse"] }] });
        let elements = [
            json!({ "node": { "kind": "CallExpression", "file": file.to_string_lossy(), "pos": 16, "start": 17, "end": 32, "line": 1 } }),
        ];
        (dir, file, tsconfig, plan, elements)
    }

    #[test]
    fn elements_of_a_version_a_link_keeps_are_judged_on_its_read_unsent() {
        // Finding 5692: a token asked inside a rule's call back is asked on the next handle, which
        // was sent the texts of the version the rule's link had just read, and read them again.
        // Named with its realm, a version a link keeps is judged on that link's read: not asked
        // for, not read again; a realm or a version no link keeps is asked for as before.
        let (plan, elements) = module_of_a();
        let sent = |realm: &str| {
            let mut sent = held_a(4, 2);
            sent["realm"] = json!(realm);
            sent
        };
        let named = json!({ "id": 4, "version": 2, "realm": "r5692" });
        let call = held_test(&plan, &elements, &named);
        let mut kept = counting_its_own_rules();
        assert_eq!(
            kept.missing(&call),
            Some(json!({ "id": 4, "version": 2 })),
            "no link keeps it yet"
        );
        let (_, link) = crate::held::Kept::read(sent("r5692")).unwrap();
        assert_eq!(kept.missing(&call), None, "a link keeps it");
        let none = crate::reader::Matchers::none();
        let read = project_of(&call, &none, Some(&mut kept)).unwrap();
        assert!(
            Arc::ptr_eq(&read, link.project.as_ref().unwrap()),
            "the link's read, not read again"
        );
        assert!(matches!(
            super::judge_keeping(&call, None, &mut kept),
            Ok(super::Answer::Value(true))
        ));
        // Another realm's version of the same number is not this one.
        let (_, other) = crate::held::Kept::read(sent("another realm")).unwrap();
        let fresh = counting_its_own_rules();
        let theirs = json!({ "id": 4, "version": 2, "realm": "a third realm" });
        assert!(
            fresh
                .missing(&Call {
                    held: Some(&theirs),
                    ..call
                })
                .is_some()
        );
        drop((link, other));
        assert!(
            fresh.missing(&call).is_some(),
            "no link keeps it once the link let it go"
        );
    }

    #[test]
    fn each_element_s_test_asked_at_once_is_its_own_request_s_answer() {
        // Finding 5647: a token asked of each element a rule's call back handed out was one request
        // per element. Asked of all of them at once, each answer is the one its own request gets
        // (with a host's checker, as the caller's request has); an element this engine does not
        // locate is not answered here (its own request declines it); a recipe that reads types is
        // answered for none, as its own request asks the host's checker.
        let module = |file: &str| json!({ "node": { "kind": "SourceFile", "file": file, "pos": 0, "start": 0, "end": 19, "line": 1 } });
        let elements = [
            module("/m/src/a.ts"),
            module("/m/src/b.ts"),
            module("/m/src/gone.ts"),
        ];
        let plan = json!({ "chain": [{ "name": "resideInFile", "from": "@nielspeter/eess-ts", "args": ["**/a.ts"] }] });
        let named = json!({ "id": 3, "version": 7 });
        let call = Call {
            method: "test",
            plan: &plan,
            elements: &elements,
            context: &Value::Null,
            tsconfig: &[],
            workspace: false,
            held: Some(&named),
            viewed: false,
        };
        let mut kept = counting_its_own_rules();
        kept.receive(Some(
            &json!([{ "id": 3, "version": 7, "tsConfigPath": "/m/tsconfig.json",
            "options": {}, "files": [
                { "path": "/m/src/a.ts", "text": "export const a = 1\n" },
                { "path": "/m/src/b.ts", "text": "export const b = 1\n" }],
            "disk": false }]),
        ));
        let each = super::test_each(&call, &mut kept).unwrap();
        let mut checker = |_: Value| -> Result<Value, String> { Err("not asked".to_string()) };
        let own: Vec<Option<bool>> = elements
            .iter()
            .map(|e| {
                let one = Call {
                    elements: std::slice::from_ref(e),
                    ..call
                };
                match super::judge_keeping(&one, Some(&mut checker), &mut kept) {
                    Ok(super::Answer::Value(b)) => Some(b),
                    Ok(other) => panic!("{other:?}"),
                    Err(_) => None,
                }
            })
            .collect();
        assert_eq!(each, own);
        assert_eq!(each, [Some(true), Some(false), None]);
        let typed = json!({ "chain": [{ "name": "haveReturnType", "from": "@nielspeter/eess-ts", "args": ["string"] }] });
        let functions = [
            json!({ "node": { "kind": "FunctionDeclaration", "file": "/m/src/a.ts", "name": "f", "line": 1 } }),
        ];
        let typed_each = super::test_each(
            &Call {
                plan: &typed,
                elements: &functions,
                ..call
            },
            &mut kept,
        );
        assert!(
            typed_each
                .as_ref()
                .is_err_and(|why| why.contains("reads types")),
            "{typed_each:?}"
        );
    }

    #[test]
    fn views_asked_of_a_recipe_with_matchers_keep_its_read_while_the_rules_is_the_same() {
        // Finding 5617: a matcher (a recipe that reads with matchers) asked of a rule's views read
        // the whole project again per element. The handle keeps the read made for it while the
        // rule's shared read is the one it was made beside; a new read of the rule's is read again.
        let (dir, file, tsconfig, plan, elements) = json_parse_project("5617");
        let configs = || tsconfig.to_vec();
        let rule = crate::loading::shared_of(configs(), false).unwrap();
        let call = viewed_call("matches", &plan, &elements, &tsconfig);
        let mut kept = counting_its_own_rules();
        let first = super::judge_keeping(&call, None, &mut kept);
        assert!(matches!(first, Ok(super::Answer::Value(true))), "{first:?}");
        let read = Arc::clone(&kept.reads.first().unwrap().read);
        assert!(super::judge_keeping(&call, None, &mut kept).is_ok());
        assert_eq!(kept.reads.len(), 1);
        assert!(Arc::ptr_eq(&read, &kept.reads[0].read), "read again");
        // The rule's project read again (a file changed): its views are of that read.
        std::fs::write(&file, "export const v = JSON.parse('12')\n").unwrap();
        drop(rule);
        let _rule = crate::loading::shared_of(configs(), false).unwrap();
        assert!(super::judge_keeping(&call, None, &mut kept).is_ok());
        assert_eq!(kept.reads.len(), 1);
        assert!(
            !Arc::ptr_eq(&read, &kept.reads[0].read),
            "judged beside an older read"
        );
        // The caller's own elements are read as they are now, never from what views kept.
        assert!(
            super::judge_keeping(
                &Call {
                    viewed: false,
                    ..call
                },
                None,
                &mut kept
            )
            .is_ok()
        );
        assert_eq!(kept.reads.len(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_read_kept_for_views_is_read_again_when_a_file_changed_on_the_disk() {
        // Finding 5646: where no link holds the rule's read (a rule read with matchers), the read a
        // handle keeps for views was used for a later rule's views though a file had changed. It
        // is checked against the disk once for each rule begun since: within a rule, its views
        // keep their read; after a file changed, a later rule's are read again. The shared read a
        // link holds is checked the same way.
        let (dir, file, tsconfig, plan, elements) = json_parse_project("5646");
        // Settled, so the read is kept for its own sake, never for being too new (bug 0716).
        crate::disk::settle();
        let call = viewed_call("matches", &plan, &elements, &tsconfig);
        let mut kept = counting_its_own_rules();
        assert!(super::judge_keeping(&call, None, &mut kept).is_ok());
        let read = Arc::clone(&kept.reads.first().unwrap().read);
        // A file changed while the rule's views are asked: they keep the read of the rule.
        std::fs::write(&file, "export const v = JSON.parse('123')\n").unwrap();
        assert!(super::judge_keeping(&call, None, &mut kept).is_ok());
        assert!(
            Arc::ptr_eq(&read, &kept.reads[0].read),
            "read again within a rule"
        );
        // A later rule: the changed file is read again for its views.
        a_rule_begins_on(&mut kept);
        assert!(super::judge_keeping(&call, None, &mut kept).is_ok());
        assert_eq!(kept.reads.len(), 1);
        assert!(
            !Arc::ptr_eq(&read, &kept.reads[0].read),
            "a later rule's views judged on a read of a file since changed"
        );
        // The shared read a link holds: checked when asked to, not handed out once a file changed.
        let configs = || tsconfig.to_vec();
        // The file the later rule read was written just before: settled, the read is kept.
        crate::disk::settle();
        let held = crate::loading::shared_of(configs(), false).unwrap();
        assert!(
            crate::loading::held_read(&tsconfig, false, true)
                .is_some_and(|r| Arc::ptr_eq(&r, &held))
        );
        std::fs::write(&file, "export const v = JSON.parse('1234')\n").unwrap();
        assert!(crate::loading::held_read(&tsconfig, false, true).is_none());
        assert!(crate::loading::held_read(&tsconfig, false, false).is_some());
        drop(held);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn utf16_offsets_become_byte_offsets() {
        assert_eq!(byte_offset("aé😀b", 0), Some(0));
        assert_eq!(byte_offset("aé😀b", 2), Some(3));
        // Inside the surrogate pair: no place in the text.
        assert_eq!(byte_offset("aé😀b", 3), None);
        assert_eq!(byte_offset("aé😀b", 4), Some(7));
        assert_eq!(byte_offset("aé😀b", 5), Some(8));
    }

    #[test]
    fn a_recipe_asked_again_is_judged_on_the_rule_it_was_read_into() {
        // Finding 5728: a token asked of one element read its recipe into a rule on every request
        // (11 to 47 µs). The handle keeps the rule while no rule begins; each answer is the one a
        // rule read afresh gives, a condition's words its own request's.
        let module = |file: &str| json!({ "node": { "kind": "SourceFile", "file": file, "pos": 0, "start": 0, "end": 19, "line": 1 } });
        let elements = [module("/m/src/a.ts"), module("/m/src/b.ts")];
        let named = json!({ "id": 9, "version": 1 });
        let sent = json!([{ "id": 9, "version": 1, "tsConfigPath": "/m/tsconfig.json",
            "options": {}, "files": [
                { "path": "/m/src/a.ts", "text": "export const a = 1\n" },
                { "path": "/m/src/b.ts", "text": "export const b = 1\n" }],
            "disk": false }]);
        let predicate = json!({ "chain": [{ "name": "resideInFile", "from": "@nielspeter/eess-ts", "args": ["**/a.ts"] }] });
        let condition =
            json!({ "chain": [{ "name": "notExist", "from": "@nielspeter/eess-ts", "args": [] }] });
        let contexts = [
            json!({ "rule": "first words" }),
            json!({ "rule": "second words", "because": "why" }),
        ];
        let mut kept = counting_its_own_rules();
        kept.receive(Some(&sent));
        let mut fresh = counting_its_own_rules();
        fresh.receive(Some(&sent));
        let answer = |kept: &mut super::ViewedRead, method, plan, element: &Value, context| {
            let call = Call {
                method,
                plan,
                elements: std::slice::from_ref(element),
                context,
                tsconfig: &[],
                workspace: false,
                held: Some(&named),
                viewed: false,
            };
            format!("{:?}", super::judge_keeping(&call, None, kept))
        };
        for round in 0..2 {
            for (element, context) in elements.iter().zip(&contexts) {
                for (method, plan) in [("test", &predicate), ("evaluate", &condition)] {
                    fresh.rules.clear();
                    let afresh = answer(&mut fresh, method, plan, element, context);
                    let again = answer(&mut kept, method, plan, element, context);
                    assert_eq!(again, afresh, "{method} round {round}");
                    assert!(!again.starts_with("Err"), "{again}");
                }
            }
        }
        assert_eq!(kept.rules.len(), 2, "one rule for each recipe");
        assert!(
            format!(
                "{:?}",
                answer(
                    &mut kept,
                    "evaluate",
                    &condition,
                    &elements[1],
                    &contexts[1]
                )
            )
            .contains("second words")
        );
        // A rule begun: what the recipe read is read again.
        a_rule_begins_on(&mut kept);
        let _ = answer(&mut kept, "test", &predicate, &elements[0], &contexts[0]);
        assert_eq!(kept.rules.len(), 1, "kept across a rule's beginning");
    }
}
