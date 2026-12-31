//! The kernel's functions a host exports under eess's name that read or judge, answered by the
//! kernel library (finding 5209): the baseline, the diff filter, the identity root, the violation
//! helpers, the configuration-finding dedupe, the glob-text and pattern faults, a path universe's views, the
//! assertion advice, the findings and refusal for subjects a predicate cannot judge, and the
//! receipt's evidence gate (`mergeCollectResults` and the emitter's `noReceiptViolation`), and
//! the two sentences a host keeps as its own text (`UNSUPPRESSABLE`, `DECLARE_INSTEAD`). Each is
//! `{"op":"call","function","args"}`, its arguments as the caller gave them; the line is `{"value"}`
//! and, when the function wrote, `"writes"` in their order (as a terminal's are said).
//!
//! A function handed the caller's own violations and answering some of them back answers their
//! places in what it was given (`[<index>…]`), so the host hands back its own objects, as eess's
//! filters do: `Baseline.filterNew`, `DiffFilter.filterToChanged`, `generateBaseline`'s refused
//! findings, `withoutWaiversInUse` (what `collectViolations` hands on), and `dedupeConfigFindings` (`{"at"}`, with the `message` and `suggestion` of a finding
//! it folded others into, which eess writes on a copy).
//!
//! A host keeps a `Baseline` as `withBaseline` answered it (`{"known", "root", "accepted"}`) and a
//! `DiffFilter` as `diffAware` answered it (`{"changed", "baseBranch"}`), and hands it back to their
//! methods.
use eess_kernel::Violation;
use eess_kernel::baseline::{
    Baseline, ReadError, discover_identity_root, discover_named_repository, generate_baseline,
    normalize_identity_text, portable_subject_of, portable_tokens, to_portable_path,
};
use eess_kernel::diff_aware::{DiffFilter, diff_aware};
use eess_kernel::jsre::pattern_fault;
use eess_kernel::session::Session;
use serde_json::{Map, Value, json};

/// One of the functions this module answers: `None` for a name it does not have.
pub(super) fn called(
    function: &str,
    args: &[Value],
    session: &mut Session,
) -> Option<Result<Value, String>> {
    let answered = match function {
        "withBaseline" | "Baseline.isKnown" | "Baseline.filterNew" | "generateBaseline" => {
            baseline(function, args, session)
        }
        "diffAware" | "DiffFilter.filterToChanged" => diff(function, args, session),
        "discoverIdentityRoot"
        | "toPortablePath"
        | "normalizeIdentityText"
        | "discoverNamedRepository"
        | "portableTokens" => identity(function, args, session),
        "severityFor"
        | "subjectOf"
        | "portableSubjectOf"
        | "isEmitterFinding"
        | "dedupeConfigFindings" => violations(function, args),
        // The fold a run's end does (ADR-028 clause 7), for a door that hands several rules' findings on and ends no run.
        "withoutWaiversInUse" => list(function, arg(args, 0)).map(|given| {
            let kept = eess_kernel::filters::without_waivers_in_use(session, given.clone());
            json!(places(&given, &kept))
        }),
        "globTextFault" | "repoRelativeCorrection" | "viewsFor" => globs(function, args),
        // Asked at the call by a host whose own patterns are not ECMAScript's (ADR-027 clause 4).
        "patternFault" => text(function, args, 0)
            .and_then(|source| Ok(json!(pattern_fault(source, text(function, args, 1)?)))),
        "assertionAdviceFor" | "undecidedViolations" | "refuseUndecided" => rules(function, args),
        "mergeCollectResults" | "noReceiptViolation" => receipts(function, args),
        // The two sentences the host keeps as its own text (finding 5291), answered so a test pins
        // the host's equal to the kernel's.
        "UNSUPPRESSABLE" => Ok(json!(eess_kernel::violation::UNSUPPRESSABLE)),
        "DECLARE_INSTEAD" => Ok(json!(eess_kernel::violation::DECLARE_INSTEAD)),
        other => super::decided::decided(other, args, session)?,
    };
    Some(answered.map(|value| {
        let writes = session.writes_in_order();
        if writes.is_empty() {
            json!({ "value": value })
        } else {
            json!({ "value": value, "writes": writes })
        }
    }))
}

pub(super) fn arg(args: &[Value], i: usize) -> &Value {
    args.get(i).unwrap_or(&Value::Null)
}

pub(super) fn text<'a>(function: &str, args: &'a [Value], i: usize) -> Result<&'a str, String> {
    arg(args, i)
        .as_str()
        .ok_or_else(|| format!("{function}: argument {i} is not a text"))
}

fn violation(function: &str, v: &Value) -> Result<Violation, String> {
    serde_json::from_value(v.clone()).map_err(|e| format!("{function}: not a violation: {e}"))
}

fn list(function: &str, v: &Value) -> Result<Vec<Violation>, String> {
    serde_json::from_value(v.clone())
        .map_err(|e| format!("{function}: not a list of violations: {e}"))
}

/// The places in `given` of what a filter kept: it keeps the given findings in order and makes
/// none, so each is the next one of `given` it equals.
fn places(given: &[Violation], kept: &[Violation]) -> Vec<usize> {
    let mut next = 0;
    kept.iter()
        .filter_map(|v| {
            let k = (next..given.len()).find(|&k| &given[k] == v)?;
            next = k + 1;
            Some(k)
        })
        .collect()
}

fn baseline(function: &str, args: &[Value], session: &mut Session) -> Result<Value, String> {
    let held = || Baseline::from_host(arg(args, 0)).map_err(|e| format!("{function}: {e}"));
    Ok(match function {
        "withBaseline" => match Baseline::load(session, text(function, args, 0)?) {
            Ok(b) => b.to_host(),
            // What the read threw, thrown as eess throws it: `JSON.parse`'s `SyntaxError` for a file
            // that is not JSON (its message's code units too where it quotes half of a surrogate
            // pair, which JSON text here cannot carry), Node's `fs` error for a path that exists and
            // cannot be read (finding 5340).
            Err(ReadError::Syntax(message)) => {
                let mut error =
                    json!({ "name": "SyntaxError", "message": message.to_string_lossy() });
                if let Some(units) = message.ill_formed() {
                    error["units"] = json!(units);
                }
                json!({ "error": error })
            }
            Err(ReadError::Fs(fs)) => json!({ "error": fs.thrown() }),
            Err(ReadError::Unanswerable(why)) => return Err(format!("{function}: {why}")),
        },
        "Baseline.isKnown" => json!(held()?.is_known(&violation(function, arg(args, 1))?)),
        "Baseline.filterNew" => {
            let given = list(function, arg(args, 1))?;
            json!(places(&given, &held()?.filter_new(given.clone())))
        }
        _ => {
            let given = list(function, arg(args, 0))?;
            match generate_baseline(session, &given, text(function, args, 1)?) {
                Ok(()) => Value::Null,
                Err(refused) => json!({
                    "refused": places(&given, &refused.violations),
                    "reason": refused.reason,
                }),
            }
        }
    })
}

fn diff(function: &str, args: &[Value], session: &mut Session) -> Result<Value, String> {
    if function == "diffAware" {
        let base = match arg(args, 0) {
            Value::Null => "main",
            Value::String(b) => b.as_str(),
            other => {
                return Err(format!(
                    "{function}: a base branch that is not a text: {other}"
                ));
            }
        };
        let made = diff_aware(session, base);
        return Ok(made.to_host());
    }
    let filter = DiffFilter::from_host(arg(args, 0)).map_err(|e| format!("{function}: {e}"))?;
    // Git could not say what changed: the list is handed back as it came (`null`).
    if filter.size() < 0 {
        return Ok(Value::Null);
    }
    let given = list(function, arg(args, 1))?;
    Ok(json!(places(
        &given,
        &filter.filter_to_changed(given.clone())
    )))
}

fn identity(function: &str, args: &[Value], session: &Session) -> Result<Value, String> {
    let resolved = |i: usize| -> Result<String, String> {
        Ok(eess_kernel::paths::resolve(
            &session.cwd,
            text(function, args, i)?,
        ))
    };
    Ok(match function {
        "discoverIdentityRoot" => json!(discover_identity_root(&resolved(0)?)),
        "toPortablePath" => json!(to_portable_path(
            text(function, args, 0)?,
            text(function, args, 1)?
        )),
        "normalizeIdentityText" => json!(normalize_identity_text(
            text(function, args, 0)?,
            text(function, args, 1)?
        )),
        "discoverNamedRepository" => match discover_named_repository(&resolved(0)?) {
            Some((root, name)) => json!({ "root": root, "name": name }),
            None => Value::Null,
        },
        _ => {
            let repo = arg(args, 1);
            let (Some(root), Some(name)) = (repo["root"].as_str(), repo["name"].as_str()) else {
                return Err(format!("{function}: a repository with no root or name"));
            };
            json!(portable_tokens(text(function, args, 0)?, root, name))
        }
    })
}

fn violations(function: &str, args: &[Value]) -> Result<Value, String> {
    use eess_kernel::violation::{Severity, severity_for, subject_of};
    Ok(match function {
        "severityFor" => {
            let fallback = match arg(args, 1).as_str() {
                Some("error") => Severity::Error,
                Some("warn") => Severity::Warn,
                _ => return Err(format!("{function}: a fallback that is not a severity")),
            };
            json!(severity_for(&violation(function, arg(args, 0))?, fallback).as_str())
        }
        "subjectOf" => json!(subject_of(&violation(function, arg(args, 0))?)),
        "portableSubjectOf" => json!(portable_subject_of(
            &violation(function, arg(args, 0))?,
            arg(args, 1).as_str()
        )),
        "isEmitterFinding" => {
            // `ruleId ?? rule ?? ''`: what the finding names itself by, read off any object.
            let v = arg(args, 0);
            let id = match &v["ruleId"] {
                Value::Null => &v["rule"],
                id => id,
            };
            json!(
                id.as_str()
                    .is_some_and(|id| eess_kernel::emitter::EMITTER_IDS.contains(&id))
            )
        }
        _ => {
            let given = list(function, arg(args, 0))?;
            let listed = eess_kernel::dedupe::listed(given.clone());
            json!(folded(&given, &listed))
        }
    })
}

/// `dedupeConfigFindings`' answer as places in what it was given: each finding it lists by the place the kernel says it has there,
/// with its `message` and `suggestion` when it was told more than once (a copy, in eess).
fn folded(given: &[Violation], listed: &[(usize, Violation)]) -> Vec<Value> {
    let one = |(place, v): &(usize, Violation)| {
        let mut at = Map::new();
        at.insert("at".into(), json!(place));
        if given.get(*place).is_none_or(|g| g.message != v.message) {
            at.insert("message".into(), json!(v.message));
            at.insert("suggestion".into(), json!(v.suggestion));
        }
        Value::Object(at)
    };
    listed.iter().map(one).collect()
}

fn globs(function: &str, args: &[Value]) -> Result<Value, String> {
    use eess_kernel::glob_site::GlobKind;
    use eess_kernel::glob_syntax::{
        GlobTextFault, TextBase, glob_text_fault, repo_relative_correction,
    };
    Ok(match function {
        "globTextFault" => {
            let base = match arg(args, 2) {
                Value::Null => TextBase::Absolute,
                Value::String(b) => {
                    TextBase::parse(b).ok_or_else(|| format!("{function}: not a base: {b}"))?
                }
                other => return Err(format!("{function}: not a base: {other}")),
            };
            json!(
                glob_text_fault(
                    text(function, args, 0)?,
                    arg(args, 1).as_str().unwrap_or_default(),
                    base
                )
                .map(GlobTextFault::as_str)
            )
        }
        "repoRelativeCorrection" => {
            let fault = GlobTextFault::parse(text(function, args, 1)?)
                .ok_or_else(|| format!("{function}: not a fault eess names"))?;
            json!(repo_relative_correction(text(function, args, 0)?, fault))
        }
        _ => {
            // The views by their names in the universe, so the host hands back its own lists.
            let kind: GlobKind = serde_json::from_value(arg(args, 1).clone())
                .map_err(|e| format!("{function}: not a glob kind: {e}"))?;
            let repo = arg(args, 2) == &Value::Bool(true);
            let names: &[&str] = match kind {
                GlobKind::FilePath => &[
                    "filePaths",
                    "tsconfigRelativeFilePaths",
                    "repoRelativeFilePaths",
                ],
                GlobKind::ParentDir => &[
                    "parentDirs",
                    "tsconfigRelativeParentDirs",
                    "repoRelativeParentDirs",
                ],
                GlobKind::ImportTarget | GlobKind::Specifier | GlobKind::Literal => &[],
            };
            let universe = eess_kernel::path_universe::PathUniverse::default();
            let views = eess_kernel::path_universe::views_for(&universe, kind, repo).len();
            json!(&names[..views])
        }
    })
}

fn rules(function: &str, args: &[Value]) -> Result<Value, String> {
    use eess_kernel::undecided::{Door, RuleOf, Undecided, refuse_undecided, undecided_violations};
    let undecided = || -> Result<Vec<Undecided>, String> {
        arg(args, 0)
            .as_array()
            .ok_or_else(|| format!("{function}: undecided that is not a list"))?
            .iter()
            .map(|u| {
                Ok(Undecided {
                    file: u["file"].as_str().ok_or("a cause with no file")?.into(),
                    line: u["line"]
                        .as_u64()
                        .and_then(|n| u32::try_from(n).ok())
                        .ok_or("a cause with no line")?,
                    element: u["element"]
                        .as_str()
                        .ok_or("a cause with no element")?
                        .into(),
                    message: u["message"]
                        .as_str()
                        .ok_or("a cause with no message")?
                        .into(),
                    advice: None,
                })
            })
            .collect::<Result<Vec<_>, &str>>()
            .map_err(|e| format!("{function}: {e}"))
    };
    Ok(match function {
        "assertionAdviceFor" => {
            let state = arg(args, 0);
            let misplaced: Vec<String> = state["misplaced"]
                .as_array()
                .ok_or_else(|| format!("{function}: no misplaced list"))?
                .iter()
                .map(|d| d.as_str().map(str::to_string))
                .collect::<Option<_>>()
                .ok_or_else(|| format!("{function}: a misplaced name that is not a text"))?;
            let conditions = state["conditionCount"]
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .ok_or_else(|| format!("{function}: no condition count"))?;
            json!(eess_kernel::terminal::assertion_advice(
                state["reachedShould"] == true,
                &misplaced,
                conditions
            ))
        }
        "undecidedViolations" => {
            let context = arg(args, 1);
            let rule = RuleOf {
                words: &eess_kernel::words::TYPESCRIPT,
                rule: context["rule"]
                    .as_str()
                    .ok_or_else(|| format!("{function}: a context with no rule"))?,
                rule_id: context["ruleId"].as_str(),
                because: context["because"].as_str(),
                docs: context["docs"].as_str(),
            };
            let already = match arg(args, 2) {
                Value::Null => Vec::new(),
                given => list(function, given)?,
            };
            let already: Vec<&Violation> = already.iter().collect();
            let made = undecided_violations(&undecided()?, &rule, &already);
            json!(
                made.iter()
                    .map(eess_kernel::violation::host_answer)
                    .collect::<Vec<_>>()
            )
        }
        _ => {
            let door = arg(args, 1);
            let (name, remedy) = match door {
                Value::String(name) => (name.as_str(), None),
                Value::Object(d) => (
                    d.get("name").and_then(Value::as_str).unwrap_or_default(),
                    Some(d.get("remedy").and_then(Value::as_str).unwrap_or_default()),
                ),
                other => return Err(format!("{function}: not a door: {other}")),
            };
            let door = remedy.map_or(Door::named(name), |remedy| Door { name, remedy });
            match refuse_undecided(&undecided()?, door) {
                Ok(()) => Value::Null,
                Err(e) => json!({ "subject": e.subject, "message": e.message }),
            }
        }
    })
}

/// A receipt as the host hands it: `{"violations", "evidence"}` (`null` evidence: a bare array).
fn receipt(function: &str, v: &Value) -> Result<eess_kernel::CollectResult, String> {
    serde_json::from_value(v.clone()).map_err(|e| format!("{function}: not a receipt: {e}"))
}

/// The receipt's evidence gate. `mergeCollectResults(parts)` keeps every finding it is handed, in
/// order, and may append the emitter's own: it answers `{"appended": [<finding>…], "evidence"}` (the
/// host builds the receipt of its own findings and those). The emitter's `noReceiptViolation` is
/// answered as the host's object, with its keys. (`withSourceEmpty` and the other three emitter
/// findings are no host's call since the host deleted them, finding 5980.)
fn receipts(function: &str, args: &[Value]) -> Result<Value, String> {
    use eess_kernel::collect_result::merge_collect_results;
    use eess_kernel::emitter::no_receipt_violation;
    use eess_kernel::violation::host_answer;
    let gated = |given: usize, out: eess_kernel::CollectResult| {
        let appended: Vec<Value> = out.violations[given.min(out.violations.len())..]
            .iter()
            .map(host_answer)
            .collect();
        json!({ "appended": appended, "evidence": out.evidence })
    };
    Ok(match function {
        "mergeCollectResults" => {
            let parts = arg(args, 0)
                .as_array()
                .ok_or_else(|| format!("{function}: parts that are not a list"))?
                .iter()
                .map(|p| receipt(function, p))
                .collect::<Result<Vec<_>, String>>()?;
            let given = parts.iter().map(eess_kernel::CollectResult::len).sum();
            gated(given, merge_collect_results(&parts))
        }
        _ => host_answer(&no_receipt_violation()),
    })
}
