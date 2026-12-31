//! The crossvalidate bindings a test calls, judged natively: shared by `rule_cases.rs` (the recorded
//! rule executions, `cases/rules/eess-crossvalidate/`) and `element_function_cases.rs` (the
//! element-function recorder's cases, `cases/element-functions/eess-crossvalidate/`). A call is the
//! binding's name and its arguments as the recorders write them: an input eess made is the chain that
//! made it (`corpus({ roots, cwd })`, `project(tsconfig)`, `features({ cwd, roots })`,
//! `diagram(text)`), options are data, a function the test wrote is not (declined before this).
//!
//! A binding here reports through `finishPreset` and says what it throws by its message only. The
//! violations an `ArchRuleError` carries are the gated receipt the kernel's `finish_preset` throws
//! (`report: 'throw'`: all of them, the receipt itself; `report: 'warn'`: the configuration findings,
//! a bare array): the runner asks the binding again under `report: 'return'`, which hands back that
//! gated receipt and writes nothing, and checks that the error built from it says the thrown message.
//! A message that is not a report's (a configuration error) is declined: its class is not carried.
#[path = "../../../eess-gherkin-native/tests/rule_support/answer.rs"]
mod rule_answer;

use crate::rule_support::{Ctx, Native};
use eess_crossvalidate_native::cases::preset;
use eess_crossvalidate_native::md::{self, Corpus};
use eess_crossvalidate_native::preset::PresetOptions;
use eess_crossvalidate_native::re::{Name, Re};
use eess_crossvalidate_native::{gherkin_ts, md_gherkin, md_ts, mermaid_bind, ts};
use eess_gherkin_native::load::{self, FeatureSet};
use eess_kernel::Session;
use eess_kernel::collect_result::CollectResult;
use eess_kernel::report::{ReportMode, RuleError};
use eess_kernel::source_roots::SourceText;
use eess_kernel::violation::{Severity, severity_for};
use rule_answer::{receipt_value, rule_error_value};
use serde_json::{Map, Value, json};

/// The single step a made input was made by, when it is that factory.
fn made<'a>(arg: &'a Value, factory: &str) -> Result<&'a Value, String> {
    match arg["chain"].as_array().map(Vec::as_slice) {
        Some([step]) if step["name"] == factory => Ok(step),
        Some([step, ..]) => Err(format!(
            "an input made by `{}`, where {factory}() is read",
            step["name"]
        )),
        _ => Err(format!("an input that is not one {factory}() call")),
    }
}

/// `corpus({ roots, cwd, ignore })`. A corpus eess loaded that this crate cannot is the engine's
/// fault, not a reason to decline: it comes back as `Err(Ok(message))`, a difference.
fn corpus_of(
    arg: &Value,
    ctx: &Ctx,
    realm: &mut SourceText,
) -> Result<Result<Corpus, String>, String> {
    if arg["chain"][0]["name"] == "corpusFromText" {
        return text_corpus_of(arg, realm);
    }
    let step = made(arg, "corpus")?;
    let o = step["args"][0]
        .as_object()
        .ok_or("corpus() without options")?;
    if let Some(k) = o
        .keys()
        .find(|k| !["roots", "cwd", "ignore"].contains(&k.as_str()))
    {
        return Err(format!("the corpus() option `{k}` is not read natively"));
    }
    let list = |k: &str| -> Result<Vec<String>, String> {
        match o.get(k) {
            None => Ok(Vec::new()),
            Some(Value::String(s)) => Ok(vec![ctx.here(s)]),
            Some(Value::Array(a)) => a
                .iter()
                .map(|v| {
                    v.as_str()
                        .map(|s| ctx.here(s))
                        .ok_or(format!("a corpus() `{k}` that is not text"))
                })
                .collect(),
            Some(other) => Err(format!("corpus() `{k}` is {other}")),
        }
    };
    let cwd = match o.get("cwd") {
        None => None,
        Some(Value::String(s)) => Some(ctx.here(s)),
        Some(other) => return Err(format!("corpus() `cwd` is {other}")),
    };
    Ok(md::corpus(
        &list("roots")?,
        cwd.as_deref(),
        &list("ignore")?,
        &eess_kernel::Invocation::of_process().cwd,
    ))
}

/// `corpusFromText(files, { root, roots, ignore })`: the texts are the case's own, claimed on `realm`.
fn text_corpus_of(arg: &Value, realm: &mut SourceText) -> Result<Result<Corpus, String>, String> {
    let step = made(arg, "corpusFromText")?;
    let files: Vec<(String, String)> = step["args"][0]
        .as_object()
        .ok_or("corpusFromText() not given a map of texts")?
        .iter()
        .map(|(k, v)| {
            v.as_str()
                .map(|t| (k.clone(), t.to_string()))
                .ok_or(format!("corpusFromText(): `{k}` is not text"))
        })
        .collect::<Result<_, _>>()?;
    let o = match step["args"].get(1) {
        None | Some(Value::Null) => Map::new(),
        Some(v) if v.get("undefined").is_some() => Map::new(),
        Some(v) => v
            .as_object()
            .cloned()
            .ok_or("corpusFromText() options that are not an object")?,
    };
    if let Some(k) = o
        .keys()
        .find(|k| !["root", "roots", "ignore"].contains(&k.as_str()))
    {
        return Err(format!(
            "the corpusFromText() option `{k}` is not read natively"
        ));
    }
    let list = |k: &str| -> Option<Vec<String>> {
        o.get(k).and_then(Value::as_array).map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
    };
    Ok(md::corpus_from_text(
        &files,
        o.get("root").and_then(Value::as_str),
        list("roots"),
        &list("ignore").unwrap_or_default(),
        realm,
    ))
}

fn project_of(
    arg: &Value,
    ctx: &Ctx,
) -> Result<Result<std::sync::Arc<ts::Project>, String>, String> {
    let step = made(arg, "project")?;
    let path = step["args"][0]
        .as_str()
        .ok_or("project() not given one tsconfig path")?;
    if step["args"].as_array().is_some_and(|a| a.len() > 1) {
        return Err("project() with options".into());
    }
    // Every case of the test run reads its projects once, as the global cache did before a run's
    // projects became the run's (finding 4175).
    static PROJECTS: std::sync::Mutex<Option<ts::Projects>> = std::sync::Mutex::new(None);
    let mut projects = PROJECTS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Ok(projects
        .get_or_insert_with(ts::Projects::default)
        .load(&ctx.here(path), &eess_kernel::Invocation::of_process().cwd))
}

fn diagram_of(arg: &Value, ctx: &Ctx) -> Result<String, String> {
    let step = made(arg, "diagram")?;
    step["args"][0]
        .as_str()
        .map(|s| ctx.here(s))
        .ok_or_else(|| "diagram() not given a string".to_string())
}

/// The options object, refusing a key the binding is not given natively.
fn options_of(arg: Option<&Value>, keys: &[&str]) -> Result<Map<String, Value>, String> {
    let Some(v) = arg.filter(|v| !v.is_null() && v.get("undefined").is_none()) else {
        return Ok(Map::new());
    };
    let o = v.as_object().ok_or("options that are not an object")?;
    let preset_keys = ["format", "reason", "report", "expectEmpty"];
    if let Some(k) = o
        .keys()
        .find(|k| !keys.contains(&k.as_str()) && !preset_keys.contains(&k.as_str()))
    {
        return Err(format!("the option `{k}` is not read natively"));
    }
    Ok(o.clone())
}

/// A recorded pattern (`{ regex, flags }`) or string, as the bindings' readers take one (`{ source, flags }`).
fn pattern(v: &Value) -> Value {
    match v.get("regex") {
        Some(source) => json!({ "source": source, "flags": v["flags"] }),
        None => v.clone(),
    }
}

/// What a preset call answers: a receipt, or the message of what it threw.
pub(crate) type Run<'a> =
    dyn Fn(&PresetOptions, &mut Session) -> Result<CollectResult, String> + 'a;

/// Call the binding as the test did, on a session holding the texts its inputs registered (`realm`,
/// eess's realm-wide registry); on a throw, build the error from the gated receipt.
pub(crate) fn preset_call(
    options: &PresetOptions,
    realm: SourceText,
    call: &Run,
) -> Result<Native, String> {
    let mut io =
        eess_crossvalidate_native::preset::session(&eess_kernel::Invocation::of_process().cwd);
    io.source_text = realm;
    let answer = match call(options, &mut io) {
        Ok(receipt) => json!({ "returned": receipt_value(&receipt) }),
        Err(message) => {
            let mut quiet = options.clone();
            quiet.mode = ReportMode::Return;
            let mut again = eess_crossvalidate_native::preset::session(
                &eess_kernel::Invocation::of_process().cwd,
            );
            again.source_text = std::mem::take(&mut io.source_text);
            let gated = call(&quiet, &mut again)
                .map_err(|_| format!("a binding that throws `{message}` whatever it reports: an error whose class the native binding does not carry"))?;
            let reason = message.split_once(" — ").map(|(_, r)| r.to_string());
            let error = match options.mode {
                ReportMode::Warn => RuleError {
                    violations: gated
                        .violations
                        .into_iter()
                        .filter(|v| severity_for(v, Severity::Warn) == Severity::Error)
                        .collect(),
                    reason,
                    evidence: None,
                },
                _ => RuleError {
                    violations: gated.violations,
                    reason,
                    evidence: gated.evidence.map(Box::new),
                },
            };
            if error.message() != message {
                return Err(format!(
                    "a binding that throws `{message}`, which is not a report's error: its class is not carried natively"
                ));
            }
            json!({ "threw": rule_error_value(&error) })
        }
    };
    Ok(Native {
        answer,
        stdout_writes: io.stdout_writes().to_vec(),
        stderr_writes: io.stderr_writes().to_vec(),
        stdout: io.stdout,
        stderr: io.stderr,
        evidence: None,
    })
}

/// The answer for an input this crate failed to make (eess made it): a difference, by construction.
fn failed(what: &str, message: String) -> Result<Native, String> {
    Ok(Native {
        answer: json!({ "nativeFailed": what, "message": message }),
        stdout: String::new(),
        stderr: String::new(),
        stdout_writes: Vec::new(),
        stderr_writes: Vec::new(),
        evidence: None,
    })
}

/// `adrCitationsResolve`'s options, as `compare.mjs`'s bindings give them (`cases.rs`).
fn md_ts_options(o: &Map<String, Value>, given: &PresetOptions) -> Result<md_ts::Options, String> {
    let mut options = md_ts::Options {
        preset: given.clone(),
        ..md_ts::Options::default()
    };
    if let Some(dir) = o.get("dir") {
        options.dir = dir.as_str().ok_or("a `dir` that is not text")?.to_string();
    }
    if let Some(section) = o.get("section") {
        options.section = Name::of(&pattern(section))?;
    }
    if let Some(column) = o.get("mechanismColumn") {
        let p = pattern(column);
        options.mechanism_column = Re::new(
            p["source"]
                .as_str()
                .ok_or("a mechanismColumn that is not a pattern")?,
            p["flags"].as_str().unwrap_or(""),
        )?;
    }
    options.expect_non_empty = o
        .get("expectNonEmpty")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    Ok(options)
}

/// A path under the temporary directory among the inputs, when the case carries no folder: the
/// recording does not hold what the binding read there.
pub(crate) fn uncarried_tmp(v: &Value, ctx: &Ctx) -> Option<String> {
    match v {
        Value::String(s)
            if s.starts_with("/tmp/") && !ctx.tmp.iter().any(|d| s.starts_with(d.as_str())) =>
        {
            Some(s.clone())
        }
        Value::Array(a) => a.iter().find_map(|x| uncarried_tmp(x, ctx)),
        Value::Object(o) => o.values().find_map(|x| uncarried_tmp(x, ctx)),
        _ => None,
    }
}

/// `features({ cwd, roots })`; like a corpus, a set this crate fails to load is a difference.
fn features_of(arg: &Value, ctx: &Ctx) -> Result<Result<FeatureSet, String>, String> {
    let step = made(arg, "features")?;
    let o = step["args"][0]
        .as_object()
        .ok_or("features() without options")?;
    if let Some(k) = o.keys().find(|k| !["cwd", "roots"].contains(&k.as_str())) {
        return Err(format!("the features() option `{k}` is not read natively"));
    }
    let cwd = o
        .get("cwd")
        .and_then(Value::as_str)
        .map_or_else(|| ".".to_string(), |c| ctx.here(c));
    let roots: Vec<String> = o
        .get("roots")
        .and_then(Value::as_array)
        .ok_or("features() without roots")?
        .iter()
        .map(|r| {
            r.as_str()
                .map(|s| ctx.here(s))
                .ok_or("a root that is not text")
        })
        .collect::<Result<_, _>>()?;
    Ok(
        load::features(&roots, &cwd, &eess_kernel::Invocation::of_process().cwd)
            .map_err(|e| e.to_string()),
    )
}

/// The native answer for `function(...args)`, the call a test made, or the reason it is declined.
pub fn judge_call(function: &str, args: &[Value], ctx: &Ctx) -> Result<Native, String> {
    if let Some(path) = args.iter().find_map(|a| uncarried_tmp(a, ctx)) {
        return Err(format!(
            "the input names a temporary folder the recording does not carry: {path}"
        ));
    }
    let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
    // The texts a `corpusFromText` input claimed: the realm's registry the binding then runs on.
    let mut realm = SourceText::default();
    match function {
        "adrCitationsResolve" | "adrCitationStats" => {
            let stats = function == "adrCitationStats";
            let o = options_of(
                args.get(if stats { 1 } else { 2 }),
                &["dir", "section", "mechanismColumn", "expectNonEmpty"],
            )?;
            let corpus = match corpus_of(&arg(0), ctx, &mut realm)? {
                Ok(c) => c,
                Err(m) => return failed("corpus", m),
            };
            let given = preset(&Value::Object(o.clone()));
            if stats {
                let (citations, adrs) = md_ts::stats(&corpus, &md_ts_options(&o, &given)?)?;
                return Ok(Native {
                    answer: json!({ "returned": { "citations": citations, "adrs": adrs } }),
                    stdout: String::new(),
                    stderr: String::new(),
                    stdout_writes: Vec::new(),
                    stderr_writes: Vec::new(),
                    evidence: None,
                });
            }
            md_ts_options(&o, &given)?;
            let project = match project_of(&arg(1), ctx)? {
                Ok(p) => p,
                Err(m) => return failed("project", m),
            };
            preset_call(&given, realm, &|p: &PresetOptions, io: &mut Session| {
                md_ts::adr_citations_resolve(&corpus, &project, &md_ts_options(&o, p)?, io)
            })
        }
        "diagramMatchesCode" => {
            let o = options_of(args.get(2), &["scope", "completeness"])?;
            let input = diagram_of(&arg(0), ctx)?;
            let classes = match mermaid_bind::diagram_classes(
                &input,
                &eess_kernel::Invocation::of_process().cwd,
            ) {
                Ok(c) => c,
                Err(m) => return failed("diagram", m),
            };
            let project = match project_of(&arg(1), ctx)? {
                Ok(p) => p,
                Err(m) => return failed("project", m),
            };
            let text = |k: &str| o.get(k).and_then(Value::as_str).map(str::to_string);
            let (scope, completeness) = (text("scope"), text("completeness"));
            preset_call(
                &preset(&Value::Object(o.clone())),
                realm,
                &|p: &PresetOptions, io: &mut Session| {
                    mermaid_bind::diagram_matches_code(
                        &classes,
                        &project,
                        scope.as_deref(),
                        completeness.as_deref(),
                        p,
                        io,
                    )
                },
            )
        }
        "embeddedDiagramsMatchCode" | "embeddedDiagramStats" => {
            let stats = function == "embeddedDiagramStats";
            let o = options_of(args.get(2), &["scope", "completeness"])?;
            let corpus = match corpus_of(&arg(0), ctx, &mut realm)? {
                Ok(c) => c,
                Err(m) => return failed("corpus", m),
            };
            if stats {
                if args.len() > 1 {
                    return Err("embeddedDiagramStats() with more than the corpus".into());
                }
                let (documents, diagrams, skipped) = mermaid_bind::embedded_diagram_stats(&corpus);
                return Ok(Native {
                    answer: json!({ "returned": { "documents": documents, "diagrams": diagrams, "skipped": skipped } }),
                    stdout: String::new(),
                    stderr: String::new(),
                    stdout_writes: Vec::new(),
                    stderr_writes: Vec::new(),
                    evidence: None,
                });
            }
            let project = match project_of(&arg(1), ctx)? {
                Ok(p) => p,
                Err(m) => return failed("project", m),
            };
            let text = |k: &str| o.get(k).and_then(Value::as_str).map(str::to_string);
            let (scope, completeness) = (text("scope"), text("completeness"));
            preset_call(
                &preset(&Value::Object(o.clone())),
                realm,
                &|p: &PresetOptions, io: &mut Session| {
                    mermaid_bind::embedded_diagrams_match_code(
                        &corpus,
                        &project,
                        scope.as_deref(),
                        completeness.as_deref(),
                        p,
                        io,
                    )
                },
            )
        }
        "tableErAgree" | "tableErStats" => {
            let o = options_of(args.get(1), &["table", "entity", "docs"])?;
            let corpus = match corpus_of(&arg(0), ctx, &mut realm)? {
                Ok(c) => c,
                Err(m) => return failed("corpus", m),
            };
            let table = o
                .get("table")
                .and_then(Value::as_object)
                .ok_or("tableErAgree() without `table`")?;
            if let Some(k) = table
                .keys()
                .find(|k| !["section", "name", "type"].contains(&k.as_str()))
            {
                return Err(format!("the table option `{k}` is not read natively"));
            }
            let re = |v: &Value| -> Result<Re, String> {
                let p = pattern(v);
                Re::new(
                    p["source"]
                        .as_str()
                        .ok_or("a table pattern that is not a pattern")?,
                    p["flags"].as_str().unwrap_or(""),
                )
            };
            // `entity`: a function the test wrote, read natively only when its text is one this runner
            // knows (`function_cases.rs`, KNOWN_FUNCTIONS): the document's `# Entity:` line.
            match o.get("entity") {
                Some(e) if e["$known"] == "entityFromH1" => {}
                other => {
                    return Err(format!(
                        "an `entity` that is not a function the native binding knows by its text: {}",
                        other.map_or("none".to_string(), |v| v.to_string())
                    ));
                }
            }
            let options = mermaid_bind::ErOptions {
                docs: match o.get("docs") {
                    None => "**".to_string(),
                    Some(d) => d.as_str().ok_or("a `docs` that is not text")?.to_string(),
                },
                section: re(table.get("section").ok_or("a table without `section`")?)?,
                name: re(table.get("name").ok_or("a table without `name`")?)?,
                ty: table.get("type").map(re).transpose()?,
                entity: None,
                by_document: None,
            };
            if function == "tableErStats" {
                let (docs, entities, attributes) = mermaid_bind::table_er_stats(&corpus, &options)?;
                return Ok(Native {
                    answer: json!({ "returned": { "docs": docs, "entities": entities, "attributes": attributes } }),
                    stdout: String::new(),
                    stderr: String::new(),
                    stdout_writes: Vec::new(),
                    stderr_writes: Vec::new(),
                    evidence: None,
                });
            }
            preset_call(
                &preset(&Value::Object(o.clone())),
                realm,
                &|p: &PresetOptions, io: &mut Session| {
                    mermaid_bind::table_er_agree(&corpus, &options, p, io)
                },
            )
        }
        "scenarioCitationsResolve" | "scenarioCitationStats" => {
            let o = options_of(args.get(2), &["dir"])?;
            let corpus = match corpus_of(&arg(0), ctx, &mut realm)? {
                Ok(c) => c,
                Err(m) => return failed("corpus", m),
            };
            let set = match features_of(&arg(1), ctx)? {
                Ok(s) => s,
                Err(m) => return failed("features", m),
            };
            let dir = match o.get("dir") {
                None => "**".to_string(),
                Some(d) => d.as_str().ok_or("a `dir` that is not text")?.to_string(),
            };
            if function == "scenarioCitationStats" {
                let (citations, features, scenarios) = md_gherkin::stats(&corpus, &set, &dir)?;
                return Ok(Native {
                    answer: json!({ "returned": { "citations": citations, "features": features, "scenarios": scenarios } }),
                    stdout: String::new(),
                    stderr: String::new(),
                    stdout_writes: Vec::new(),
                    stderr_writes: Vec::new(),
                    evidence: None,
                });
            }
            preset_call(
                &preset(&Value::Object(o.clone())),
                realm,
                &|p: &PresetOptions, io: &mut Session| {
                    md_gherkin::scenario_citations_resolve(&corpus, &set, &dir, p, io)
                },
            )
        }
        "scenarioTestsResolve" | "scenariosCovered" | "scenarioTestStats" => {
            let o = options_of(args.get(2), &[])?;
            let project = match project_of(&arg(0), ctx)? {
                Ok(p) => p,
                Err(m) => return failed("project", m),
            };
            let set = match features_of(&arg(1), ctx)? {
                Ok(s) => s,
                Err(m) => return failed("features", m),
            };
            if function == "scenarioTestStats" {
                if !o.is_empty() {
                    return Err("scenarioTestStats() with options".into());
                }
                let (citations, scenarios) = gherkin_ts::stats(&project, &set);
                return Ok(Native {
                    answer: json!({ "returned": { "citations": citations, "scenarios": scenarios } }),
                    stdout: String::new(),
                    stderr: String::new(),
                    stdout_writes: Vec::new(),
                    stderr_writes: Vec::new(),
                    evidence: None,
                });
            }
            let covered = function == "scenariosCovered";
            preset_call(
                &preset(&Value::Object(o.clone())),
                realm,
                &|p: &PresetOptions, io: &mut Session| {
                    if covered {
                        gherkin_ts::scenarios_covered(&project, &set, None, p, io)
                    } else {
                        gherkin_ts::scenario_tests_resolve(&project, &set, p, io)
                    }
                },
            )
        }
        other => Err(format!(
            "the binding `{other}` is not mapped to a native one"
        )),
    }
}
