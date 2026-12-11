//! A binding run from a description in JSON, for the comparison harness (`compare.mjs bindings`).
//! The same description drives the real package in `js-side.mjs`.
use eess_kernel::Session;
use eess_kernel::collect_result::CollectResult;
use eess_kernel::report::ReportMode;

use crate::preset::{PresetOptions, format_of};
use eess_gherkin_native::load::{self, FeatureSet};
use serde_json::{Value, json};

use crate::md::{Corpora, Corpus};
use crate::re::{Name, Re};
use crate::{files, gherkin_ts, md_gherkin, md_ts, mermaid_bind, ts};

fn strings(v: &Value) -> Vec<String> {
    match v {
        Value::String(s) => vec![s.clone()],
        Value::Array(a) => a
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    }
}

pub fn preset(options: &Value) -> PresetOptions {
    PresetOptions {
        format: format_of(options.get("format").and_then(Value::as_str)),
        reason: options
            .get("reason")
            .and_then(Value::as_str)
            .map(str::to_string),
        mode: match options.get("report").and_then(Value::as_str) {
            Some("return") => ReportMode::Return,
            Some("warn") => ReportMode::Warn,
            _ => ReportMode::Throw,
        },
        expect_empty: options
            .get("expectEmpty")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        unfinished: false,
    }
}

fn corpus_of<'a>(spec: &Value, corpora: &'a mut Corpora, from: &str) -> Result<&'a Corpus, String> {
    corpora.corpus(
        &strings(&spec["roots"]),
        spec.get("cwd").and_then(Value::as_str),
        &strings(&spec["ignore"]),
        from,
    )
}
fn features_of(spec: &Value, from: &str) -> Result<FeatureSet, String> {
    load::features(
        &strings(&spec["roots"]),
        spec["cwd"].as_str().unwrap_or("."),
        from,
    )
    .map_err(|e| e.to_string())
}
fn pattern(v: &Value) -> Result<Re, String> {
    Re::new(
        v["source"].as_str().ok_or("a pattern with no source")?,
        v["flags"].as_str().unwrap_or(""),
    )
}

fn run(
    case: &Value,
    io: &mut Session,
    corpora: &mut Corpora,
    projects: &mut ts::Projects,
) -> Result<(Option<CollectResult>, Value), String> {
    let options = &case["options"];
    let p = preset(options);
    // The run's working directory, which its session carries (finding 4153).
    let here = io.cwd.clone();
    let mut tsconfig = || {
        projects.load(
            case["tsconfig"].as_str().ok_or("a case with no tsconfig")?,
            &here,
        )
    };
    match case["kind"].as_str().ok_or("a case with no kind")? {
        "md-ts" => {
            let corpus = corpus_of(&case["corpus"], corpora, &here)?;
            let project = tsconfig()?;
            let mut o = md_ts::Options {
                preset: p,
                ..md_ts::Options::default()
            };
            if let Some(dir) = options.get("dir").and_then(Value::as_str) {
                o.dir = dir.to_string();
            }
            if let Some(section) = options.get("section") {
                o.section = Name::of(section)?;
            }
            if let Some(column) = options.get("mechanismColumn") {
                o.mechanism_column = pattern(column)?;
            }
            o.expect_non_empty = options
                .get("expectNonEmpty")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let receipt = md_ts::adr_citations_resolve(corpus, &project, &o, io)?;
            let (citations, adrs) = md_ts::stats(corpus, &o)?;
            Ok((
                Some(receipt),
                json!({ "citations": citations, "adrs": adrs }),
            ))
        }
        kind @ ("scenario-tests-resolve" | "scenarios-covered" | "scenario-exemptions") => {
            let project = tsconfig()?;
            let set = features_of(&case["features"], &here)?;
            let tag = case.get("tag").and_then(Value::as_str);
            let receipt = match kind {
                "scenario-tests-resolve" => {
                    gherkin_ts::scenario_tests_resolve(&project, &set, &p, io)?
                }
                "scenarios-covered" => gherkin_ts::scenarios_covered(&project, &set, tag, &p, io)?,
                _ => gherkin_ts::scenario_exemptions_current(
                    &project,
                    &set,
                    tag.unwrap_or("wip"),
                    &p,
                    io,
                )?,
            };
            let (citations, scenarios) = gherkin_ts::stats(&project, &set);
            Ok((
                Some(receipt),
                json!({ "citations": citations, "scenarios": scenarios }),
            ))
        }
        "md-gherkin" => {
            let corpus = corpus_of(&case["corpus"], corpora, &here)?;
            let set = features_of(&case["features"], &here)?;
            let dir = options.get("dir").and_then(Value::as_str).unwrap_or("**");
            let receipt = md_gherkin::scenario_citations_resolve(corpus, &set, dir, &p, io)?;
            let (citations, features, scenarios) = md_gherkin::stats(corpus, &set, dir)?;
            Ok((
                Some(receipt),
                json!({ "citations": citations, "features": features, "scenarios": scenarios }),
            ))
        }
        "files" => {
            let selected = files::files(
                &strings(&case["glob"]),
                case.get("cwd").and_then(Value::as_str),
                &strings(&case["ignore"]),
                &here,
            )?;
            let mut out = json!({ "elements": selected.elements.iter().map(|(path, abs)| json!({ "path": path, "absPath": abs })).collect::<Vec<_>>() });
            if selected.source_empty {
                out["sourceEmpty"] = json!(true);
            }
            Ok((None, out))
        }
        other => mermaid_bind::run(other, case, &p, io, corpora, projects),
    }
}

/// What `eess-crossvalidate-native bindings <cases.json>` writes (finding 4152): every case run in
/// the working directory `cwd`, over the projects read so far (a host's handle keeps them).
pub fn run_all(cases: &Value, cwd: &str, projects: &mut ts::Projects) -> Result<Value, String> {
    let mut io = crate::preset::session(cwd);
    let mut corpora = Corpora::default();
    let out: Vec<Value> = cases
        .as_array()
        .ok_or("the cases are not a list")?
        .iter()
        .map(|case| {
            io.stdout.clear();
            io.stderr.clear();
            let mut o = json!({ "result": null, "thrown": null, "stats": null });
            match run(case, &mut io, &mut corpora, projects) {
                Ok((receipt, stats)) => {
                    o["result"] = receipt.map_or(Value::Null, |r| r.flat_json());
                    o["stats"] = stats;
                }
                Err(message) => o["thrown"] = json!(message),
            }
            o["stdout"] = json!(io.stdout);
            o["stderr"] = json!(io.stderr);
            o
        })
        .collect();
    Ok(Value::Array(out))
}
