//! `kernel-probe`: this crate's functions, one call per case, for the differential against the
//! JavaScript kernel (`harness/differential.mjs`). Reads a JSON array of cases on stdin and prints
//! a JSON array of what each returned and wrote.
use std::collections::HashSet;

use eess_kernel::baseline::{Baseline, hash_violation, normalize_identity_text};
use eess_kernel::collect_result::{CollectResult, merge_collect_results, with_source_empty};
use eess_kernel::exclusion_comments::parse_exclusion_comments;
use eess_kernel::fail::{Context, Fail};
use eess_kernel::filters::{DiskWaivers, Exclusion, Flavor, RuleContext, apply_filters};
use eess_kernel::report::{
    OutputFormat, PresetReportOptions, ReportMode, RuleError, finish_preset, report_violations,
};
use eess_kernel::session::{UntestedReason, suppression_notice};
use eess_kernel::{Session, Violation};
use serde_json::{Value, json};
use std::process::ExitCode;

fn violations(value: &Value) -> Result<Vec<Violation>, Fail> {
    serde_json::from_value(value.clone()).context("violations")
}

fn receipt(value: &Value) -> Result<CollectResult, Fail> {
    Ok(CollectResult {
        violations: violations(&value["violations"])?,
        evidence: value
            .get("evidence")
            .filter(|e| !e.is_null())
            .map(|e| serde_json::from_value(e.clone()).context("evidence"))
            .transpose()?,
    })
}

fn shown(result: &CollectResult) -> Value {
    json!({ "violations": result.violations, "evidence": result.evidence })
}

/// What a terminal returned, or the violations and message it threw.
fn ended(outcome: Result<CollectResult, RuleError>) -> Value {
    match outcome {
        Ok(result) => json!({ "returned": shown(&result) }),
        Err(error) => json!({ "thrown": error.violations, "message": error.message() }),
    }
}

/// A call's value, with what the session wrote on each stream.
fn streams(session: &Session, value: &Value) -> Value {
    json!({ "value": value, "stdout": session.stdout, "stderr": session.stderr })
}

fn text(value: &Value) -> Option<String> {
    value.as_str().map(str::to_string)
}

fn format_of(value: &Value) -> OutputFormat {
    value
        .as_str()
        .and_then(|f| OutputFormat::parse(f, &eess_kernel::Invocation::of_process()))
        .unwrap_or(OutputFormat::Terminal)
}

/// A whole number of the case as a `usize`, when it is one.
fn index(value: &Value) -> Option<usize> {
    value.as_u64().and_then(|n| usize::try_from(n).ok())
}

fn run(case: &Value, process_cwd: &str) -> Result<Value, Fail> {
    let cwd = case["cwd"].as_str().unwrap_or("/");
    let mut session = Session::new(cwd);
    Ok(match case["op"].as_str().unwrap_or_default() {
        "parse" => serde_json::to_value(parse_exclusion_comments(
            case["text"].as_str().unwrap_or_default(),
            case["file"].as_str().unwrap_or_default(),
            None,
        ))
        .context("parse result")?,
        "applyFilters" => filters(case, &mut session)?,
        "merge" => shown(&merge_collect_results(
            &case["parts"]
                .as_array()
                .context("parts")?
                .iter()
                .map(receipt)
                .collect::<Result<Vec<_>, _>>()?,
        )),
        "withSourceEmpty" => shown(&with_source_empty(
            case["loadedNothing"] == true,
            receipt(&case["receipt"])?,
        )),
        "finishPreset" => preset(case, &mut session)?,
        "reportViolations" => {
            let reason = text(&case["reason"]);
            let outcome = report_violations(
                &mut session,
                receipt(&case["receipt"])?,
                format_of(&case["format"]),
                reason.as_deref(),
            );
            streams(&session, &ended(outcome))
        }
        "format" => format(case, cwd)?,
        "codeFrame" => Value::String(eess_kernel::code_frame::generate_code_frame(
            case["source"].as_str().unwrap_or_default(),
            case["line"]
                .as_u64()
                .map_or(0, |n| u32::try_from(n).unwrap_or(u32::MAX)),
            index(&case["context"]).unwrap_or(3),
        )),
        "dedupe" => json!(eess_kernel::dedupe::dedupe_config_findings(violations(
            &case["violations"]
        )?)),
        "disambiguate" => {
            let mut collisions = Vec::new();
            let out = eess_kernel::violation::disambiguate_identities(
                violations(&case["violations"])?,
                &mut collisions,
            );
            json!({ "violations": out, "collisions": collisions })
        }
        "hash" => Value::String(hash_violation(
            &violations(&json!([case["violation"]]))?[0],
            case["root"].as_str(),
        )),
        "normalize" => Value::String(normalize_identity_text(
            case["text"].as_str().unwrap_or_default(),
            case["root"].as_str().unwrap_or_default(),
        )),
        "baseline" => baseline(case, &mut session)?,
        "generateBaseline" => generate_baseline(case, &mut session)?,
        "notices" => notices(case, &mut session),
        "walk" => walk(case, process_cwd),
        "regexTest" => regex_test(case)?,
        other => json!({ "unknownOp": other }),
    })
}

/// `applyFilters(violations, ctx)` of the kernel or of eess-ts (`flavor: "ts"`).
fn filters(case: &Value, session: &mut Session) -> Result<Value, Fail> {
    let ctx = &case["ctx"];
    let exclusions: Vec<Exclusion> = ctx["exclusions"]
        .as_array()
        .map(|list| {
            list.iter()
                .map(|x| {
                    x.as_str().map_or_else(
                        || {
                            Exclusion::pattern(
                                x["regex"].as_str().unwrap_or_default(),
                                x["flags"].as_str().unwrap_or_default(),
                            )
                            .context("pattern")
                        },
                        |t| Ok(Exclusion::Text(t.to_string())),
                    )
                })
                .collect::<Result<_, _>>()
        })
        .transpose()?
        .unwrap_or_default();
    let silent: HashSet<usize> = ctx["silent"]
        .as_array()
        .map(|l| l.iter().filter_map(index).collect())
        .unwrap_or_default();
    let context = RuleContext {
        unstated: HashSet::new(),
        words: eess_kernel::words::TYPESCRIPT,
        reason: text(&ctx["reason"]),
        describe: text(&ctx["describe"]),
        id: text(&ctx["id"]),
        because: text(&ctx["because"]),
        suggestion: text(&ctx["suggestion"]),
        docs: text(&ctx["docs"]),
        exclusions,
        expect_all_excluded: false,
        expect_empty: false,
        silent,
    };
    let flavor = if case["flavor"] == "ts" {
        Flavor::TS
    } else {
        Flavor::KERNEL
    };
    let filtered = apply_filters(
        session,
        violations(&case["violations"])?,
        &context,
        &mut DiskWaivers::default(),
        flavor,
    );
    let suppressed: Vec<Value> = session
        .comment_suppressions()
        .iter()
        .map(|s| json!({ "ruleId": s.rule_id, "file": s.file }))
        .collect();
    Ok(
        json!({ "value": filtered.kept, "stderr": session.stderr, "suppressed": suppressed, "notice": session.comment_suppression_notice() }),
    )
}

/// `finishPreset(receipt, { report, expectEmpty, format, reason })`.
fn preset(case: &Value, session: &mut Session) -> Result<Value, Fail> {
    let report = match case["report"].as_str() {
        Some("return") => ReportMode::Return,
        Some("warn") => ReportMode::Warn,
        _ => ReportMode::Throw,
    };
    let reason = text(&case["reason"]);
    let options = PresetReportOptions {
        report,
        expect_empty: case["expectEmpty"] == true,
        format: format_of(&case["format"]),
        reason: reason.as_deref(),
    };
    let outcome = finish_preset(session, receipt(&case["receipt"])?, &options);
    Ok(streams(session, &ended(outcome)))
}

/// One of the four report formats over the case's violations.
fn format(case: &Value, cwd: &str) -> Result<Value, Fail> {
    let list = violations(&case["violations"])?;
    let reason = text(&case["reason"]);
    let reason = reason.as_deref();
    Ok(Value::String(
        match case["kind"].as_str().unwrap_or_default() {
            "terminal" => eess_kernel::format::format_violations(
                &list,
                reason,
                &eess_kernel::format::FormatOptions {
                    cwd,
                    base: cwd,
                    code_frames: case["codeFrames"] != false,
                    color: case["color"] == true,
                    writer: None,
                },
            ),
            "plain" => Ok(eess_kernel::format::format_violations_plain(&list, reason)),
            "github" => eess_kernel::format_github::format_violations_github(
                &list,
                case["severity"].as_str().unwrap_or("error"),
                cwd,
                None,
            ),
            _ => eess_kernel::format_json::format_violations_json(
                &list,
                reason,
                case["examined"].as_i64(),
                eess_kernel::format_json::Beside::default(),
                None,
            ),
        }
        .context("a report")?,
    ))
}

/// `withBaseline(path).filterNew(violations)`.
fn baseline(case: &Value, session: &mut Session) -> Result<Value, Fail> {
    Ok(
        match Baseline::load(session, case["path"].as_str().unwrap_or_default()) {
            Ok(baseline) => {
                let kept = baseline.filter_new(violations(&case["violations"])?);
                streams(session, &json!({ "size": baseline.size(), "kept": kept }))
            }
            Err(error) => json!({ "error": error.to_string() }),
        },
    )
}

/// `generateBaseline(violations, path)`: the file written, and what it threw.
fn generate_baseline(case: &Value, session: &mut Session) -> Result<Value, Fail> {
    let path = case["path"].as_str().unwrap_or_default();
    let outcome =
        eess_kernel::baseline::generate_baseline(session, &violations(&case["violations"])?, path);
    let file = std::fs::read_to_string(path).unwrap_or_default();
    Ok(streams(
        session,
        &json!({ "file": file, "thrown": outcome.err().map(|e| json!({ "violations": e.violations, "reason": e.reason })) }),
    ))
}

/// The run's notices after the case's suppressions, coverage and diff.
fn notices(case: &Value, session: &mut Session) -> Value {
    for s in case["suppressions"].as_array().into_iter().flatten() {
        session.record_comment_suppression(
            s[0].as_str().unwrap_or_default(),
            s[1].as_str().unwrap_or_default(),
        );
    }
    for c in case["coverage"].as_array().into_iter().flatten() {
        let reason = match c[3].as_str() {
            Some("all-filtered") => UntestedReason::AllFiltered,
            Some("none-matched") => UntestedReason::NoneMatched,
            _ => UntestedReason::NoEdges,
        };
        session.record_edge_coverage(
            c[0].as_str().unwrap_or_default(),
            c[1].as_u64().unwrap_or(0),
            c[2].as_u64().unwrap_or(0),
            reason,
        );
    }
    let d = &case["diff"];
    let (n, changed, base) = (index(&d[0]).unwrap_or(0), d[1].as_i64(), d[2].as_str());
    json!({
        "comment": session.comment_suppression_notice(),
        "coverage": session.edge_coverage_notice(),
        "untested": session.untested_rules().iter().map(|c| json!([c.rule, c.subjects, c.edges])).collect::<Vec<_>>(),
        "suppression": suppression_notice(n, changed, base),
        "active": [session.active_notice(n, changed, base), session.active_notice(n, changed, base)],
    })
}

/// `walkFiles(dir, root, ignoreDirs)` in the probe's working directory.
fn walk(case: &Value, process_cwd: &str) -> Value {
    let ignore: Vec<String> = case["ignore"]
        .as_array()
        .map(|l| {
            l.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    json!(eess_kernel::file_walk::walk_files(
        process_cwd,
        case["dir"].as_str().unwrap_or_default(),
        case["root"].as_str().unwrap_or_default(),
        &|name| ignore.iter().any(|i| i == name)
    ))
}

/// `pattern.test(text)` for each text in turn, on one pattern (its `lastIndex` carried over).
fn regex_test(case: &Value) -> Result<Value, Fail> {
    let regex = eess_kernel::jsre::JsRegex::new(
        case["source"].as_str().unwrap_or_default(),
        case["flags"].as_str().unwrap_or_default(),
    )
    .context("pattern")?;
    Ok(json!(
        case["texts"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|t| regex.test(t.as_str().unwrap_or_default()))
            .collect::<Vec<_>>()
    ))
}

fn main() -> ExitCode {
    eess_kernel::fail::exit("kernel-probe", probe())
}

fn probe() -> Result<ExitCode, Fail> {
    let cases: Vec<Value> = serde_json::from_reader(std::io::stdin()).context("cases")?;
    let cwd = eess_kernel::Invocation::of_process().cwd;
    let results: Vec<Value> = cases
        .iter()
        .map(|case| run(case, &cwd))
        .collect::<Result<_, _>>()?;
    serde_json::to_writer(std::io::stdout(), &results).context("stdout")?;
    Ok(ExitCode::SUCCESS)
}
