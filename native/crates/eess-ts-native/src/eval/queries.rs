//! What a test asks a builder without running it, natively: the builder-query seam
//! (`native/conformance/cases/queries/eess-ts/`). `builder.subjects()` lists the elements the
//! selector keeps, `builder.examinedUnits()` counts what the rule would examine. A query this engine
//! cannot answer is an error naming why; the runner declines it by that reason.
use std::collections::HashMap;

use serde_json::{Value, json};

use super::{Context, Rule, context_of, evaluate};
use crate::eval_rest::El;
use crate::project::{File, Project};

/// A position as TypeScript counts it: UTF-16 code units from the start of the text.
fn utf16(source: &str, byte: usize) -> usize {
    source.get(..byte).map_or(0, |s| s.encode_utf16().count())
}

/// Where a file's first token starts (`SourceFile.getStart()`): after leading white space, comments
/// and a `#!` line, which TypeScript reads as trivia.
pub(crate) fn first_token(source: &str) -> usize {
    let mut i = 0;
    if source.starts_with('\u{feff}') {
        i = 3;
    }
    if source[i..].starts_with("#!") {
        i += source[i..].find('\n').unwrap_or(source.len() - i);
    }
    loop {
        let rest = &source[i..];
        let Some(c) = rest.chars().next() else {
            return i;
        };
        if c.is_whitespace() || c == '\u{feff}' {
            i += c.len_utf8();
        } else if rest.starts_with("//") {
            i += rest
                .find(['\n', '\r', '\u{2028}', '\u{2029}'])
                .unwrap_or(rest.len());
        } else if let Some(body) = rest.strip_prefix("/*") {
            match body.find("*/") {
                Some(end) => i += end + 4,
                None => return source.len(),
            }
        } else {
            return i;
        }
    }
}

/// The 1-based line of a byte offset, counting line breaks as TypeScript does.
fn line_at(source: &str, byte: usize) -> usize {
    let head = source.get(..byte).unwrap_or(source);
    let mut line = 1;
    let mut chars = head.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if chars.peek() != Some(&'\n') {
                    line += 1;
                }
            }
            '\n' | '\u{2028}' | '\u{2029}' => line += 1,
            _ => {}
        }
    }
    line
}

/// A source file as the recorder writes a ts-morph `SourceFile` node.
pub fn source_file_node(file: &File) -> Value {
    let source = &file.facts.source;
    let start = first_token(source);
    json!({
        "$node": "SourceFile",
        "file": file.path,
        "start": utf16(source, start),
        "end": utf16(source, source.len()),
        "line": line_at(source, start),
    })
}

/// Why this engine does not answer a query on this rule: it is judged whole, across projects, by a
/// smell detector, or by a selection the queries do not read.
fn unread_shape(rule: &Rule) -> Option<&'static str> {
    if rule.whole.is_some() {
        Some("a rule judged whole (slices, a tsconfig)")
    } else if rule.cross.is_some() {
        Some("a rule across projects")
    } else if rule.siblings.is_some() || rule.duplicates.is_some() {
        Some("a smell detector")
    } else if rule.only.is_some() {
        Some("a rule restricted to given elements")
    } else {
        None
    }
}

fn modules<'p>(rule: &Rule, project: &'p Project, context: &Context) -> Vec<&'p File> {
    project
        .files
        .iter()
        .filter(|file| {
            context.kept(|| {
                rule.preds
                    .iter()
                    .all(|p| context.holds(p, file, El::Module))
            })
        })
        .collect()
}

/// The functions a `functions()` selector keeps, as the recorder writes an ArchFunction: what its
/// getters say (`getName()`, `getStartLineNumber()`, `isAsync()`, `isExported()`).
fn functions(rule: &Rule, project: &Project, context: &Context) -> Vec<Value> {
    let (of_subject, of_file): (Vec<&super::Pred>, Vec<&super::Pred>) =
        rule.preds.iter().partition(|p| super::reads_subject(p));
    let (methods, literals) = rule.fn_options;
    let mut out = Vec::new();
    for file in &project.files {
        if !of_file.iter().all(|p| context.holds(p, file, El::Module)) {
            continue;
        }
        for function in file
            .functions()
            .iter()
            .filter(|f| (methods || !f.member) && (literals || !f.objlit))
        {
            if context.kept(|| {
                of_subject
                    .iter()
                    .all(|p| context.holds_fn(p, file, function))
            }) {
                out.push(json!({ "$function": {
                    "name": function.name,
                    "line": function.line,
                    "async": function.is_async,
                    "exported": function.exported,
                } }));
            }
        }
    }
    out
}

/// `builder.subjects()`: the elements the selector keeps, in the project's order.
pub fn subjects(
    rule: &Rule,
    project: &Project,
    world: &crate::rest::World,
) -> Result<Value, String> {
    if let Some(shape) = unread_shape(rule) {
        return Err(format!("subjects() of {shape} is not ported"));
    }
    let context = context_of(project, world);
    if let Some(selection) = &rule.within {
        let listed = within_functions(rule, project, &context, selection);
        context.declined("subjects")?;
        return Ok(Value::Array(listed));
    }
    let listed = match rule.head.as_str() {
        "modules" => Ok(Value::Array(
            modules(rule, project, &context)
                .into_iter()
                .map(source_file_node)
                .collect(),
        )),
        "functions" => Ok(Value::Array(functions(rule, project, &context))),
        "classes" => classes(rule, project, &context).map(Value::Array),
        "calls" => Ok(Value::Array(selected_calls(rule, project, &context))),
        "jsxElements" => Ok(Value::Array(
            picked(rule, project, &context, |f| f.facts.rest.jsx.len(), El::Jsx)
                .into_iter()
                .flat_map(|(file, picks)| {
                    picks
                        .into_iter()
                        .map(move |i| jsx_node(file, &file.facts.rest.jsx[i]))
                })
                .collect(),
        )),
        "types" => {
            if picked(
                rule,
                project,
                &context,
                |f| f.facts.rest.types.len(),
                El::Type,
            )
            .is_empty()
            {
                Ok(Value::Array(Vec::new()))
            } else {
                Err("subjects() of a types() builder that selects a type is not ported (its elements' spans are not read)".to_string())
            }
        }
        other => Err(format!(
            "subjects() of a {other}() builder is not ported (its elements' spans are not read)"
        )),
    };
    // A subject kept on a type read TypeScript's checker has not answered is no answer (finding
    // 5815).
    context.declined("subjects")?;
    listed
}

/// An `ArchCall` as the recorder writes one: its node's kind, file, span and line, its name, and
/// the object and method it names.
pub fn call_node(file: &File, call: &crate::calls::CallFact) -> Value {
    let source = &file.facts.source;
    let mut value = json!({
        "$call": "CallExpression",
        "file": file.path,
        "start": utf16(source, call.start as usize),
        "end": utf16(source, call.end as usize),
        "line": call.line,
        "name": call.name(source),
        "method": call.method(source),
    });
    if let (Some(object), Some(o)) = (call.object(source), value.as_object_mut()) {
        o.insert("object".to_string(), Value::String(object.to_string()));
    }
    value
}

/// An `ArchJsxElement` as the recorder writes one: its node's kind, file, span and line, its tag.
fn jsx_node(file: &File, jsx: &crate::rest::JsxFact) -> Value {
    let source = &file.facts.source;
    json!({
        "$jsx": if jsx.self_closing { "JsxSelfClosingElement" } else { "JsxElement" },
        "file": file.path,
        "start": utf16(source, jsx.start as usize),
        "end": utf16(source, jsx.end as usize),
        "line": jsx.line,
        "name": jsx.name,
    })
}

/// The calls a `calls()` selector keeps, in the project's order (as `subjects_of` selects them).
fn selected_calls(rule: &Rule, project: &Project, context: &Context) -> Vec<Value> {
    let (of_subject, of_file): (Vec<&super::Pred>, Vec<&super::Pred>) =
        rule.preds.iter().partition(|p| super::reads_subject(p));
    let mut out = Vec::new();
    for file in &project.files {
        if !of_file.iter().all(|p| context.holds(p, file, El::Module)) {
            continue;
        }
        for call in
            file.facts.call_list.iter().filter(|c| {
                context.kept(|| of_subject.iter().all(|p| context.holds_call(p, file, c)))
            })
        {
            out.push(call_node(file, call));
        }
    }
    out
}

/// The elements of one kind the selector keeps, file by file: their indices among the file's.
fn picked<'p>(
    rule: &Rule,
    project: &'p Project,
    context: &Context,
    count: impl Fn(&File) -> usize,
    element: impl Fn(usize) -> El,
) -> Vec<(&'p File, Vec<usize>)> {
    project
        .files
        .iter()
        .filter_map(|file| {
            let picks: Vec<usize> = (0..count(file))
                .filter(|&i| {
                    context.kept(|| {
                        rule.preds
                            .iter()
                            .all(|p| context.holds(p, file, element(i)))
                    })
                })
                .collect();
            (!picks.is_empty()).then_some((file, picks))
        })
        .collect()
}

/// The classes a `classes()` selector keeps, as the recorder writes a `ClassDeclaration`: each is
/// found in its file's tree among the classes the reader read, in the same order.
fn classes(rule: &Rule, project: &Project, context: &Context) -> Result<Vec<Value>, String> {
    let mut out = Vec::new();
    for (file, picks) in picked(rule, project, context, |f| f.facts.classes.len(), El::Class) {
        let source = &file.facts.source;
        let nodes = crate::element_at::class_declarations(&file.path, source)?;
        if nodes.len() != file.facts.classes.len() {
            return Err(format!(
                "{} holds {} class declarations in its tree and {} in its facts",
                file.path,
                nodes.len(),
                file.facts.classes.len()
            ));
        }
        for i in picks {
            let node = &nodes[i];
            let start = node.start as usize;
            let line = line_at(source, start);
            if line != file.facts.classes[i].line as usize {
                return Err(format!(
                    "the class at line {line} of {} is not the one the facts hold",
                    file.path
                ));
            }
            let mut value = json!({
                "$node": node.kind,
                "file": file.path,
                "start": utf16(source, start),
                "end": utf16(source, node.end as usize),
                "line": line,
            });
            if let (Some(name), Some(o)) = (&node.name, value.as_object_mut()) {
                o.insert("name".to_string(), Value::String(name.clone()));
            }
            out.push(value);
        }
    }
    Ok(out)
}

/// `within(calls(p)…).functions()…`: the functions handed to the calls the selection keeps, call
/// by call, that the function predicates keep.
fn within_functions(
    rule: &Rule,
    project: &Project,
    context: &Context,
    selection: &[super::Pred],
) -> Vec<Value> {
    let (call_subject, call_file): (Vec<&super::Pred>, Vec<&super::Pred>) =
        selection.iter().partition(|p| super::reads_subject(p));
    let (of_subject, of_file): (Vec<&super::Pred>, Vec<&super::Pred>) =
        rule.preds.iter().partition(|p| super::reads_subject(p));
    let mut out = Vec::new();
    for file in &project.files {
        // The file's own predicates first, as `evaluate`'s selection asks them: a file they leave
        // out is not read for the rule's matchers to list its callbacks (finding 4542).
        if !call_file.iter().all(|p| context.holds(p, file, El::Module))
            || !of_file.iter().all(|p| context.holds(p, file, El::Module))
            || file.callbacks().is_empty()
        {
            continue;
        }
        for call in file.facts.call_list.iter().filter(|call| {
            call_subject
                .iter()
                .all(|p| context.holds_call(p, file, call))
        }) {
            for callback in file
                .callbacks()
                .iter()
                .filter(|c| c.call == (call.start, call.end))
                .filter(|c| {
                    context.kept(|| {
                        of_subject
                            .iter()
                            .all(|p| context.holds_fn(p, file, &c.function))
                    })
                })
            {
                let function = &callback.function;
                out.push(json!({ "$function": {
                    "name": function.name,
                    "line": function.line,
                    "async": function.is_async,
                    "exported": function.exported,
                } }));
            }
        }
    }
    out
}

/// `builder.examinedUnits()`: what the rule's receipt would count, without running its gates. A rule
/// with a condition is judged and its receipt read; a selection with none is counted.
pub fn examined_units(
    rule: &Rule,
    project: &Project,
    world: &crate::rest::World,
    unused: &HashMap<String, Vec<(String, u32)>>,
) -> Result<i64, String> {
    // A slice rule: `SliceRuleBuilder.examinedUnits()`, the slices that hold a file, whether or not
    // the rule has a condition (finding 2402).
    if rule.whole.is_some()
        && let Some((_, examined)) =
            crate::eval_rest::slices_read(&context_of(project, world), rule)
    {
        return Ok(examined as i64);
    }
    // `CrossProjectBuilder.examinedUnits()`: the keys of both sides, materialized (finding 4675).
    if let Some(cross) = &rule.cross {
        let own = super::diagnose::Target {
            key: "",
            project,
            world,
            unused,
        };
        return super::diagnose::cross_examined(rule, cross, &own).map(|n| n as i64);
    }
    // `InconsistentSiblingsBuilder.examinedUnits()`: the sibling files it groups, none when its
    // `inFolder()` globs match no file (finding 4675).
    if let Some(siblings) = &rule.siblings {
        return crate::smells::examined(&context_of(project, world), siblings).map(|n| n as i64);
    }
    // A tsconfig rule (the other rule judged whole) is read off its receipt: the compiler options
    // it requires.
    let judged_whole = rule.duplicates.is_some() || rule.siblings.is_some() || rule.whole.is_some();
    if !judged_whole && let Some(shape) = unread_shape(rule) {
        return Err(format!("examinedUnits() of {shape} is not ported"));
    }
    if judged_whole || !rule.conds.is_empty() {
        if let Some(reason) = super::cannot_judge(rule, project, world) {
            return Err(reason);
        }
        // A judgement that stops to have a type read (finding 5815) or a predicate written by hand
        // (finding 5851) answered counts nothing yet: where the rule still waits on one, its
        // judgement is asked first whether it reaches it.
        if let Some(read) = super::unanswered_stop(rule, project, world, unused) {
            return Err(super::unanswered_decline("examinedUnits", &read));
        }
        // Only the receipt's evidence is read: what the run would write, which the working
        // directory and colour shape, is dropped.
        let mut session = eess_kernel::Session::new(String::new());
        let outcome = evaluate(rule, project, world, unused, &mut session);
        return outcome
            .receipt
            .evidence
            .map(|e| e.examined)
            .ok_or_else(|| "the receipt carries no evidence".to_string());
    }
    // A schema rule: `selected().length`, the elements its predicates kept.
    if let Some(selected) = crate::graphql::schema_selected(rule) {
        return Ok(selected as i64);
    }
    let context = context_of(project, world);
    let counted = match rule.head.as_str() {
        "modules" => modules(rule, project, &context).len() as i64,
        "classes" | "functions" | "calls" => {
            super::subjects_of(rule, project, &context).len() as i64
        }
        other => {
            return Err(format!(
                "examinedUnits() of a {other}() selection with no condition is not ported"
            ));
        }
    };
    // A subject counted on a type read TypeScript's checker has not answered is no count (finding
    // 5815).
    context.declined("examinedUnits")?;
    Ok(counted)
}

/// Where the assertion gate's finding points: every gate that says "this rule asserts nothing"
/// (a selection with no condition, a slice or tsconfig rule with none, a crossProject or a smell
/// detector with nothing to look for) cites it, and nothing else does.
const ASSERT_SOMETHING: &str = "#a-rule-must-assert-something";

/// `builder.assertionAdvice()`: what the assertion gate tells this rule, or `None` when it asserts
/// something (`builder.assertsSomething()` is whether this is `None`). Read off the gate's own
/// finding, which comes before anything else is looked at.
pub fn assertion_advice(
    rule: &Rule,
    project: &Project,
    world: &crate::rest::World,
    unused: &HashMap<String, Vec<(String, u32)>>,
) -> Result<Option<String>, String> {
    if let Some(shape) = unread_shape(rule)
        && rule.siblings.is_none()
        && rule.cross.is_none()
        && rule.whole.is_none()
    {
        return Err(format!("assertionAdvice() of {shape} is not ported"));
    }
    let counted = std::cell::Cell::new(super::Counted::default());
    let found = super::judge(rule, project, world, unused, &counted);
    let suffix = format!(" {}", eess_kernel::violation::UNSUPPRESSABLE);
    Ok(found
        .first()
        .filter(|f| {
            f.kind == "configuration"
                && f.docs
                    .as_deref()
                    .is_some_and(|d| d.ends_with(ASSERT_SOMETHING))
        })
        .map(|f| {
            f.message
                .strip_suffix(&suffix)
                .unwrap_or(&f.message)
                .to_string()
        }))
}

/// `builder.assertionAdvice()` as the builder's class words it, whether or not the rule asserts
/// (finding 5330): eess-ts's method is the text for the state "asserts nothing", which the gate
/// reads only of a rule in that state, and a caller may ask of any rule.
pub fn class_assertion_advice(rule: &Rule) -> String {
    use crate::eval_rest::Whole;
    if let Some(advice) = crate::graphql::assertion_advice(rule) {
        return advice;
    }
    if let Some(cross) = &rule.cross {
        return crate::cross_project::advice(cross);
    }
    if rule.siblings.is_some() {
        return super::judge::NO_PATTERN.to_string();
    }
    match &rule.whole {
        Some(Whole::Slices { .. }) => crate::eval_rest::SLICES_ADVICE.to_string(),
        Some(Whole::Tsconfig { .. }) => crate::eval_rest::TSCONFIG_ADVICE.to_string(),
        // `crossLayer(…)…`'s `PairFinalBuilder` and `smells.duplicateBodies()` keep
        // `TerminalBuilder`'s own.
        Some(Whole::CrossLayer { .. }) => crate::outside::TERMINAL_ADVICE.to_string(),
        None if rule.duplicates.is_some() => crate::outside::TERMINAL_ADVICE.to_string(),
        // A `RuleBuilder`'s `assertionAdviceOf(this.asDeclared())`.
        None => crate::outside::assertion_advice_of(
            rule.reached_should,
            &rule.misplaced,
            rule.conds.len(),
        ),
    }
}

/// `resolveByDefinition(project, definition)`: each named slice and the files its glob takes, a file
/// going to the first slice whose glob matches it.
pub fn resolve_by_definition(
    project: &Project,
    world: &crate::rest::World,
    definition: &[(String, String)],
) -> Value {
    slices_of(
        project,
        world,
        &crate::eval_rest::Discovery::Assigned(definition.to_vec()),
    )
}

/// `resolveByMatching(project, glob)`: the slices `slices(p).matching(glob)` discovers, each named
/// by the folder (or file) under the glob's literal prefix, with its files.
pub fn resolve_by_matching(project: &Project, world: &crate::rest::World, glob: &str) -> Value {
    slices_of(
        project,
        world,
        &crate::eval_rest::Discovery::Matching(glob.to_string()),
    )
}

fn slices_of(
    project: &Project,
    world: &crate::rest::World,
    discovery: &crate::eval_rest::Discovery,
) -> Value {
    let context = context_of(project, world);
    Value::Array(
        crate::eval_rest::resolve_slices(&context, discovery)
            .into_iter()
            .map(|slice| {
                json!({
                    "name": slice.name,
                    "files": slice.files.into_iter().map(source_file_node).collect::<Vec<_>>(),
                })
            })
            .collect(),
    )
}

/// `builder.inertAdvice()` of an inconsistent-siblings detector: what it is told when no folder can
/// reach a majority today, or `""`.
pub fn inert_advice(
    rule: &Rule,
    project: &Project,
    world: &crate::rest::World,
) -> Result<Value, String> {
    let siblings = rule
        .siblings
        .as_ref()
        .ok_or("inertAdvice() of a rule that is not an inconsistentSiblings() detector")?;
    let context = context_of(project, world);
    crate::smells::inert_advice(&context, rule, siblings).map(Value::String)
}

/// `builder.assertsCardinality()`: a rule whose every condition asserts how many subjects there
/// are (`notExist()`); a rule judged whole or a smell detector asserts no cardinality.
pub fn asserts_cardinality(rule: &Rule) -> Result<bool, String> {
    // `CorrespondenceBuilder` keeps `TerminalBuilder.assertsCardinality()`'s `false` (finding 5206).
    if rule.cross.is_some() {
        return Ok(false);
    }
    // A `GraphqlRuleBuilder` does not override `assertsCardinality()`, which is `false`.
    if rule.whole.is_some()
        || rule.siblings.is_some()
        || rule.duplicates.is_some()
        || rule.graphql.is_some()
    {
        return Ok(false);
    }
    let mut cardinal = !rule.conds.is_empty();
    for cond in &rule.conds {
        cardinal &= match cond {
            super::Cond::NotExist
            | super::Cond::Call(crate::calls::CallCond::NotExist, _)
            | super::Cond::Node(crate::fn_eval::NodeCond::NotExist) => true,
            super::Cond::Rest(r) => r.asserts_cardinality(),
            // eess-ts's functions `notExist()` is marked (`marksAssertsCardinality`), no other
            // functions condition is.
            super::Cond::Fn(f) => matches!(
                f,
                crate::fn_eval::FnCond::NotExist
                    | crate::fn_eval::FnCond::Node(crate::fn_eval::NodeCond::NotExist)
            ),
            _ => false,
        };
    }
    Ok(cardinal)
}

/// `builder.declaresEmpty()`: `.expectEmpty()` was declared; for a crossProject() rule, every side
/// was declared empty (and there is at least one side); for a crossLayer() rule, each pair has a layer
/// that is declared missing.
pub fn declares_empty(rule: &Rule) -> bool {
    match &rule.cross {
        Some(cross) => {
            !cross.sides.is_empty()
                && cross
                    .sides
                    .iter()
                    .all(|(name, _)| cross.expect_empty.contains(name))
        }
        None => rule.expect_empty || super::missing::compares_nothing(rule),
    }
}

// ─── globs(): the globs a rule declares ─────────────────────────────────────

/// One declared glob: its text, `GlobKind`, and `GlobBase` where the declaration gives one.
fn glob_site(glob: &str, kind: &str, base: Option<&str>) -> Value {
    let mut site = json!({ "glob": glob, "kind": kind });
    if let (Some(base), Some(o)) = (base, site.as_object_mut()) {
        o.insert("base".to_string(), Value::String(base.to_string()));
    }
    site
}

/// `globAnyOf(globs, kind, base)`
fn any_of(globs: &[&str], kind: &str, base: Option<&str>) -> Value {
    json!({ "op": "any", "children": globs.iter().map(|g| glob_site(g, kind, base)).collect::<Vec<_>>() })
}

/// `isProjectRelative(glob) ? 'normalized' : 'absolute'`
fn path_base(glob: &str) -> &'static str {
    if crate::glob_eval::is_project_relative(glob) {
        "normalized"
    } else {
        "absolute"
    }
}

/// `negateGlobs`: `op` inverted, each site's polarity flipped, down the tree.
fn negate_globs(tree: &Value) -> Value {
    match tree.as_object() {
        Some(o) if o.contains_key("op") => json!({
            "op": if o["op"] == "all" { "any" } else { "all" },
            "children": o["children"].as_array().map(|c| c.iter().map(negate_globs).collect::<Vec<_>>()),
        }),
        Some(o) if o.contains_key("opaque") => tree.clone(),
        Some(o) => {
            let mut leaf = o.clone();
            let positive = o
                .get("polarity")
                .and_then(Value::as_str)
                .unwrap_or("positive")
                == "positive";
            leaf.insert(
                "polarity".to_string(),
                Value::String(if positive { "negative" } else { "positive" }.to_string()),
            );
            Value::Object(leaf)
        }
        None => tree.clone(),
    }
}

/// The globs one predicate or condition step declares (`predicate.globs`), or `None`.
pub(crate) fn declared_globs(step: &Value) -> Option<Value> {
    let a = super::args(step);
    let text = |i: usize| a.get(i).and_then(Value::as_str);
    let inner = |v: &Value| -> Option<Value> {
        match super::steps(v).and_then(|c| c.first()) {
            Some(first) => declared_globs(first),
            // A predicate or condition written as an object carries its own `globs`.
            None => v.get("globs").filter(|g| g.is_object()).cloned(),
        }
    };
    match super::name(step) {
        "resideInFile" | "havePathMatching" | "conditionResideInFile" => {
            text(0).map(|g| any_of(&[g], "file-path", Some(path_base(g))))
        }
        "resideInFolder" | "conditionResideInFolder" => {
            text(0).map(|g| any_of(&[g], "parent-dir", Some(path_base(g))))
        }
        "importFrom"
        | "importFromWithOptions"
        | "notImportFrom"
        | "notImportFromWithOptions"
        | "predicateNotImportFrom"
        | "conditionNotImportFrom"
        | "onlyImportFrom"
        | "onlyImportFromWithOptions"
        | "onlyHaveTypeImportsFrom"
        | "dependOn" => {
            let (globs, _) = super::glob_args(a);
            let globs: Vec<&str> = globs.iter().map(String::as_str).collect();
            Some(any_of(&globs, "import-target", None))
        }
        "onlyBeImportedVia" => {
            let (globs, _) = super::glob_args(a);
            let globs: Vec<&str> = globs.iter().map(String::as_str).collect();
            Some(any_of(&globs, "file-path", None))
        }
        "withStringArg" => text(1).map(|g| any_of(&[g], "literal", None)),
        "not" => a.first().and_then(inner).map(|t| negate_globs(&t)),
        "and" | "or" if !a.is_empty() => Some(json!({
            "op": if super::name(step) == "and" { "all" } else { "any" },
            "children": a.iter().map(|part| inner(part).unwrap_or(json!({ "opaque": true }))).collect::<Vec<_>>(),
        })),
        "satisfy" | "withCondition" | "withPredicate" => a.first().and_then(inner),
        _ => None,
    }
}

/// `countDeclaredGlobs`
fn count_sites(tree: &Value) -> usize {
    match tree.as_object() {
        Some(o) if o.contains_key("op") => o["children"]
            .as_array()
            .map_or(0, |c| c.iter().map(count_sites).sum()),
        Some(o) if o.contains_key("opaque") => 0,
        Some(_) => 1,
        None => 0,
    }
}

/// `stampGlobs(tree, position, origin)`: each site told where it sits and what declared it.
fn stamp_globs(tree: &Value, position: &str, origin: &dyn Fn(&str) -> String) -> Value {
    match tree.as_object() {
        Some(o) if o.contains_key("op") => json!({
            "op": o["op"],
            "children": o["children"].as_array().map(|c| c.iter().map(|x| stamp_globs(x, position, origin)).collect::<Vec<_>>()),
        }),
        Some(o) if o.contains_key("opaque") => tree.clone(),
        Some(o) => {
            let mut leaf = o.clone();
            leaf.insert("position".to_string(), Value::String(position.to_string()));
            let glob = o.get("glob").and_then(Value::as_str).unwrap_or_default();
            leaf.insert("origin".to_string(), Value::String(origin(glob)));
            Value::Object(leaf)
        }
        None => tree.clone(),
    }
}

/// `stampGlobs` with `describeOrigin`: the description, and the glob when it names several.
fn stamped(tree: &Value, position: &str, description: &str) -> Value {
    let count = count_sites(tree);
    stamp_globs(tree, position, &|glob| {
        if count > 1 {
            format!("{description} (\"{glob}\")")
        } else {
            description.to_string()
        }
    })
}

/// `declaredGlobsOf(predicates, conditions)` over a subject-by-subject chain: the steps read as
/// the engine reads them, each predicate's and condition's globs stamped with its own words.
fn chain_globs(head: &str, chain: &[Value], conditions: &[String]) -> Result<Vec<Value>, String> {
    let (mut selectors, mut asserted) = (Vec::new(), Vec::new());
    let mut judging = false;
    let mut next_condition = conditions.iter();
    for step in chain {
        match super::name(step) {
            "that" => judging = false,
            "should" | "andShould" => judging = true,
            "and" if super::args(step).is_empty() => {}
            "because" | "expectNonEmpty" | "expectEmpty" | "expectMissing" | "asSeverity"
            | "excluding" | "expectAllExcluded" | "rule" | "identifiedByArg" => {}
            method if judging && !super::predicate_only(head, method) => {
                let words = next_condition
                    .next()
                    .ok_or("more condition steps than the rule's conditions")?;
                if let Some(tree) = declared_globs(step) {
                    asserted.push(stamped(&tree, "condition", words));
                }
            }
            _ => {
                let (_, words) = super::pred_of(head, step)?;
                if let Some(tree) = declared_globs(step) {
                    // A step's `originLabel` names each of its sites as it is (finding 5645).
                    selectors.push(match crate::vacuity::origin_label(step) {
                        Some(label) => stamp_globs(&tree, "selector", &|_| label.clone()),
                        None => stamped(&tree, "selector", &words),
                    });
                }
            }
        }
    }
    selectors.extend(asserted);
    Ok(selectors)
}

/// The tree of the glob of the layer `name`, whose one site says so where `rule` declares that layer missing: that nothing meets
/// it is then as it should be.
fn of_layer(rule: &Rule, name: &str, mut tree: Value) -> Value {
    if rule.says_missing(name) {
        tree["children"][0]["declaredMissing"] = Value::Bool(true);
    }
    tree
}

/// `builder.globs()`: every glob the rule declares, as a tree per declaration, each site with its
/// kind, base, position (`selector`, `condition`, `discovery`, `exclusion`) and origin.
pub fn globs(rule: &Rule, plan: &Value) -> Result<Value, String> {
    let plan = super::canonical(plan);
    if let Some(trees) = crate::graphql::globs(&plan) {
        return Ok(Value::Array(trees));
    }
    let chain = super::steps(&plan).ok_or("not a chain")?;
    let head = chain.first().ok_or("an empty chain")?;
    let rest = |from: usize| chain.get(from..).unwrap_or_default();
    let trees: Vec<Value> = match super::name(head) {
        "modules" | "classes" | "functions" | "calls" | "types" | "jsxElements" => {
            chain_globs(super::name(head), rest(1), rule.words().1)?
        }
        "within" => {
            // `[...callSelection.globs(), ...super.globs()]`: the call selection's, then the rule's.
            let selection = super::args(head)
                .first()
                .and_then(super::steps)
                .ok_or("within() of no selection")?;
            let mut trees = chain_globs("calls", selection.get(1..).unwrap_or_default(), &[])?;
            let own = rest(1);
            let at = own
                .iter()
                .position(|s| super::name(s) == "functions")
                .ok_or("within() with no functions()")?;
            trees.extend(chain_globs(
                "functions",
                own.get(at + 1..).unwrap_or_default(),
                rule.words().1,
            )?);
            trees
        }
        "slices" => {
            let mut trees = Vec::new();
            for step in rest(1) {
                match super::name(step) {
                    "matching" => {
                        let authored = super::args(step)
                            .first()
                            .and_then(Value::as_str)
                            .ok_or("matching() takes a glob")?;
                        let (full, prefix) = crate::eval_rest::matching_glob(authored);
                        let glob = if prefix.is_empty() {
                            "**/\u{0}never-matches".to_string()
                        } else {
                            full
                        };
                        trees.push(stamp_globs(
                            &any_of(&[&glob], "file-path", None),
                            "discovery",
                            &|_| format!("matching(\"{authored}\")"),
                        ));
                    }
                    "assignedFrom" => {
                        let entries = super::args(step)
                            .first()
                            .and_then(Value::as_object)
                            .ok_or("assignedFrom() takes an object")?;
                        for (name, glob) in entries {
                            let glob = glob.as_str().ok_or("a slice glob that is not text")?;
                            let tree = stamp_globs(
                                &any_of(&[glob], "file-path", Some(path_base(glob))),
                                "discovery",
                                &|g| format!("assignedFrom({{ {name}: \"{g}\" }})"),
                            );
                            trees.push(of_layer(rule, name, tree));
                        }
                    }
                    _ => {}
                }
            }
            trees
        }
        "crossLayer" => rest(1)
            .iter()
            .filter(|s| super::name(s) == "layer")
            .map(|s| {
                let a = super::args(s);
                let (name, glob) = (
                    a.first()
                        .and_then(Value::as_str)
                        .ok_or("layer() takes a name")?,
                    a.get(1)
                        .and_then(Value::as_str)
                        .ok_or("layer() takes a glob")?,
                );
                let tree = stamp_globs(
                    &any_of(&[glob], "file-path", Some(path_base(glob))),
                    "discovery",
                    &|g| format!("layer(\"{name}\", \"{g}\")"),
                );
                Ok(of_layer(rule, name, tree))
            })
            .collect::<Result<_, String>>()?,
        "smells" => {
            let steps = rest(2);
            let text_args = |method: &str| -> Vec<String> {
                steps
                    .iter()
                    .filter(|s| super::name(s) == method)
                    .flat_map(|s| super::glob_args(super::args(s)).0)
                    .collect()
            };
            let folders = text_args("inFolder");
            let mut trees = Vec::new();
            if !folders.is_empty() {
                let base = if folders
                    .iter()
                    .all(|g| crate::glob_eval::is_project_relative(g))
                {
                    "normalized"
                } else {
                    "absolute"
                };
                let globs: Vec<&str> = folders.iter().map(String::as_str).collect();
                trees.push(stamp_globs(
                    &any_of(&globs, "file-path", Some(base)),
                    "discovery",
                    &|g| format!("inFolder(\"{g}\")"),
                ));
            }
            for glob in text_args("ignorePaths") {
                trees.push(stamp_globs(
                    &any_of(&[&glob], "file-path", None),
                    "exclusion",
                    &|g| format!("ignorePaths(\"{g}\")"),
                ));
            }
            trees
        }
        // `CorrespondenceBuilder` keeps `TerminalBuilder.globs()`'s empty default (finding 5206).
        "tsconfig" | "crossProject" => Vec::new(),
        other => return Err(format!("globs() of a {other}() rule is not ported")),
    };
    Ok(Value::Array(trees))
}

/// `ruleDescriptionOf(predicates, conditions)`: `that …` and `should …`, each only when there is
/// one (a rule with no condition says no `should`, which the check gate's sentence does).
pub(crate) fn description_of(rule: &Rule) -> String {
    let (selecting, asserting) = rule.words();
    let mut parts = Vec::new();
    if !selecting.is_empty() {
        parts.push(format!("that {}", selecting.join(" and ")));
    }
    if !asserting.is_empty() {
        parts.push(format!("should {}", asserting.join(" and ")));
    }
    parts.join(" ")
}

/// `buildImperative`: a rule of one condition as an instruction, `Do NOT …` for a negative one,
/// scoped by its predicates; any other rule is its own description.
fn imperative_of(rule: &Rule) -> String {
    let (selecting, asserting) = rule.words();
    imperative_from(selecting, asserting, &description_of(rule))
}

/// `buildImperative(declared)` (`rule-declaration.ts`) over a rule's words: `selecting`, its
/// predicates' descriptions; `asserting`, its conditions'; `described`, its sentence
/// (`buildRuleDescription`).
pub(crate) fn imperative_from(
    selecting: &[String],
    asserting: &[String],
    described: &str,
) -> String {
    let [only] = asserting else {
        return if described.is_empty() {
            "Follow the architecture rule.".to_string()
        } else {
            described.to_string()
        };
    };
    // `/^(not|no)\b/i`, then `/^(not|no)\s+/i` taken off.
    let word = only
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .next()
        .unwrap_or_default();
    let negative = word.eq_ignore_ascii_case("not") || word.eq_ignore_ascii_case("no");
    let body = if negative
        && only[word.len()..]
            .chars()
            .next()
            .is_some_and(char::is_whitespace)
    {
        only[word.len()..].trim_start()
    } else {
        only.as_str()
    };
    let scope = selecting.join(" and ");
    let suffix = if scope.is_empty() {
        String::new()
    } else {
        format!(" (in code that {scope})")
    };
    format!(
        "{} {body}{suffix}",
        if negative { "Do NOT" } else { "MUST" }
    )
}

/// `describeRule()`'s answer of a rule named `name`: the rest as the base declaration's, the
/// instruction the one the rule declares, else its reason.
pub(crate) fn described_as(rule: &Rule, name: &str, id: Option<&str>) -> Value {
    json!({
        "rule": name,
        "id": id,
        "because": rule.because,
        "suggestion": rule.suggestion,
        "docs": rule.docs,
        "imperative": rule.imperative.clone().or_else(|| rule.because.clone()),
    })
}

/// `builder.describeRule()`: the rule as a sentence, its metadata, and the instruction an agent is
/// given. `id` is what `.rule({ id })` declared. A rule read subject by subject is described by
/// its predicates and conditions; a slice rule by its id (its own sentence names the slices found,
/// which only a run knows), with its reason as the instruction.
/// `builder.describeRule()` asked of a rule over its project: an id-less slice rule names the
/// slices its discovery finds in the project (`slices [a, b] should …`, `buildRuleDescription`), which
/// [`describe_rule`] cannot without one; every other rule is [`describe_rule`]'s.
pub fn describe_rule_over(
    rule: &Rule,
    id: Option<&str>,
    project: &Project,
    world: &crate::rest::World,
) -> Result<Value, String> {
    let described = describe_rule(rule, id)?;
    if id.is_some() {
        return Ok(described);
    }
    match crate::eval_rest::slices_read(&context_of(project, world), rule) {
        Some((sentence, _)) => {
            let mut described = described;
            described["rule"] = Value::String(sentence);
            Ok(described)
        }
        None => Ok(described),
    }
}

pub fn describe_rule(rule: &Rule, id: Option<&str>) -> Result<Value, String> {
    let mut described = description(rule, id)?;
    // What it declares missing, so that a reader knows that nothing is there (plan 1248).
    if !rule.missing.is_empty() {
        let missing = rule.missing.iter().map(|missing| missing.text.as_str());
        described["declaredMissing"] = missing.collect();
    }
    Ok(described)
}

/// [`describe_rule`], but for what the rule declares missing.
fn description(rule: &Rule, id: Option<&str>) -> Result<Value, String> {
    if let Some(described) = crate::graphql::describe_rule(rule, id) {
        return Ok(described);
    }
    // `CorrespondenceBuilder.describeRule()`: named by its id, else by its sides
    // (`crossProject [a <-> b]`, plain `crossProject` with none), the rest the base declaration's
    // (finding 5206).
    if let Some(cross) = &rule.cross {
        let sides: Vec<&str> = cross.sides.iter().map(|(name, _)| name.as_str()).collect();
        let named = if sides.is_empty() {
            "crossProject".to_string()
        } else {
            format!("crossProject [{}]", sides.join(" <-> "))
        };
        return Ok(described_as(rule, id.unwrap_or(&named), id));
    }
    // A smell detector, a tsconfig() or slice rule overrides only `rule` of
    // `TerminalBuilder.describeRule()` (finding 5203): its id, else the sentence the builder writes of
    // itself (a slice rule's: its predicates and conditions); the instruction falls back to the reason.
    // A crossLayer() rule overrides nothing: its id, else `unnamed`, the name `eval::described`
    // gives its gates (findings 5514 and 5562); `id` is the declared one here, where a facts
    // request's rule carries the request's own.
    let own = match &rule.whole {
        _ if rule.siblings.is_some() || rule.duplicates.is_some() => Some(rule.sentence.clone()),
        Some(crate::eval_rest::Whole::Slices { .. }) if id.is_none() => Some(description_of(rule)),
        Some(crate::eval_rest::Whole::Slices { .. }) | None => None,
        Some(crate::eval_rest::Whole::CrossLayer { .. }) => Some(crate::eval::UNNAMED.to_string()),
        Some(_) => Some(rule.sentence.clone()),
    };
    if let Some(sentence) = own {
        return Ok(described_as(rule, id.unwrap_or(&sentence), id));
    }
    let (sentence, fallback) = match (&rule.whole, id) {
        (Some(_), Some(id)) => (id.to_string(), rule.because.clone()),
        _ => (description_of(rule), Some(imperative_of(rule))),
    };
    Ok(json!({
        "rule": sentence,
        "id": id,
        "because": rule.because,
        "suggestion": rule.suggestion,
        "docs": rule.docs,
        "imperative": rule.imperative.clone().or(fallback),
    }))
}

/// `builder.select({ label, identify })` of a `calls()`, `modules()`, `classes()` or
/// `jsxElements()` builder (`RuleBuilder.select`), and such a builder's `subjects()`: the elements
/// its selector keeps, in the project's order (as [`subjects`] lists them), each handed as a host's
/// element is (its node in its file's view, [`crate::host_view::selected`]: a module its file's
/// root, a call eess-ts's `fromCallExpression` over it, a JSX element its `ArchJsxElement`), and
/// whether the project loaded no source file (`loadedNothing`, spike 0640). The host makes the
/// `Selection` from them with its own `label` and `identify`. The answer, and the views of the files
/// this host has not been sent.
pub fn select(
    rule: &Rule,
    project: &Project,
    world: &crate::rest::World,
    sent: &mut crate::host_view::Sent,
) -> Result<(Value, crate::host_view::Written), String> {
    let marked = marked(rule, project, world)?;
    let texts: HashMap<&str, &str> = project
        .files
        .iter()
        .map(|f| (f.path.as_str(), f.facts.source.as_str()))
        .collect();
    let source = |path: &str| texts.get(path).map(|t| t.to_string());
    let marker = json!({ "fn": crate::host_view::SUBJECTS, "elements": marked }).to_string();
    let (elements, files) = crate::host_view::selected(&[marker], &source, sent)?;
    Ok((
        json!({ "elements": elements, "sourceEmpty": project.files.is_empty() }),
        files,
    ))
}

/// The elements [`select`] hands, as a host marker names them: `{"file"}` for a module, with
/// `"class"` or `"type"` (each its number in its file, and its `"span"`), `"jsx"` or `"call"`
/// (each its span).
pub(crate) fn marked(
    rule: &Rule,
    project: &Project,
    world: &crate::rest::World,
) -> Result<Vec<Value>, String> {
    if !matches!(
        rule.head.as_str(),
        "calls" | "modules" | "classes" | "types" | "jsxElements"
    ) {
        return Err(format!(
            "select() of a {}() builder is not answered natively (its elements are not handed as views)",
            rule.head
        ));
    }
    if let Some(shape) = unread_shape(rule) {
        return Err(format!("select() of {shape} is not ported"));
    }
    if rule.within.is_some() {
        return Err("select() of a within() selection is not ported".to_string());
    }
    let context = context_of(project, world);
    let mut marked = Vec::new();
    match rule.head.as_str() {
        // A module, a class and a JSX element as a host's condition is handed one (`host_view`).
        "modules" => {
            for file in modules(rule, project, &context) {
                marked.push(json!({ "file": file.path }));
            }
        }
        "classes" => {
            for (file, picks) in picked(
                rule,
                project,
                &context,
                |f| f.facts.classes.len(),
                El::Class,
            ) {
                marked.extend(picks.into_iter().filter_map(|k| {
                    let (start, end) = file.facts.classes.get(k)?.span;
                    Some(json!({ "file": file.path, "class": k, "span": [start, end] }))
                }));
            }
        }
        "types" => {
            for (file, picks) in picked(
                rule,
                project,
                &context,
                |f| f.facts.rest.types.len(),
                El::Type,
            ) {
                marked.extend(picks.into_iter().filter_map(|k| {
                    let (start, end) = file.facts.rest.types.get(k)?.span;
                    Some(json!({ "file": file.path, "type": k, "span": [start, end] }))
                }));
            }
        }
        "jsxElements" => {
            for (file, picks) in
                picked(rule, project, &context, |f| f.facts.rest.jsx.len(), El::Jsx)
            {
                marked.extend(picks.into_iter().filter_map(|k| {
                    let j = file.facts.rest.jsx.get(k)?;
                    Some(crate::host_view::jsx_element(file, j))
                }));
            }
        }
        _ => {
            for (file, calls) in picked_calls(rule, project, &context) {
                marked.extend(
                    calls
                        .into_iter()
                        .map(|call| crate::host_view::call_element(file, call)),
                );
            }
        }
    }
    // An element kept on a type read TypeScript's checker has not answered is not handed (finding
    // 5815).
    context.declined("select")?;
    Ok(marked)
}

/// The calls a `calls()` selector keeps, by file: each file's whose module predicates hold, and of
/// those the calls whose own predicates hold.
fn picked_calls<'p>(
    rule: &Rule,
    project: &'p Project,
    context: &Context,
) -> Vec<(&'p File, Vec<&'p crate::calls::CallFact>)> {
    let (of_subject, of_file): (Vec<&super::Pred>, Vec<&super::Pred>) =
        rule.preds.iter().partition(|p| super::reads_subject(p));
    project
        .files
        .iter()
        .filter(|file| of_file.iter().all(|p| context.holds(p, file, El::Module)))
        .map(|file| {
            let calls = file.facts.call_list.iter();
            let kept = calls.filter(|c| {
                context.kept(|| of_subject.iter().all(|p| context.holds_call(p, file, c)))
            });
            (file, kept.collect())
        })
        .collect()
}

/// A file's elements by their byte spans.
pub(crate) type FileSpans<'p> = (&'p File, Vec<(u32, u32)>);

/// [`marked`]'s calls (`calls()`) or JSX elements (`jsxElements()`) as a frozen population names
/// them (`host_view::population_of_spans`): by file and byte span, no element made (finding 5767).
/// `None` for any other builder, or one [`marked`] declines.
pub(crate) fn population_spans<'p>(
    rule: &Rule,
    project: &'p Project,
    world: &crate::rest::World,
) -> Option<Vec<FileSpans<'p>>> {
    if unread_shape(rule).is_some() || rule.within.is_some() {
        return None;
    }
    let context = context_of(project, world);
    let spans = match rule.head.as_str() {
        "calls" => Some(
            picked_calls(rule, project, &context)
                .into_iter()
                .map(|(file, calls)| (file, calls.iter().map(|c| (c.start, c.end)).collect()))
                .collect(),
        ),
        "jsxElements" => Some(
            picked(rule, project, &context, |f| f.facts.rest.jsx.len(), El::Jsx)
                .into_iter()
                .map(|(file, picks)| {
                    let jsx = &file.facts.rest.jsx;
                    let spans = picks
                        .iter()
                        .filter_map(|&k| jsx.get(k).map(|j| (j.start, j.end)));
                    (file, spans.collect())
                })
                .collect(),
        ),
        _ => None,
    };
    // Kept on a type read TypeScript's checker has not answered: left to [`marked`], which
    // declines it (finding 5815).
    spans.filter(|_| context.declined("select").is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_token_follows_comments_and_a_shebang() {
        let text = "#!/usr/bin/env node\n// a\n/* b\n */\n  export const x = 1\n";
        let at = first_token(text);
        assert_eq!(&text[at..at + 6], "export");
        assert_eq!(line_at(text, at), 5);
    }

    #[test]
    fn positions_count_utf16_units() {
        assert_eq!(utf16("é😀x", "é😀".len()), 3);
    }

    /// `subjects()` of `within(calls(…).that().resideInFolder(…)).functions()` over a project
    /// whose files a rule reads again for its matchers asks each file its folder first: a file
    /// outside the folder is not read for the matchers. It asked for the file's callbacks first,
    /// which read every file (finding 4542's note, fixed with finding 4471).
    #[test]
    fn within_subjects_read_only_the_folders_files_for_the_matchers() {
        let dir = std::env::temp_dir().join(format!("eess-ts-within-in-{}", std::process::id()));
        let src = dir.join("src");
        for folder in ["a", "b"] {
            std::fs::create_dir_all(src.join(folder)).unwrap();
            std::fs::write(
                src.join(folder).join("x.ts"),
                "declare const app: { get(p: string, f: () => number): void }\napp.get('/x', function handler() { return 1 })\n",
            )
            .unwrap();
        }
        std::fs::write(dir.join("tsconfig.json"), r#"{ "include": ["src"] }"#).unwrap();
        let cwd = std::fs::canonicalize(&dir)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let project = json!({ "chain": [{ "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] }] });
        let plan = json!({ "chain": [
            { "name": "within", "from": "@nielspeter/eess-ts", "args": [{ "chain": [
                { "name": "calls", "from": "@nielspeter/eess-ts", "args": [project] },
                { "name": "that", "args": [] },
                { "name": "resideInFolder", "args": ["**/src/a/**"] },
            ] }] },
            { "name": "functions", "args": [] },
        ] });
        let mut registry = crate::eval::Registry::new(0);
        let rule = crate::eval::rule_of("t/r", &plan, &HashMap::new(), &mut registry).unwrap();
        let shared =
            crate::loading::load(&project, &crate::reader::Matchers::none(), &cwd).unwrap();
        let over = crate::project::with_matchers(
            &shared,
            crate::reader::Matchers::builtins(vec![crate::rest::Builtin::NonNull]),
        );
        let world = crate::rest::World::new(&over);
        let listed = subjects(&rule, &over, &world).unwrap();
        let read: Vec<bool> = over
            .files
            .iter()
            .map(crate::project::File::matched_read)
            .collect();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(listed.as_array().map(Vec::len), Some(1), "{listed}");
        assert_eq!(read, [true, false]);
    }

    /// A project of one file, `src/a.ts`, read as a rule's `project('tsconfig.json')` reads it.
    fn one_file(name: &str, source: &str) -> (std::path::PathBuf, crate::project::Project) {
        let dir = std::env::temp_dir().join(format!("eess-ts-q5815-{name}-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("tsconfig.json"), r#"{ "include": ["src"] }"#).unwrap();
        std::fs::write(dir.join("src/a.ts"), source).unwrap();
        let cwd = std::fs::canonicalize(&dir)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let project =
            crate::loading::load(&tsconfig(), &crate::reader::Matchers::none(), &cwd).unwrap();
        (dir, project)
    }

    fn tsconfig() -> Value {
        json!({ "chain": [{ "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] }] })
    }

    /// A rule read as with a host's checker to ask, which nothing here asks.
    fn with_checker(head: &str, steps: Value) -> Rule {
        let mut registry = crate::eval::Registry::new(0);
        registry.functions.checker = true;
        crate::eval::rule_of(
            "t/r",
            &plan_of(head, &steps),
            &HashMap::new(),
            &mut registry,
        )
        .unwrap()
    }

    /// The plan of `head(project('tsconfig.json'))` and its `steps`.
    fn plan_of(head: &str, steps: &Value) -> Value {
        let mut chain =
            vec![json!({ "name": head, "from": "@nielspeter/eess-ts", "args": [tsconfig()] })];
        chain.extend(steps.as_array().unwrap().iter().cloned());
        json!({ "chain": chain })
    }

    /// The checker's answer to the rule's first type read of a predicate, over the functions of
    /// `src/a.ts`: an async function returns `Promise<number>`, any other `number`.
    fn answer_return_types(rule: &Rule, project: &crate::project::Project) {
        answer_returns(rule, &[&project.files[0]], |function| {
            if function.is_async {
                "Promise<number>"
            } else {
                "number"
            }
        });
    }

    /// The checker's answer to the rule's first type read of a predicate over the functions of
    /// `files`: each function's return type `text_of` it.
    fn answer_returns(
        rule: &Rule,
        files: &[&crate::project::File],
        text_of: impl Fn(&crate::functions::FunctionFact) -> &'static str,
    ) {
        let read = &crate::type_reads::preds(&rule.preds)[0].read;
        let mut answers: crate::type_reads::Answers = HashMap::new();
        for &file in files {
            for function in file.functions() {
                let text = text_of(function);
                let facts = json!({ "text": text, "nonNullable": {
                    "text": text, "string": false, "number": false, "boolean": false, "array": false,
                    "union": null, "stringLiteral": null, "element": null,
                } });
                answers.entry(file.path.clone()).or_default().insert(
                    (function.start, function.end),
                    crate::type_reads::answer_of("return", &facts).unwrap(),
                );
            }
        }
        crate::eval::set_typed(rule, read.id, answers).unwrap();
    }

    const TWO_FUNCTIONS: &str =
        "export async function load() { return 1 }\nexport function now() { return 2 }\n";

    fn return_type() -> Value {
        json!({ "name": "haveReturnType", "from": "@nielspeter/eess-ts", "args": [{ "regex": "ZZZ_NOTHING_MATCHES", "flags": "" }] })
    }

    /// Finding 5815: each query that reads a selection through a type-reading predicate the host's
    /// checker has not answered declines by the predicate's name; it counted every candidate
    /// (`core__evidence-at-every-seam#489fa20ee26f`: `examinedUnits()` 16 where eess-ts said 0).
    #[test]
    fn a_query_over_an_unanswered_type_read_is_declined_by_its_name_never_counted() {
        let (dir, project) = one_file("fn", TWO_FUNCTIONS);
        let world = crate::rest::World::new(&project);
        let none = HashMap::new();
        let why = "turns on predicate `haveReturnType`, a type read TypeScript's checker has not answered";
        let selection = with_checker(
            "functions",
            json!([{ "name": "that", "args": [] }, return_type()]),
        );
        let declined = |answer: Result<String, String>| {
            assert!(
                answer.as_ref().is_err_and(|e| e.contains(why)),
                "{answer:?}"
            );
        };
        // `subjects()` and `examinedUnits()` of a selection with no condition.
        declined(subjects(&selection, &project, &world).map(|v| v.to_string()));
        declined(examined_units(&selection, &project, &world, &none).map(|n| n.to_string()));
        // Under `not(…)`: holding unanswered, the `not` kept nothing.
        let negated = with_checker(
            "functions",
            json!([{ "name": "that", "args": [] }, { "name": "satisfy", "args": [{ "chain": [{ "name": "not", "from": "@nielspeter/eess-ts", "args": [{ "chain": [return_type()] }] }] }] }]),
        );
        declined(subjects(&negated, &project, &world).map(|v| v.to_string()));
        // `examinedUnits()` of a rule with a condition: its judgement stops for the read.
        let judged_steps = json!([{ "name": "that", "args": [] }, return_type(), { "name": "should", "args": [] }, { "name": "notExist", "args": [] }]);
        let judged = with_checker("functions", judged_steps.clone());
        declined(examined_units(&judged, &project, &world, &none).map(|n| n.to_string()));
        // `diagnose([rule])` of a rule that asserts, which reads its `examinedUnits()`.
        let plan = plan_of("functions", &judged_steps);
        let target = || crate::eval::diagnose::Target {
            key: "k",
            project: &project,
            world: &world,
            unused: &none,
        };
        let subject = crate::eval::diagnose::Subject {
            rule: &judged,
            plan: &plan,
            target: Some(target()),
            own: Some(target()),
        };
        declined(
            crate::eval::diagnose::diagnose(&[subject], false)
                .map(|f| f.findings.len().to_string()),
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_within_selection_over_an_unanswered_type_read_is_declined_by_its_name() {
        let (dir, project) = one_file(
            "within",
            "declare const app: { get(p: string, f: () => number): void }\napp.get('/x', function handler() { return 1 })\n",
        );
        let world = crate::rest::World::new(&project);
        let calls = json!({ "chain": [{ "name": "calls", "from": "@nielspeter/eess-ts", "args": [tsconfig()] }] });
        let plan = json!({ "chain": [
            { "name": "within", "from": "@nielspeter/eess-ts", "args": [calls] },
            { "name": "functions", "args": [] },
            { "name": "that", "args": [] },
            return_type(),
        ] });
        let mut registry = crate::eval::Registry::new(0);
        registry.functions.checker = true;
        let rule = crate::eval::rule_of("t/r", &plan, &HashMap::new(), &mut registry).unwrap();
        let listed = subjects(&rule, &project, &world);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(
            listed
                .as_ref()
                .is_err_and(|e| e.contains("predicate `haveReturnType`")),
            "{listed:?}"
        );
    }

    /// A `types()` predicate read by TypeScript's checker (finding 4682): `select()` and
    /// `examinedUnits()` decline it unanswered.
    #[test]
    fn a_types_selection_over_an_unanswered_type_read_is_declined_by_its_name() {
        let (dir, project) = one_file(
            "types",
            "export interface A { id: string }\nexport type B = { name: string }\n",
        );
        let world = crate::rest::World::new(&project);
        let none = HashMap::new();
        let have = json!({ "name": "haveProperty", "from": "@nielspeter/eess-ts", "args": ["id"] });
        let selection = with_checker("types", json!([{ "name": "that", "args": [] }, have]));
        let handed = marked(&selection, &project, &world);
        let negated = with_checker(
            "types",
            json!([{ "name": "that", "args": [] }, { "name": "satisfy", "args": [{ "chain": [{ "name": "not", "from": "@nielspeter/eess-ts", "args": [{ "chain": [have] }] }] }] }]),
        );
        let handed_not = marked(&negated, &project, &world);
        let judged = with_checker(
            "types",
            json!([{ "name": "that", "args": [] }, have, { "name": "should", "args": [] }, { "name": "notExist", "args": [] }]),
        );
        let counted = examined_units(&judged, &project, &world, &none);
        std::fs::remove_dir_all(&dir).unwrap();
        let why =
            "turns on predicate `haveProperty`, a type read TypeScript's checker has not answered";
        assert!(
            handed.as_ref().is_err_and(|e| e.contains(why)),
            "{handed:?}"
        );
        assert!(
            handed_not.as_ref().is_err_and(|e| e.contains(why)),
            "{handed_not:?}"
        );
        assert!(
            counted.as_ref().is_err_and(|e| e.contains(why)),
            "{counted:?}"
        );
    }

    /// `noAnyProperties()` over a class whose declared property only the checker types: its
    /// judgement stops to ask the property types, so `examinedUnits()` declines unanswered.
    #[test]
    fn examined_units_of_property_types_the_checker_has_not_answered_is_declined() {
        let (dir, project) = one_file("props", "type T = string\nexport class A { x: T = '' }\n");
        let world = crate::rest::World::new(&project);
        let rule = with_checker(
            "classes",
            json!([{ "name": "should", "args": [] }, { "name": "satisfy", "args": [{ "chain": [
                { "name": "noAnyProperties", "from": "@nielspeter/eess-ts/rules/typescript", "args": [] },
            ] }] }]),
        );
        let counted = examined_units(&rule, &project, &world, &HashMap::new());
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(
            counted
                .as_ref()
                .is_err_and(|e| e.contains("turns on condition `noAnyProperties`")),
            "{counted:?}"
        );
    }

    /// An unanswered read the answer does not turn on declines nothing: a predicate after it keeps
    /// no function either way; and once the checker answers, the query counts what it said.
    #[test]
    fn a_query_answers_where_no_subject_turns_on_an_unanswered_read_and_once_answered() {
        let (dir, project) = one_file("answered", TWO_FUNCTIONS);
        let world = crate::rest::World::new(&project);
        let none = HashMap::new();
        let nowhere = json!({ "name": "haveNameMatching", "from": "@nielspeter/eess-ts", "args": [{ "regex": "^zzz", "flags": "" }] });
        let unmet = with_checker(
            "functions",
            json!([{ "name": "that", "args": [] }, return_type(), nowhere]),
        );
        assert_eq!(subjects(&unmet, &project, &world), Ok(json!([])));
        assert_eq!(examined_units(&unmet, &project, &world, &none), Ok(0));
        // Answered: `load` returns `Promise<number>`, `now` `number`; one matches.
        let promise = json!({ "name": "haveReturnType", "from": "@nielspeter/eess-ts", "args": [{ "regex": "Promise", "flags": "" }] });
        let rule = with_checker(
            "functions",
            json!([{ "name": "that", "args": [] }, promise]),
        );
        answer_return_types(&rule, &project);
        let counted = examined_units(&rule, &project, &world, &none);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(counted, Ok(1));
    }

    #[test]
    fn globs_of_a_predicate_the_caller_wrote_name_its_sites_by_its_origin_label() {
        // Finding 5645: `globs()` names a spread copy's sites by its `originLabel`, as stock's
        // `declaredGlobsOf` does (and the dead-selector gate, finding 5615); with none, by its
        // description and, where it holds several, the glob.
        let globs = json!({ "op": "any", "children": [
            { "glob": "**/native-*.ts", "kind": "file-path", "base": "absolute" },
            { "glob": "**/presets/**", "kind": "parent-dir", "base": "absolute" },
        ] });
        let origins = |host: Value| {
            let chain = [
                json!({ "name": "that", "args": [] }),
                json!({ "name": "satisfy", "args": [host] }),
            ];
            let trees = chain_globs("modules", &chain, &[]).unwrap();
            trees[0]["children"]
                .as_array()
                .unwrap()
                .iter()
                .map(|site| site["origin"].as_str().unwrap().to_string())
                .collect::<Vec<_>>()
        };
        let labelled = json!({ "host": 0, "description": "d", "predicate": true, "globs": globs, "originLabel": "spread" });
        let unlabelled =
            json!({ "host": 0, "description": "d", "predicate": true, "globs": globs });
        assert_eq!(origins(labelled), ["spread", "spread"]);
        assert_eq!(
            origins(unlabelled),
            ["d (\"**/native-*.ts\")", "d (\"**/presets/**\")"]
        );
    }

    /// `satisfy(definePredicate('counted', …))`, the predicate numbered `id`, as the host's plan
    /// names it.
    fn written_by_hand(id: u64) -> Value {
        json!({ "name": "satisfy", "args": [{ "host": id, "description": "counted" }] })
    }

    /// Finding 5851: each query that reads a selection through a predicate written by hand that
    /// the host has not answered declines by its description; it read the predicate as holding
    /// (with a condition, the receipt of a judgement that stopped to ask it).
    #[test]
    fn a_query_over_an_unanswered_hand_written_predicate_is_declined_by_its_name() {
        let (dir, project) = one_file(
            "host",
            "export async function load() { return 1 }\nexport function now() { return 2 }\nexport class A {}\nexport class B {}\n",
        );
        let world = crate::rest::World::new(&project);
        let none = HashMap::new();
        let why = "turns on predicate `counted`, written by hand, which the host has not answered: it is asked before the query";
        let declined = |answer: Result<String, String>| {
            assert!(
                answer.as_ref().is_err_and(|e| e.contains(why)),
                "{answer:?}"
            );
        };
        let that = || json!({ "name": "that", "args": [] });
        let selection = with_checker("functions", json!([that(), written_by_hand(1)]));
        declined(subjects(&selection, &project, &world).map(|v| v.to_string()));
        declined(examined_units(&selection, &project, &world, &none).map(|n| n.to_string()));
        // Under `not(…)`: holding unanswered, the `not` kept every function.
        let not = json!({ "name": "satisfy", "args": [{ "chain": [{ "name": "not", "from": "@nielspeter/eess-ts", "args": [{ "host": 1, "description": "counted" }] }] }] });
        let negated = with_checker("functions", json!([that(), not]));
        declined(subjects(&negated, &project, &world).map(|v| v.to_string()));
        // `examinedUnits()` of a rule with a condition: its judgement stops to ask the predicate.
        let should = [
            json!({ "name": "should", "args": [] }),
            json!({ "name": "notExist", "args": [] }),
        ];
        let judged = with_checker(
            "functions",
            json!([that(), written_by_hand(1), should[0], should[1]]),
        );
        declined(examined_units(&judged, &project, &world, &none).map(|n| n.to_string()));
        // `select()` of classes, and `examinedUnits()` of classes with a condition.
        let classes = with_checker("classes", json!([that(), written_by_hand(1)]));
        declined(marked(&classes, &project, &world).map(|v| v.len().to_string()));
        let judged_classes = with_checker(
            "classes",
            json!([that(), written_by_hand(1), should[0], should[1]]),
        );
        declined(examined_units(&judged_classes, &project, &world, &none).map(|n| n.to_string()));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Finding 5851: a predicate written by hand that decides nothing (a later predicate drops every
    /// function either way) declines nothing, and once the host answered it the query counts.
    #[test]
    fn a_query_answers_where_no_subject_turns_on_an_unanswered_hand_written_predicate() {
        let (dir, project) = one_file("host-answered", TWO_FUNCTIONS);
        let world = crate::rest::World::new(&project);
        let none = HashMap::new();
        let that = json!({ "name": "that", "args": [] });
        let nowhere = json!({ "name": "haveNameMatching", "from": "@nielspeter/eess-ts", "args": [{ "regex": "^zzz", "flags": "" }] });
        let unmet = with_checker("functions", json!([that, written_by_hand(1), nowhere]));
        assert_eq!(subjects(&unmet, &project, &world), Ok(json!([])));
        assert_eq!(examined_units(&unmet, &project, &world, &none), Ok(0));
        // Answered: it holds for `load` alone.
        let rule = with_checker("functions", json!([that, written_by_hand(1)]));
        let file = &project.files[0];
        let load = file.functions().iter().find(|f| f.is_async).unwrap();
        let kept: crate::host_view::Kept =
            HashMap::from([(file.path.clone(), [(load.start, load.end)].into())]);
        crate::eval::set_tested(&rule, 1, kept, HashMap::new()).unwrap();
        let counted = examined_units(&rule, &project, &world, &none);
        let listed = subjects(&rule, &project, &world);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(counted, Ok(1));
        assert_eq!(
            listed.map(|v| v.as_array().map(Vec::len)),
            Ok(Some(1)),
            "subjects() of the answered predicate"
        );
    }

    /// Finding 5852: judged for a query, the stand-in judgement of a selection whose selector glob
    /// can never match asks its predicate written by hand, as eess-ts's `filterElements()` does;
    /// the rule run's dead-selector gate stopped it before, and nothing was asked.
    #[test]
    fn a_query_asks_its_reads_past_the_dead_selector_gate() {
        let (dir, project) = one_file("dead-glob", TWO_FUNCTIONS);
        let world = crate::rest::World::new(&project);
        let none = HashMap::new();
        let dead = json!({ "name": "resideInFile", "args": ["**/nowhere/**"] });
        let plan = plan_of(
            "functions",
            &json!([{ "name": "that", "args": [] }, written_by_hand(1), dead]),
        );
        let stand_in = crate::host_view::stand_in_plan(&plan).unwrap();
        let judged = |queried: bool| {
            let mut registry = crate::eval::Registry::new(0);
            let mut rule =
                crate::eval::rule_of("t/r", &stand_in, &HashMap::new(), &mut registry).unwrap();
            crate::eval::selection_only(&mut rule);
            if queried {
                crate::eval::for_query(&mut rule);
            }
            crate::eval::host_calls(&rule, &project, &world, &none)
        };
        let run = judged(false);
        let query = judged(true);
        std::fs::remove_dir_all(&dir).unwrap();
        let tested = |calls: &[String]| {
            calls
                .iter()
                .filter(|c| crate::host_view::marker_kind(c) == Some("test"))
                .count()
        };
        // The rule run's gate: nothing asked.
        assert_eq!(tested(&run), 0, "{run:?}");
        // The query: the predicate's marker (no candidate: the glob keeps none).
        assert_eq!(tested(&query), 1, "{query:?}");
    }

    /// The stand-in judgement of `head(…).that()` and `steps`, judged as a query, with each
    /// predicate written by hand of `answered` answered first (its number, and the names of the
    /// subjects it holds for): the predicates the host is asked next, each by its number and the
    /// names of the elements it is asked of (a type's by its number).
    fn asked_next(
        project: &crate::project::Project,
        head: &str,
        steps: Value,
        answered: &[(u64, &[&str])],
    ) -> Vec<(u64, Vec<String>)> {
        let world = crate::rest::World::new(project);
        let none = HashMap::new();
        let mut chain = vec![json!({ "name": "that", "args": [] })];
        chain.extend(steps.as_array().unwrap().iter().cloned());
        let plan = plan_of(head, &Value::Array(chain));
        let stand_in = crate::host_view::stand_in_plan(&plan).unwrap();
        let mut registry = crate::eval::Registry::new(0);
        let mut rule =
            crate::eval::rule_of("t/r", &stand_in, &HashMap::new(), &mut registry).unwrap();
        crate::eval::selection_only(&mut rule);
        crate::eval::for_query(&mut rule);
        let file = &project.files[0];
        for &(id, names) in answered {
            let keys = file
                .functions()
                .iter()
                .filter(|f| names.contains(&f.name.as_deref().unwrap_or("")))
                .map(|f| (f.start, f.end))
                .collect();
            let kept = HashMap::from([(file.path.clone(), keys)]);
            crate::eval::set_tested(&rule, id, kept, HashMap::new()).unwrap();
        }
        crate::eval::host_calls(&rule, project, &world, &none)
            .iter()
            .filter(|c| crate::host_view::marker_kind(c) == Some("test"))
            .map(|c| {
                let marker: Value = serde_json::from_str(c).unwrap();
                let names = marker["elements"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|e| match e.get("type") {
                        Some(k) => format!("type {k}"),
                        None => e["name"].as_str().unwrap().to_string(),
                    })
                    .collect();
                (marker["test"].as_u64().unwrap(), names)
            })
            .collect()
    }

    /// Finding 4431: a predicate written by hand is asked in eess-ts's order, one at a time, of
    /// the elements the predicates before it leave to it, never of those the rest of the selection
    /// keeps. Before, `[h, haveNameMatching(/^zzz/)]` asked `h` of no function, where eess-ts asks
    /// it of both (and its throw is the query's), and `[h1, h2]` asked both of both at once.
    #[test]
    fn a_hand_written_predicate_is_asked_of_what_the_predicates_before_it_leave_to_it() {
        let (dir, project) = one_file("host-order", TWO_FUNCTIONS);
        let nowhere = json!({ "name": "haveNameMatching", "from": "@nielspeter/eess-ts", "args": [{ "regex": "^zzz", "flags": "" }] });
        let both = || vec!["load".to_string(), "now".to_string()];
        let asked = |steps: Value, answered: &[(u64, &[&str])]| {
            asked_next(&project, "functions", steps, answered)
        };
        // Before a predicate that keeps nothing: asked of every function.
        let before_nowhere = asked(json!([written_by_hand(1), nowhere]), &[]);
        // After it: asked of none, so never asked, and the query answers.
        let after_nowhere = asked(json!([nowhere, written_by_hand(1)]), &[]);
        // Two in a row: the first alone, then the second of what the first kept.
        let first = asked(json!([written_by_hand(1), written_by_hand(2)]), &[]);
        let second = asked(
            json!([written_by_hand(1), written_by_hand(2)]),
            &[(1, &["load"])],
        );
        // `or(h1, h2)`: the second of what the first did not keep.
        let or = json!([{ "name": "satisfy", "args": [{ "chain": [{ "name": "or", "from": "@nielspeter/eess-ts", "args": [
            { "host": 1, "description": "one" }, { "host": 2, "description": "two" }] }] }] }]);
        let either = asked(or, &[(1, &["load"])]);
        let world = crate::rest::World::new(&project);
        let unmet = with_checker(
            "functions",
            json!([{ "name": "that", "args": [] }, nowhere, written_by_hand(1)]),
        );
        let listed = subjects(&unmet, &project, &world);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(before_nowhere, vec![(1, both())]);
        assert_eq!(after_nowhere, vec![]);
        assert_eq!(first, vec![(1, both())]);
        assert_eq!(second, vec![(2, vec!["load".to_string()])]);
        assert_eq!(either, vec![(2, vec!["now".to_string()])]);
        assert_eq!(listed, Ok(json!([])), "a predicate no function reaches");
    }

    /// The kinds of the markers the next judgement of `rule` names; a `test` marker's with the
    /// number of the predicate written by hand it asks and the functions it asks it of
    /// (`test 1: load`), where it names them as elements (calls are named by their spans).
    fn next_markers(rule: &Rule, project: &crate::project::Project) -> Vec<String> {
        let world = crate::rest::World::new(project);
        crate::eval::host_calls(rule, project, &world, &HashMap::new())
            .iter()
            .filter_map(|c| {
                let kind = crate::host_view::marker_kind(c)?;
                if kind != "test" {
                    return Some(kind.to_string());
                }
                let marker: Value = serde_json::from_str(c).unwrap();
                let Some(elements) = marker["elements"].as_array() else {
                    return Some(format!("test {}", marker["test"]));
                };
                let names: Vec<&str> = elements
                    .iter()
                    .map(|e| e["name"].as_str().unwrap())
                    .collect();
                Some(format!("test {}: {}", marker["test"], names.join(", ")))
            })
            .collect()
    }

    /// Finding 5876: a predicate written by hand after a type read is asked once the checker has
    /// answered the read, of the functions it keeps. Before, it was asked first, with the read
    /// read as going either way: of both functions, where eess-ts asks it of `load` alone.
    #[test]
    fn a_hand_written_predicate_after_a_type_read_is_asked_of_what_the_read_keeps() {
        let (dir, project) = one_file("host-typed", TWO_FUNCTIONS);
        let promise = json!({ "name": "haveReturnType", "from": "@nielspeter/eess-ts", "args": [{ "regex": "Promise", "flags": "" }] });
        let named = json!({ "name": "haveNameMatching", "args": [{ "regex": "^", "flags": "" }] });
        let rule = with_checker(
            "functions",
            json!([
                { "name": "that", "args": [] },
                promise,
                written_by_hand(1),
                { "name": "should", "args": [] },
                named,
            ]),
        );
        let first = next_markers(&rule, &project);
        answer_return_types(&rule, &project);
        let second = next_markers(&rule, &project);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(first, ["types"], "the read alone");
        assert_eq!(second, ["test 1: load"]);
    }

    /// Finding 5877: a condition's matcher written by hand is asked once the selection's
    /// predicates written by hand are answered, of the arguments of the calls they keep. Before,
    /// it was asked beside the first predicate, of every call's arguments.
    #[test]
    fn a_condition_s_hand_written_matcher_is_asked_of_what_the_selection_keeps() {
        let (dir, project) = one_file(
            "host-matcher",
            "declare function f(x: number): number\ndeclare function g(x: number): number\nconst a = 1\nconst b = 2\nf(a)\ng(b)\n",
        );
        let matcher = json!({ "host": 2, "description": "m", "kinds": ["Identifier"] });
        let rule = with_checker(
            "calls",
            json!([
                { "name": "that", "args": [] },
                written_by_hand(1),
                { "name": "should", "args": [] },
                { "name": "haveArgumentContaining", "args": [matcher] },
            ]),
        );
        let first = next_markers(&rule, &project);
        // The predicate keeps `f(a)` alone.
        let file = &project.files[0];
        let kept: Vec<(u32, u32)> = file
            .facts
            .call_list
            .iter()
            .filter(|c| {
                c.args.first().is_some_and(|a| {
                    file.facts.source.get(a.start as usize..a.end as usize) == Some("a")
                })
            })
            .map(|c| (c.start, c.end))
            .collect();
        assert_eq!(kept.len(), 1);
        let kept = HashMap::from([(file.path.clone(), kept.into_iter().collect())]);
        crate::eval::set_tested(&rule, 1, kept, HashMap::new()).unwrap();
        let world = crate::rest::World::new(&project);
        let second = crate::eval::host_calls(&rule, &project, &world, &HashMap::new());
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(first, ["test 1"], "the predicate alone");
        assert_eq!(second.len(), 1, "{second:?}");
        let marker: Value = serde_json::from_str(&second[0]).unwrap();
        let nodes = marker["elements"].as_array().unwrap();
        assert_eq!(
            (marker["match"].as_u64(), nodes.len()),
            (Some(2), 1),
            "{marker}"
        );
    }

    /// A project of `files` under `src/` whose TypeScript program leaves its JavaScript files out
    /// (finding 5704).
    fn held_project(
        name: &str,
        files: &[(&str, &str)],
    ) -> (std::path::PathBuf, crate::project::Project) {
        let dir = std::env::temp_dir().join(format!("eess-ts-held-{name}-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(
            dir.join("tsconfig.json"),
            r#"{ "compilerOptions": { "allowJs": true }, "include": ["src"] }"#,
        )
        .unwrap();
        for (file, text) in files {
            std::fs::write(dir.join("src").join(file), text).unwrap();
        }
        let cwd = std::fs::canonicalize(&dir)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let mut project =
            crate::loading::load(&tsconfig(), &crate::reader::Matchers::none(), &cwd).unwrap();
        project.takes_js.js = false;
        (dir, project)
    }

    /// A project whose TypeScript program leaves its JavaScript file out (finding 5704): `first`
    /// (number) and `other` (string) in `a.ts`, `make` in `b.js`, `last` (number) in `c.ts`.
    fn held_without_js(name: &str) -> (std::path::PathBuf, crate::project::Project) {
        held_project(
            name,
            &[
                (
                    "a.ts",
                    "export function first(): number { return 1 }\nexport function other(): string { return '' }\n",
                ),
                ("b.js", "export function make(x) { return x }\n"),
                ("c.ts", "export function last(): number { return 2 }\n"),
            ],
        )
    }

    /// `head().that()`, the two `steps`, then `should().haveNameMatching(/^ZZZ/)`.
    fn held_rule(head: &str, steps: [&Value; 2]) -> Rule {
        let named =
            json!({ "name": "haveNameMatching", "args": [{ "regex": "^ZZZ", "flags": "" }] });
        with_checker(
            head,
            json!([{ "name": "that", "args": [] }, steps[0], steps[1], { "name": "should", "args": [] }, named]),
        )
    }

    /// What judging `rule` throws, once nothing more is asked of the host.
    fn thrown_after(rule: &Rule, project: &crate::project::Project) -> Option<&'static str> {
        let world = crate::rest::World::new(project);
        let calls = crate::eval::host_calls(rule, project, &world, &HashMap::new());
        let asked: Vec<&String> = calls
            .iter()
            .filter(|c| crate::host_view::marker_kind(c).is_some())
            .collect();
        assert!(asked.is_empty(), "{asked:?}");
        world.thrown.get().map(|t| t.message)
    }

    /// The checker's answer to the rule's type read of a predicate over the functions the host
    /// holds in its program: `other` returns `string`, any other `number`.
    fn answer_held_return_types(rule: &Rule, project: &crate::project::Project) {
        let in_program: Vec<&crate::project::File> = project
            .files
            .iter()
            .filter(|f| f.path.ends_with(".ts"))
            .collect();
        answer_returns(rule, &in_program, |function| {
            if function.name.as_deref() == Some("other") {
                "string"
            } else {
                "number"
            }
        });
    }

    /// `set_tested` of the predicate numbered `id`, keeping the functions named `names`.
    fn keep_functions(rule: &Rule, project: &crate::project::Project, id: u64, names: &[&str]) {
        let mut kept: crate::host_view::Kept = HashMap::new();
        for file in &project.files {
            for function in file.functions() {
                if names.contains(&function.name.as_deref().unwrap_or("")) {
                    kept.entry(file.path.clone())
                        .or_default()
                        .insert((function.start, function.end));
                }
            }
        }
        crate::eval::set_tested(rule, id, kept, HashMap::new()).unwrap();
    }

    /// Finding 5900: over a project whose program leaves `b.js` out, eess-ts's `haveReturnType`
    /// throws at `make`, element by element: a predicate written by hand after the read is asked
    /// of `first` alone (what the read kept before `make`), one before the read of `first`,
    /// `other` and `make` (and then the read throws there, so never of `last`). Before, the throw
    /// was set as the selection was first read, and the predicate was asked of none.
    #[test]
    fn a_hand_written_predicate_beside_a_read_that_throws_is_asked_of_what_comes_before_it() {
        let (dir, project) = held_without_js("throws");
        let number = json!({ "name": "haveReturnType", "from": "@nielspeter/eess-ts", "args": [{ "regex": "number", "flags": "" }] });
        let rule_of = |steps: [&Value; 2]| held_rule("functions", steps);
        let thrown = |rule: &Rule| thrown_after(rule, &project);
        let escaped = Some("Cannot read properties of undefined (reading 'escapedName')");
        // The read, then the predicate.
        let after = rule_of([&number, &written_by_hand(1)]);
        let read_first = next_markers(&after, &project);
        answer_held_return_types(&after, &project);
        let after_asked = next_markers(&after, &project);
        keep_functions(&after, &project, 1, &["first"]);
        let after_thrown = thrown(&after);
        // The predicate, then the read; `make` kept, so the read reaches it and throws.
        let before = rule_of([&written_by_hand(1), &number]);
        answer_held_return_types(&before, &project);
        let before_asked = next_markers(&before, &project);
        keep_functions(&before, &project, 1, &["first", "other", "make"]);
        let before_thrown = thrown(&before);
        // `make` not kept: eess-ts reads on and asks it of `last` (finding 5913), and the read
        // keeps `first` and `last`.
        let past = rule_of([&written_by_hand(1), &number]);
        answer_held_return_types(&past, &project);
        let past_asked = next_markers(&past, &project);
        keep_functions(&past, &project, 1, &["first", "other"]);
        let past_again = next_markers(&past, &project);
        keep_functions(&past, &project, 1, &["last"]);
        let past_world = crate::rest::World::new(&project);
        let past_calls = crate::eval::host_calls(&past, &project, &past_world, &HashMap::new());
        let past_subjects = subjects(&past, &project, &past_world).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(read_first, ["types"], "the read alone");
        assert_eq!(after_asked, ["test 1: first"]);
        assert_eq!(after_thrown, escaped);
        assert_eq!(before_asked, ["test 1: first, other, make"]);
        assert_eq!(before_thrown, escaped);
        assert_eq!(past_asked, ["test 1: first, other, make"]);
        assert_eq!(past_again, ["test 1: last"], "asked again, past `make`");
        assert!(
            past_calls
                .iter()
                .all(|c| crate::host_view::marker_kind(c).is_none()),
            "{past_calls:?}"
        );
        assert!(past_world.thrown.get().is_none());
        let kept: Vec<&str> = past_subjects
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["$function"]["name"].as_str().unwrap())
            .collect();
        assert_eq!(kept, ["first", "last"]);
    }

    /// A project whose TypeScript program leaves its JavaScript file out (finding 5704): `Base`,
    /// `First extends Base` and `Other` in `a.ts`, `Made extends Base` in `b.js`, `Last extends
    /// Base` in `c.ts`.
    fn held_classes_without_js(name: &str) -> (std::path::PathBuf, crate::project::Project) {
        held_project(
            name,
            &[
                (
                    "a.ts",
                    "export class Base {}\nexport class First extends Base {}\nexport class Other {}\n",
                ),
                (
                    "b.js",
                    "import { Base } from './a'\nexport class Made extends Base {}\n",
                ),
                (
                    "c.ts",
                    "import { Base } from './a'\nexport class Last extends Base {}\n",
                ),
            ],
        )
    }

    /// The classes the next markers ask a predicate written by hand of, by file name and number.
    fn class_markers(rule: &Rule, project: &crate::project::Project) -> Vec<String> {
        let world = crate::rest::World::new(project);
        crate::eval::host_calls(rule, project, &world, &HashMap::new())
            .iter()
            .filter(|c| crate::host_view::marker_kind(c).is_some())
            .map(|c| {
                let marker: Value = serde_json::from_str(c).unwrap();
                let classes: Vec<String> = marker["elements"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|e| {
                        let file = e["file"].as_str().unwrap();
                        let base = file.rsplit('/').next().unwrap();
                        format!("{base}#{}", e["class"])
                    })
                    .collect();
                format!("test {}: {}", marker["test"], classes.join(", "))
            })
            .collect()
    }

    /// `set_tested` of the predicate numbered `id`, keeping the classes `kept` names (file name and
    /// number).
    fn keep_classes(rule: &Rule, project: &crate::project::Project, id: u64, kept: &[(&str, u32)]) {
        let mut answer: crate::host_view::Kept = HashMap::new();
        for file in &project.files {
            for (base, k) in kept {
                if file.path.ends_with(&format!("/{base}")) {
                    answer
                        .entry(file.path.clone())
                        .or_default()
                        .insert(crate::host_view::class_key(*k));
                }
            }
        }
        crate::eval::set_tested(rule, id, answer, HashMap::new()).unwrap();
    }

    /// Finding 5914: over a project whose program leaves `b.js` out, eess-ts's `extend('Base')`
    /// throws at `Made`, element by element: a predicate written by hand after it is asked of
    /// `First` alone, one before it of the classes up to `Made` (and then the read throws there);
    /// where `Made` is not kept, of `Last` too. Before, the throw was set as the subjects were read,
    /// and the predicate was asked of `First` and `Last` (after) or of every class (before).
    #[test]
    fn a_hand_written_predicate_beside_a_heritage_read_that_throws_is_asked_of_what_comes_before_it()
     {
        let (dir, project) = held_classes_without_js("heritage");
        let extend = json!({ "name": "extend", "args": ["Base"] });
        let rule_of = |steps: [&Value; 2]| held_rule("classes", steps);
        let thrown = |rule: &Rule| thrown_after(rule, &project);
        let flags = Some("Cannot read properties of undefined (reading 'flags')");
        // The read, then the predicate.
        let after = rule_of([&extend, &written_by_hand(1)]);
        let after_asked = class_markers(&after, &project);
        keep_classes(&after, &project, 1, &[]);
        let after_thrown = thrown(&after);
        // The predicate, then the read; `Made` kept, so the read reaches it and throws.
        let before = rule_of([&written_by_hand(1), &extend]);
        let before_asked = class_markers(&before, &project);
        keep_classes(
            &before,
            &project,
            1,
            &[("a.ts", 0), ("a.ts", 1), ("a.ts", 2), ("b.js", 0)],
        );
        let before_thrown = thrown(&before);
        // `Made` not kept: eess-ts reads on and asks it of `Last` (finding 5913).
        let past = rule_of([&written_by_hand(1), &extend]);
        let past_asked = class_markers(&past, &project);
        keep_classes(&past, &project, 1, &[("a.ts", 1)]);
        let past_again = class_markers(&past, &project);
        keep_classes(&past, &project, 1, &[("c.ts", 0)]);
        let past_thrown = thrown(&past);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(after_asked, ["test 1: a.ts#1"]);
        assert_eq!(after_thrown, flags);
        assert_eq!(before_asked, ["test 1: a.ts#0, a.ts#1, a.ts#2, b.js#0"]);
        assert_eq!(before_thrown, flags);
        assert_eq!(past_asked, ["test 1: a.ts#0, a.ts#1, a.ts#2, b.js#0"]);
        assert_eq!(past_again, ["test 1: c.ts#0"], "asked again, past `Made`");
        assert_eq!(past_thrown, None);
    }

    /// The functions a types marker names, by name.
    fn typed_names(marker: &str) -> Vec<String> {
        let marker: Value = serde_json::from_str(marker).unwrap();
        marker["elements"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["name"].as_str().unwrap().to_string())
            .collect()
    }

    /// Finding 5900: a type read eess-ts throws at outside TypeScript's program is not asked of
    /// the host's checker there, which cannot find the function; the judgement throws once the
    /// selection reaches it.
    #[test]
    fn a_type_read_that_throws_outside_the_program_is_asked_of_the_functions_in_it() {
        let (dir, project) = held_without_js("types");
        let number = json!({ "name": "haveReturnType", "from": "@nielspeter/eess-ts", "args": [{ "regex": "number", "flags": "" }] });
        let rule = with_checker(
            "functions",
            json!([{ "name": "that", "args": [] }, number, { "name": "should", "args": [] }, { "name": "haveNameMatching", "args": [{ "regex": "^ZZZ", "flags": "" }] }]),
        );
        let world = crate::rest::World::new(&project);
        let calls = crate::eval::host_calls(&rule, &project, &world, &HashMap::new());
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(calls.len(), 1, "{calls:?}");
        assert_eq!(typed_names(&calls[0]), ["first", "other", "last"]);
        assert!(
            world.thrown.get().is_none(),
            "not before the read is answered"
        );
    }

    /// Finding 5901: `examinedUnits()` of a rule with a condition is read off eess-ts's
    /// `filterElements()`, so the condition's matcher written by hand is never asked. Before, the
    /// query's judgement asked it of the arguments of the calls the selection kept.
    #[test]
    fn examined_units_asks_no_condition_s_hand_written_matcher() {
        let (dir, project) = one_file(
            "examined-matcher",
            "declare function f(x: number): number\ndeclare function g(x: number): number\nconst a = 1\nconst b = 2\nf(a)\ng(b)\n",
        );
        let matcher = json!({ "host": 2, "description": "m", "kinds": ["Identifier"] });
        let mut rule = with_checker(
            "calls",
            json!([
                { "name": "that", "args": [] },
                written_by_hand(1),
                { "name": "should", "args": [] },
                { "name": "haveArgumentContaining", "args": [matcher] },
            ]),
        );
        crate::eval::for_query(&mut rule);
        let file = &project.files[0];
        let kept: std::collections::HashSet<(u32, u32)> = file
            .facts
            .call_list
            .iter()
            .map(|c| (c.start, c.end))
            .collect();
        let count = kept.len();
        crate::eval::set_tested(
            &rule,
            1,
            HashMap::from([(file.path.clone(), kept)]),
            HashMap::new(),
        )
        .unwrap();
        let asked = next_markers(&rule, &project);
        let world = crate::rest::World::new(&project);
        let examined = examined_units(&rule, &project, &world, &HashMap::new());
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(asked, Vec::<String>::new(), "no matcher asked");
        assert_eq!(examined, Ok(count as i64));
    }

    /// Finding 5866: a predicate written by hand over `types()` is asked of each type, handed by
    /// its number in its file as a class is; it was declined ("over types()").
    #[test]
    fn a_hand_written_predicate_over_types_is_asked_of_each_type() {
        let (dir, project) = one_file(
            "host-types",
            "export interface A { id: string }\nexport type B = { x: number }\n",
        );
        let asked = asked_next(&project, "types", json!([written_by_hand(1)]), &[]);
        let world = crate::rest::World::new(&project);
        let rule = with_checker(
            "types",
            json!([{ "name": "that", "args": [] }, written_by_hand(1)]),
        );
        let file = &project.files[0];
        let kept: crate::host_view::Kept =
            HashMap::from([(file.path.clone(), [crate::host_view::class_key(1)].into())]);
        crate::eval::set_tested(&rule, 1, kept, HashMap::new()).unwrap();
        let listed = marked(&rule, &project, &world);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            asked,
            vec![(1, vec!["type 0".to_string(), "type 1".to_string()])]
        );
        let listed = listed.unwrap();
        assert_eq!(
            listed.len(),
            1,
            "the types the answered predicate keeps: B alone"
        );
        assert_eq!(listed[0]["type"], json!(1), "{listed:?}");
    }

    /// A host that hands `diagnose()` one rule, each method answered as the engine answers it off the plan.
    struct OneRule<'a>(&'a Rule, &'a Value, i64);

    impl crate::eval::diagnose::Asked for OneRule<'_> {
        fn method(&mut self, _: usize, name: &str) -> Result<Value, String> {
            let OneRule(rule, plan, examined) = self;
            match name {
                "describeRule" => describe_rule(rule, None),
                "globs" => globs(rule, plan),
                "declaresEmpty" => Ok(Value::Bool(declares_empty(rule))),
                "forbiddenTargets" => {
                    let forbidden = crate::eval::targets::forbidden(rule).into_iter();
                    Ok(forbidden.map(|one| one.to_json()).collect())
                }
                "examinedUnits" => Ok(json!(examined)),
                _ => Ok(Value::Null),
            }
        }
    }

    /// What a rule declares missing (plan 1248) is told by neither door of `diagnose()`, and any other dead layer is.
    #[test]
    fn a_layer_that_is_declared_missing_is_no_dead_glob() {
        let (dir, project) = one_file("declared", "export const a = 1\n");
        let world = crate::rest::World::new(&project);
        let none = HashMap::new();
        let step = |name: &str, args: Value| json!({ "name": name, "args": args });
        let told = |head: &str, steps: &[Value], missing: Value| -> Vec<String> {
            let mut steps = steps.to_vec();
            steps.push(step("expectMissing", missing));
            let steps = Value::Array(steps);
            let (rule, plan) = (with_checker(head, steps.clone()), plan_of(head, &steps));
            let target = || crate::eval::diagnose::Target {
                key: "k",
                project: &project,
                world: &world,
                unused: &none,
            };
            let subject = crate::eval::diagnose::Subject {
                rule: &rule,
                plan: &plan,
                target: Some(target()),
                own: Some(target()),
            };
            let named = |findings: Vec<crate::eval::diagnose::Finding>| -> Vec<String> {
                let findings = findings.iter().map(|found| found.to_json());
                findings
                    .map(|found| {
                        format!(
                            "{} {}",
                            found["kind"].as_str().unwrap(),
                            found
                                .get("origin")
                                .and_then(Value::as_str)
                                .unwrap_or_default()
                        )
                    })
                    .collect()
            };
            let by_the_engine = named(
                crate::eval::diagnose::diagnose(&[subject], false)
                    .unwrap()
                    .findings,
            );
            let examined = examined_units(&rule, &project, &world, &none).unwrap_or(0);
            let read = [crate::eval::diagnose::Read {
                project: &project,
                world: &world,
                config: "tsconfig.json",
            }];
            let mut host = OneRule(&rule, &plan, examined);
            let by_the_host =
                crate::eval::diagnose::diagnose_asked(1, &[Some(0)], &read, &mut host).unwrap();
            assert_eq!(named(by_the_host.findings), by_the_engine);
            by_the_engine
        };
        let glob = [
            step("should", json!([])),
            step("notImportFrom", json!(["src/none/**"])),
        ];
        let layers = json!([{ "app": "src/**", "data": "src/data/**", "old": "../src/old/**" }]);
        let slices = [
            step("assignedFrom", layers),
            step("should", json!([])),
            step("respectLayerOrder", json!(["app", "data", "old"])),
        ];
        let never = json!([{ "opaque": "function", "source": "() => false" }]);
        let alike = json!([{ "chain": [{ "name": "haveMatchingCounterpart", "from": "@nielspeter/eess-ts", "args": [] }] }]);
        let layers = [
            step("layer", json!(["app", "src/**"])),
            step("layer", json!(["web", "src/web/**"])),
            step("mapping", never),
            step("forEachPair", json!([])),
            step("should", alike),
        ];
        let found = [
            told("modules", &glob, json!(["src/none/**"])),
            told("slices", &slices, json!(["data", "old"])),
            told("slices", &slices, json!(["old"])),
            told("crossLayer", &layers, json!(["web"])),
            told("crossLayer", &layers, json!(["app"])),
        ];
        std::fs::remove_dir_all(&dir).unwrap();
        let old = "dead-glob assignedFrom({ old: \"../src/old/**\" })".to_string();
        let data = "dead-glob assignedFrom({ data: \"src/data/**\" })".to_string();
        let web = "dead-glob layer(\"web\", \"src/web/**\")".to_string();
        assert_eq!(
            found,
            [
                vec![],
                vec![old.clone()],
                vec![data, old],
                vec![],
                vec![web]
            ]
        );
    }
}
