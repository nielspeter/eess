//! `eess-ts doctor` (`packages/ts/src/cli/commands/doctor.ts`): what each rule cannot enforce.
//!
//! The command's own answers (no rule files, a bad format, rule files that hold no rule, rule files
//! that could not be loaded), and the diagnosis: `diagnose()` per rule file and
//! `orphanExclusions()` over all of them (`eval::diagnose`), in the terminal report or as JSON. A
//! rule this engine cannot diagnose as eess-ts would declines the whole run, by why.
use std::collections::HashMap;

use eess_ts_native::eval::{self, diagnose};
use eess_ts_native::hosted;
use eess_ts_native::rule_file_findings::Thrown;
use eess_ts_native::{project, reader, rest};
use serde_json::{Map, Value};

use super::{Args, End};

/// One rule file as recorded: it loaded (its entries), its import threw (the whole message), or its
/// import ran a rule that threw (`isArchRuleError`: a preset run at import, finding 3703).
enum Loaded {
    Entries(Vec<Value>),
    /// Its message, and whether the file imports a test runner.
    Failed(String, bool),
    Threw(String),
}

/// A rule file whose import threw something other than a rule's findings: doctor's answer adds a
/// sentence when the file imports a test runner (`importsTestRunner`, the engine's reading of the
/// file's imports, finding 6004).
fn failed(name: &str, message: &str) -> Result<Loaded, String> {
    let source =
        std::fs::read(name).map_err(|e| format!("{name}: its text, which doctor reads: {e}"))?;
    let runner =
        eess_ts_native::runner_imports::imports_test_runner(&String::from_utf8_lossy(&source))
            .map_err(|reason| format!("{name}: {reason}"))?;
    Ok(Loaded::Failed(message.to_string(), runner))
}

/// What a rule file wrote while it loaded: stdout, stderr.
type Written = (String, String);

/// The plans given in place of rule files, each with the name the CLI was given, and what the
/// presets it calls at import wrote while it loaded (stdout, stderr). `Err`: one this program
/// cannot see as eess-ts would load it.
fn plans(paths: &[String]) -> Result<Vec<(String, Loaded, Written)>, String> {
    let mut out = Vec::new();
    for path in paths {
        let text = std::fs::read_to_string(path).map_err(|e| format!("the plan {path}: {e}"))?;
        let plan: Value =
            serde_json::from_str(&text).map_err(|e| format!("the plan {path}: {e}"))?;
        // A rule run at import (`….check()` at module scope) can throw while eess-ts loads the
        // file, which the recording does not run: what doctor says then is not known here. A
        // preset's call at import is run (finding 3703).
        let named = || plan["file"].as_str().unwrap_or(path).to_string();
        let others = plan
            .as_object()
            .map(eess_ts_native::at_import::other_terminals)
            .transpose()
            .map_err(|reason| format!("{}: {reason}", named()))?
            .unwrap_or_default();
        if let Some(reason) = super::runs_at_import(Some(&Value::Array(others))) {
            return Err(format!("{}: {reason}", named()));
        }
        match plan.get("error") {
            None => {
                let file = super::rule_files(std::slice::from_ref(path))?;
                for f in file {
                    let written = f
                        .at_import
                        .map(|s| (s.stdout, s.stderr))
                        .unwrap_or_default();
                    let loaded = match f.threw {
                        None => Loaded::Entries(f.entries),
                        Some(Thrown::RuleError { message, .. }) => Loaded::Threw(message),
                        Some(other) => failed(&f.name, other.text())?,
                    };
                    out.push((f.name, loaded, written));
                }
            }
            Some(_) => {
                let name = named();
                let Some(message) = plan["message"].as_str() else {
                    return Err(format!(
                        "{name} could not be recorded, and the recording kept only the first line of why"
                    ));
                };
                let loaded = failed(&name, message)?;
                out.push((name, loaded, Default::default()));
            }
        }
    }
    Ok(out)
}

pub fn run(args: &Args, stdout: &mut String, stderr: &mut String) -> End {
    let format = args.string("format");
    if let Some(error) = super::invalid_format("doctor", format, &["terminal", "json"]) {
        stderr.push_str(&error);
        return End::Exit(1);
    }
    let json = format == Some("json");
    if args.positionals.is_empty() {
        stderr.push_str(
            "Error: no rule files. Pass them as arguments or set `rules` in your config.\n",
        );
        return End::Exit(1);
    }
    let (files, written): (Vec<(String, Loaded)>, Vec<Written>) = match plans(&args.positionals) {
        Ok(files) => files
            .into_iter()
            .map(|(name, loaded, written)| ((name, loaded), written))
            .unzip(),
        Err(reason) => return End::Decline(reason),
    };
    // `loadRuleFiles` refuses an entry that is not a builder; what it says then is not ported.
    for (name, loaded) in &files {
        let Loaded::Entries(entries) = loaded else {
            continue;
        };
        for entry in entries {
            let plan = &entry["plan"];
            let builder = plan.get("chain").is_some()
                || plan["opaque"] == "object with functions"
                    && plan["members"]
                        .as_array()
                        .is_some_and(|m| m.iter().any(|n| n == "violations"));
            if !builder {
                return End::Decline(format!(
                    "{name}: an entry that is not a rule builder; eess-ts's load error for it is not ported"
                ));
            }
        }
    }
    let mut failures = Vec::new();
    let mut rules = 0;
    for ((name, loaded), (out, err)) in files.iter().zip(&written) {
        stdout.push_str(out);
        stderr.push_str(err);
        match loaded {
            Loaded::Entries(entries) => rules += entries.len(),
            Loaded::Failed(message, runner) => {
                stderr.push_str(&hosted::doctor_not_loaded(name, false, message, *runner));
                failures.push(serde_json::json!({ "file": name, "error": message }));
            }
            Loaded::Threw(message) => {
                stderr.push_str(&hosted::doctor_not_loaded(name, true, message, false));
                failures.push(serde_json::json!({ "file": name, "error": message }));
            }
        }
    }
    if rules > 0 {
        return diagnosis(args, &files, failures, json, stdout, stderr);
    }
    if failures.is_empty() {
        stderr.push_str("Error: no rules found in the given files.\n");
    }
    if json {
        let document = serde_json::json!({ "findings": [], "loadFailures": failures });
        match super::json::stringify(&document, "  ") {
            Ok(text) => {
                stdout.push_str(&text);
                stdout.push('\n');
            }
            Err(reason) => return End::Decline(reason),
        }
    }
    End::Exit(1)
}

/// `runDoctor` past loading: `diagnose()` per rule file, `orphanExclusions()` over all of them,
/// then the report. `files`: every rule file given, in order; `failures`: those that could not be
/// loaded (already said on stderr).
fn diagnosis(
    args: &Args,
    files: &[(String, Loaded)],
    failures: Vec<Value>,
    json: bool,
    stdout: &mut String,
    stderr: &mut String,
) -> End {
    match diagnosed(args, files) {
        Err(reason) => End::Decline(reason),
        Ok((findings, targets)) => {
            let failed = !failures.is_empty();
            if json {
                let failed_or_found = failed || !findings.is_empty();
                let mut document = Map::new();
                document.insert(
                    "findings".into(),
                    Value::Array(findings.into_iter().map(Value::Object).collect()),
                );
                document.insert("loadFailures".into(), Value::Array(failures));
                if !targets.is_empty() {
                    document.insert("targets".into(), Value::Array(targets));
                }
                return match super::json::stringify(&Value::Object(document), "  ") {
                    Ok(text) => {
                        stdout.push_str(&text);
                        stdout.push('\n');
                        End::Exit(i32::from(failed_or_found))
                    }
                    Err(reason) => End::Decline(reason),
                };
            }
            let targets = hosted::doctor_targets(&targets);
            if findings.is_empty() {
                if failed {
                    stderr.push_str("No findings in the rules that loaded — but at least one file could not be loaded (see above), so this is not a clean bill of health.\n");
                    stderr.push_str(&targets);
                    return End::Exit(1);
                }
                stderr.push_str("No rules that cannot enforce anything.\n");
                stderr.push_str(&targets);
                return End::Exit(0);
            }
            let findings: Vec<Value> = findings.into_iter().map(Value::Object).collect();
            match hosted::doctor_format(&findings) {
                Ok(text) => {
                    stderr.push_str(&text);
                    stderr.push_str(&targets);
                    End::Exit(1)
                }
                Err(reason) => End::Decline(reason),
            }
        }
    }
}

/// Each loaded rule file's rules, read: (file, [(plan, rule)]); and the matchers they and
/// `--matchers` (the matchers a rule file wrote as functions, supplied as data by description)
/// number.
fn read_rules<'f>(
    args: &Args,
    files: &'f [(String, Loaded)],
) -> Result<(RulesRead<'f>, reader::Matchers), String> {
    let supplied: HashMap<String, Vec<reader::Clause>> = match args.string("matchers") {
        None => HashMap::new(),
        Some(file) => {
            let text =
                std::fs::read_to_string(file).map_err(|e| format!("the matchers file: {e}"))?;
            serde_json::from_str(&text).map_err(|e| format!("the matchers file: {e}"))?
        }
    };
    let (sidecar, clauses) = reader::numbered(supplied);
    let mut registry = eval::Registry::new(clauses.len());
    let mut read: RulesRead = Vec::new();
    for (name, loaded) in files {
        let Loaded::Entries(entries) = loaded else {
            continue;
        };
        let mut rules = Vec::new();
        for entry in entries {
            let plan = &entry["plan"];
            if plan.get("chain").is_none() {
                return Err(format!(
                    "{name}: a hand-written builder; what diagnose() reads of its own methods is not ported"
                ));
            }
            let id = entry["id"].as_str().unwrap_or(eval::NO_ID);
            let rule = eval::rule_of(id, plan, &sidecar, &mut registry)
                .map_err(|reason| format!("{name}: {id}: {reason}"))?;
            rules.push((plan, rule));
        }
        read.push((name.as_str(), rules));
    }
    let mut matchers = reader::Matchers::with(&clauses, registry.builtins)?;
    matchers.2 = registry.functions.list;
    Ok((read, matchers))
}

/// Each rule file's name with its rules, each with the plan it was read from.
type RulesRead<'f> = Vec<(&'f str, Vec<(&'f Value, eval::Rule)>)>;

/// What `doctor` found, and what meets each target that a rule forbids, each as its document has it.
type Found = (Vec<Map<String, Value>>, Vec<Value>);

/// The findings of `diagnose()` per rule file (each with its `ruleFile`), then the orphan
/// exclusions over every rule, as `runDoctor` collects them; and what meets each glob that the rules
/// forbid an import by, with its `ruleFile` too.
fn diagnosed(args: &Args, files: &[(String, Loaded)]) -> Result<Found, String> {
    let (read, matchers) = read_rules(args, files)?;
    // `project(path)` caches a project by its resolved path: one key, one project, for every file.
    let mut keys: Vec<String> = Vec::new();
    for (_, rules) in &read {
        for (_, rule) in rules {
            let key = eval::project_key(rule);
            if diagnose::reads_a_project(rule) && !keys.iter().any(|k| k == key) {
                keys.push(key.to_string());
            }
        }
    }
    let run = eess_kernel::Invocation::of_process();
    let projects: Vec<project::Project> = keys
        .iter()
        .map(|key| {
            eess_ts_native::loading::load(
                &eess_ts_native::loading::key_value(key),
                &matchers,
                &run.cwd,
            )
        })
        .collect::<Result<_, _>>()?;
    let worlds: Vec<rest::World> = projects.iter().map(rest::World::new).collect();
    let unused: Vec<HashMap<String, Vec<(String, u32)>>> = keys
        .iter()
        .zip(&projects)
        .map(|(key, project)| {
            let wanted = read
                .iter()
                .flat_map(|(_, rules)| rules)
                .any(|(_, rule)| eval::needs_exports(rule) && eval::project_key(rule) == key);
            if wanted {
                eess_ts_native::loading::unused_by_file(project)
            } else {
                HashMap::new()
            }
        })
        .collect();
    let target = |rule: &eval::Rule| {
        let key = eval::project_key(rule);
        keys.iter()
            .position(|k| k == key)
            .map(|i| diagnose::Target {
                key: &keys[i],
                project: &projects[i],
                world: &worlds[i],
                unused: &unused[i],
            })
    };
    let mut findings: Vec<Map<String, Value>> = Vec::new();
    let mut targets: Vec<Value> = Vec::new();
    for (name, rules) in &read {
        // `diagnose(loaded)`: no project is handed to it, so a rule that names none has none.
        let subjects: Vec<diagnose::Subject> = rules
            .iter()
            .map(|(plan, rule)| diagnose::Subject {
                rule,
                plan,
                target: diagnose::names_its_project(rule)
                    .then(|| target(rule))
                    .flatten(),
                own: diagnose::reads_a_project(rule)
                    .then(|| target(rule))
                    .flatten(),
            })
            .collect();
        let said = diagnose::diagnose(&subjects, true)?;
        targets.extend(said.targets.into_iter().map(|mut target| {
            target["ruleFile"] = Value::String((*name).to_string());
            target
        }));
        for finding in said.findings {
            let mut written = finding.to_json();
            written.insert("ruleFile".into(), Value::String((*name).to_string()));
            findings.push(written);
        }
    }
    // `orphanExclusions(rules, { ruleFilesChecked: args.ruleFiles.length })`.
    let mut named: Vec<&project::Project> = Vec::new();
    for (_, rule) in read.iter().flat_map(|(_, rules)| rules) {
        if let Some(own) = diagnose::names_its_project(rule)
            .then(|| target(rule))
            .flatten()
            && !named.iter().any(|p| std::ptr::eq(*p, own.project))
        {
            named.push(own.project);
        }
    }
    findings.extend(orphans(&read, &named, args.positionals.len()));
    Ok((findings, targets))
}

/// `orphanExclusions(rules, { ruleFilesChecked })` over the projects the rules name, each written
/// as `doctor` writes it.
fn orphans(
    read: &RulesRead,
    named: &[&project::Project],
    checked: usize,
) -> Vec<Map<String, Value>> {
    let ids: Vec<Option<&str>> = read
        .iter()
        .flat_map(|(_, rules)| rules)
        .map(|(plan, _)| diagnose::declared_id(plan))
        .collect();
    let checked = u64::try_from(checked).ok();
    diagnose::orphan_exclusions(&ids, named, checked, None)
        .into_iter()
        .map(|orphan| {
            let mut written = Map::new();
            written.insert("kind".into(), "orphan-exclusion".into());
            written.insert("rule".into(), orphan.rule_id.into());
            written.insert("advice".into(), orphan.advice.into());
            written.insert("sourceFile".into(), orphan.file.into());
            written.insert("line".into(), orphan.line.into());
            written
        })
        .collect()
}
