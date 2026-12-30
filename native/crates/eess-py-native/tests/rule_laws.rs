//! What must hold of eess-py's import rules whatever the answer is, checked on the engine alone over the
//! projects of the rule cases (the testing review of plan 0686's tasks 33 to 37): the evaluator is asked
//! nothing, so a mistake the two share is no shelter here, and nothing is recorded. Each law is asked of
//! the conditions the recorded rules hold, over the modules and the environment each is recorded with.
#![expect(
    clippy::unwrap_used,
    reason = "a case runner: it stops on what it cannot read"
)]

#[expect(
    dead_code,
    reason = "shared with the other runners; this one reads no inputs folder"
)]
mod common;
mod written;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use common::{Kind, STACK, json_file};
use eess_py_native::facts::Import;
use eess_py_native::resolve::{Found, ImportResolution, Resolver};
use eess_py_native::{PyVersion, facts, judge, request};
use serde_json::{Value, json};

const RULES: Kind = Kind {
    folder: "py-rules",
    recorder: "rules.py",
};

/// The interpreter whose recorded environment the laws are asked in: they say nothing of a version.
const PYTHON: (&str, PyVersion) = ("3.12", PyVersion::Py312);

/// What a recorded rule judges its modules with: all of its request but its conditions.
#[derive(Clone, Debug)]
struct Context {
    set: String,
    cwd: PathBuf,
    project: Value,
    /// The steps before `.should()`.
    selection: Vec<Value>,
    roots: Vec<Value>,
    environment: Value,
}

/// An import condition as a plan writes it, and the names its rule declares missing.
#[derive(Clone, Debug, PartialEq)]
struct Condition {
    step: Value,
    missing: BTreeSet<String>,
}

/// A finding of a module's: its file, its line, its message, and whether it is a cause.
type Finding = (String, i64, String, bool);

impl Condition {
    fn targets(&self) -> &[Value] {
        self.step["args"].as_array().unwrap()
    }

    /// The module names and the globs its targets hold: what a rule may declare missing.
    fn names(&self) -> BTreeSet<String> {
        let calls = self.targets().iter().map(|target| &target["chain"][0]);
        calls
            .filter(|call| call["name"] == "modulesNamed" || call["name"] == "files")
            .flat_map(|call| call["args"].as_array().unwrap().clone())
            .map(|name| name.as_str().unwrap().to_owned())
            .collect()
    }

    /// Whether the two can stand in one rule and each still declare what it did: a name one declares
    /// missing is not another's to name undeclared.
    fn stands_beside(&self, other: &Condition) -> bool {
        let clear = |a: &Condition, b: &Condition| {
            a.missing
                .iter()
                .all(|name| b.missing.contains(name) || !b.names().contains(name))
        };
        clear(self, other) && clear(other, self)
    }

    /// It with these targets.
    fn with(&self, targets: Vec<Value>) -> Condition {
        Condition {
            step: json!({ "name": self.step["name"], "args": targets }),
            missing: self.missing.clone(),
        }
    }

    /// It as `notImport` or `onlyImport`.
    fn as_step(&self, name: &str) -> Condition {
        Condition {
            step: json!({ "name": name, "args": self.step["args"] }),
            missing: self.missing.clone(),
        }
    }
}

impl Context {
    /// What the engine answers of these conditions, over the context's modules.
    fn answer(&self, selection: &[Value], conditions: &[Condition], select: bool) -> Value {
        let made = json!({ "chain": [{ "name": "project", "args": [self.project] }] });
        // Each condition is of one subject, and a selection alone is of modules.
        let subject = match conditions
            .first()
            .and_then(|condition| condition.step["name"].as_str())
        {
            Some("notCall") => "calls",
            Some("notRead") => "references",
            Some("notBeSilent") => "exceptHandlers",
            Some("haveTypeHints" | "notHaveTypeHints") => "variables",
            Some("haveAReason") => "comments",
            _ => "modules",
        };
        let mut chain = vec![json!({ "name": subject, "args": [made] })];
        chain.extend(selection.iter().cloned());
        if !conditions.is_empty() {
            chain.push(json!({ "name": "should", "args": [] }));
        }
        chain.extend(conditions.iter().map(|condition| condition.step.clone()));
        let missing: BTreeSet<&String> = conditions.iter().flat_map(|c| &c.missing).collect();
        if !missing.is_empty() {
            chain.push(json!({ "name": "expectMissing", "args": missing }));
        }
        let request = json!({
            "plan": { "chain": chain },
            "environment": self.environment,
            "roots": self.roots,
        });
        let cwd = self.cwd.to_string_lossy().into_owned();
        std::thread::Builder::new()
            .stack_size(STACK)
            .spawn(move || {
                let request = request.as_object().unwrap();
                let mut said = judge::rule_request(request, select, &cwd).unwrap().said;
                // A law compares files as written from the working directory, as the report writes them.
                written::as_the_report_writes(&mut said, &cwd);
                said
            })
            .unwrap()
            .join()
            .unwrap()
    }

    /// The findings of the modules judged: one of the rule itself (a target that names nothing) is none.
    fn findings(&self, conditions: &[Condition]) -> BTreeSet<Finding> {
        findings(&self.answer(&self.selection, conditions, false))
    }
}

fn findings(answer: &Value) -> BTreeSet<Finding> {
    assert_eq!(answer["judged"], true, "{answer}");
    let findings = answer["findings"].as_array().unwrap().iter();
    let of = |finding: &Value| finding["file"].as_str().unwrap_or_default().to_owned();
    findings
        .filter(|finding| !of(finding).is_empty())
        .map(|finding| {
            (
                of(finding),
                finding["line"].as_i64().unwrap(),
                finding["message"].as_str().unwrap().to_owned(),
                finding["bypassFilters"] == true,
            )
        })
        .collect()
}

/// Findings by their place and kind, whatever they say.
fn places(findings: &BTreeSet<Finding>) -> BTreeSet<(String, i64, bool)> {
    let place = |(file, line, _, cause): &Finding| (file.clone(), *line, *cause);
    findings.iter().map(place).collect()
}

/// Every rule of imports the cases record: its context and its conditions.
fn recorded() -> Vec<(Context, Vec<Condition>)> {
    let rules = recorded_with(&["notImport", "onlyImport"]);
    assert!(
        rules.len() > 200,
        "only {} rules of imports were read",
        rules.len()
    );
    rules
}

/// Every rule the cases record that has one of the conditions `steps`: its context and those conditions.
fn recorded_with(steps: &[&str]) -> Vec<(Context, Vec<Condition>)> {
    let mut rules = Vec::new();
    for set in RULES.recorded_sets() {
        let dir = RULES.set(&set);
        let cwd = dir.join("fixture").canonicalize().unwrap();
        let doc = json_file(&dir.join("cases.json"));
        for case in json_file(&dir.join("rules.json"))["rules"]
            .as_array()
            .unwrap()
        {
            let chain = case["plan"]["chain"].as_array().unwrap();
            let answer = &doc["answers"][PYTHON.0]["rules"][case["name"].as_str().unwrap()];
            let of = |names: &[&str]| -> Vec<Value> {
                let steps = chain
                    .iter()
                    .filter(|step| names.contains(&step["name"].as_str().unwrap()));
                steps.cloned().collect()
            };
            let conditions = of(steps);
            if conditions.is_empty() || answer["findings"].is_null() {
                continue;
            }
            // An answer to a near name (`not`) is left out: the finding it settles is then on each side of a law.
            let missing: BTreeSet<String> = of(&["expectMissing"])
                .iter()
                .flat_map(|step| step["args"].as_array().unwrap())
                .filter(|named| named.get("not").is_none())
                .map(|name| name.as_str().unwrap().to_owned())
                .collect();
            let mut environment = doc["answers"][PYTHON.0]["environment"].clone();
            for (key, value) in case["environment"].as_object().into_iter().flatten() {
                environment[key] = value.clone();
            }
            let roots = case["roots"]
                .as_array()
                .cloned()
                .unwrap_or_else(|| vec![json!(".")]);
            let context = Context {
                set: set.clone(),
                cwd: cwd.clone(),
                project: chain[0]["args"][0]["chain"][0]["args"][0].clone(),
                selection: of(&["resideIn", "doNotResideIn"]),
                roots: roots
                    .iter()
                    .map(|path| json!({ "path": path, "reason": "the case's" }))
                    .collect(),
                environment,
            };
            let conditions = conditions
                .into_iter()
                .map(|step| {
                    let mut condition = Condition {
                        step,
                        missing: BTreeSet::new(),
                    };
                    let names = condition.names();
                    condition.missing = missing
                        .iter()
                        .filter(|name| names.contains(*name))
                        .cloned()
                        .collect();
                    condition
                })
                .collect();
            rules.push((context, conditions));
        }
    }
    rules
}

/// Each condition the rules of a context's own project hold, over the same modules' project, roots or not.
fn beside(context: &Context, rules: &[(Context, Vec<Condition>)]) -> Vec<Condition> {
    let same = |other: &Context| {
        other.set == context.set && other.project["root"] == context.project["root"]
    };
    let mut conditions: Vec<Condition> = Vec::new();
    for condition in rules
        .iter()
        .filter(|(other, _)| same(other))
        .flat_map(|(_, conditions)| conditions)
    {
        if !conditions.contains(condition) {
            conditions.push(condition.clone());
        }
    }
    conditions
}

/// A pair of conditions for each recorded rule: its first, and some others its project's rules hold, a few
/// for each so that the whole takes seconds, each rule starting at another.
fn pairs() -> Vec<(Context, Condition, Condition)> {
    let rules = recorded();
    let mut pairs = Vec::new();
    for (at, (context, conditions)) in rules.iter().enumerate() {
        let first = &conditions[0];
        let others: Vec<Condition> = beside(context, &rules)
            .into_iter()
            .filter(|other| other != first && first.stands_beside(other))
            .collect();
        let own = conditions.get(1).filter(|own| first.stands_beside(own));
        let some = others
            .iter()
            .cycle()
            .skip(at % others.len().max(1))
            .step_by(3)
            .take(others.len().min(5));
        pairs.extend(
            own.into_iter()
                .chain(some)
                .map(|other| (context.clone(), first.clone(), other.clone())),
        );
    }
    assert!(
        pairs.len() > 800,
        "only {} pairs of conditions",
        pairs.len()
    );
    pairs
}

/// Says each rule that breaks a law, and how many were asked.
fn report(law: &str, asked: usize, broken: &[String]) {
    eprintln!("laws: {law}: {asked} asked");
    assert!(asked > 100, "{law}: only {asked} asked");
    assert!(
        broken.is_empty(),
        "{law}: {} of {asked} do not:\n{}",
        broken.len(),
        broken.join("\n")
    );
}

/// Two conditions in one rule find exactly what each finds alone, in whichever order they are written. A declaration that a
/// name is missing is the rule's, and no condition's: an import of the name is settled by it under every condition of the
/// rule (plan 0686, task 92; spike 1048's table), so each condition is asked alone with what the rule of both declares.
#[test]
fn two_conditions_find_what_each_finds_alone_in_either_order() {
    let (mut asked, mut broken) = (0, Vec::new());
    for (context, a, b) in pairs() {
        let declared: BTreeSet<String> = a.missing.union(&b.missing).cloned().collect();
        let alone = |condition: &Condition| {
            let alone = Condition {
                step: condition.step.clone(),
                missing: declared.clone(),
            };
            context.findings(&[alone])
        };
        let apart: BTreeSet<Finding> = alone(&a).union(&alone(&b)).cloned().collect();
        for both in [[a.clone(), b.clone()], [b.clone(), a.clone()]] {
            asked += 1;
            let together = context.findings(&both);
            if together != apart {
                broken.push(format!(
                    "{context:?}\n  {both:?}\n  together alone: {:?}\n  apart alone: {:?}",
                    together.difference(&apart).collect::<Vec<_>>(),
                    apart.difference(&together).collect::<Vec<_>>()
                ));
            }
        }
    }
    report("conditions together and apart", asked, &broken);
}

/// The order of a condition's targets keeps each finding's place and kind, and `notImport` of two targets
/// finds where `notImport` of either does: a violation where one of them does, else a cause. A place where each alone is a
/// cause by which root comes first may be a violation of the two together, where one order finds what the first names and
/// every other what the second does. That it is then a violation, and not a cause, is not checked here: a verdict by hand does
/// (`workspace`, "a conftest in either package forbidden").
#[test]
fn the_order_of_a_conditions_targets_changes_no_findings_place_or_kind() {
    let (mut asked, mut broken) = (0, Vec::new());
    for (context, a, b) in pairs() {
        asked += 1;
        let targets = [a.targets(), b.targets()].concat();
        let mut whole = a.with(targets.clone());
        whole.missing.extend(b.missing.clone());
        let mut reversed = whole.with(targets.into_iter().rev().collect());
        reversed.missing.clone_from(&whole.missing);
        let found = places(&context.findings(std::slice::from_ref(&whole)));
        if found != places(&context.findings(&[reversed])) {
            broken.push(format!("reversed: {context:?}\n  {whole:?}"));
        }
        let of = |condition: &Condition| context.findings(&[condition.as_step("notImport")]);
        let (both, a, b) = (places(&of(&whole)), of(&a), of(&b));
        let mut either = [places(&a), places(&b)].concat_places();
        for (file, line) in by_the_roots(&a).intersection(&by_the_roots(&b)) {
            let violation = (file.clone(), *line, false);
            if both.contains(&violation) {
                either.remove(&(file.clone(), *line, true));
                either.insert(violation);
            }
        }
        if both != either {
            broken.push(format!(
                "either: {context:?}\n  {whole:?}\n  {both:?}\n  {either:?}"
            ));
        }
    }
    report("the order of targets", asked, &broken);
}

/// The places of the causes that which root comes first decides.
fn by_the_roots(findings: &BTreeSet<Finding>) -> BTreeSet<(String, i64)> {
    let turns = |(_, _, message, cause): &&Finding| *cause && message.contains("root comes first");
    let place = |(file, line, ..): &Finding| (file.clone(), *line);
    findings.iter().filter(turns).map(place).collect()
}

trait Places {
    /// The places of either, a violation over a cause of the same place.
    fn concat_places(&self) -> BTreeSet<(String, i64, bool)>;
}

impl Places for [BTreeSet<(String, i64, bool)>; 2] {
    fn concat_places(&self) -> BTreeSet<(String, i64, bool)> {
        let all: BTreeSet<_> = self.iter().flatten().cloned().collect();
        let violated = |file: &String, line: i64| all.contains(&(file.clone(), line, false));
        let kept = all
            .iter()
            .filter(|(file, line, cause)| !cause || !violated(file, *line));
        kept.cloned().collect()
    }
}

/// A target that names nothing any module imports changes no other finding.
#[test]
fn a_target_that_nothing_imported_is_changes_no_other_finding() {
    let (mut asked, mut broken) = (0, Vec::new());
    for (context, a, b) in pairs() {
        for target in b.targets() {
            let mut alone = b.with(vec![target.clone()]).as_step("notImport");
            alone.missing = alone.names().intersection(&b.missing).cloned().collect();
            if !context.findings(&[alone.clone()]).is_empty() {
                continue;
            }
            asked += 1;
            let mut with = a.with([a.targets(), std::slice::from_ref(target)].concat());
            with.missing.extend(alone.missing);
            let (before, after) = (
                places(&context.findings(std::slice::from_ref(&a))),
                places(&context.findings(std::slice::from_ref(&with))),
            );
            if before != after {
                broken.push(format!(
                    "{context:?}\n  {with:?}\n  without {before:?}\n  with {after:?}"
                ));
            }
        }
    }
    report("a target nothing imported is", asked, &broken);
}

/// The order the roots are given in changes no finding's place or kind: the host sends them in one, and a
/// runner may put any of them first.
#[test]
fn the_order_the_roots_are_given_in_changes_no_findings_place_or_kind() {
    let (mut asked, mut broken) = (0, Vec::new());
    for (context, conditions) in recorded() {
        if context.roots.len() < 2 {
            continue;
        }
        asked += 1;
        let mut reversed = context.clone();
        reversed.roots.reverse();
        let (given, other) = (
            context.findings(&conditions),
            reversed.findings(&conditions),
        );
        if places(&given) != places(&other) {
            broken.push(format!(
                "{context:?}\n  {conditions:?}\n  given {given:?}\n  reversed {other:?}"
            ));
        }
    }
    report("the order of the roots", asked, &broken);
}

/// One context for each project, roots and environment the cases have, over every module of the project.
fn whole_projects() -> Vec<(Context, Vec<Condition>)> {
    whole(recorded())
}

/// [`whole_projects`] of `rules`.
fn whole(rules: Vec<(Context, Vec<Condition>)>) -> Vec<(Context, Vec<Condition>)> {
    let mut seen = BTreeSet::new();
    let mut whole = Vec::new();
    for (context, _) in &rules {
        let key = json!([
            context.set,
            context.project,
            context.roots,
            context.environment
        ])
        .to_string();
        if seen.insert(key) {
            let mut context = context.clone();
            context.selection.clear();
            let conditions = beside(&context, &rules);
            whole.push((context, conditions));
        }
    }
    whole
}

/// What finds the imports of a context's modules, in its environment and by its roots.
fn resolver_of(context: &Context) -> Resolver {
    let cwd = context.cwd.to_string_lossy().into_owned();
    let environment = request::environment(Some(&context.environment), &cwd).unwrap();
    let roots = request::roots(Some(&json!(context.roots)), &context.cwd).unwrap();
    let reading = std::sync::Arc::new(eess_py_native::disk::Reading::new());
    Resolver::new(reading, environment, roots, PYTHON.1)
}

/// The files a context's modules are, from the project's root.
fn files_of(context: &Context) -> Vec<String> {
    let said = context.answer(&context.selection, &[], true);
    let from = |file: &Value| {
        let root = context.project["root"].as_str().unwrap_or(".");
        let file = file["file"].as_str().unwrap();
        file.strip_prefix(&format!("{root}/"))
            .unwrap_or(file)
            .to_owned()
    };
    // A selection that some file with no facts leaves undecided is refused: its project is passed over.
    said["elements"]
        .as_array()
        .into_iter()
        .flatten()
        .map(from)
        .collect()
}

/// Modules judged one at a time are found what they are found judged together.
#[test]
fn modules_judged_one_at_a_time_answer_as_together() {
    let (mut asked, mut broken) = (0, Vec::new());
    for (at, (context, conditions)) in whole_projects().into_iter().enumerate() {
        let some = conditions
            .iter()
            .skip(at % 3)
            .step_by(conditions.len().div_ceil(3).max(1));
        for condition in some {
            let mut apart = BTreeSet::new();
            let files = files_of(&context);
            for file in &files {
                let one = [json!({ "name": "resideIn", "args": [file] })];
                apart.extend(findings(&context.answer(
                    &one,
                    std::slice::from_ref(condition),
                    false,
                )));
            }
            asked += files.len();
            let together = context.findings(std::slice::from_ref(condition));
            if !files.is_empty() && together != apart {
                broken.push(format!("{context:?}\n  {condition:?}"));
            }
        }
    }
    report("modules one at a time", asked, &broken);
}

/// The files a resolution reaches, each by its real path, and whether it is all that is imported.
fn reached(resolution: &ImportResolution) -> Option<Vec<BTreeSet<PathBuf>>> {
    let real = |path: &PathBuf| path.canonicalize().unwrap();
    let files = match &resolution.found {
        Found::File { path, .. } => BTreeSet::from([real(path)]),
        Found::Namespace { portions } => portions.iter().map(real).collect(),
        _ => return None,
    };
    let mut all = vec![files];
    if let Some(submodule) = &resolution.submodule {
        all.extend(reached(submodule)?);
    }
    Some(all)
}

/// Whether the source at `path` has the name `name` at its top level; a star import takes whatever there is.
fn has_symbol(path: &Path, name: &str) -> bool {
    let source = std::fs::read_to_string(path).unwrap_or_default();
    let is_python = path.extension().is_some_and(|suffix| suffix == "py");
    let read = facts(&source, PYTHON.1).ok().filter(|_| is_python);
    name == "*"
        || read.is_some_and(|read| read.scopes.symbols.iter().any(|symbol| symbol.name == name))
}

/// The imports of a context's modules that reach each real file, each by its module's file and its line:
/// those alone on their line, that the code does not handle the absence of.
fn by_real_file(context: &Context) -> BTreeMap<Vec<BTreeSet<PathBuf>>, Vec<(String, i64)>> {
    let resolver = resolver_of(context);
    let root = context.project["root"].as_str().unwrap_or(".");
    let mut imports: BTreeMap<_, Vec<(String, i64)>> = BTreeMap::new();
    for file in files_of(context) {
        let file = if root == "." {
            file
        } else {
            format!("{root}/{file}")
        };
        let path = context.cwd.join(&file);
        let Ok(read) = facts(&std::fs::read_to_string(&path).unwrap(), PYTHON.1) else {
            continue;
        };
        for import in &read.imports {
            let beside = read
                .imports
                .iter()
                .filter(|other| other.line == import.line)
                .count();
            if beside > 1 || import.context.try_import_error {
                continue;
            }
            let (module, name) = (import.module.as_deref(), import.name.as_deref());
            let resolution = resolver.resolve_import(&path, import.level, module, name);
            // `x` of a package that holds no module `x` is an attribute or nothing: another question.
            let package = matches!(
                resolution.found,
                Found::File { package: true, .. } | Found::Namespace { .. }
            );
            if name.is_some() && package && resolution.submodule.is_none() {
                continue;
            }
            // Nor does a plain module hold a name its source does not have: an import of nothing.
            if let (
                Some(name),
                Found::File {
                    path,
                    package: false,
                    ..
                },
            ) = (name, &resolution.found)
                && !has_symbol(path, name)
            {
                continue;
            }
            // Of its own names a module has, as it runs, only those it bound above; whoever imports it has what it ends with: another
            // question (bug 0851). One in a function runs when the module has ended, and one of the module itself names nothing of it: both stay in.
            let real = |path: &Path| path.canonicalize().unwrap();
            if name.is_some()
                && !import.context.function
                && resolution.submodule.is_none()
                && matches!(&resolution.found, Found::File { path: found, .. } if real(found) == real(&path))
            {
                continue;
            }
            if let Some(reached) = reached(&resolution) {
                let at = (file.clone(), i64::try_from(import.line).unwrap());
                imports.entry(reached).or_default().push(at);
            }
        }
    }
    imports
}

/// What an import is answered: nothing, a violation, or a cause.
fn kind_at(found: &BTreeSet<Finding>, (file, line): &(String, i64)) -> &'static str {
    let mut here = found.iter().filter(|(at, on, ..)| at == file && on == line);
    match here.next() {
        None => "passes",
        // What lies behind a link, what turns on the order of the roots, whether a file beside the importing one bears
        // the name, and from which package a module that may set its own reads it, is another question than which file it
        // is: the answer there is that it is not known.
        Some((_, _, message, true))
            if message.contains("reached through a link")
                || message.contains("which root comes first")
                || message.contains("is a module of that name too")
                || message.contains(
                    "its own `__package__`, from which Python reads its relative imports",
                ) =>
        {
            "not asked"
        }
        Some((.., true)) => "a cause",
        Some((.., false)) => "a violation",
    }
}

/// Two imports that reach one real file get the same answer from every target, by whatever name, link or
/// root each reaches it.
#[test]
fn two_imports_of_one_file_are_answered_alike() {
    let (mut asked, mut broken) = (0, Vec::new());
    for (context, conditions) in whole_projects() {
        let mut groups = by_real_file(&context);
        groups.retain(|_, group| group.len() > 1);
        if groups.is_empty() {
            continue;
        }
        let targets: BTreeSet<String> = conditions
            .iter()
            .flat_map(|condition| condition.targets().iter().map(Value::to_string))
            .collect();
        for target in &targets {
            let target: Value = serde_json::from_str(target).unwrap();
            for step in ["notImport", "onlyImport"] {
                let condition = Condition {
                    step: json!({ "name": step, "args": [target] }),
                    missing: BTreeSet::new(),
                };
                let found = context.findings(&[condition]);
                for (reached, group) in &groups {
                    // What `onlyImport` asks of a `from` import turns on what its package binds by the name.
                    if step == "onlyImport" && reached.len() > 1 {
                        continue;
                    }
                    asked += 1;
                    let kinds: BTreeMap<_, _> =
                        group.iter().map(|at| (at, kind_at(&found, at))).collect();
                    let answers: BTreeSet<&str> = kinds
                        .values()
                        .copied()
                        .filter(|kind| *kind != "not asked")
                        .collect();
                    if answers.len() > 1 {
                        broken.push(format!(
                            "{} {:?} {step}({target}): {kinds:?}",
                            context.set, context.roots
                        ));
                    }
                }
            }
        }
    }
    report("two imports of one file", asked, &broken);
}

/// The rule of no cycles, with deferred imports counted or left out.
fn free_of_cycles(ignoring_deferred: bool) -> Condition {
    let options = json!({ "ignoring": "deferred-imports" });
    let args = if ignoring_deferred {
        json!([options])
    } else {
        json!([])
    };
    Condition {
        step: json!({ "name": "beFreeOfCycles", "args": args }),
        missing: BTreeSet::new(),
    }
}

/// Each project recorded for its cycles, over all its modules, and some of the others.
fn projects_with_cycles() -> Vec<Context> {
    let cycles = whole(recorded_with(&["beFreeOfCycles"]));
    let others = whole_projects().into_iter().step_by(5);
    let every = cycles.into_iter().chain(others);
    every.map(|(context, _)| context).collect()
}

/// The findings that are no causes, by their places.
fn found(findings: &BTreeSet<Finding>) -> BTreeSet<(String, i64)> {
    let found = findings.iter().filter(|(.., cause)| !cause);
    found
        .map(|(file, line, ..)| (file.clone(), *line))
        .collect()
}

/// Whether a module is on a cycle is said of it alone as with every other, and whatever order the roots are in; and a
/// cycle found with deferred imports left out is found with them.
#[test]
fn a_cycle_is_found_of_one_module_as_of_all_in_any_order_of_the_roots() {
    let (mut asked, mut broken) = (0, Vec::new());
    for context in projects_with_cycles() {
        let mut every = BTreeSet::new();
        for ignoring in [false, true] {
            let condition = free_of_cycles(ignoring);
            let together = context.findings(std::slice::from_ref(&condition));
            let mut apart = BTreeSet::new();
            // One by one of the rule that counts every import, which reads the most of each.
            let files = if ignoring {
                Vec::new()
            } else {
                files_of(&context)
            };
            for file in &files {
                let one = [json!({ "name": "resideIn", "args": [file] })];
                apart.extend(findings(&context.answer(
                    &one,
                    std::slice::from_ref(&condition),
                    false,
                )));
            }
            asked += files.len();
            if !files.is_empty() && together != apart {
                broken.push(format!(
                    "apart: {context:?}\n  {:?}",
                    together.symmetric_difference(&apart).collect::<Vec<_>>()
                ));
            }
            let mut reversed = context.clone();
            reversed.roots.reverse();
            if places(&together) != places(&reversed.findings(&[condition])) {
                broken.push(format!("the roots reversed: {context:?}"));
            }
            if ignoring && !found(&together).is_subset(&every) {
                broken.push(format!("only with deferred imports left out: {context:?}"));
            }
            every.extend(found(&together));
        }
    }
    report("cycles of one module and of all", asked, &broken);
}

/// The module that an import statement at `path` names: a relative one by the module's own name, which the nearest folder that it is
/// imported from gives it.
fn module_of(
    context: &Context,
    resolver: &Resolver,
    path: &Path,
    import: &Import,
) -> Option<String> {
    let (module, name) = (import.module.as_deref(), import.name.as_deref());
    let found = resolver.resolve_import(path, import.level, module, name);
    let by_its_path = || {
        let roots = context.roots.iter().map(|root| &root["path"]);
        let folders = roots.chain(context.environment["sys_path"].as_array()?);
        let folders = folders.map(|folder| context.cwd.join(folder.as_str().unwrap()));
        let under = folders.filter_map(|folder| path.strip_prefix(folder).ok());
        let inside = under.min_by_key(|inside| inside.components().count())?;
        let over = inside
            .ancestors()
            .nth(usize::try_from(import.level).unwrap())?;
        let over = over.iter().map(|part| part.to_str().unwrap());
        Some(over.chain(module).collect::<Vec<_>>().join("."))
    };
    let is_relative = import.level > 0;
    let module = found.module;
    module.or_else(|| is_relative.then(by_its_path).flatten())
}

/// What the reads of the module `file` import, each by its line, as the rule's guide says it: a read of a name through an import counts as
/// an import of what it reads, made where the read stands, and what a statement has loaded that always ran before it, or that gives the name, adds nothing. Written from that
/// sentence and from what finds a module by its name, and not from what the engine makes of a read. What a `from` import takes is taken
/// for its module: where it may be something else, the rule says so and finds no cycle by it.
///
/// Where a statement has always run by ([`Import::made`]) is the engine's own word here too, so no law guards it: one
/// that reaches too far finds less, and is asked for nothing. The evaluator works it out from CPython's tree, and the recorded rules hold it to Python.
fn imported_by_reads(context: &Context, resolver: &Resolver, file: &str) -> Vec<(i64, String)> {
    let path = context.cwd.join(file);
    let source = std::fs::read_to_string(&path).unwrap_or_default();
    let Ok(read) = facts(&source, PYTHON.1) else {
        return Vec::new();
    };
    let place = |module: &str| match resolver.resolve_import(&path, 0, Some(module), None).found {
        Found::File { path, .. } => Some(path),
        _ => None,
    };
    let is_there = |package: &str, name: &str| {
        let found = resolver.resolve_import(&path, 0, Some(package), Some(name));
        found.submodule.is_some()
    };
    // By an assignment of its own, where an import of its own may give it its module.
    let sets = |package: &str, name: &str| {
        let source = place(package).map(|init| std::fs::read_to_string(init).unwrap_or_default());
        let read = source.and_then(|source| facts(&source, PYTHON.1).ok());
        let mut symbols = read.into_iter().flat_map(|read| read.scopes.symbols);
        symbols.any(|symbol| symbol.name == name && symbol.flags.contains(&"assigned"))
    };
    // The packages over the module are running while it is, whatever loads them, so none is yet a name of the package over it.
    let is_running = |module: &str| {
        let init = place(module).filter(|init| init.ends_with("__init__.py"));
        init.is_some_and(|init| path.starts_with(init.parent().unwrap()))
    };
    // What each import statement binds: a module, or a name of one. And what each loads, with where in the file it has.
    let (mut binds, mut loads) = (Vec::new(), Vec::new());
    for (index, import) in read.imports.iter().enumerate() {
        let module = module_of(context, resolver, &path, import);
        let name = import.name.as_ref();
        if let Some(module) = &module
            && !import.context.type_checking
        {
            let over = module.match_indices('.');
            let over = over.map(|(end, _)| module[..end].to_owned());
            let taken = name.map(|name| format!("{module}.{name}"));
            let all = over.chain(taken).chain([module.clone()]);
            loads.extend(all.map(|loaded| (loaded, index, import.made.clone())));
        }
        binds.push(module.map(|module| match (name, &import.asname) {
            (None, None) => (module.split('.').next().unwrap().to_owned(), None),
            _ => (module, name),
        }));
    }
    let mut imported = Vec::new();
    for reference in &read.references {
        let by = reference.resolved.imports.iter();
        for (by, (mut at, taken)) in by.filter_map(|index| Some((*index, binds[*index].clone()?))) {
            for name in taken.into_iter().chain(&reference.parts[1..]) {
                let to = format!("{at}.{name}");
                let is_there = is_there(&at, name);
                let has_it = is_there
                    && (loads.iter()).any(|(loaded, index, made)| {
                        *loaded == to
                            && (*index == by
                                || made.iter().any(|made| made.contains(&reference.at)))
                    });
                let of_the_package = (!has_it || sets(&at, name)).then_some(&at);
                let of_itself = (is_there && (!has_it || is_running(&to))).then_some(&to);
                for module in of_the_package.into_iter().chain(of_itself) {
                    let file = place(module);
                    let file = file
                        .and_then(|file| Some(file.strip_prefix(&context.cwd).ok()?.to_owned()));
                    let line = i64::try_from(reference.line).unwrap();
                    imported.extend(file.map(|file| (line, file.display().to_string())));
                }
                if !is_there {
                    break;
                }
                at = to;
            }
        }
    }
    imported
}

/// Each import found on a cycle leads back to its module by imports that `notImport` forbids, and the packages those run:
/// the two conditions read an import alike. Every file is forbidden in turn, so what each module imports is the engine's own answer.
/// Each read found on one leads back too, by what [`imported_by_reads`] says that it imports (bug 0979).
#[test]
fn a_cycle_goes_by_the_imports_that_not_import_finds() {
    let (mut asked, mut broken) = (0, Vec::new());
    for context in projects_with_cycles() {
        let on_a_cycle = found(&context.findings(&[free_of_cycles(false)]));
        // A project with a file of no facts hands back no list of its modules, and is passed over.
        let files = files_of(&context);
        if on_a_cycle.is_empty() || files.is_empty() {
            continue;
        }
        let root = context.project["root"].as_str().unwrap_or(".").to_owned();
        let from_cwd = |file: &String| match root.as_str() {
            "." => file.clone(),
            root => format!("{root}/{file}"),
        };
        let mut imported: BTreeMap<String, BTreeSet<(i64, String)>> = BTreeMap::new();
        let resolver = resolver_of(&context);
        for file in files {
            let from = from_cwd(&file);
            let by_reads = imported_by_reads(&context, &resolver, &from);
            imported.entry(from).or_default().extend(by_reads);
            let target = json!({ "chain": [{ "name": "files", "args": [file] }] });
            let forbidden = Condition {
                step: json!({ "name": "notImport", "args": [target] }),
                missing: BTreeSet::new(),
            };
            // Found, or not known: which of two files an import is may turn on the order of the roots.
            for (from, line, ..) in context.findings(&[forbidden]) {
                let found = from_cwd(&file);
                // And the packages over it, which Python runs on the way, but for those over the importing module.
                let over = Path::new(&found).ancestors().skip(1);
                let over = over.filter(|folder| !Path::new(&from).starts_with(folder));
                let over = over.map(|folder| folder.join("__init__.py").display().to_string());
                let run = over.filter(|init| context.cwd.join(init).is_file());
                let to = std::iter::once(found.clone()).chain(run);
                let to: Vec<(i64, String)> = to.map(|to| (line, to)).collect();
                imported.entry(from).or_default().extend(to);
            }
        }
        for (file, line) in on_a_cycle {
            asked += 1;
            let (mut met, mut queue) = (BTreeSet::new(), Vec::new());
            let first = imported.get(&file).into_iter().flatten();
            queue.extend(
                first
                    .filter(|(at, _)| *at == line)
                    .map(|(_, to)| to.clone()),
            );
            while let Some(at) = queue.pop() {
                if met.insert(at.clone()) {
                    queue.extend(
                        imported
                            .get(&at)
                            .into_iter()
                            .flatten()
                            .map(|(_, to)| to.clone()),
                    );
                }
            }
            // A cycle may go by a file the walk did not keep, which no rule selects: `ignored` is the one such project.
            if !met.contains(&file) && root != "ignored" {
                broken.push(format!("{file}:{line} in {context:?}"));
            }
        }
    }
    report("cycles by what notImport finds", asked, &broken);
}

/// The rule that forbids `names` to a call, or to a read.
fn forbids(step: &str, names: &[String]) -> Condition {
    Condition {
        step: json!({ "name": step, "args": names }),
        missing: BTreeSet::new(),
    }
}

/// Each project recorded for what its calls and its reads name, over all its modules, with each name its rules ask for.
fn projects_with_names() -> Vec<(Context, Vec<String>)> {
    let every = whole(recorded_with(&["notCall", "notRead"])).into_iter();
    // Once for each project and its roots: what another environment of one says changes no law, and takes as long again.
    let mut met = BTreeSet::new();
    every
        .filter(|(context, _)| {
            let key = json!([context.set, context.project["root"], context.roots]);
            met.insert(key.to_string())
        })
        .map(|(context, conditions)| {
            let names = conditions.iter().flat_map(Condition::targets);
            let names: BTreeSet<String> = names
                .map(|name| name.as_str().unwrap().to_owned())
                .collect();
            (context, names.into_iter().collect())
        })
        .collect()
}

/// A rule that forbids several names finds where a rule of each does, in either order of them and of the roots, and of one
/// file as of all: a violation where a rule of one finds one. Where each alone is a cause it is a cause, or a violation where two
/// of them are causes there: of a read that is one of two names nobody knows which, but that it is forbidden. A name of
/// `builtins` is the name alone.
#[test]
fn several_names_are_found_where_each_is_whatever_their_order() {
    let (mut asked, mut broken) = (0, Vec::new());
    for (context, names) in projects_with_names() {
        for step in ["notCall", "notRead"] {
            let all = forbids(step, &names);
            let together = context.findings(std::slice::from_ref(&all));
            let mut apart = BTreeMap::new();
            let mut causes_at: BTreeMap<(String, i64), Vec<&String>> = BTreeMap::new();
            for name in &names {
                let one = context.findings(&[forbids(step, std::slice::from_ref(name))]);
                asked += 1;
                if !name.contains('.') {
                    let of_builtins = format!("builtins.{name}");
                    let same = context.findings(&[forbids(step, &[of_builtins])]);
                    if places(&one) != places(&same) {
                        broken.push(format!("{step} {name} and as a builtin's: {context:?}"));
                    }
                }
                // Whether one name alone is found at each place, and how many may be.
                let places: BTreeSet<_> = one
                    .into_iter()
                    .map(|(file, line, _, cause)| ((file, line), cause))
                    .collect();
                for (place, cause) in places {
                    if cause {
                        causes_at.entry(place.clone()).or_default().push(name);
                    }
                    let (found, may_be) = apart.entry(place).or_insert((false, 0));
                    *found |= !cause;
                    *may_be += usize::from(cause);
                }
            }
            let mut of_all = BTreeMap::new();
            for (file, line, _, cause) in &together {
                let only_a_cause = of_all.entry((file.clone(), *line)).or_insert(true);
                *only_a_cause &= cause;
            }
            let same = of_all.keys().eq(apart.keys());
            let as_sure = of_all.iter().all(|(place, only_a_cause)| {
                let (found, may_be) = apart.get(place).copied().unwrap_or_default();
                if found {
                    !only_a_cause
                } else {
                    *only_a_cause || may_be > 1
                }
            });
            if !same || !as_sure {
                broken.push(format!("{step} {names:?}, each alone: {context:?}"));
            }
            // Where several names, each alone a cause, are found for certain together, the read is one of them: without any one
            // of them it may be that one, so the others are no longer certain there. A third value the read may have is then seen
            // where the rule asks for it too (the enforcement review, R4).
            let promoted = of_all.iter().filter(|(place, only_a_cause)| {
                !**only_a_cause && !apart.get(*place).is_some_and(|(found, _)| *found)
            });
            for (place, _) in promoted {
                for left_out in causes_at.get(place).into_iter().flatten() {
                    let covered = names.iter().any(|other| {
                        other != *left_out
                            && (left_out.starts_with(&format!("{other}."))
                                || (step == "notRead"
                                    && other.starts_with(&format!("{left_out}.")))
                                || *left_out == &format!("builtins.{other}")
                                || *other == format!("builtins.{left_out}"))
                    });
                    let rest: Vec<String> = names
                        .iter()
                        .filter(|name| name != left_out)
                        .cloned()
                        .collect();
                    if covered || rest.is_empty() {
                        continue;
                    }
                    asked += 1;
                    let without = context.findings(&[forbids(step, &rest)]);
                    let certain = without.iter().any(|(file, line, _, cause)| {
                        (file, line) == (&place.0, &place.1) && !cause
                    });
                    if certain {
                        broken.push(format!(
                            "{step} {names:?} without {left_out}, at {place:?}: {context:?}"
                        ));
                    }
                }
            }
            let reversed: Vec<String> = names.iter().rev().cloned().collect();
            let mut roots = context.clone();
            roots.roots.reverse();
            for (what, other) in [
                ("the names", context.findings(&[forbids(step, &reversed)])),
                ("the roots", roots.findings(std::slice::from_ref(&all))),
            ] {
                if places(&other) != places(&together) {
                    broken.push(format!("{step} {names:?}, {what} reversed: {context:?}"));
                }
            }
            let files = files_of(&context);
            let mut by_file = BTreeSet::new();
            for file in &files {
                let one = [json!({ "name": "resideIn", "args": [file] })];
                let said = context.answer(&one, std::slice::from_ref(&all), false);
                by_file.extend(findings(&said));
            }
            asked += files.len();
            if !files.is_empty() && by_file != together {
                broken.push(format!("{step} {names:?}, one file at a time: {context:?}"));
            }
        }
    }
    report("several names", asked, &broken);
}

/// A call of a name reads it: where `notCall` finds a name, `notRead` finds it too, as surely or more so, for it finds what is
/// under the name as well: of `node = os.getenv` and `node = node.f` a call may be of another, and a read is of `os.getenv`.
#[test]
fn what_is_called_is_read() {
    let (mut asked, mut broken) = (0, Vec::new());
    for (context, names) in projects_with_names() {
        for name in &names {
            let of = |step| places(&context.findings(&[forbids(step, std::slice::from_ref(name))]));
            let (called, read) = (of("notCall"), of("notRead"));
            asked += called.len();
            for (file, line, cause) in called.difference(&read) {
                if *cause && read.contains(&(file.clone(), *line, false)) {
                    continue;
                }
                broken.push(format!("{name} {file}:{line} cause {cause}: {context:?}"));
            }
        }
    }
    report("what is called is read", asked, &broken);
}

/// The filter `call` keeps the calls that `notCall` of the same names finds, and no other: over what it keeps, `notCall` finds each,
/// and nothing else is examined. Where `notCall` has a cause the filter has one, so no call is left out unsaid.
#[test]
fn what_the_call_filter_keeps_is_what_not_call_finds() {
    let (mut asked, mut broken) = (0, Vec::new());
    for (context, names) in projects_with_names() {
        let each = names.iter().map(std::slice::from_ref);
        for names in each.chain([names.as_slice()]) {
            asked += 1;
            let forbidden = [forbids("notCall", names)];
            let mut kept = context.clone();
            kept.selection
                .push(json!({ "name": "call", "args": names }));
            let of_all = context.findings(&forbidden);
            let answer = kept.answer(&kept.selection, &forbidden, false);
            let found = answer["findings"].as_array().unwrap();
            let sure = found.iter().filter(|f| f["bypassFilters"] != true);
            if places(&findings(&answer)) != places(&of_all)
                || answer["examined"].as_u64() != u64::try_from(sure.count()).ok()
            {
                broken.push(format!("{names:?}: {context:?}"));
            }
        }
    }
    report("what the call filter keeps", asked, &broken);
}

/// The files that something is found in.
fn files_among(findings: &BTreeSet<Finding>) -> BTreeSet<String> {
    findings.iter().map(|(file, ..)| file.clone()).collect()
}

/// How many names the law below asks of each name.
const OTHERS: usize = 2;

/// A `notCall` that is said to forbid nothing beside a `call`, over a project or over one file of it, finds nothing of what the
/// filter keeps anywhere in the project; and one of several names is said so where a rule of each of them is.
#[test]
fn a_not_call_said_to_forbid_nothing_finds_nothing() {
    let (mut asked, mut said, mut broken) = (0, 0, Vec::new());
    for (context, names) in projects_with_names() {
        let ask = |kept: &String, forbidden: &[String], file: Option<&String>| {
            let mut selection = context.selection.clone();
            let only = file.map(|file| json!({ "name": "resideIn", "args": [file] }));
            selection.extend(only);
            selection.push(json!({ "name": "call", "args": [kept] }));
            let answer = context.answer(&selection, &[forbids("notCall", forbidden)], false);
            let found = answer["findings"].as_array().unwrap();
            let nothing = |f: &Value| {
                f["message"]
                    .as_str()
                    .is_some_and(|m| m.contains(" forbids nothing: "))
            };
            (
                found.iter().any(nothing),
                found.iter().all(nothing),
                findings(&answer),
            )
        };
        for (at, kept) in names.iter().enumerate() {
            // The names after it, those of its own module first: one project has 89.
            let after = names.iter().cycle().skip(at + 1).take(names.len() - 1);
            let others: Vec<String> = after.take(OTHERS).cloned().collect();
            let (mut each, mut elsewhere) = (true, None);
            for forbidden in &others {
                asked += 1;
                let forbidden = std::slice::from_ref(forbidden);
                let (never, _, found) = ask(kept, forbidden, None);
                said += usize::from(never);
                each &= never;
                let certain = found.iter().filter(|(.., cause)| !cause);
                let files: BTreeSet<String> = certain.map(|(file, ..)| file.clone()).collect();
                if files.is_empty() {
                    continue;
                }
                // Where it finds in one file, it is not said over another whose calls are not of the name.
                let elsewhere = elsewhere.get_or_insert_with(|| {
                    let of_it = [forbids("notCall", std::slice::from_ref(kept))];
                    files_among(&context.findings(&of_it))
                });
                for file in elsewhere.difference(&files) {
                    if ask(kept, forbidden, Some(file)).0 {
                        broken.push(format!("{kept} and {forbidden:?} in {file}: {context:?}"));
                    }
                }
            }
            if others.is_empty() {
                continue;
            }
            let (never, clean, _) = ask(kept, &others, None);
            if clean && never != each {
                broken.push(format!("{kept} and all the others: {context:?}"));
            }
        }
    }
    assert!(said > 0, "said of none of {asked}");
    report("a notCall said to forbid nothing", asked, &broken);
}

/// A condition of these arguments.
fn condition(name: &str, args: Value) -> Condition {
    Condition {
        step: json!({ "name": name, "args": args }),
        missing: BTreeSet::new(),
    }
}

/// `context` over what its filter `name` selects of it.
fn filtered(context: &Context, name: &str) -> Context {
    let mut filtered = context.clone();
    filtered.selection.push(json!({ "name": name, "args": [] }));
    filtered
}

/// Every project the cases record, over all its modules: those recorded for their handlers, and the others.
fn every_project() -> Vec<Context> {
    let of_names = recorded_with(&["notBeSilent", "notCall", "notRead"]);
    let every = whole(of_names).into_iter().chain(whole_projects());
    let mut met = BTreeSet::new();
    every
        .map(|(context, _)| context)
        .filter(|context| {
            let key = json!([context.set, context.project, context.roots]);
            met.insert(key.to_string())
        })
        .collect()
}

/// What is said of handlers, variables and comments is said of one file as of all, in any order of the roots; a filter only
/// leaves out; and no name is found both with a hint and without one.
#[test]
fn handlers_variables_and_comments_are_judged_of_one_file_as_of_all() {
    let (mut asked, mut broken) = (0, Vec::new());
    for context in every_project() {
        let files = files_of(&context);
        let mut reversed = context.clone();
        reversed.roots.reverse();
        for (name, args, filter) in [
            ("notBeSilent", json!([]), "catchBroadly"),
            ("haveTypeHints", json!([]), "areClassFields"),
            ("haveTypeHints", json!([{ "refuseAny": true }]), "arePublic"),
            ("haveAReason", json!([]), "areTypeIgnores"),
        ] {
            let condition = [condition(name, args)];
            let fewer = filtered(&context, filter);
            // Which comments a rule means is always said, so there is no rule of all to ask.
            let whole = if filter == "areTypeIgnores" {
                &fewer
            } else {
                &context
            };
            let (all, some) = (whole.findings(&condition), fewer.findings(&condition));
            if !found(&some).is_subset(&found(&all)) {
                broken.push(format!("{filter} adds to {name}: {context:?}"));
            }
            if places(&some) != places(&filtered(&reversed, filter).findings(&condition)) {
                broken.push(format!("{filter} {name}, the roots reversed: {context:?}"));
            }
            let mut apart = BTreeSet::new();
            for file in &files {
                let one = json!({ "name": "resideIn", "args": [file] });
                let selection = [fewer.selection.as_slice(), &[one]].concat();
                apart.extend(findings(&context.answer(&selection, &condition, false)));
            }
            asked += files.len();
            if !files.is_empty() && apart != some {
                broken.push(format!("{filter} {name}, one file at a time: {context:?}"));
            }
        }
        let without = found(&context.findings(&[condition("haveTypeHints", json!([]))]));
        let with = context.findings(&[condition("notHaveTypeHints", json!([]))]);
        let on_one_line = found(&with).intersection(&without).count();
        // Two names may share a line; no recorded project has one with a hint beside one without.
        if on_one_line > 0 {
            broken.push(format!("a hint and none on one line: {context:?}"));
        }
    }
    report(
        "handlers, variables and comments, a file at a time",
        asked,
        &broken,
    );
}

/// A handler is broad by the name it reads: where one is found by its type, `notRead` finds `Exception` or `BaseException`
/// between it and the handler's body, as surely.
#[test]
fn a_broad_handler_reads_the_name_that_makes_it_so() {
    let (mut asked, mut broken) = (0, Vec::new());
    for context in every_project() {
        let broad = filtered(&context, "catchBroadly");
        let silent = broad.findings(&[condition("notBeSilent", json!([]))]);
        let names = ["Exception".to_owned(), "BaseException".to_owned()];
        let read = context.findings(&[forbids("notRead", &names)]);
        for (file, line, message, cause) in silent {
            if cause || message.starts_with("`except:`") {
                continue;
            }
            asked += 1;
            // A type over several lines names it on one of the next few.
            let is = |(at, on, _, cause): &Finding| {
                let lines = if message.contains('…') { 9 } else { 0 };
                *at == file && !cause && (line..=line + lines).contains(on)
            };
            if !read.iter().any(is) {
                broken.push(format!("{file}:{line} {message}: {context:?}"));
            }
        }
    }
    eprintln!("laws: a broad handler reads its name: {asked} asked");
    assert!(asked > 30, "only {asked} broad handlers were found");
    assert!(broken.is_empty(), "{}", broken.join("\n"));
}

/// The folder the cases lie in is the one the runner of the cases reads.
#[test]
fn the_laws_read_the_rule_cases() {
    assert!(RULES.recorded_sets().iter().any(|set| set == "identity"));
    assert!(Path::new(&RULES.set("identity")).join("fixture").is_dir());
}
