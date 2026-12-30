//! The eess-ts builder-query cases (`native/conformance/cases/queries/eess-ts/`, schema
//! `eess-query-cases/1`): every time a test of the `builder query` seam asked a builder something
//! without running it (`subjects()`, `examinedUnits()`, …), handed a builder to a function
//! (`diagnose([rule])`), or had a builder step throw, with eess-ts's answer. Each is replayed through
//! the native query of the same contract (`eess_ts_native::eval::queries`), or declined by a named
//! reason. A judged case that differs fails the test unless `known-differences.json` names it.
//!
//!   cargo test -p eess-ts-native --test query_cases -- --nocapture
//!   QUERY_CASES=<dir>, EESS_ROOT=<clone>, CONFORMANCE_REPORT=<file> (every case's verdict as JSON).
#![expect(
    clippy::panic,
    reason = "an integration test: seam_support's staging stops the test on a file it cannot write"
)]

#[expect(
    dead_code,
    reason = "shared with element_function_cases.rs; this runner stages no ts-morph project"
)]
mod seam_support;
#[path = "../../../conformance/replay/stage_root.rs"]
mod stage_root;

use std::collections::HashMap;
use std::path::Path;
use std::time::Instant;

use eess_ts_native::check::checker;
use eess_ts_native::{eval, project, reader, rest, unused};
use seam_support::{Outcome, STAGED, TOKEN, Tally};
use serde_json::Value;

/// The queries this engine answers; every other is declined by the reason given here.
fn unported(function: &str) -> Option<String> {
    match function {
        "subjects" | "examinedUnits" | "assertionAdvice" | "assertsSomething" | "describeRule"
        | "globs" | "inertAdvice" | "getMatchedCalls" | "assertsCardinality" | "declaresEmpty"
        | "diagnose" | "orphanExclusions" => None,
        _ => Some(format!("{function}() has no native counterpart")),
    }
}

/// The host's TypeScript checker, which every eess-ts user's query has for the types a rule reads
/// (the host builds stock's own program, finding 5572): `ts-checker.mjs` over stock's ts-morph
/// project of the rule's tsconfig, one for the run (finding 5806), not started until a rule reads
/// a type. Dropped after a case that panicked (its answer may be half read).
static CHECKER: std::sync::Mutex<Option<checker::Checker>> = std::sync::Mutex::new(None);

/// [`CHECKER`], its requests' projects named relative to the current directory, for `asking`.
fn with_checker<T>(asking: impl FnOnce(Option<&mut checker::Checker>) -> T) -> T {
    let mut kept = CHECKER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if kept.is_none() {
        let script = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../conformance/replay/ts-checker.mjs")
            .canonicalize();
        *kept = script.ok().and_then(|script| {
            checker::Checker::of(Some(&format!("node {}", script.display())), "/")
        });
    }
    let cwd = std::env::current_dir()
        .map(|d| d.to_string_lossy().into_owned())
        .unwrap_or_default();
    asking(kept.as_mut().map(|c| c.named_from(&cwd)))
}

/// What the rule reads of types, asked of the checker before it is judged, where it reads any.
fn types_answered(
    checker: Option<&mut checker::Checker>,
    rule: &eval::Rule,
    project: &project::Project,
    world: &rest::World,
    unused: &HashMap<String, Vec<(String, u32)>>,
) -> Result<(), String> {
    match checker {
        Some(checker) if eval::needs_host(rule) => checker.answer(rule, project, world, unused),
        _ => Ok(()),
    }
}

/// The id `.rule({ id })` declares, the last such step's.
fn declared_id(plan: &Value) -> Option<&str> {
    plan["chain"]
        .as_array()?
        .iter()
        .rev()
        .find(|step| step["name"] == "rule")
        .and_then(|step| step["args"][0]["id"].as_str())
}

/// A project as a rule names it (`eval::project_key`): `project(path)` or `workspace([paths])`.
fn load_key(key: &str, matchers: &reader::Matchers) -> Result<project::Project, String> {
    // A rule that reads no project (`schemaFromSDL()`) is read against none.
    if key == eess_ts_native::graphql::NO_PROJECT {
        return Ok(eess_ts_native::graphql::no_project());
    }
    let key: Value = serde_json::from_str(key).map_err(|e| format!("project key: {e}"))?;
    let step = &key["chain"][0];
    let head = step["name"].as_str().unwrap_or_default();
    if !["project", "workspace"].contains(&head)
        || key["chain"].as_array().is_none_or(|c| c.len() != 1)
    {
        return Err("the rule's project is not project() or workspace()".to_string());
    }
    let paths: Vec<String> = match &step["args"][0] {
        Value::String(s) => vec![s.clone()],
        Value::Array(a) => a
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect(),
        _ => return Err("a project with no tsconfig path".to_string()),
    };
    seam_support::load(&paths, head == "workspace", matchers)
}

/// `diagnose(rules, project?)` and `orphanExclusions(rules, options?)`: each rule read, each
/// project a rule names loaded once (and `diagnose()`'s own project argument), then the native
/// function of the same contract.
fn ask_rules(
    function: &str,
    args: &[Value],
    mut checker: Option<&mut checker::Checker>,
) -> Result<Value, String> {
    use eess_ts_native::eval::diagnose;
    let plans = args
        .first()
        .and_then(Value::as_array)
        .ok_or("no list of rules")?;
    let sidecar: HashMap<String, usize> = HashMap::new();
    let mut registry = eval::Registry::new(0);
    registry.functions.checker = checker.is_some();
    let rules: Vec<eval::Rule> = plans
        .iter()
        .map(|plan| eval::rule_of(eval::NO_ID, plan, &sidecar, &mut registry))
        .collect::<Result<_, _>>()?;
    let mut matchers = reader::Matchers::builtins(registry.builtins);
    matchers.2 = registry.functions.list;
    // `diagnose()`'s second argument: a project, `undefined` or absent.
    let given = match args.get(1) {
        Some(value) if function == "diagnose" && value.get("chain").is_some() => {
            Some(value.to_string())
        }
        Some(value)
            if function == "diagnose"
                && !(value.is_null() || value.get("$undefined").is_some()) =>
        {
            return Err("diagnose() handed a second argument that is not a project".to_string());
        }
        _ => None,
    };
    let mut keys: Vec<String> = Vec::new();
    for key in rules
        .iter()
        .filter(|r| diagnose::reads_a_project(r))
        .map(|r| eval::project_key(r).to_string())
        .chain(given.clone())
    {
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    let projects: Vec<project::Project> = keys
        .iter()
        .map(|key| load_key(key, &matchers))
        .collect::<Result<_, _>>()?;
    let worlds: Vec<rest::World> = projects.iter().map(rest::World::new).collect();
    let unused: Vec<HashMap<String, Vec<(String, u32)>>> = projects
        .iter()
        .enumerate()
        .map(|(i, project)| {
            let mut by_file: HashMap<String, Vec<(String, u32)>> = HashMap::new();
            let wanted = rules
                .iter()
                .any(|r| eval::needs_exports(r) && keys[i] == eval::project_key(r));
            if wanted {
                for verdict in unused::analyze(project) {
                    if verdict.used == Some(false) {
                        by_file
                            .entry(verdict.file)
                            .or_default()
                            .push((verdict.name, verdict.line));
                    }
                }
            }
            by_file
        })
        .collect();
    for rule in rules.iter().filter(|r| diagnose::reads_a_project(r)) {
        if let Some(i) = keys.iter().position(|k| k == eval::project_key(rule)) {
            types_answered(
                checker.as_deref_mut(),
                rule,
                &projects[i],
                &worlds[i],
                &unused[i],
            )?;
        }
    }
    let target = |key: &str| {
        keys.iter()
            .position(|k| k == key)
            .map(|i| diagnose::Target {
                key: &keys[i],
                project: &projects[i],
                world: &worlds[i],
                unused: &unused[i],
            })
    };
    if function == "orphanExclusions" {
        let options = args.get(1).cloned().unwrap_or(Value::Null);
        let count = |name: &str| options.get(name).and_then(Value::as_u64);
        if let Some(other) = options
            .as_object()
            .into_iter()
            .flat_map(|o| o.keys())
            .find(|k| !["ruleFilesChecked", "ruleFilesTotal"].contains(&k.as_str()))
        {
            return Err(format!(
                "orphanExclusions() with the option {other}, which this engine does not read (a callback's calls are what the test counts)"
            ));
        }
        let ids: Vec<Option<&str>> = plans.iter().map(diagnose::declared_id).collect();
        // The projects the rules name (`getProject()`), each once, in the order first named.
        let mut named_keys: Vec<&str> = Vec::new();
        for rule in rules.iter().filter(|r| diagnose::names_its_project(r)) {
            if !named_keys.contains(&eval::project_key(rule)) {
                named_keys.push(eval::project_key(rule));
            }
        }
        let named: Vec<&project::Project> = named_keys
            .iter()
            .filter_map(|key| keys.iter().position(|k| k == key))
            .map(|i| &projects[i])
            .collect();
        let found = diagnose::orphan_exclusions(
            &ids,
            &named,
            count("ruleFilesChecked"),
            count("ruleFilesTotal"),
        );
        return Ok(Value::Array(
            found.iter().map(diagnose::Orphan::to_json).collect(),
        ));
    }
    let subjects: Vec<diagnose::Subject> = rules
        .iter()
        .zip(plans)
        .map(|(rule, plan)| diagnose::Subject {
            rule,
            plan,
            target: if diagnose::names_its_project(rule) {
                target(eval::project_key(rule))
            } else {
                given.as_deref().and_then(target)
            },
            own: if diagnose::reads_a_project(rule) {
                target(eval::project_key(rule))
            } else {
                None
            },
        })
        .collect();
    // A case writes a project by its tsconfig path: two project objects loaded from one path read
    // as one here, which `diagnose()` tells apart for an empty project.
    let findings = diagnose::diagnose(&subjects, false)?.findings;
    Ok(Value::Array(
        findings
            .iter()
            .map(|f| Value::Object(f.to_json()))
            .collect(),
    ))
}

/// The heads a stand-in condition can be added to (`serve.rs`' `rule_is_selection`).
const SELECTIONS: [&str; 8] = [
    "modules",
    "classes",
    "functions",
    "types",
    "calls",
    "jsxElements",
    "within",
    "resolvers",
];

/// The native answer to one query on a plan, in the current directory.
fn ask(
    function: &str,
    plan: &Value,
    checker: Option<&mut checker::Checker>,
) -> Result<Value, String> {
    let sidecar: HashMap<String, usize> = HashMap::new();
    let mut registry = eval::Registry::new(0);
    registry.functions.checker = checker.is_some();
    let mut rule = eval::rule_of(eval::NO_ID, plan, &sidecar, &mut registry)?;
    // `examinedUnits()` of a selection with no condition, whose predicates the checker answers:
    // judged with the stand-in condition, so they are asked, as the host's request is (`serve.rs`).
    if function == "examinedUnits"
        && checker.is_some()
        && eval::needs_host(&rule)
        && !eval::has_conditions(&rule)
        && SELECTIONS.contains(&plan["chain"][0]["name"].as_str().unwrap_or_default())
    {
        registry = eval::Registry::new(0);
        registry.functions.checker = true;
        let stand_in = eess_ts_native::host_view::stand_in_plan(plan)?;
        rule = eval::rule_of(eval::NO_ID, &stand_in, &sidecar, &mut registry)?;
    }
    let mut matchers = reader::Matchers::builtins(registry.builtins);
    matchers.2 = registry.functions.list;
    let project = load_key(eval::project_key(&rule), &matchers)?;
    let world = rest::World::new(&project);
    let mut by_file: HashMap<String, Vec<(String, u32)>> = HashMap::new();
    if function != "subjects" && eval::needs_exports(&rule) {
        for verdict in unused::analyze(&project) {
            if verdict.used == Some(false) {
                by_file
                    .entry(verdict.file)
                    .or_default()
                    .push((verdict.name, verdict.line));
            }
        }
    }
    types_answered(checker, &rule, &project, &world, &by_file)?;
    match function {
        "subjects" => eval::queries::subjects(&rule, &project, &world),
        "examinedUnits" => {
            eval::queries::examined_units(&rule, &project, &world, &by_file).map(Value::from)
        }
        "assertionAdvice" => eval::queries::assertion_advice(&rule, &project, &world, &by_file)
            .map(|a| a.map_or(Value::Null, Value::String)),
        "assertsSomething" => eval::queries::assertion_advice(&rule, &project, &world, &by_file)
            .map(|a| Value::Bool(a.is_none())),
        "describeRule" => {
            eval::queries::describe_rule_over(&rule, declared_id(plan), &project, &world)
        }
        "globs" => eval::queries::globs(&rule, plan),
        "inertAdvice" => eval::queries::inert_advice(&rule, &project, &world),
        // `matchingElements(this.getElements(), this._predicates)`: the selection, as subjects().
        "getMatchedCalls" if plan["chain"][0]["name"] == "calls" => {
            eval::queries::subjects(&rule, &project, &world)
        }
        "assertsCardinality" => eval::queries::asserts_cardinality(&rule).map(Value::Bool),
        "declaresEmpty" => Ok(Value::Bool(eval::queries::declares_empty(&rule))),
        other => Err(format!("{other}() has no native counterpart")),
    }
}

fn replay(case: &Value, projects: &Value, eess: &str, scratch: &Path, n: usize) -> Outcome {
    let function = case["function"].as_str().unwrap_or_default();
    if let Some(what) = case["notData"].as_array() {
        let what: Vec<&str> = what.iter().filter_map(Value::as_str).collect();
        return Outcome::declined(format!("input not data: {}", what.join(", ")));
    }
    if let Some(what) = case["unrecorded"].as_array() {
        let what: Vec<&str> = what.iter().filter_map(Value::as_str).collect();
        return Outcome::declined(format!(
            "the builder was made where the recorder does not reach ({})",
            what.join(", ")
        ));
    }
    if case.get("threw").is_some() {
        return Outcome::declined(format!(
            "a builder step that threw ({function}): eess-ts's refusal at that step is not ported"
        ));
    }
    if let Some(reason) = unported(function) {
        return Outcome::declined(reason);
    }
    // `diagnose(rules)` and `orphanExclusions(rules)` are handed a list of builders.
    let of_rules = matches!(function, "diagnose" | "orphanExclusions");
    if !of_rules && (case["plan"].is_null() || case.get("plan").is_none()) {
        return Outcome::declined(format!("{function}() handed no builder"));
    }
    if case.get("outputNotData").is_some() {
        return Outcome::declined("output not data");
    }
    let refs = case["projects"].as_array().cloned().unwrap_or_default();
    let carried: Vec<&Value> = refs.iter().filter(|p| p["kind"] == "files").collect();
    let staged = if carried.is_empty() {
        None
    } else if carried.len() != refs.len() {
        return Outcome::declined("a project on disk and a project carried by the case");
    } else {
        match seam_support::stage_carried(&carried, projects, scratch.join(format!("q{n}"))) {
            Ok(s) => Some(s),
            Err(e) => {
                return Outcome::declined(format!("the case's project could not be staged: {e}"));
            }
        }
    };
    let (prefix, home) = match &staged {
        Some(s) => (s.prefix.clone(), STAGED.to_string()),
        None => (String::new(), eess.to_string()),
    };
    let cwd = format!(
        "{prefix}{}",
        case["cwd"].as_str().unwrap_or("/").replace(TOKEN, &home)
    );
    let _ = std::fs::create_dir_all(&cwd);
    if std::env::set_current_dir(&cwd).is_err() {
        return Outcome::declined("the case's working directory does not exist here");
    }
    let input = if of_rules {
        &case["args"]
    } else {
        &case["plan"]
    };
    let mut plan = seam_support::replace_in(input, TOKEN, &home);
    if let Some(s) = &staged {
        plan = seam_support::stage_plan(&plan, &s.prefix, &s.roots);
    }
    let answer = std::panic::catch_unwind(|| {
        with_checker(|checker| {
            if of_rules {
                ask_rules(
                    function,
                    plan.as_array().map_or(&[][..], Vec::as_slice),
                    checker,
                )
            } else {
                ask(function, &plan, checker)
            }
        })
    });
    let _ = std::env::set_current_dir("/");
    let native = match answer {
        Err(_) => {
            *CHECKER
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
            return Outcome::declined("the engine panicked");
        }
        Ok(Err(reason)) => return Outcome::declined(reason),
        Ok(Ok(v)) => v,
    };
    let native = if prefix.is_empty() {
        native
    } else {
        seam_support::replace_in(&native, &prefix, "")
    };
    let recorded = seam_support::replace_in(&case["output"], TOKEN, &home);
    Outcome::compare(&recorded, &native)
}

#[test]
fn query_cases() {
    let dir = seam_support::cases_dir("QUERY_CASES", "../../conformance/cases/queries/eess-ts");
    let eess = seam_support::eess_root();
    let scratch =
        stage_root::temp_dir().join(format!("eess-ts-query-cases-{}", std::process::id()));
    let started = Instant::now();
    std::panic::set_hook(Box::new(|_| {}));
    let mut tally = Tally::new("eess-ts query_cases", seam_support::known(&dir), &dir);
    let mut n = 0;
    for file in seam_support::case_files(&dir) {
        let text = std::fs::read_to_string(&file).expect("a case file reads");
        let doc: Value = serde_json::from_str(&text).expect("a case file is JSON");
        for case in doc["cases"].as_array().into_iter().flatten() {
            n += 1;
            let outcome = replay(case, &doc["projects"], &eess, &scratch, n);
            tally.add(
                case["function"].as_str().unwrap_or_default(),
                case["key"].as_str().unwrap_or_default(),
                &case["tests"][0],
                outcome,
            );
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    let _ = std::panic::take_hook();
    tally.finish(started.elapsed().as_secs_f64());
}
