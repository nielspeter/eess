//! eess-ts's GraphQL rules (`@nielspeter/eess-ts/graphql`, `packages/ts/src/graphql/`), natively:
//! `schemaFromSDL(sdl, path?)` and `resolvers(p, glob)`, the two `GraphqlRuleBuilder`s.
//!
//! A resolver rule is a `functions()` rule underneath, as eess-ts's is: every collected function of
//! the files whose path relative to the tsconfig's folder the glob matches, object-literal functions
//! included, constructors and accessors left out, judged by the `functions()` conditions. Its
//! `resolveFieldReturning()` reads the return type TypeScript's checker gives, asked of the host
//! ([`crate::type_reads`]); without a host it is declined.
//!
//! A schema rule reads no project. Its schema is read by [`sdl::read`], which declines what it does
//! not read as `graphql`'s `buildSchema` would; its predicates select at reading time (they read the
//! schema alone), and [`judge_schema`] runs the conditions with `GraphqlRuleBuilder`'s gates.
//! `schema(p, glob)`, the schema read from `.graphql` files, is not ported (no recorded case).
//!
//! A schema token its caller asks itself (`queries().test(element)`, `haveFields(…).evaluate(…)`)
//! is judged by [`asked`] on the elements the caller holds.
pub(crate) mod asked;
pub mod sdl;

use std::collections::HashMap;

use serde_json::{Value, json};

use crate::eval::{Finding, NO_ID, Registry, Rule, args, name};
use crate::jsre::JsRegex;
use crate::project::Project;

/// The project key of a rule that reads no project: every loader gives it [`no_project`].
pub const NO_PROJECT: &str = "null";

/// What a rule that reads no project is judged against: nothing loaded, no tsconfig.
pub fn no_project() -> Project {
    Project {
        config_path: String::new(),
        custom_conditions: Vec::new(),
        maps_paths: false,
        takes_js: crate::project::TakesJs::NONE,
        roots: Vec::new(),
        brought_in: std::sync::Arc::default(),
        files: Vec::new(),
        held: None,
        exports: std::sync::OnceLock::new(),
        type_packages: Some(Vec::new()),
        read: 0,
        content: String::new(),
        text_keys: Vec::new(),
    }
}

/// Which `GraphqlRuleBuilder` a rule is.
pub enum Family {
    Schema(Schema),
    Resolvers(Resolvers),
}

/// `resolvers(p, glob)`: the discovery glob as written.
pub struct Resolvers {
    pub glob: String,
}

/// One `SchemaElement`: a type, or a field of it.
struct Element {
    ty: usize,
    field: Option<usize>,
}

enum SchemaCond {
    HaveFields(Vec<String>),
    AcceptArgs(Vec<String>),
    /// `haveMatchingResolver(resolverFileTexts)`: the texts of the map's values, joined by a line
    /// break, as eess-ts searches them.
    MatchingResolver(String),
}

/// `schemaFromSDL(sdl, path?)…`: the schema, what the predicates selected, the conditions.
pub struct Schema {
    /// `documents[0].filePath`: the path given, else `<inline>`.
    file: String,
    types: Vec<sdl::TypeDef>,
    selected: Vec<Element>,
    conds: Vec<SchemaCond>,
}

const ASSERTION_DOCS: &str = "https://github.com/nielspeter/eess/blob/main/docs/violation-reporting.md#a-rule-must-assert-something";

/// The steps every `TerminalBuilder` takes, which `eval::rule_of` reads for any builder.
fn generic(step: &str) -> bool {
    matches!(
        step,
        "because"
            | "rule"
            | "asSeverity"
            | "excluding"
            | "expectAllExcluded"
            | "expectEmpty"
            | "expectNonEmpty"
    )
}

/// The steps `GraphqlRuleBuilder` reads as readability markers: `that()`, `and()`, `should()`,
/// `andShould()`, each with no argument.
fn marker(step: &Value) -> bool {
    matches!(name(step), "that" | "and" | "should" | "andShould") && args(step).is_empty()
}

/// `ruleDescriptionOf(predicates, conditions, subject)`.
fn description(subject: &str, selecting: &[String], asserting: &[String]) -> String {
    let mut parts = vec![subject.to_string()];
    if !selecting.is_empty() {
        parts.push(format!("that {}", selecting.join(" and ")));
    }
    if !asserting.is_empty() {
        parts.push(format!("should {}", asserting.join(" and ")));
    }
    parts.join(" ")
}

/// `String(pattern)` for a string or a regular expression, and the pattern: a string is
/// `"text"`, a regular expression `/source/flags`. One with `g` or `y` is declined: its `test`
/// starts where the last subject's match ended.
fn pattern_of(value: &Value) -> Result<(String, Pattern), String> {
    if let Some(text) = value.as_str() {
        return Ok((format!("\"{text}\""), Pattern::Text(text.to_string())));
    }
    let source = value
        .get("regex")
        .and_then(Value::as_str)
        .ok_or("a pattern that is neither a string nor a regular expression")?;
    let flags = value.get("flags").and_then(Value::as_str).unwrap_or("");
    if flags.contains('g') || flags.contains('y') {
        return Err(
            "a regular expression with the g or y flag (its lastIndex carries from one subject to the next)"
                .to_string(),
        );
    }
    Ok((
        JsRegex::display(source, flags),
        Pattern::Regex(JsRegex::new(source, flags)?),
    ))
}

enum Pattern {
    Text(String),
    Regex(JsRegex),
}

/// `returnListOf`'s `/^\[(.+?)!?\]!?$/` on a printed type: the shortest inner text after which
/// the rest is `]`, `]!`, `!]` or `!]!`.
fn list_inner(printed: &str) -> Option<&str> {
    let rest = printed.strip_prefix('[')?;
    (1..=rest.len())
        .filter(|&k| rest.is_char_boundary(k))
        .find(|&k| matches!(&rest[k..], "]" | "]!" | "!]" | "!]!"))
        .map(|k| &rest[..k])
}

fn strings(step: &Value) -> Result<Vec<String>, String> {
    args(step)
        .iter()
        .map(|a| {
            a.as_str()
                .map(str::to_string)
                .ok_or_else(|| format!("{}() with an argument that is not a string", name(step)))
        })
        .collect()
}

/// `schemaFromSDL(sdl, path?)…`, read: the schema, the selection, the conditions, the rule.
pub(crate) fn schema_rule(
    id: &str,
    chain: &[Value],
    sidecar: &HashMap<String, usize>,
    registry: &mut Registry,
) -> Result<Rule, String> {
    let head = chain.first().ok_or("an empty chain")?;
    let text = args(head)
        .first()
        .and_then(Value::as_str)
        .ok_or("schemaFromSDL() takes an SDL string")?;
    let file = match args(head).get(1) {
        None | Some(Value::Null) => "<inline>".to_string(),
        Some(Value::String(path)) => path.clone(),
        Some(other) if other.get("$undefined").is_some() => "<inline>".to_string(),
        Some(_) => return Err("schemaFromSDL() with a path that is not a string".to_string()),
    };
    let types = sdl::read(text)?;
    let mut elements: Vec<Element> = Vec::new();
    for (ty, def) in types.iter().enumerate() {
        elements.push(Element { ty, field: None });
        elements.extend((0..def.fields.len()).map(|f| Element { ty, field: Some(f) }));
    }
    let (mut selecting, mut asserting) = (Vec::new(), Vec::new());
    let mut conds = Vec::new();
    let mut kept: Vec<Value> = Vec::new();
    for step in &chain[1..] {
        if marker(step) {
            continue;
        }
        if generic(name(step)) {
            kept.push(step.clone());
            continue;
        }
        let field_of = |e: &Element| e.field.map(|f| &types[e.ty].fields[f]);
        match name(step) {
            "queries" | "mutations" => {
                let (root, words) = if name(step) == "queries" {
                    ("Query", "are queries")
                } else {
                    ("Mutation", "are mutations")
                };
                elements.retain(|e| types[e.ty].name == root && e.field.is_some());
                selecting.push(words.to_string());
            }
            "typesNamed" => {
                let (shown, pattern) =
                    pattern_of(args(step).first().ok_or("typesNamed() takes a pattern")?)?;
                elements.retain(|e| {
                    e.field.is_none()
                        && match &pattern {
                            Pattern::Text(t) => types[e.ty].name == *t,
                            Pattern::Regex(r) => r.test(&types[e.ty].name),
                        }
                });
                selecting.push(format!("types named {shown}"));
            }
            "returnListOf" => {
                let (shown, pattern) = pattern_of(
                    args(step)
                        .first()
                        .ok_or("returnListOf() takes a type name")?,
                )?;
                elements.retain(|e| {
                    field_of(e).and_then(|f| list_inner(&f.ty)).is_some_and(
                        |inner| match &pattern {
                            Pattern::Text(t) => inner == t,
                            Pattern::Regex(r) => r.test(inner),
                        },
                    )
                });
                selecting.push(format!("return list of {shown}"));
            }
            "haveFields" | "acceptArgs" => {
                let names = strings(step)?;
                let quoted: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
                if name(step) == "haveFields" {
                    asserting.push(format!("have fields {}", quoted.join(", ")));
                    conds.push(SchemaCond::HaveFields(names));
                } else {
                    asserting.push(format!("accept args {}", quoted.join(", ")));
                    conds.push(SchemaCond::AcceptArgs(names));
                }
            }
            "haveMatchingResolver" => {
                // A `Map` is carried as its entries (`{"map": [[key, value]…]}`); eess-ts reads
                // `[...map.values()].join('\n')`.
                let entries = args(step)
                    .first()
                    .and_then(|m| m.get("map"))
                    .and_then(Value::as_array)
                    .ok_or("haveMatchingResolver() takes a Map of resolver file texts")?;
                let texts = entries
                    .iter()
                    .map(|e| e.get(1).and_then(Value::as_str))
                    .collect::<Option<Vec<&str>>>()
                    .ok_or("haveMatchingResolver() over a Map whose values are not all texts")?;
                asserting.push("have matching resolver".to_string());
                conds.push(SchemaCond::MatchingResolver(texts.join("\n")));
            }
            other => return Err(format!("`{other}` is not a method of schemaFromSDL()")),
        }
    }
    // `acceptArgs` reads `field.args`, which an input object's field does not have: eess-ts throws
    // a TypeError there (before it reads the names, so with none as well), which is not ported.
    let reads_args = conds.iter().any(|c| matches!(c, SchemaCond::AcceptArgs(_)));
    if reads_args
        && elements.iter().any(|e| {
            e.field
                .is_some_and(|f| types[e.ty].fields[f].args.is_none())
        })
    {
        return Err(
            "acceptArgs() over a field of an input type, where eess-ts throws (an input field has no arguments)"
                .to_string(),
        );
    }
    let mut plan = vec![json!({ "name": "functions", "args": [Value::Null] })];
    plan.extend(kept);
    let mut rule = crate::eval::rule_of(id, &json!({ "chain": plan }), sidecar, registry)?;
    rule.head = "schemaFromSDL".to_string();
    rule.globbed = false;
    rule.sentence = description("schema", &selecting, &asserting);
    rule.words = (selecting, asserting);
    rule.graphql = Some(Family::Schema(Schema {
        file,
        types,
        selected: elements,
        conds,
    }));
    Ok(rule)
}

/// `resolvers(p, glob)…`, read as the `functions()` rule it is underneath.
pub(crate) fn resolvers_rule(
    id: &str,
    chain: &[Value],
    sidecar: &HashMap<String, usize>,
    registry: &mut Registry,
) -> Result<Rule, String> {
    let head = chain.first().ok_or("an empty chain")?;
    let project = args(head)
        .first()
        .cloned()
        .ok_or("resolvers() takes a project")?;
    let glob = args(head)
        .get(1)
        .and_then(Value::as_str)
        .ok_or("resolvers() takes a glob")?
        .to_string();
    let built_by = crate::eval::steps(&project)
        .and_then(|c| c.first())
        .map(name)
        .unwrap_or_default();
    // A project the caller built by hand (`crate::held`) names its tsconfig as `project()` does.
    if built_by != "project" && project.get("held").is_none() {
        return Err(format!(
            "resolvers() over a project built by `{built_by}` (the tsconfig whose folder the glob is read from is not ported)"
        ));
    }
    let mut conditions: Vec<Value> = Vec::new();
    let mut kept: Vec<Value> = Vec::new();
    let mut selecting: Vec<Value> = Vec::new();
    for step in &chain[1..] {
        if marker(step) {
            continue;
        }
        match name(step) {
            step_name if generic(step_name) => kept.push(step.clone()),
            "contain" | "notContain" | "useInsteadOf" => conditions.push(step.clone()),
            // The stand-in condition a selection is read with (`examinedUnits()`, finding 4675).
            "satisfy"
                if args(step)
                    .first()
                    .and_then(|a| a.get("host"))
                    .and_then(Value::as_u64)
                    == Some(crate::host_view::SUBJECTS) =>
            {
                conditions.push(step.clone())
            }
            // A predicate of the `functions()` rule underneath (`fn_eval::pred_of`).
            "resolveFieldReturning" => selecting.push(step.clone()),
            other => return Err(format!("`{other}` is not a method of resolvers()")),
        }
    }
    let mut plan = vec![json!({
        "name": "functions",
        "args": [project, { "includeObjectLiteralFunctions": true }],
    })];
    plan.extend(selecting);
    if !conditions.is_empty() {
        plan.push(json!({ "name": "should", "args": [] }));
        plan.extend(conditions);
    }
    plan.extend(kept);
    let mut rule = crate::eval::rule_of(id, &json!({ "chain": plan }), sidecar, registry)?;
    rule.preds
        .push(crate::eval::Pred::Discovered(crate::glob::Glob::negatable(
            &glob, false,
        )?));
    rule.preds
        .push(crate::eval::Pred::Fn(crate::fn_eval::FnPred::Kind(
            vec![
                crate::functions::CONSTRUCTOR,
                crate::functions::GETTER,
                crate::functions::SETTER,
            ],
            true,
        )));
    // `getProject()` names the project: the gates name the rule by its id, else its sentence.
    rule.globbed = true;
    rule.sentence = description("resolvers", &rule.words.0, &rule.words.1);
    rule.graphql = Some(Family::Resolvers(Resolvers { glob }));
    Ok(rule)
}

/// The tsconfig's folder, absolute: what `path.dirname(p.tsConfigPath)` gives. `None` for a tsconfig
/// read by a relative path: every engine entry (a rule's project, a preset's, `doctor`'s) makes the
/// path absolute from its run's working directory before reading it (finding 4153), so such a
/// project is one read by a relative path directly (a test, the `project` command), whose files are
/// relative too and so under no absolute folder.
fn config_folder(config_path: &str) -> Option<String> {
    let folder = config_path
        .rfind('/')
        .map_or("", |at| &config_path[..at])
        .to_string();
    folder.starts_with('/').then_some(folder)
}

/// `picomatch(glob)(path.relative(dirname(tsConfigPath), file))`, for a file under that folder.
pub(crate) fn discovered(glob: &crate::glob::Glob, config_path: &str, file: &str) -> bool {
    let Some(folder) = config_folder(config_path) else {
        return false;
    };
    let relative = if folder == "/" {
        file.strip_prefix('/')
    } else {
        file.strip_prefix(folder.as_str())
            .and_then(|r| r.strip_prefix('/'))
    };
    relative.is_some_and(|r| glob.is_match(r))
}

/// Why this engine cannot judge a GraphQL rule on this project, where it cannot.
pub(crate) fn cannot_judge(rule: &Rule, project: &Project) -> Option<String> {
    let Some(Family::Resolvers(_)) = &rule.graphql else {
        return None;
    };
    let folder = config_folder(&project.config_path);
    let outside = project.files.iter().find(|f| match &folder {
        Some(folder) => folder != "/" && !f.path.starts_with(&format!("{folder}/")),
        None => true,
    })?;
    Some(format!(
        "resolvers() over a project with a file outside its tsconfig's folder ({}: the relative path picomatch is handed is not ported)",
        outside.path
    ))
}

/// `assertionAdvice()` of a GraphQL rule: `None` for any other rule.
pub(crate) fn assertion_advice(rule: &Rule) -> Option<String> {
    let examples = match rule.graphql.as_ref()? {
        Family::Schema(_) => "haveFields(...) or acceptArgs(...)",
        Family::Resolvers(_) => "contain(...), notContain(...) or useInsteadOf(...)",
    };
    Some(format!(
        "this rule has no condition, so it asserts nothing and can never fail. Add a condition after .should(), e.g. {examples}."
    ))
}

/// `examinedUnitNoun()`, and its singular (`singularise`).
pub(crate) fn unit_noun(rule: &Rule, n: usize) -> &'static str {
    match (&rule.graphql, n == 1) {
        (Some(Family::Schema(_)), false) => "schema types",
        (Some(Family::Schema(_)), true) => "schema type",
        (Some(Family::Resolvers(_)), false) => "resolvers",
        (Some(Family::Resolvers(_)), true) => "resolver",
        (None, false) => "subjects",
        (None, true) => "subject",
    }
}

/// How many elements a schema rule selected (`examinedUnits()`).
pub(crate) fn schema_selected(rule: &Rule) -> Option<usize> {
    match &rule.graphql {
        Some(Family::Schema(schema)) => Some(schema.selected.len()),
        _ => None,
    }
}

/// `describeRule()` of a GraphQL rule: its id, else its sentence; the instruction is the one the
/// rule declares, else its reason (`TerminalBuilder.describeRule`).
pub(crate) fn describe_rule(rule: &Rule, id: Option<&str>) -> Option<Value> {
    rule.graphql.as_ref()?;
    Some(crate::eval::queries::described_as(
        rule,
        id.unwrap_or(&rule.sentence),
        id,
    ))
}

/// `globs()` of a GraphQL rule: a resolver rule's discovery glob, read from the tsconfig's folder;
/// a schema rule declares none.
pub(crate) fn globs(plan: &Value) -> Option<Vec<Value>> {
    let head = crate::eval::steps(plan)?.first()?;
    match name(head) {
        "schemaFromSDL" => Some(Vec::new()),
        "resolvers" => {
            let glob = args(head).get(1).and_then(Value::as_str)?;
            Some(vec![json!({
                "op": "any",
                "children": [{
                    "glob": glob,
                    "kind": "file-path",
                    "base": "tsconfig-relative",
                    "position": "discovery",
                    "origin": format!("resolvers(p, \"{glob}\")"),
                }],
            })])
        }
        _ => None,
    }
}

/// The name a gate finding gives the rule: `describeRule().id || describeRule().rule`.
fn named(rule: &Rule) -> String {
    if rule.id != NO_ID {
        rule.id.clone()
    } else {
        rule.sentence.clone()
    }
}

fn about_the_rule(
    rule: &Rule,
    element: String,
    message: String,
    suggestion: String,
    because: Option<String>,
    docs: Option<&str>,
) -> Finding {
    let keys = if docs.is_some() {
        crate::shapes::ASSERTS_NOTHING
    } else {
        crate::shapes::VACUITY
    };
    Finding {
        because,
        docs: docs.map(str::to_string),
        ..Finding::about_rule(rule, named(rule), element, message, suggestion, keys)
    }
}

/// The discovery-glob finding of a resolver rule whose glob can never match (`deadSelectorFindings`,
/// position `discovery`).
pub(crate) fn dead_discovery(rule: &Rule, ground: &crate::vacuity::Ground) -> Option<Finding> {
    let Some(Family::Resolvers(resolvers)) = &rule.graphql else {
        return None;
    };
    let site = crate::vacuity::declared_site(
        &resolvers.glob,
        "file-path",
        Some("tsconfig-relative"),
        true,
    );
    if !ground.is_dead_site(&site) {
        return None;
    }
    let diagnosis = ground.diagnosis(&site, false)?;
    let scope = if matches!(diagnosis.fault, "dot-segment" | "unanchored") {
        "can never match anything in any project"
    } else {
        "can never match anything in this project"
    };
    let message = format!(
        "This rule's discovery glob resolvers(p, \"{}\") {scope}, so it discovers nothing to check and cannot fail — {}. Correct the glob, or remove the rule. {}",
        resolvers.glob,
        diagnosis.advice,
        eess_kernel::violation::UNSUPPRESSABLE
    );
    Some(about_the_rule(
        rule,
        resolvers.glob.clone(),
        message.clone(),
        message,
        rule.because.clone(),
        None,
    ))
}

/// A schema rule, run as `collectWithAssertionGuard` runs a `GraphqlRuleBuilder`: the assertion
/// gate, the conditions over the selection, the floor, an expired `.expectEmpty()`. With the count
/// examined.
pub(crate) fn judge_schema(rule: &Rule) -> Option<(Vec<Finding>, usize)> {
    let Some(Family::Schema(schema)) = &rule.graphql else {
        return None;
    };
    const UNSUPPRESSABLE: &str = eess_kernel::violation::UNSUPPRESSABLE;
    if schema.conds.is_empty() {
        let advice = format!("{} {UNSUPPRESSABLE}", assertion_advice(rule)?);
        return Some((
            vec![about_the_rule(
                rule,
                named(rule),
                advice.clone(),
                advice,
                None,
                Some(ASSERTION_DOCS),
            )],
            0,
        ));
    }
    let declaration = rule.declaration.as_deref().unwrap_or(".expectEmpty()");
    let examined = schema.selected.len();
    if examined == 0 {
        if rule.expect_empty {
            return Some((Vec::new(), 0));
        }
        let advice = format!(
            "This rule examined 0 schema types, so it enforces nothing as written today. Its own narrowing may have removed them — including any default it applies that you did not write. Either close the gap — widen the selector, or add the code it is waiting for — or declare the empty state with {declaration} — a declaration is an assertion, not a silencer: it fails the day something does match. {UNSUPPRESSABLE} {}",
            eess_kernel::violation::DECLARE_INSTEAD
        );
        return Some((
            vec![about_the_rule(
                rule,
                named(rule),
                advice.clone(),
                advice,
                rule.because.clone(),
                None,
            )],
            0,
        ));
    }
    let mut found = schema_findings(rule, schema);
    found.extend(asks_nothing(rule, schema));
    if rule.expect_empty {
        let message = format!(
            "{declaration} asserted this rule examines nothing, and it examined {examined} {}.",
            unit_noun(rule, examined)
        );
        let suggestion = format!(
            "Remove {declaration} and let the rule enforce itself — it has something to check now, whether because the code changed, because the selection widened, or because an upgrade changed what this rule reads. If instead the selection is wider than you meant, narrow it and keep the declaration. The rule's own violations are reported as separate findings under the same rule id. {UNSUPPRESSABLE}"
        );
        found.insert(
            0,
            about_the_rule(
                rule,
                named(rule),
                message,
                suggestion,
                rule.because.clone(),
                None,
            ),
        );
    }
    Some((found, examined))
}

/// The finding of each condition that is given no name (bug 1272): it asks nothing of any schema. None of a rule that declares
/// `.expectEmpty()`, as for the conditions over modules and slices.
fn asks_nothing(rule: &Rule, schema: &Schema) -> Vec<Finding> {
    if rule.expect_empty {
        return Vec::new();
    }
    let empty = |cond: &SchemaCond| match cond {
        SchemaCond::HaveFields(names) if names.is_empty() => Some(("haveFields()", "field")),
        SchemaCond::AcceptArgs(names) if names.is_empty() => Some(("acceptArgs()", "argument")),
        _ => None,
    };
    let found: Vec<_> = schema.conds.iter().filter_map(empty).collect();
    // A rule with no other condition asserts nothing, which is what a finding with these docs says of it.
    let docs = (found.len() == schema.conds.len()).then_some(ASSERTION_DOCS);
    let told = found.into_iter().map(|(condition, list)| {
        let (message, fix) = crate::eval::asks_nothing::said(condition, list);
        Finding {
            keys: Some(crate::shapes::SLICE_META),
            ..about_the_rule(rule, named(rule), message, fix, rule.because.clone(), docs)
        }
    });
    told.collect()
}

/// What a schema rule asserts nothing by, for one that has conditions: each is given no name.
pub(crate) fn asserts_nothing(rule: &Rule) -> Option<String> {
    let Some(Family::Schema(schema)) = &rule.graphql else {
        return None;
    };
    let first = asks_nothing(rule, schema).into_iter().next()?;
    first.docs.is_some().then(|| {
        let suffix = format!(" {}", eess_kernel::violation::UNSUPPRESSABLE);
        first
            .message
            .strip_suffix(&suffix)
            .unwrap_or(&first.message)
            .to_string()
    })
}

/// Each condition over each selected type or field, in order: a field a type is missing, a field
/// no resolver names, an argument a field is missing.
fn schema_findings(rule: &Rule, schema: &Schema) -> Vec<Finding> {
    let violation = |element: String, message: String| Finding {
        rule: rule.sentence.clone(),
        rule_id: rule.id.clone(),
        severity: "error",
        element,
        file: schema.file.clone(),
        line: 1,
        kind: "violation",
        message,
        because: rule.because.clone(),
        suggestion: rule.suggestion.clone(),
        docs: rule.docs.clone(),
        code_frame: None,
        measured: None,
        related_files: None,
        identity: None,
        framed: false,
        keys: Some(crate::shapes::NO_FRAME),
    };
    let mut found = Vec::new();
    for cond in &schema.conds {
        for element in &schema.selected {
            let ty = &schema.types[element.ty];
            match cond {
                SchemaCond::HaveFields(names) => {
                    for missing in names
                        .iter()
                        .filter(|n| !ty.fields.iter().any(|f| f.name == **n))
                    {
                        found.push(violation(
                            ty.name.clone(),
                            format!("Type \"{}\" is missing field \"{missing}\"", ty.name),
                        ));
                    }
                }
                SchemaCond::MatchingResolver(text) => {
                    let Some(field) = element.field.map(|f| &ty.fields[f]) else {
                        continue;
                    };
                    let shown = format!("{}.{}", ty.name, field.name);
                    if !names_resolver(text, &ty.name, &field.name) {
                        found.push(violation(
                            shown.clone(),
                            format!("Field \"{shown}\" has no matching resolver"),
                        ));
                    }
                }
                SchemaCond::AcceptArgs(names) => {
                    let Some(field) = element.field.map(|f| &ty.fields[f]) else {
                        continue;
                    };
                    let given = field.args.as_deref().unwrap_or_default();
                    let shown = format!("{}.{}", ty.name, field.name);
                    for missing in names.iter().filter(|n| !given.contains(n)) {
                        found.push(violation(
                            shown.clone(),
                            format!("Field \"{shown}\" is missing argument \"{missing}\""),
                        ));
                    }
                }
            }
        }
    }
    found
}

/// Whether the resolvers' text names a field as `haveMatchingResolver` looks for it:
/// `/\b<field>\b/` (a GraphQL name holds only word characters, so it is its own pattern, between
/// two of JavaScript's word boundaries) or `/<Type>\.<field>/`.
fn names_resolver(text: &str, type_name: &str, field: &str) -> bool {
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let bytes = text.as_bytes();
    let bounded = text.match_indices(field).any(|(at, _)| {
        let end = at + field.len();
        let starts = field.bytes().next().is_some_and(word);
        let ends = field.bytes().last().is_some_and(word);
        let before = at > 0 && word(bytes[at - 1]);
        let after = end < bytes.len() && word(bytes[end]);
        // `\b` before a word character needs a non-word one (or the start) before it, and the
        // other way round; the same after.
        (starts != before) && (ends != after)
    });
    bounded || text.contains(&format!("{type_name}.{field}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_resolver_is_named_between_word_boundaries_or_as_type_dot_field() {
        let text = "export function users() {} \nexport function user() {}";
        assert!(names_resolver(text, "Query", "users"));
        assert!(names_resolver(text, "Query", "user"));
        assert!(!names_resolver(text, "Query", "use"));
        assert!(!names_resolver(text, "Query", "posts"));
        assert!(names_resolver("Query.posts = 1", "Query", "posts"));
        assert!(!names_resolver("myposts_", "Query", "posts"));
        assert!(names_resolver("é posts", "Query", "posts"));
    }

    fn read(steps: Value) -> Result<Rule, String> {
        let mut chain = vec![
            json!({ "name": "schemaFromSDL", "args": ["input I { a: Int } type Q { q(x: Int): Int }"] }),
        ];
        chain.extend(steps.as_array().cloned().unwrap_or_default());
        schema_rule(NO_ID, &chain, &HashMap::new(), &mut Registry::new(0))
    }

    #[test]
    fn accept_args_over_an_input_field_is_declined_with_or_without_names() {
        // eess-ts reads `field.args.map(…)` before it looks at a name: it throws either way.
        for names in [json!([]), json!(["x"])] {
            let steps =
                json!([{ "name": "should", "args": [] }, { "name": "acceptArgs", "args": names }]);
            assert!(read(steps).is_err());
        }
        let type_only = json!([{ "name": "typesNamed", "args": ["Q"] }, { "name": "should", "args": [] }, { "name": "acceptArgs", "args": [] }]);
        assert!(read(type_only).is_ok());
    }

    /// What a schema rule of these steps finds: each finding's message, and whether it says that the rule asserts nothing.
    fn told(steps: Value) -> Vec<(String, bool)> {
        let rule = read(steps).expect("a schema rule");
        let (found, _) = judge_schema(&rule).expect("a schema rule");
        let told = found.into_iter().map(|f| (f.message, f.docs.is_some()));
        told.collect()
    }

    #[test]
    fn a_condition_that_is_given_no_name_says_so() {
        let step = |name: &str, args: Value| json!({ "name": name, "args": args });
        let of = |names: &[Value]| {
            let head = [step("typesNamed", json!(["Q"])), step("should", json!([]))];
            Value::Array(head.iter().chain(names).cloned().collect())
        };
        for (condition, list) in [("haveFields", "field"), ("acceptArgs", "argument")] {
            let empty = step(condition, json!([]));
            let said = format!(
                "{condition}() names no {list}, so it asks nothing and can never fail. Name the {list}s that it is about."
            );
            let alone = told(of(std::slice::from_ref(&empty)));
            assert_eq!(alone.len(), 1, "{alone:?}");
            assert!(alone[0].0.starts_with(&said), "{alone:?}");
            assert!(alone[0].1, "it is all the rule has");

            let beside = told(of(&[empty.clone(), step("haveFields", json!(["gone"]))]));
            assert_eq!(beside.len(), 2, "{beside:?}");
            assert_eq!(beside[0].0, "Type \"Q\" is missing field \"gone\"");
            assert!(beside[1].0.starts_with(&said) && !beside[1].1, "{beside:?}");

            // One that says it examines nothing is told that it does, and of its list once it no longer says so.
            let declared = told(of(&[empty, step("expectEmpty", json!([]))]));
            assert_eq!(declared.len(), 1, "{declared:?}");
            assert!(
                declared[0]
                    .0
                    .contains("asserted this rule examines nothing")
            );
        }
        assert_eq!(told(of(&[step("haveFields", json!(["q"]))])), []);
    }

    #[test]
    fn the_inner_type_of_a_list_is_the_shortest_that_leaves_a_closing_bracket() {
        assert_eq!(list_inner("[User!]!"), Some("User"));
        assert_eq!(list_inner("[User]"), Some("User"));
        assert_eq!(list_inner("[[User!]!]!"), Some("[User!]"));
        assert_eq!(list_inner("User"), None);
        assert_eq!(list_inner("[]"), None);
    }
}
