//! The kernel's pure-function cases (`native/conformance/cases/kernel/`, schema `eess-kernel-cases/1`):
//! every call a test of `packages/core` (and the eess-ts tests of that seam) made to an exported
//! kernel function, as `{ function, input, output | threw }`, replayed against the Rust function of
//! the same contract. A case is judged, or declined with a reason (no Rust counterpart, an input that
//! is not data, module state, a disk that changed since the recording). A judged case that differs
//! fails the test unless `known-differences.json` names it with its cause. Recorded answers are
//! never edited.
//!
//!   cargo test -p eess-kernel-native --test kernel_cases -- --nocapture
//!   CONFORMANCE_REPORT=<file> ... writes every case's verdict as JSON.
#![expect(
    clippy::unwrap_used,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use eess_kernel::baseline::{
    discover_identity_root, hash_violation, normalize_identity_text, to_portable_path,
};
use eess_kernel::cli_config::{ThrownValue, is_typescript_specifier_miss};
use eess_kernel::collect_result::{
    CollectResult, Evidence, merge_collect_results, with_source_empty,
};
use eess_kernel::exclusion_comments::{
    ExclusionComment, is_excluded_by_comment, parse_exclusion_comments,
};
use eess_kernel::filters::{DiskWaivers, Exclusion, Flavor, RuleContext, apply_filters};
use eess_kernel::format::{FormatOptions, format_violations, format_violations_plain};
use eess_kernel::glob_syntax::{
    GlobTextFault, TextBase, glob_text_fault, repo_relative_correction,
};
use eess_kernel::report::{
    OutputFormat, PresetReportOptions, RuleError, finish_preset, report_violations,
};
use eess_kernel::session::UntestedReason;
use eess_kernel::source_roots::{Foreign, Lookup, Registry, Slot};
use eess_kernel::violation::{Severity, remedy_repeats_message, severity_for, subject_of};
use eess_kernel::{Session, Violation};
use serde_json::{Map, Value, json};

#[path = "../../../conformance/replay/known.rs"]
mod known;
#[path = "../../../conformance/replay/place.rs"]
mod place;
#[path = "../../../conformance/replay/stage_root.rs"]
mod stage_root;

const TOKEN: &str = "<EESS>";

#[path = "kernel_cases/globs_errors.rs"]
mod globs_errors;
#[path = "kernel_cases/predicates.rs"]
mod predicates;
#[path = "kernel_cases/walk_tree.rs"]
mod walk_tree;

fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}
fn cases_dir() -> PathBuf {
    std::env::var("KERNEL_CASES")
        .map(PathBuf::from)
        .unwrap_or_else(|_| here().join("../../conformance/cases/kernel"))
}
fn eess_root() -> String {
    std::env::var("EESS_ROOT").unwrap_or_else(|_| {
        fs::canonicalize(here().join("../../../native/eess-stock"))
            .map(|p| p.display().to_string())
            .unwrap_or_default()
    })
}

// ------------------------------------------------------------------ recorded values, read back
/// The recorder's tagged JSON as plain JSON: `$undefined` dropped from objects (null elsewhere), a
/// receipt (`$array` with evidence) as `{ violations, evidence }`, a Set as its array, an error as
/// `{ name, message, ...its own fields }`.
fn plain(v: &Value) -> Value {
    match v {
        Value::Array(items) => Value::Array(items.iter().map(plain).collect()),
        Value::Object(m) => {
            if m.contains_key("$undefined") || m.contains_key("$hole") {
                return Value::Null;
            }
            if let Some(items) = m.get("$array") {
                let props = m.get("props").map(plain).unwrap_or(Value::Null);
                return json!({ "violations": plain(items), "evidence": props });
            }
            if let Some(items) = m.get("$set") {
                return plain(items);
            }
            if let Some(name) = m.get("$error") {
                let mut out = Map::new();
                out.insert("name".into(), name.clone());
                out.insert(
                    "message".into(),
                    m.get("message").cloned().unwrap_or(Value::Null),
                );
                if let Some(Value::Object(props)) = m.get("props") {
                    for (k, x) in props {
                        out.insert(k.clone(), plain(x));
                    }
                }
                return Value::Object(out);
            }
            Value::Object(
                m.iter()
                    .filter(|(_, x)| !is_undefined(x))
                    .map(|(k, x)| (k.clone(), plain(x)))
                    .collect(),
            )
        }
        other => other.clone(),
    }
}
fn is_undefined(v: &Value) -> bool {
    v.as_object().is_some_and(|m| m.contains_key("$undefined"))
}

/// Key order, absent-or-null-or-false and `3` against `3.0` are not differences; everything else is.
fn canon(v: &Value) -> Value {
    match v {
        Value::Array(items) => Value::Array(items.iter().map(canon).collect()),
        Value::Object(m) => {
            let sorted: BTreeMap<_, _> = m
                .iter()
                .filter(|(_, x)| !x.is_null() && **x != Value::Bool(false))
                .map(|(k, x)| (k.clone(), canon(x)))
                .collect();
            Value::Object(sorted.into_iter().collect())
        }
        Value::Number(n) => match n.as_f64() {
            Some(f) if f.fract() == 0.0 && f.abs() < 9.0e15 => json!(f as i64),
            _ => v.clone(),
        },
        other => other.clone(),
    }
}

fn arg(input: &[Value], i: usize) -> Value {
    input.get(i).map(plain).unwrap_or(Value::Null)
}
fn text(v: &Value) -> Option<String> {
    v.as_str().map(str::to_string)
}
fn violation(v: &Value) -> Result<Violation, String> {
    serde_json::from_value(v.clone()).map_err(|e| format!("not a violation: {e}"))
}
fn violations(v: &Value) -> Result<Vec<Violation>, String> {
    match v {
        Value::Object(m) if m.contains_key("violations") && m.contains_key("evidence") => {
            violations(&m["violations"])
        }
        Value::Array(items) => items.iter().map(violation).collect(),
        _ => Err("not a list of violations".into()),
    }
}
fn receipt(v: &Value) -> Result<CollectResult, String> {
    match v {
        Value::Object(m) if m.contains_key("violations") && m.contains_key("evidence") => {
            let evidence = if m["evidence"].is_null() {
                None
            } else {
                Some(
                    serde_json::from_value::<Evidence>(m["evidence"].clone())
                        .map_err(|e| format!("evidence: {e}"))?,
                )
            };
            Ok(CollectResult {
                violations: violations(&m["violations"])?,
                evidence,
            })
        }
        Value::Array(_) => Ok(CollectResult::bare(violations(v)?)),
        _ => Err("not a receipt".into()),
    }
}
fn shown(r: &CollectResult) -> Value {
    match &r.evidence {
        Some(e) => json!({ "violations": r.violations, "evidence": e }),
        None => json!(r.violations),
    }
}
fn thrown(e: &RuleError) -> Value {
    let violations = match &e.evidence {
        Some(evidence) => json!({ "violations": e.violations, "evidence": evidence }),
        None => json!(e.violations),
    };
    json!({ "threw": { "name": "ArchRuleError", "message": e.message(), "violations": violations } })
}
/// The recorded answer in the shape `run` gives: `{ value }` or `{ threw }`, and what was written.
fn recorded(case: &Value, compare_streams: bool) -> Value {
    let mut out = Map::new();
    if let Some(t) = case.get("threw") {
        let t = plain(t);
        let mut threw = json!({ "name": t["name"], "message": t["message"], "violations": t.get("violations").cloned().unwrap_or(Value::Null) });
        // A Node `fs` error's own fields (finding 5340).
        for field in ["errno", "code", "syscall", "path"] {
            if let Some(v) = t.get(field) {
                threw[field] = v.clone();
            }
        }
        out.insert("threw".into(), threw);
    } else {
        out.insert(
            "value".into(),
            case.get("output").map(plain).unwrap_or(Value::Null),
        );
    }
    if compare_streams {
        out.insert(
            "stdout".into(),
            case.get("stdout").cloned().unwrap_or(json!("")),
        );
        out.insert(
            "stderr".into(),
            case.get("stderr").cloned().unwrap_or(json!("")),
        );
    }
    Value::Object(out)
}
fn format_of(v: &Value) -> Result<OutputFormat, String> {
    match v.as_str() {
        None => Ok(OutputFormat::Terminal),
        Some(t) => OutputFormat::parse(t, &eess_kernel::Invocation::of_process())
            .ok_or_else(|| format!("format `{t}`")),
    }
}

// ------------------------------------------------------------------ one case
enum Verdict {
    Judged { native: Value, recorded: Value },
    Declined(String),
}

/// The functions with a Rust counterpart, by the kernel's JavaScript name.
const MAPPED: &[(&str, &str)] = &[
    ("generateCodeFrame", "code_frame::generate_code_frame"),
    ("formatViolations", "format::format_violations"),
    ("formatViolationsPlain", "format::format_violations_plain"),
    (
        "formatViolationsGitHub",
        "format_github::format_violations_github",
    ),
    (
        "formatViolationsJson",
        "format_json::format_violations_json",
    ),
    ("escapeGitHub", "format_github::escape_github"),
    (
        "bold",
        "format::ansi (colour as Session::for_invocation decides it)",
    ),
    (
        "dim",
        "format::ansi (colour as Session::for_invocation decides it)",
    ),
    (
        "red",
        "format::ansi (colour as Session::for_invocation decides it)",
    ),
    (
        "yellow",
        "format::ansi (colour as Session::for_invocation decides it)",
    ),
    (
        "cyan",
        "format::ansi (colour as Session::for_invocation decides it)",
    ),
    (
        "gray",
        "format::ansi (colour as Session::for_invocation decides it)",
    ),
    ("globTextFault", "glob_syntax::glob_text_fault"),
    (
        "repoRelativeCorrection",
        "glob_syntax::repo_relative_correction",
    ),
    (
        "parseExclusionComments",
        "exclusion_comments::parse_exclusion_comments",
    ),
    (
        "isExcludedByComment",
        "exclusion_comments::is_excluded_by_comment",
    ),
    ("collectResult", "CollectResult::new"),
    (
        "mergeCollectResults",
        "collect_result::merge_collect_results",
    ),
    ("withSourceEmpty", "collect_result::with_source_empty"),
    ("finishPreset", "report::finish_preset"),
    ("reportViolations", "report::report_violations"),
    ("dedupeConfigFindings", "dedupe::dedupe_config_findings"),
    (
        "disambiguateIdentities",
        "violation::disambiguate_identities",
    ),
    ("hashViolation", "baseline::hash_violation"),
    ("normalizeIdentityText", "baseline::normalize_identity_text"),
    ("discoverIdentityRoot", "baseline::discover_identity_root"),
    ("toPortablePath", "baseline::to_portable_path"),
    ("severityFor", "violation::severity_for"),
    ("remedyRepeatsMessage", "violation::remedy_repeats_message"),
    ("subjectOf", "violation::subject_of"),
    ("maskNonCommentSpans", "mask::mask_non_comment_spans"),
    ("maskMarkdownCodeSpans", "mask::mask_markdown_code_spans"),
    ("maskEverything", "mask::mask_everything"),
    ("isEmitterFinding", "emitter::is_emitter_finding"),
    ("noReceiptViolation", "emitter::no_receipt_violation"),
    ("sourceEmptyViolation", "emitter::source_empty_violation"),
    (
        "passWithoutEvidenceViolation",
        "emitter::pass_without_evidence_violation",
    ),
    ("suppressionNotice", "session::suppression_notice"),
    ("walkFiles", "file_walk::walk_files"),
    ("new ArchRuleError", "report::RuleError::message"),
    (
        "DiffFilter.filterToChanged",
        "diff_aware::DiffFilter::filter_to_changed",
    ),
    ("applyFilters", "filters::apply_filters"),
    (
        "ArchRuleError.toString",
        "report::RuleError::message, after its name",
    ),
    ("detectFormat", "report::OutputFormat::detect"),
    ("isCI", "report::is_ci"),
    ("setCorrespondence", "matching::set_correspondence"),
    ("validateOverrides", "report::validate_overrides"),
    ("diffAware", "diff_aware::diff_aware"),
    ("new DiffFilter", "diff_aware::DiffFilter::new"),
    ("generateBaseline", "baseline::generate_baseline"),
    (
        "Baseline.filterNew",
        "baseline::dialect::Baseline::filter_new",
    ),
    ("Baseline.isKnown", "baseline::dialect::Baseline::is_known"),
    ("withBaseline", "baseline::Baseline::load"),
    ("portableSubjectOf", "baseline::portable_subject_of"),
    (
        "discoverNamedRepository",
        "baseline::discover_named_repository",
    ),
    ("assertionAdviceFor", "terminal::assertion_advice"),
    ("undecidedViolations", "undecided::undecided_violations"),
    ("refuseUndecided", "undecided::refuse_undecided"),
    ("activeNotice", "Session::active_notice"),
    (
        "commentSuppressionNotice",
        "Session::comment_suppression_notice",
    ),
    ("commentSuppressions", "Session::comment_suppressions"),
    (
        "recordCommentSuppression",
        "Session::record_comment_suppression",
    ),
    (
        "resetCommentSuppression",
        "Session::reset_comment_suppression",
    ),
    ("recordEdgeCoverage", "Session::record_edge_coverage"),
    ("resetEdgeCoverage", "Session::reset_edge_coverage"),
    ("untestedRules", "Session::untested_rules"),
    ("edgeCoverageNotice", "Session::edge_coverage_notice"),
    ("writeStderr", "Session::write_stderr"),
    (
        "resetDiffDisclosureForTests",
        "a Session whose diff notice is unsaid (Session::new)",
    ),
    (
        "resetStderrGuardForTests",
        "none needed: the native writer attaches no listener (a no-op)",
    ),
    ("isFaultPosition", "glob_site::GlobPosition::is_fault"),
    ("isGlobNode", "glob_site::Child::is_node"),
    ("isOpaqueGlob", "glob_site::Child::is_opaque"),
    ("countDeclaredGlobs", "glob_site::count_declared_globs"),
    ("globAnyOf", "glob_site::glob_any_of"),
    ("globNode", "glob_site::glob_node"),
    ("negateGlobs", "glob_site::negate_globs"),
    ("combineGlobs", "glob_site::combine_globs"),
    (
        "isRecord",
        "serde_json::Value::is_object (a JSON value's record test)",
    ),
    ("isArchRuleError", "config_error::is_arch_rule_error"),
    ("isArchConfigError", "config_error::is_arch_config_error"),
    ("new ArchConfigError", "config_error::ConfigError::new"),
    (
        "ArchConfigError.toString",
        "config_error::ConfigError, Display",
    ),
    ("readReportMode", "config_error::read_report_mode"),
    ("viewsFor", "path_universe::views_for"),
    ("registerSourceText", "source_roots::SourceText::register"),
    ("sourceLookup", "source_roots::SourceText::lookup"),
    ("applyFixes", "apply_fixes::apply_fixes"),
    ("executeWarn", "terminal::execute_warn"),
    (
        "isNullaryCallable",
        "none needed: no JSON value is a function (`typeof` is not 'function' for data)",
    ),
    ("matchingElements", "undecided::matching_elements"),
    (
        "matchSelections",
        "matching::strategy, pair_by_keys, pair_by_predicate",
    ),
    (
        "membership",
        "undecided::list::evaluate (Asked::Membership)",
    ),
    ("partition", "undecided::list::evaluate (Asked::Partition)"),
    ("kleene.test", "undecided::list::evaluate (Asked::Test)"),
    (
        "kleene.undecided",
        "undecided::list::evaluate (Asked::Undecided)",
    ),
    (
        "isTypeScriptSpecifierMiss",
        "cli_config::is_typescript_specifier_miss",
    ),
];

/// A call that leaves something in the kernel's module state for later calls of its test file (the
/// suppressed-by-comment list, edge coverage, the diff notice said, the source-text registry, what
/// was written to stderr). A call that only reads that state leaves nothing and is not replayed.
fn leaves_state(name: &str) -> bool {
    const LEAVES: [&str; 9] = [
        "applyFilters",
        "finishPreset",
        "reportViolations",
        "executeCheck",
        "executeWarn",
        "dispatchRule",
        "writeStderr",
        "generateBaseline",
        "activeNotice",
    ];
    LEAVES.contains(&name)
        || ["reset", "record", "register", "clear", "set"]
            .iter()
            .any(|p| name.starts_with(p))
}

/// A call whose answer reads the source-text registry and no other module state: the kernel's
/// `applyFilters` (what it writes, the suppressed-by-comment list and stderr, no later answer of it
/// reads) and the registry's own two functions. It is replayed after the registry as its test file
/// left it, not after every earlier call.
fn reads_registry_only(name: &str, case: &Value) -> bool {
    matches!(name, "registerSourceText" | "sourceLookup")
        || (matches!(name, "applyFilters" | "executeWarn") && case["module"] == "execute-rule")
}

/// A change a test made to the source-text registry past the kernel (`trace/setup.mjs`).
const REGISTRY: &str = "(registry)";

/// The realm's registry key as the recorder wrote it, as the kernel's [`Slot`]: `readRegistry`
/// over a JavaScript value (`{ $absent }`, or the key's `value` and whether it is `writable`).
fn registry_slot(entry: &Value) -> Result<Slot, String> {
    if entry.get("$absent").is_some() {
        return Ok(Slot::Empty);
    }
    if entry.get("notData").is_some() {
        return Err("the registry a test wrote is not data".into());
    }
    let value = &entry["value"];
    let foreign = |f: Foreign| Ok(Slot::Unreadable(f));
    let kind = |k: &str| foreign(Foreign::NotAnObject(k.into()));
    match value {
        Value::Null => foreign(Foreign::Null),
        Value::String(_) => kind("string"),
        Value::Bool(_) => kind("boolean"),
        Value::Number(_) => kind("number"),
        Value::Array(_) => foreign(Foreign::NoShapeVersion),
        Value::Object(m) if m.contains_key("$undefined") => Ok(if entry["writable"] == true {
            Slot::Empty
        } else {
            Slot::Locked
        }),
        Value::Object(m) if m.contains_key("$number") => kind("number"),
        Value::Object(m) if m.contains_key("$bigint") => kind("bigint"),
        Value::Object(m) if m.get("$notData") == Some(&json!("function")) => kind("function"),
        Value::Object(m) if m.get("$notData") == Some(&json!("symbol")) => kind("symbol"),
        Value::Object(m) if m.contains_key("$map") || m.contains_key("$set") => {
            foreign(Foreign::NoShapeVersion)
        }
        Value::Object(m) if m.keys().any(|k| k.starts_with('$')) => Err(format!(
            "a registry value the runner does not read: {value}"
        )),
        Value::Object(m) => {
            let version = match m.get("version") {
                Some(Value::Number(n)) => match n.as_f64() {
                    Some(f) => eess_kernel::js::number(f),
                    None => return Err("a version that is not a number".into()),
                },
                Some(Value::Object(t)) if t.contains_key("$number") => {
                    t["$number"].as_str().unwrap_or_default().to_string()
                }
                _ => return foreign(Foreign::NoShapeVersion),
            };
            // `isRegistry`: shape 1, and `roots` a Map of string to a Map of string to string.
            let roots = (version == "1")
                .then(|| m.get("roots").and_then(|r| r["$map"].as_array()))
                .flatten()
                .and_then(|roots| {
                    roots
                        .iter()
                        .map(|pair| {
                            let root = pair[0].as_str()?.to_string();
                            let files = pair[1]["$map"]
                                .as_array()?
                                .iter()
                                .map(|f| {
                                    Some((f[0].as_str()?.to_string(), f[1].as_str()?.to_string()))
                                })
                                .collect::<Option<Vec<_>>>()?;
                            Some((root, files))
                        })
                        .collect::<Option<Vec<_>>>()
                });
            match roots {
                Some(roots) => Ok(Slot::Registry(Registry::from_roots(roots))),
                None => foreign(Foreign::Shape(version)),
            }
        }
    }
}

/// What the runner knows besides the case: every case by key, and each test file's calls in order
/// (`kernel.sequences.json`), for a call whose answer depends on what earlier calls left.
struct Ctx {
    cases: std::collections::HashMap<String, Value>,
    /// key -> (test file, position in its sequence): the first file whose sequence holds it.
    at: std::collections::HashMap<String, (String, usize)>,
    sequences: Map<String, Value>,
}

impl Ctx {
    /// The calls before this one in its test file, written out, with the registry changes
    /// between them as `{ function: "(registry)", registry }`.
    fn prior(&self, key: &str) -> Option<Vec<Value>> {
        let (file, pos) = self.at.get(key)?;
        let seq = self.sequences.get(file)?.as_array()?;
        Some(
            seq[..*pos]
                .iter()
                .filter_map(|e| match (e.get("key"), e.get("registry")) {
                    (Some(k), _) => self.cases.get(k.as_str()?).cloned(),
                    (None, Some(r)) => Some(json!({ "function": REGISTRY, "registry": r })),
                    (None, None) => e.get("call").cloned(),
                })
                .collect(),
        )
    }
}

fn run(case: &Value, ctx: &Ctx) -> Verdict {
    let name = case["function"].as_str().unwrap_or_default();
    if case.get("tooLarge").is_some() || case.get("recorderError").is_some() {
        return Verdict::Declined(
            "the recording is incomplete (too large, or the recorder failed)".into(),
        );
    }
    let input_described = case.get("outputNotData").is_none()
        && predicates::answered_by_data(name, case["input"].as_array().map_or(&[], Vec::as_slice));
    if let Some(kinds) = case
        .get("inputNotData")
        .filter(|_| !input_described)
        .or(case.get("outputNotData"))
    {
        let side = if case.get("inputNotData").is_some() {
            "input"
        } else {
            "output"
        };
        return Verdict::Declined(format!(
            "{side} not data: {}",
            kinds
                .as_array()
                .map(|k| k
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", "))
                .unwrap_or_default()
        ));
    }
    if !MAPPED
        .iter()
        .any(|(n, r)| *n == name && !r.contains("none yet"))
    {
        return Verdict::Declined("no Rust counterpart".into());
    }
    if case.get("writes").is_some() && name != "generateBaseline" && name != "applyFixes" {
        return Verdict::Declined("writes files".into());
    }
    if let Some(Value::Object(r)) = case.get("receiver")
        && r.contains_key("unknown")
    {
        return Verdict::Declined(
            "the object it was called on was made where the recorder does not reach".into(),
        );
    }
    // A call with module state is replayed after the calls before it in its test file that read or
    // leave state; one whose order was not recorded is declined.
    let mut session = Session::new(case["cwd"].as_str().unwrap_or("/"));
    let registry_only = reads_registry_only(name, case);
    let replay = registry_only
        || (case.get("stateful").is_some() && name != "suppressionNotice")
        || name == "applyFilters";
    if replay {
        let Some(prior) = ctx.prior(case["key"].as_str().unwrap_or_default()) else {
            return Verdict::Declined(
                "module state: the order of its test file's calls was not recorded".into(),
            );
        };
        // The registry as a test last left it holds everything before it.
        let from = if registry_only {
            prior
                .iter()
                .rposition(|p| p["function"] == REGISTRY)
                .unwrap_or(0)
        } else {
            0
        };
        for p in prior[from..].iter().filter(|p| {
            let f = p["function"].as_str().unwrap_or_default();
            f == REGISTRY
                || if registry_only {
                    f == "registerSourceText"
                } else {
                    leaves_state(f)
                }
        }) {
            let fname = p["function"].as_str().unwrap_or_default();
            if fname == REGISTRY {
                match registry_slot(&p["registry"]) {
                    Ok(slot) => session.source_text.slot = slot,
                    Err(why) => return Verdict::Declined(format!("module state: {why}")),
                }
                continue;
            }
            if !MAPPED.iter().any(|(n, _)| *n == fname) {
                return Verdict::Declined(format!(
                    "module state: it depends on an earlier call in its test file to `{fname}`, which has no Rust counterpart"
                ));
            }
            if p.get("inputNotData").is_some() || p.get("tooLarge").is_some() {
                return Verdict::Declined(format!(
                    "module state: it depends on an earlier call to `{fname}` whose input was not recorded as data"
                ));
            }
            let _staged = match stage(p) {
                Ok(s) => s,
                Err(why) => {
                    return Verdict::Declined(format!(
                        "module state: an earlier call to `{fname}` could not be staged: {why}"
                    ));
                }
            };
            if let Some(why) = p
                .get("reads")
                .and_then(Value::as_array)
                .and_then(|r| disk_changed(r))
            {
                return Verdict::Declined(format!(
                    "module state: an earlier call to `{fname}` reads the disk, which changed since the recording: {why}"
                ));
            }
            let input: Vec<Value> = p["input"].as_array().cloned().unwrap_or_default();
            if let Err(why) = call(
                fname,
                &input,
                p["cwd"].as_str().unwrap_or("/"),
                p,
                &mut session,
            ) {
                return Verdict::Declined(format!(
                    "module state: an earlier call to `{fname}` could not be replayed: {why}"
                ));
            }
        }
    }
    // `existsSync(new URL(…))` is recorded with the URL as its path: read as the file path it names.
    let with_paths;
    let case = if name == "isTypeScriptSpecifierMiss" {
        with_paths = reads_as_paths(case);
        &with_paths
    } else {
        case
    };
    // A temporary folder the recording read, gone since, is staged where it was, for this call only.
    let _staged = match stage(case) {
        Ok(s) => s,
        Err(why) => return Verdict::Declined(format!("could not stage what it read: {why}")),
    };
    let receiver_reads = case
        .get("receiver")
        .and_then(|r| r.get("reads"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let reads: Vec<Value> = case
        .get("reads")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .chain(receiver_reads)
        .collect();
    if let Some(why) = disk_changed(&reads) {
        return Verdict::Declined(format!(
            "reads the disk, which changed since the recording: {why}"
        ));
    }
    let input: Vec<Value> = case["input"].as_array().cloned().unwrap_or_default();
    let cwd = case["cwd"].as_str().unwrap_or("/").to_string();
    let writes0 = (session.stdout_writes().len(), session.stderr_writes().len());
    match call(name, &input, &cwd, case, &mut session) {
        Ok((mut native, streams)) => {
            let mut recorded = recorded(case, streams);
            // Each write, where the call writes: the native session's writes since the call began,
            // against the recorded list. A case whose calls split their output differently
            // (`writesVary`) compares the joined text only.
            if streams && case.get("writesVary").is_none() {
                native["stdoutWrites"] =
                    json!(session.stdout_writes().get(writes0.0..).unwrap_or_default());
                native["stderrWrites"] =
                    json!(session.stderr_writes().get(writes0.1..).unwrap_or_default());
                for key in ["stdoutWrites", "stderrWrites"] {
                    recorded[key] = case.get(key).cloned().unwrap_or(json!([]));
                }
            }
            if name == "applyFixes" {
                recorded["files"] = fixed_files(case, true);
            }
            if name == "diffAware" {
                // The changed files are a set: compared in one order (the native filter's).
                if let Some(Value::Array(files)) = recorded.pointer_mut("/value/made/input/0") {
                    files.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
                }
            }
            if name == "generateBaseline" {
                let last = case["writes"]
                    .as_array()
                    .and_then(|w| w.iter().rev().find(|w| w["op"] == "writeFileSync"))
                    .cloned()
                    .unwrap_or(Value::Null);
                recorded["written"] =
                    json!({ "path": last["path"], "text": last["text"].as_str().map(mask_time) });
            }
            Verdict::Judged { native, recorded }
        }
        Err(why) => Verdict::Declined(why),
    }
}

/// A recorded temporary folder (`/tmp/<name>`) that no longer exists, made again at its recorded
/// path with what the call read there (files with their text, folders, what existed), and removed
/// when this is dropped. A folder that exists again is left alone (the disk check then decides).
struct Staged(Vec<PathBuf>);

/// The staged folders are at their recorded `/tmp` paths, which every process on the machine shares.
/// A second run of these cases side by side (a mutation shard, another checkout's tests) would find a
/// folder the first staged, leave it alone, and lose it when the first drops it mid-call: the
/// recorded answer then differs. So one run at a time replays the cases: an exclusive lock on a file
/// beside the staged folders, held until the returned file is dropped (and freed if the process dies).
fn stage_lock() -> std::io::Result<fs::File> {
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open("/tmp/eess-kernel-cases.lock")?;
    lock.lock()?;
    Ok(lock)
}
impl Drop for Staged {
    fn drop(&mut self) {
        for dir in &self.0 {
            let _ = fs::remove_dir_all(dir);
        }
    }
}

const MARKERS: [&str; 7] = [
    ".git",
    "package.json",
    "pnpm-workspace.yaml",
    "pnpm-workspace.yml",
    "lerna.json",
    "rush.json",
    "nx.json",
];

fn temp_top(path: &str) -> Option<String> {
    let seg = path.strip_prefix("/tmp/")?.split('/').next()?;
    (!seg.is_empty() && !MARKERS.contains(&seg)).then(|| format!("/tmp/{seg}"))
}

fn strings<'v>(v: &'v Value, out: &mut Vec<&'v str>) {
    match v {
        Value::String(s) => out.push(s),
        Value::Array(items) => items.iter().for_each(|x| strings(x, out)),
        Value::Object(m) => m.values().for_each(|x| strings(x, out)),
        _ => {}
    }
}

fn stage(case: &Value) -> Result<Staged, String> {
    let receiver = case.get("receiver").cloned().unwrap_or(Value::Null);
    let reads: Vec<&Value> = case
        .get("reads")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .chain(
            receiver
                .get("reads")
                .and_then(Value::as_array)
                .into_iter()
                .flatten(),
        )
        .collect();
    let writes: Vec<&Value> = case
        .get("writes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .collect();
    let mut named = Vec::new();
    strings(&case["input"], &mut named);
    strings(&receiver["input"], &mut named);
    strings(&case["cwd"], &mut named);
    named.extend(
        reads
            .iter()
            .chain(&writes)
            .filter_map(|r| r["path"].as_str()),
    );
    let mut tops: Vec<String> = named.iter().filter_map(|s| temp_top(s)).collect();
    tops.sort();
    tops.dedup();
    let mut made = Staged(Vec::new());
    for top in &tops {
        if Path::new(top).exists() {
            continue;
        }
        fs::create_dir(top).map_err(|e| format!("{top}: {e}"))?;
        made.0.push(PathBuf::from(top));
    }
    let staged = |p: &str| {
        made.0
            .iter()
            .any(|t| p == t.to_string_lossy() || p.starts_with(&format!("{}/", t.display())))
    };
    let mut exists: Vec<String> = Vec::new();
    let parent = |p: &str| Path::new(p).parent().map(fs::create_dir_all);
    for r in &reads {
        let path = r["path"].as_str().unwrap_or_default();
        if !staged(path) {
            continue;
        }
        // A read that failed as Node reports it: a folder where a file was read (`EISDIR`), a
        // file it may not read (`EACCES`, finding 5340).
        if r["op"] == "readFileSync" {
            match r["error"].as_str() {
                Some("EISDIR") => {
                    fs::create_dir_all(path).map_err(|e| format!("{path}: {e}"))?;
                    continue;
                }
                Some("EACCES") => {
                    use std::os::unix::fs::PermissionsExt;
                    parent(path);
                    fs::write(path, "").map_err(|e| format!("{path}: {e}"))?;
                    fs::set_permissions(path, fs::Permissions::from_mode(0o000))
                        .map_err(|e| format!("{path}: {e}"))?;
                    continue;
                }
                _ => {}
            }
        }
        if r.get("error").is_some() {
            continue;
        }
        match r["op"].as_str().unwrap_or_default() {
            "readFileSync" => match r["text"].as_str() {
                Some(t) => {
                    parent(path);
                    fs::write(path, t).map_err(|e| format!("{path}: {e}"))?;
                }
                None => return Err(format!("{path}: its text was too large to record")),
            },
            "existsSync" if r["exists"] == true => exists.push(path.to_string()),
            "statSync" | "lstatSync" if r["stat"]["dir"] == true => {
                let _ = fs::create_dir_all(path);
            }
            "statSync" | "lstatSync" => exists.push(path.to_string()),
            "readdirSync" => {
                let _ = fs::create_dir_all(path);
                for e in r["entries"].as_array().into_iter().flatten() {
                    let entry = format!(
                        "{path}/{}",
                        e.as_str().or(e["name"].as_str()).unwrap_or_default()
                    );
                    if e["dir"] == true {
                        let _ = fs::create_dir_all(&entry);
                    } else {
                        exists.push(entry);
                    }
                }
            }
            _ => {}
        }
    }
    let every: Vec<&str> = reads.iter().filter_map(|r| r["path"].as_str()).collect();
    for path in exists {
        if Path::new(&path).exists() {
            continue;
        }
        if every.iter().any(|p| p.starts_with(&format!("{path}/"))) {
            let _ = fs::create_dir_all(&path);
        } else {
            if let Some(d) = Path::new(&path).parent() {
                let _ = fs::create_dir_all(d);
            }
            fs::write(&path, "").map_err(|e| format!("{path}: {e}"))?;
        }
    }
    Ok(made)
}

/// What git answered a call (`{"op": "execFileSync", "file": "git", "path": <its working
/// directory>, "args", "stdout" | "error"}`), where the recording has it.
fn git_read(call: &Value) -> Option<&Value> {
    call["reads"]
        .as_array()?
        .iter()
        .find(|r| r["op"] == "execFileSync" && r["file"] == "git")
}

/// `git <args>` with a committer of its own, in `dir`; `Err` when it fails.
fn git(dir: &str, args: &[&str]) -> Result<(), String> {
    let ran = std::process::Command::new("git")
        .args([
            "-c",
            "user.name=eess",
            "-c",
            "user.email=eess@example.invalid",
        ])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .map_err(|e| format!("git {args:?}: {e}"))?;
    if ran.status.success() {
        Ok(())
    } else {
        Err(format!(
            "git {args:?}: {}",
            String::from_utf8_lossy(&ran.stderr)
        ))
    }
}

/// A repository that answers `git diff --name-only <base>...HEAD` as git answered the recording
/// (finding 5209), in the temporary folder `stage` made for it, which is the repository: its base
/// branch holds one empty commit, and each file git listed is committed on a branch made from it,
/// which HEAD is on. A refusal is staged as no repository (`not a git repository`) or as one with
/// no such branch. What git answers there is checked against the recording before the call runs.
fn stage_git(read: &Value) -> Result<(), String> {
    let cwd = read["path"].as_str().ok_or("no working directory")?;
    let top = temp_top(cwd).ok_or("git ran outside a temporary folder")?;
    let args: Vec<&str> = read["args"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let base = match args.as_slice() {
        ["diff", "--name-only", range] => range
            .strip_suffix("...HEAD")
            .ok_or("a range that is not `<base>...HEAD`")?,
        _ => return Err(format!("git {args:?} is not a diff this staging makes")),
    };
    fs::create_dir_all(cwd).map_err(|e| format!("{cwd}: {e}"))?;
    let listed = read["stdout"].as_str();
    let refused = read["error"]["stderr"].as_str().unwrap_or_default();
    if listed.is_some() || !refused.to_lowercase().contains("not a git repository") {
        let branch = if listed.is_some() {
            base
        } else {
            "eess-staged"
        };
        git(&top, &["init", "-q"])?;
        git(&top, &["checkout", "-q", "-b", branch])?;
        git(&top, &["commit", "-q", "--allow-empty", "-m", "base"])?;
        git(&top, &["checkout", "-q", "-b", "work"])?;
        for file in listed
            .unwrap_or_default()
            .split('\n')
            .filter(|f| !f.is_empty())
        {
            let path = Path::new(&top).join(file);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
            }
            fs::write(&path, "export {}\n").map_err(|e| format!("{}: {e}", path.display()))?;
        }
        git(&top, &["add", "-A"])?;
        git(&top, &["commit", "-q", "--allow-empty", "-m", "work"])?;
    }
    let now = std::process::Command::new("git")
        .args(&args)
        .current_dir(cwd)
        .output()
        .map_err(|e| format!("git {args:?}: {e}"))?;
    let same = match listed {
        Some(out) => now.status.success() && now.stdout == out.as_bytes(),
        None => !now.status.success() && now.stderr == refused.as_bytes(),
    };
    if same {
        return Ok(());
    }
    Err(format!(
        "the staged repository does not answer as git did: {}{}",
        String::from_utf8_lossy(&now.stdout),
        String::from_utf8_lossy(&now.stderr)
    ))
}

/// The case with each read whose path is a plain `file:///` URL given that path instead.
fn reads_as_paths(case: &Value) -> Value {
    let mut case = case.clone();
    for r in case["reads"].as_array_mut().into_iter().flatten() {
        let path = r["path"]
            .as_str()
            .and_then(|p| p.strip_prefix("file://"))
            .map(str::to_string);
        if let Some(path) = path.filter(|p| p.starts_with('/')) {
            r["path"] = json!(path);
        }
    }
    case
}

/// What the call read, against the disk now: `None` when every read gives the same answer.
fn disk_changed(reads: &[Value]) -> Option<String> {
    for r in reads {
        let path = r["path"].as_str().unwrap_or_default();
        let now_text = fs::read_to_string(path);
        let same = match r["op"].as_str().unwrap_or_default() {
            "readFileSync" => match (&r["text"], &now_text) {
                (Value::String(t), Ok(n)) => t == n,
                (Value::Null, _) if r.get("error").is_some() => now_text.is_err(),
                _ => false,
            },
            "existsSync" => r["exists"].as_bool() == Some(Path::new(path).exists()),
            "readdirSync" => {
                let mut now: Vec<String> = fs::read_dir(path)
                    .map(|d| {
                        d.filter_map(|e| {
                            e.ok().map(|e| e.file_name().to_string_lossy().to_string())
                        })
                        .collect()
                    })
                    .unwrap_or_default();
                let mut was: Vec<String> = r["entries"]
                    .as_array()
                    .map(|l| {
                        l.iter()
                            .filter_map(|e| {
                                e.as_str()
                                    .map(str::to_string)
                                    .or_else(|| e["name"].as_str().map(str::to_string))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                now.sort();
                was.sort();
                r.get("error").is_none() && now == was
            }
            "statSync" | "lstatSync" => match fs::metadata(path) {
                Ok(m) => {
                    r["stat"]["dir"].as_bool() == Some(m.is_dir())
                        && r["stat"]["file"].as_bool() == Some(m.is_file())
                }
                Err(_) => r.get("error").is_some(),
            },
            "realpathSync" => {
                fs::canonicalize(path).ok().map(|p| p.display().to_string())
                    == r["real"].as_str().map(str::to_string)
            }
            _ => true,
        };
        if !same {
            return Some(path.to_string());
        }
    }
    None
}

/// One call to the Rust function, and its answer as the recorded one is shaped; `bool`: whether
/// stdout and stderr are part of the answer.
fn call(
    name: &str,
    input: &[Value],
    cwd: &str,
    case: &Value,
    session: &mut Session,
) -> Result<(Value, bool), String> {
    session.cwd = cwd.to_string();
    // What this call writes is what the streams gain from here (a replayed session holds earlier calls' output).
    let (out0, err0) = (session.stdout.len(), session.stderr.len());
    let streams = |session: &Session, v: Value| {
        Ok((
            json!({ "value": v, "stdout": session.stdout[out0..], "stderr": session.stderr[err0..] }),
            true,
        ))
    };
    let nothing = || Value::Null;
    let value = |v: Value| Ok((json!({ "value": v }), false));
    let plain_input: Vec<Value> = input.iter().map(plain).collect();
    if let Some(answer) = globs_errors::call(name, input, &plain_input, case, &violations) {
        return answer.map(|v| (v, false));
    }
    if let Some(answer) = predicates::call(name, input, case) {
        return answer.map(|v| (v, false));
    }
    match name {
        "generateCodeFrame" => {
            let options = arg(input, 2);
            let context = match options.get("contextLines") {
                None | Some(Value::Null) => 3,
                Some(n) => n.as_u64().ok_or("contextLines not a whole number")? as usize,
            };
            let line = arg(input, 1).as_f64().ok_or("line not a number")?;
            if line.fract() != 0.0 || line < 0.0 {
                return Err("a line that is not a whole number".into());
            }
            value(json!(eess_kernel::code_frame::generate_code_frame(arg(input, 0).as_str().unwrap_or_default(), line as u32, context)))
        }
        "formatViolations" => {
            let list = violations(&arg(input, 0))?;
            let options = arg(input, 2);
            let own_cwd = options.get("cwd").and_then(Value::as_str).unwrap_or(cwd).to_string();
            let o = FormatOptions { cwd: &own_cwd, base: cwd, code_frames: options.get("codeFrames") != Some(&Value::Bool(false)), color: options.get("color") == Some(&Value::Bool(true)), writer: None };
            value(json!(format_violations(&list, text(&arg(input, 1)).as_deref(), &o).map_err(|t| t.to_string())?))
        }
        "formatViolationsPlain" => value(json!(format_violations_plain(&violations(&arg(input, 0))?, text(&arg(input, 1)).as_deref()))),
        "formatViolationsGitHub" => {
            let severity = text(&arg(input, 1)).unwrap_or_else(|| "error".into());
            value(json!(eess_kernel::format_github::format_violations_github(&violations(&arg(input, 0))?, &severity, cwd, None).map_err(|t| t.to_string())?))
        }
        "formatViolationsJson" => {
            let first = arg(input, 0);
            let examined = first.get("evidence").and_then(|e| e.get("examined")).and_then(Value::as_i64);
            for i in 2..input.len() {
                let extra = arg(input, i);
                if !(extra.is_null() || extra.as_array().is_some_and(Vec::is_empty)) {
                    return Err("the untested/suppressed lists are not mapped".into());
                }
            }
            value(json!(eess_kernel::format_json::format_violations_json(&violations(&first)?, text(&arg(input, 1)).as_deref(), examined, Default::default(), None).map_err(|t| t.to_string())?))
        }
        "parseExclusionComments" => {
            if !arg(input, 2).is_null() {
                return Err("parse options are not mapped".into());
            }
            value(serde_json::to_value(parse_exclusion_comments(arg(input, 0).as_str().unwrap_or_default(), arg(input, 1).as_str().unwrap_or_default(), None)).map_err(|e| e.to_string())?)
        }
        "isExcludedByComment" => {
            let v = violation(&arg(input, 0))?;
            let comments: Vec<ExclusionComment> = arg(input, 1)
                .as_array()
                .ok_or("comments not a list")?
                .iter()
                .map(|c| ExclusionComment { rule_id: c["ruleId"].as_str().unwrap_or_default().into(), reason: c["reason"].as_str().unwrap_or_default().into(), file: c["file"].as_str().unwrap_or_default().into(), line: c["line"].as_u64().unwrap_or(0) as u32, is_block: c["isBlock"] == true, end_line: c["endLine"].as_u64().map(|n| n as u32) })
                .collect();
            value(json!(is_excluded_by_comment(&v, &comments)))
        }
        "collectResult" => {
            let evidence: Evidence = serde_json::from_value(arg(input, 1)).map_err(|e| format!("evidence: {e}"))?;
            value(shown(&CollectResult::new(violations(&arg(input, 0))?, evidence)))
        }
        "mergeCollectResults" => {
            let parts: Vec<CollectResult> = arg(input, 0).as_array().ok_or("parts not a list")?.iter().map(receipt).collect::<Result<_, _>>()?;
            value(shown(&merge_collect_results(&parts)))
        }
        "withSourceEmpty" => value(shown(&with_source_empty(arg(input, 0) == true, receipt(&arg(input, 1))?))),
        "finishPreset" | "reportViolations" => {
            let r = receipt(&arg(input, 0))?;
            let options = arg(input, 1);
            let reason = text(&options["reason"]);
            let outcome = if name == "finishPreset" {
                // `readReportMode` refuses before anything is written.
                let report = match globs_errors::report_mode(options.get("report")) {
                    Ok(mode) => mode,
                    Err(mut threw) => {
                        threw["stdout"] = json!("");
                        threw["stderr"] = json!("");
                        return Ok((threw, true));
                    }
                };
                let o = PresetReportOptions { report, expect_empty: options["expectEmpty"] == true, format: format_of(&options["format"])?, reason: reason.as_deref() };
                finish_preset(session, r, &o)
            } else {
                report_violations(session, r, format_of(&options["format"])?, reason.as_deref())
            };
            let mut out = match outcome {
                Ok(result) => json!({ "value": shown(&result) }),
                Err(e) => thrown(&e),
            };
            out["stdout"] = json!(session.stdout[out0..]);
            out["stderr"] = json!(session.stderr[err0..]);
            Ok((out, true))
        }
        "dedupeConfigFindings" => value(json!(eess_kernel::dedupe::dedupe_config_findings(violations(&arg(input, 0))?))),
        "disambiguateIdentities" => {
            let mut collisions = Vec::new();
            value(json!(eess_kernel::violation::disambiguate_identities(violations(&arg(input, 0))?, &mut collisions)))
        }
        "hashViolation" => value(json!(hash_violation(&violation(&arg(input, 0))?, arg(input, 1).as_str()))),
        "normalizeIdentityText" => value(json!(normalize_identity_text(arg(input, 0).as_str().unwrap_or_default(), arg(input, 1).as_str().unwrap_or_default()))),
        "discoverIdentityRoot" => value(json!(discover_identity_root(arg(input, 0).as_str().unwrap_or_default()))),
        "toPortablePath" => value(json!(to_portable_path(arg(input, 0).as_str().unwrap_or_default(), arg(input, 1).as_str().unwrap_or_default()))),
        "severityFor" => {
            let fallback = match arg(input, 1).as_str() {
                Some("warn") => Severity::Warn,
                Some("error") => Severity::Error,
                other => return Err(format!("fallback {other:?}")),
            };
            value(json!(severity_for(&violation(&arg(input, 0))?, fallback).as_str()))
        }
        "remedyRepeatsMessage" => value(json!(remedy_repeats_message(&violation(&arg(input, 0))?))),
        "subjectOf" => value(json!(subject_of(&violation(&arg(input, 0))?))),
        "maskNonCommentSpans" => value(json!(eess_kernel::mask::mask_non_comment_spans(arg(input, 0).as_str().unwrap_or_default()))),
        "maskMarkdownCodeSpans" => value(json!(eess_kernel::mask::mask_markdown_code_spans(arg(input, 0).as_str().unwrap_or_default()))),
        "maskEverything" => value(json!(eess_kernel::mask::mask_everything(arg(input, 0).as_str().unwrap_or_default()))),
        "isEmitterFinding" => {
            // `ruleId ?? rule ?? ''` of any object, as the seam reads it (finding 5209).
            let v = arg(input, 0);
            let id = if v["ruleId"].is_null() { &v["rule"] } else { &v["ruleId"] };
            value(json!(id.as_str().is_some_and(|id| eess_kernel::emitter::EMITTER_IDS.contains(&id))))
        }
        "portableSubjectOf" => value(json!(eess_kernel::baseline::portable_subject_of(&violation(&arg(input, 0))?, arg(input, 1).as_str()))),
        "discoverNamedRepository" => value(
            eess_kernel::baseline::discover_named_repository(arg(input, 0).as_str().unwrap_or_default())
                .map_or(Value::Null, |(root, name)| json!({ "root": root, "name": name })),
        ),
        "assertionAdviceFor" => {
            let state = arg(input, 0);
            let misplaced: Vec<String> = serde_json::from_value(state["misplaced"].clone()).map_err(|e| format!("misplaced: {e}"))?;
            let conditions = state["conditionCount"].as_u64().ok_or("no condition count")? as usize;
            value(json!(eess_kernel::terminal::assertion_advice(state["reachedShould"] == true, &misplaced, conditions)))
        }
        "undecidedViolations" | "refuseUndecided" => {
            let undecided = arg(input, 0)
                .as_array()
                .ok_or("undecided not a list")?
                .iter()
                .map(|u| {
                    Ok(eess_kernel::undecided::Undecided {
                        file: u["file"].as_str().ok_or("no file")?.into(),
                        line: u["line"].as_u64().ok_or("no line")? as u32,
                        element: u["element"].as_str().ok_or("no element")?.into(),
                        message: u["message"].as_str().ok_or("no message")?.into(),
                        advice: None,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?;
            if name == "refuseUndecided" {
                let door = arg(input, 1);
                let door = match &door {
                    Value::String(n) => eess_kernel::undecided::Door::named(n),
                    d => eess_kernel::undecided::Door { name: d["name"].as_str().unwrap_or_default(), remedy: d["remedy"].as_str().unwrap_or_default() },
                };
                return match eess_kernel::undecided::refuse_undecided(&undecided, door) {
                    Ok(()) => value(nothing()),
                    Err(e) => Ok((json!({ "threw": { "name": "ArchConfigError", "message": e.message, "violations": null } }), false)),
                };
            }
            let context = arg(input, 1);
            let rule = eess_kernel::undecided::RuleOf { words: &eess_kernel::words::TYPESCRIPT,
                rule: context["rule"].as_str().ok_or("a context with no rule")?,
                rule_id: context["ruleId"].as_str(),
                because: context["because"].as_str(),
                docs: context["docs"].as_str(),
            };
            let already = match arg(input, 2) {
                Value::Null => Vec::new(),
                given => violations(&given)?,
            };
            let already: Vec<&Violation> = already.iter().collect();
            value(json!(eess_kernel::undecided::undecided_violations(&undecided, &rule, &already)))
        }
        "withBaseline" => {
            // The kernel's own `withBaseline(path)`: what it read is what its `Baseline`'s methods
            // are asked of (their cases, by the receiver's constructor input); here, that it reads.
            let path = text(&arg(input, 0)).ok_or("baseline path not a string")?;
            let loaded = eess_kernel::baseline::Baseline::load(session, &path);
            match loaded {
                // What it read, against the `Baseline` stock made of the same file where a later call
                // of the test asked it (findings 5340, 5341): the same known hashes, root and accepted
                // measurements, or both, side by side.
                Ok(b) => match case.get("$stockBaseline").map(stock_baseline) {
                    Some(stock) if stock != b.to_host() => streams(session, json!({ "$kernelObject": "Baseline", "native": b.to_host(), "stock": stock })),
                    _ => streams(session, json!({ "$kernelObject": "Baseline" })),
                },
                // Its message as the error writes it, as a command line's `--baseline` says it.
                Err(e @ eess_kernel::baseline::ReadError::Syntax(_)) => Ok((json!({ "threw": { "name": "SyntaxError", "message": e.to_string(), "violations": null } }), false)),
                // Node's `fs` error, with its own fields (finding 5340).
                Err(eess_kernel::baseline::ReadError::Fs(e)) => {
                    let mut threw = e.thrown();
                    threw["violations"] = Value::Null;
                    Ok((json!({ "threw": threw }), false))
                }
                Err(eess_kernel::baseline::ReadError::Unanswerable(why)) => Err(why),
            }
        }
        "noReceiptViolation" => value(json!(eess_kernel::emitter::no_receipt_violation())),
        "sourceEmptyViolation" => value(json!(eess_kernel::emitter::source_empty_violation())),
        "passWithoutEvidenceViolation" => value(json!(eess_kernel::emitter::pass_without_evidence_violation())),
        // `ansi.ts`: colour as the recorded run had it (its environment; a test runner's stdout is
        // no terminal), decided as `Session::for_invocation` decides it for the CLI.
        "bold" | "dim" | "red" | "yellow" | "cyan" | "gray" => {
            let env = case["env"].as_object().map(|o| {
                o.iter()
                    .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                    .collect()
            });
            let run = eess_kernel::Invocation {
                cwd: cwd.to_string(),
                env: env.unwrap_or_default(),
                stdout_is_terminal: false,
            };
            let on = Session::for_invocation(&run).color;
            let text = arg(input, 0);
            let text = text.as_str().ok_or("text not a string")?;
            value(json!(eess_kernel::format::ansi(name, on, text)))
        }
        "escapeGitHub" => value(json!(eess_kernel::format_github::escape_github(arg(input, 0).as_str().ok_or("text not a string")?))),
        "globTextFault" => {
            let base = match arg(input, 2) {
                Value::Null => TextBase::Absolute,
                Value::String(b) => TextBase::parse(&b).ok_or_else(|| format!("base `{b}`"))?,
                other => return Err(format!("base {other}")),
            };
            let glob = arg(input, 0);
            value(json!(glob_text_fault(glob.as_str().ok_or("glob not a string")?, arg(input, 1).as_str().unwrap_or_default(), base).map(GlobTextFault::as_str)))
        }
        "repoRelativeCorrection" => {
            let fault = arg(input, 1);
            let fault = GlobTextFault::parse(fault.as_str().ok_or("fault not a string")?).ok_or("fault not one eess names")?;
            value(json!(repo_relative_correction(arg(input, 0).as_str().ok_or("glob not a string")?, fault)))
        }
        "matchingElements" => {
            let elements = arg(input, 0);
            let elements = elements.as_array().ok_or("elements not an array")?;
            if !arg(input, 1).as_array().is_some_and(Vec::is_empty) {
                return Err("predicates the test wrote as functions".into());
            }
            let door = arg(input, 2);
            let door = door.as_str().ok_or("a door that is not a name")?;
            match eess_kernel::undecided::matching_elements(elements, &[], eess_kernel::undecided::Door::named(door)) {
                Ok(admitted) => value(json!(admitted)),
                Err(e) => Ok((json!({ "threw": { "name": "ArchConfigError", "message": e.message } }), false)),
            }
        }
        "isTypeScriptSpecifierMiss" => {
            let thrown = input.first().ok_or("no argument")?;
            // `isRecord`: an object (an error is one), not an array; its own string fields.
            let field = |key: &str| thrown.get(key).and_then(Value::as_str);
            let record = thrown.is_object() && thrown.get("$undefined").is_none();
            let error = if !record {
                ThrownValue::default()
            } else if thrown.get("$error").is_some() {
                // An error as the recorder writes it: its own fields are under `props`.
                let props = |key: &str| thrown["props"].get(key).and_then(Value::as_str);
                ThrownValue { code: props("code"), url: props("url") }
            } else if thrown.as_object().is_some_and(|m| m.keys().any(|k| k.starts_with('$'))) {
                return Err("a thrown value JSON does not carry plainly".into());
            } else {
                ThrownValue { code: field("code"), url: field("url") }
            };
            value(json!(is_typescript_specifier_miss(error)?))
        }
        "suppressionNotice" => {
            let n = arg(input, 0).as_u64().ok_or("suppressed not a whole number")? as usize;
            value(json!(eess_kernel::session::suppression_notice(n, arg(input, 1).as_i64(), arg(input, 2).as_str())))
        }
        "walkFiles" => {
            let ignore: HashSet<String> = arg(input, 2).as_array().map(|l| l.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
            // A written case's tree (finding 5972) is made again, the working directory of the
            // call, its path put for `<TREE>`; a recorded one walks its `cwd`.
            let tree = case["tree"].as_array().map(|t| walk_tree::Tree::make(t, case["key"].as_str().unwrap_or_default())).transpose()?;
            let here = tree.as_ref().map_or_else(|| cwd.to_string(), |t| t.root.display().to_string());
            let placed = |v: Value| v.as_str().unwrap_or_default().replace("<TREE>", &here);
            let walked = eess_kernel::file_walk::walk_files(&here, &placed(arg(input, 0)), &placed(arg(input, 1)), &|n| ignore.contains(n));
            drop(tree);
            value(json!(walked))
        }
        "new ArchRuleError" => {
            let e = RuleError { violations: violations(&arg(input, 0))?, reason: text(&arg(input, 1)), evidence: None };
            // The recorded answer is the constructed error itself.
            Ok((json!({ "value": { "name": "ArchRuleError", "message": e.message(), "violations": e.violations } }), false))
        }
        "DiffFilter.filterToChanged" => {
            let receiver = case.get("receiver").ok_or("no receiver")?;
            if let Some(read) = git_read(receiver).filter(|_| receiver["function"] == "diffAware") {
                // Made by `diffAware` where git's answer was recorded: made again in a repository
                // staged to answer the same (what it wrote is the diffAware case's).
                stage_git(read)?;
                let made: Vec<Value> = receiver["input"].as_array().cloned().unwrap_or_default();
                let base = text(&arg(&made, 0)).unwrap_or_else(|| "main".into());
                let mut own = Session::new(read["path"].as_str().unwrap_or("/"));
                let filter = eess_kernel::diff_aware::diff_aware(&mut own, &base);
                return value(json!(filter.filter_to_changed(violations(&arg(input, 0))?)));
            }
            if receiver["new"] != "DiffFilter" && receiver["function"] != "new DiffFilter" {
                return Err("a DiffFilter made by diffAware() (reads git) is not mapped".into());
            }
            let made: Vec<Value> = receiver["input"].as_array().cloned().unwrap_or_default();
            let changed = arg(&made, 0);
            let changed: Option<HashSet<String>> = if changed.is_null() { None } else { Some(changed.as_array().ok_or("changed files not a set")?.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()) };
            let base = text(&arg(&made, 1)).unwrap_or_else(|| "the base branch".into());
            let filter = eess_kernel::diff_aware::DiffFilter::new(changed, &base);
            value(json!(filter.filter_to_changed(violations(&arg(input, 0))?)))
        }
        "applyFilters" => {
            if case["module"] != "execute-rule" {
                return Err(format!("applyFilters of module `{}` is not mapped", case["module"].as_str().unwrap_or_default()));
            }
            let context = rule_context(&arg(input, 1))?;
            let filtered = apply_filters(session, violations(&arg(input, 0))?, &context, &mut DiskWaivers::default(), Flavor::KERNEL);
            streams(session, json!(filtered.kept))
        }
        "generateBaseline" => {
            let path = text(&arg(input, 1)).ok_or("output path not a string")?;
            let outcome = eess_kernel::baseline::generate_baseline(session, &violations(&arg(input, 0))?, &path);
            let resolved = if path.starts_with('/') { path.clone() } else { format!("{}/{path}", cwd.trim_end_matches('/')) };
            let written = fs::read_to_string(&resolved).ok();
            let mut out = match outcome {
                Ok(()) => json!({ "value": nothing() }),
                Err(e) => thrown(&e),
            };
            out["stdout"] = json!(session.stdout[out0..]);
            out["stderr"] = json!(session.stderr[err0..]);
            out["written"] = json!({ "path": resolved, "text": written.map(|t| mask_time(&t)) });
            Ok((out, true))
        }
        "Baseline.filterNew" | "Baseline.isKnown"
            if case.get("receiver").is_some_and(|r| r["new"] == "Baseline") =>
        {
            // The kernel's own `Baseline`, made by its `withBaseline` with what it read: its known
            // hashes, its folder, its identity root and the measurements it accepted.
            let made: Vec<Value> = case["receiver"]["input"].as_array().cloned().unwrap_or_default();
            let known: HashSet<String> = serde_json::from_value(arg(&made, 0)).map_err(|e| format!("known hashes: {e}"))?;
            let root = arg(&made, 2).as_str().map(str::to_string);
            let accepted = made
                .get(3)
                .and_then(|m| m["$map"].as_array())
                .into_iter()
                .flatten()
                .map(|e| {
                    let unit = e[1]["unit"].as_str().map(str::to_string);
                    // A number JSON has not is written `{"$number": "Infinity"}` (finding 5341).
                    let value = eess_kernel::baseline::number_from_host(&e[1]["value"]).or_else(|| eess_kernel::baseline::number_from_host(&e[1]["value"]["$number"]));
                    Ok((e[0].as_str().ok_or("a hash that is not a text")?.to_string(), value.ok_or("a value that is not a number")?, unit))
                })
                .collect::<Result<Vec<_>, String>>()?;
            let baseline = eess_kernel::baseline::Baseline::of(known, root, accepted);
            if name == "Baseline.isKnown" {
                value(json!(baseline.is_known(&violation(&arg(input, 0))?)))
            } else {
                value(json!(baseline.filter_new(violations(&arg(input, 0))?)))
            }
        }
        "Baseline.filterNew" | "Baseline.isKnown" => {
            let receiver = case.get("receiver").ok_or("no receiver")?;
            if receiver["function"] != "withBaseline" {
                return Err("a Baseline not made by eess-ts's withBaseline is not mapped".into());
            }
            let made: Vec<Value> = receiver["input"].as_array().cloned().unwrap_or_default();
            let root = match arg(&made, 1).get("root") {
                None | Some(Value::Null) => None,
                Some(Value::String(root)) => Some(root.clone()),
                Some(_) => return Err("withBaseline's `root` option is not a string".into()),
            };
            let path = text(&arg(&made, 0)).ok_or("baseline path not a string")?;
            let baseline = eess_kernel::baseline::dialect::Baseline::load_with_root(session, "eess-ts", &path, root.as_deref()).map_err(|e| format!("the baseline did not load natively: {e}"))?;
            if name == "Baseline.isKnown" {
                value(json!(baseline.is_known(&violation(&arg(input, 0))?)))
            } else {
                value(json!(baseline.filter_new(violations(&arg(input, 0))?)))
            }
        }
        "activeNotice" => {
            let n = arg(input, 0).as_u64().ok_or("suppressed not a whole number")? as usize;
            value(json!(session.active_notice(n, arg(input, 1).as_i64(), arg(input, 2).as_str())))
        }
        "commentSuppressionNotice" => value(json!(session.comment_suppression_notice())),
        "commentSuppressions" => value(json!(session.comment_suppressions().iter().map(|s| json!({ "ruleId": s.rule_id, "file": s.file })).collect::<Vec<_>>())),
        "recordCommentSuppression" => {
            session.record_comment_suppression(arg(input, 0).as_str().ok_or("rule id not a string")?, arg(input, 1).as_str().ok_or("file not a string")?);
            value(nothing())
        }
        "resetCommentSuppression" => {
            session.reset_comment_suppression();
            value(nothing())
        }
        "recordEdgeCoverage" => {
            let reason = match arg(input, 3).as_str() {
                Some("no-edges") | None => UntestedReason::NoEdges,
                Some("all-filtered") => UntestedReason::AllFiltered,
                Some("none-matched") => UntestedReason::NoneMatched,
                Some(other) => return Err(format!("reason `{other}`")),
            };
            let count = |i: usize| arg(input, i).as_u64().ok_or_else(|| format!("argument {i} not a whole number"));
            session.record_edge_coverage(arg(input, 0).as_str().ok_or("rule not a string")?, count(1)?, count(2)?, reason);
            value(nothing())
        }
        "resetEdgeCoverage" => {
            session.reset_edge_coverage();
            value(nothing())
        }
        "untestedRules" => {
            let reason = |r: UntestedReason| match r {
                UntestedReason::NoEdges => "no-edges",
                UntestedReason::AllFiltered => "all-filtered",
                UntestedReason::NoneMatched => "none-matched",
            };
            value(json!(session.untested_rules().iter().map(|c| json!({ "rule": c.rule, "subjects": c.subjects, "edges": c.edges, "reason": reason(c.reason) })).collect::<Vec<_>>()))
        }
        "edgeCoverageNotice" => value(json!(session.edge_coverage_notice())),
        "writeStderr" => {
            session.write_stderr(arg(input, 0).as_str().ok_or("message not a string")?);
            streams(session, nothing())
        }
        "resetDiffDisclosureForTests" => {
            // Only the diff notice's flag: what else the session holds is carried over.
            if session.untested_rules().is_empty() && session.edge_coverage_notice().is_none() {
                let mut fresh = Session::new(cwd);
                for s in session.comment_suppressions().to_vec() {
                    fresh.record_comment_suppression(&s.rule_id, &s.file);
                }
                fresh.take_output_from(session);
                fresh.violations_written = session.violations_written;
                fresh.collisions = std::mem::take(&mut session.collisions);
                fresh.source_text = std::mem::take(&mut session.source_text);
                *session = fresh;
                value(nothing())
            } else {
                Err("resetting the diff notice alone, with edge coverage recorded, has no native counterpart".into())
            }
        }
        "resetStderrGuardForTests" => value(nothing()),
        "executeWarn" => {
            if case["module"] != "execute-rule" {
                return Err(format!("executeWarn of module `{}` is not mapped", case["module"].as_str().unwrap_or_default()));
            }
            let options = arg(input, 2);
            if !options["baseline"].is_null() || !options["diff"].is_null() {
                return Err("executeWarn with a baseline or a diff is not mapped".into());
            }
            let context = rule_context(&arg(input, 1))?;
            let outcome = eess_kernel::terminal::execute_warn(session, violations(&arg(input, 0))?, &context, format_of(&options["format"])?);
            let mut out = match outcome {
                Ok(()) => json!({ "value": nothing() }),
                Err(e) => thrown(&e),
            };
            out["stdout"] = json!(session.stdout[out0..]);
            out["stderr"] = json!(session.stderr[err0..]);
            Ok((out, true))
        }
        "applyFixes" => {
            let mut fixes = Vec::new();
            for v in arg(input, 0).as_array().ok_or("violations not a list")? {
                let f = &v["fix"];
                if f.is_null() {
                    continue;
                }
                let offset = |k: &str| f[k].as_u64().map(|n| n as usize).ok_or_else(|| format!("a fix whose {k} is not a whole number"));
                fixes.push(eess_kernel::apply_fixes::Fix {
                    file: text(&f["file"]).ok_or("a fix whose file is not a string")?,
                    start: offset("start")?,
                    end: offset("end")?,
                    replacement: text(&f["replacement"]).ok_or("a fix whose replacement is not a string")?,
                    describe: text(&f["describe"]).ok_or("a fix whose describe is not a string")?,
                });
            }
            let write = arg(input, 1)["write"] == true;
            let mut out = match eess_kernel::apply_fixes::apply_fixes(&fixes, write) {
                Ok(r) => json!({ "value": { "applied": r.applied, "skipped": r.skipped, "files": r.files, "descriptions": r.descriptions } }),
                Err(e) => return Err(format!("could not read or write a file it fixes: {e}")),
            };
            // What each file it read holds afterwards.
            out["files"] = fixed_files(case, false);
            Ok((out, false))
        }
        "registerSourceText" => {
            // `Object.entries(files)`: the recording keeps JavaScript's key order.
            let files: Vec<(String, Option<String>)> = match input.get(1) {
                Some(Value::Object(m)) if !m.keys().any(|k| k.starts_with('$')) => m.iter().map(|(k, v)| (k.clone(), v.as_str().map(str::to_string))).collect(),
                other => return Err(format!("files that are not a plain object: {other:?}")),
            };
            let root = input.first().and_then(Value::as_str).ok_or("a root that is not a string")?;
            match session.source_text.register(root, &files) {
                Ok(()) => value(nothing()),
                Err(e) => Ok((json!({ "threw": { "name": "ArchConfigError", "message": e.message } }), false)),
            }
        }
        "sourceLookup" => {
            // The lookup it returns, called as the test called it (`{ $calls }`).
            let calls = case["output"]["$calls"].as_array().ok_or("its answer's calls were not recorded")?;
            let mut answers = Vec::new();
            for c in calls {
                let file = c["input"][0].as_str().ok_or("a lookup of something that is not a string")?;
                let answer = match session.source_text.lookup(file) {
                    Lookup::Disk => json!({ "kind": "disk" }),
                    Lookup::Text(text) => json!({ "kind": "text", "text": text }),
                    Lookup::Finding { cause, remedy } => json!({ "kind": "finding", "cause": cause, "remedy": remedy }),
                };
                answers.push(json!({ "input": c["input"], "output": answer }));
            }
            value(json!({ "$calls": answers }))
        }
        "ArchRuleError.toString" => {
            let receiver = case.get("receiver").ok_or("no receiver")?;
            if receiver["new"] != "ArchRuleError" && receiver["function"] != "new ArchRuleError" {
                return Err("an ArchRuleError not made by `new ArchRuleError` is not mapped".into());
            }
            let made: Vec<Value> = receiver["input"].as_array().cloned().unwrap_or_default();
            let e = RuleError { violations: violations(&arg(&made, 0))?, reason: text(&arg(&made, 1)), evidence: None };
            value(json!(format!("ArchRuleError: {}", e.message())))
        }
        "diffAware" if git_read(case).is_none() => Err("runs `git diff` where it was called; what git answered was not recorded (the tests stub or depend on it)".into()),
        "diffAware" => {
            // Judged where git's answer was recorded (a scenario over a real repository), in a
            // repository staged to answer the same, with what the filter was made of.
            stage_git(git_read(case).ok_or("no git answer")?)?;
            let base = match arg(input, 0) {
                Value::Null => "main".to_string(),
                Value::String(b) => b,
                other => return Err(format!("a base branch that is not a text: {other}")),
            };
            let filter = eess_kernel::diff_aware::diff_aware(session, &base).to_host();
            let made = json!({ "new": "DiffFilter", "input": [filter["changed"], filter["baseBranch"]] });
            match case["output"].get("made") {
                Some(_) => streams(session, json!({ "$kernelObject": "DiffFilter", "made": made })),
                None => streams(session, json!({ "$kernelObject": "DiffFilter" })),
            }
        }
        "new DiffFilter" => Err("returns a kernel object: its method calls are the cases (DiffFilter.filterToChanged)".into()),
        "detectFormat" => {
            // It reads the environment: judged only where the environment reads as the recording's did.
            let recorded = case["env"]["GITHUB_ACTIONS"].as_str().map(str::to_string);
            if std::env::var("GITHUB_ACTIONS").ok() != recorded {
                return Err("reads GITHUB_ACTIONS, which is not as it was recorded".into());
            }
            value(json!(match OutputFormat::detect(&eess_kernel::Invocation::of_process()) {
                OutputFormat::Terminal => "terminal",
                OutputFormat::Json => "json",
                OutputFormat::Github => "github",
            }))
        }
        "isCI" => {
            // It reads the environment: judged in the environment the recording read.
            let mut run = eess_kernel::Invocation::at(cwd);
            run.env = case["env"]
                .as_object()
                .ok_or("the environment was not recorded")?
                .iter()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                .collect();
            value(json!(eess_kernel::report::is_ci(&run)))
        }
        "setCorrespondence" => {
            let keys = |v: &Value| -> Result<Vec<String>, String> {
                v.as_array()
                    .ok_or("keys that are not a list")?
                    .iter()
                    .map(|k| k.as_str().map(str::to_string).ok_or_else(|| "a key that is not a text".to_string()))
                    .collect()
            };
            let r = eess_kernel::matching::set_correspondence(&keys(&arg(input, 0))?, &keys(&arg(input, 1))?);
            value(json!({ "missing": r.missing, "orphans": r.orphans, "aEmpty": r.a_empty, "bEmpty": r.b_empty }))
        }
        "validateOverrides" => {
            let texts = |v: &Value| -> Result<Vec<String>, String> {
                v.as_array()
                    .ok_or("not a list")?
                    .iter()
                    .map(|k| k.as_str().map(str::to_string).ok_or_else(|| "an id that is not a text".to_string()))
                    .collect()
            };
            let keys: Option<Vec<String>> = match arg(input, 0) {
                Value::Null => None,
                Value::Object(m) => Some(m.keys().cloned().collect()),
                other => return Err(format!("overrides that are not an object: {other}")),
            };
            eess_kernel::report::validate_overrides(session, keys.as_deref(), &texts(&arg(input, 1))?);
            streams(session, nothing())
        }
        _ => Err("no Rust counterpart".into()),
    }
}

/// The text of every file a call read, after it: as the recording says (its last write, else
/// what it read), or as the disk holds it now.
fn fixed_files(case: &Value, recorded: bool) -> Value {
    let mut out = Map::new();
    for r in case["reads"].as_array().into_iter().flatten() {
        let Some(path) = r["path"].as_str().filter(|_| r["op"] == "readFileSync") else {
            continue;
        };
        let text = if recorded {
            case["writes"]
                .as_array()
                .and_then(|w| w.iter().rev().find(|w| w["path"] == path))
                .map_or(r["text"].clone(), |w| w["text"].clone())
        } else {
            fs::read_to_string(path).map_or(Value::Null, Value::String)
        };
        out.insert(path.to_string(), text);
    }
    Value::Object(out)
}

/// `ExecuteRuleContext` as recorded: the reason, the metadata, the exclusions and the silent ones.
fn rule_context(ctx: &Value) -> Result<RuleContext, String> {
    let exclusions: Vec<Exclusion> = ctx["exclusions"]
        .as_array()
        .map(|list| {
            list.iter()
                .map(|x| match x {
                    Value::String(t) => Ok(Exclusion::Text(t.clone())),
                    _ => Exclusion::pattern(
                        x["$regex"]
                            .as_str()
                            .ok_or("an exclusion that is neither text nor a pattern")?,
                        x["flags"].as_str().unwrap_or_default(),
                    ),
                })
                .collect::<Result<Vec<_>, String>>()
        })
        .transpose()?
        .unwrap_or_default();
    let silent: HashSet<usize> = ctx["silentIndices"]
        .as_array()
        .map(|l| {
            l.iter()
                .filter_map(|n| n.as_u64().map(|n| n as usize))
                .collect()
        })
        .unwrap_or_default();
    let meta = &ctx["metadata"];
    Ok(RuleContext {
        words: eess_kernel::words::TYPESCRIPT,
        reason: text(&ctx["reason"]),
        describe: None,
        id: text(&meta["id"]),
        because: text(&meta["because"]),
        suggestion: text(&meta["suggestion"]),
        docs: text(&meta["docs"]),
        exclusions,
        expect_all_excluded: false,
        expect_empty: false,
        silent,
        unstated: HashSet::new(),
    })
}

/// An ISO time (`generatedAt`) is the moment of writing, not part of the answer.
/// A `withBaseline` case with `$stockBaseline`: the input of the `new Baseline` its test's
/// `Baseline.isKnown` and `Baseline.filterNew` calls were asked of, for the same folder, when there
/// is exactly one.
fn stock_made(case: &Value, all: &[Value]) -> Value {
    let mut out = case.clone();
    let path = arg(case["input"].as_array().map_or(&[][..], Vec::as_slice), 0);
    let dir = path
        .as_str()
        .and_then(|p| Path::new(p).parent())
        .map(|d| d.display().to_string());
    let mut made: Vec<&Value> = Vec::new();
    for m in all
        .iter()
        .filter(|c| {
            matches!(
                c["function"].as_str(),
                Some("Baseline.isKnown" | "Baseline.filterNew")
            )
        })
        .filter(|c| c["receiver"]["new"] == "Baseline" && c["receiver"]["nested"] == true)
        .filter(|c| {
            c["tests"].as_array().is_some_and(|t| {
                t.iter()
                    .any(|t| case["tests"].as_array().is_some_and(|w| w.contains(t)))
            })
        })
        .filter(|c| c["receiver"]["input"][1].as_str() == dir.as_deref())
        .map(|c| &c["receiver"]["input"])
    {
        if !made.contains(&m) {
            made.push(m);
        }
    }
    if let [one] = made.as_slice() {
        out["$stockBaseline"] = (*one).clone();
    }
    out
}

/// The `Baseline` stock's `withBaseline` constructed (`new Baseline(knownHashes, baselineDir, root,
/// accepted)`, as the recorder wrote its input), in the form `Baseline::to_host` gives.
fn stock_baseline(made: &Value) -> Value {
    let input = made.as_array().cloned().unwrap_or_default();
    let mut known: Vec<Value> = plain(&arg(&input, 0))
        .as_array()
        .cloned()
        .unwrap_or_default();
    known.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
    let mut accepted: Vec<Value> = arg(&input, 3)["$map"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|e| {
            let value = match &e[1]["value"] {
                Value::Object(m) => m.get("$number").cloned().unwrap_or(Value::Null),
                v => eess_kernel::js::json_number(v.as_f64().unwrap_or(f64::NAN)),
            };
            let mut entry = json!({ "hash": e[0], "value": value });
            if let Some(unit) = e[1]["unit"].as_str() {
                entry["unit"] = json!(unit);
            }
            entry
        })
        .collect();
    accepted.sort_by(|a, b| a["hash"].as_str().cmp(&b["hash"].as_str()));
    json!({ "known": known, "root": arg(&input, 2).as_str(), "accepted": accepted })
}

fn mask_time(text: &str) -> String {
    let b = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < b.len() {
        let iso = b.len() >= i + 24
            && b[i..i + 4].iter().all(u8::is_ascii_digit)
            && b[i + 4] == b'-'
            && b[i + 10] == b'T'
            && b[i + 23] == b'Z';
        if iso {
            out.push_str("<TIME>");
            i += 24;
        } else {
            let c = text[i..].chars().next().unwrap();
            out.push(c);
            i += c.len_utf8();
        }
    }
    out
}

/// The recorded answer of `new ArchRuleError` is the error object: only its name, message and violations are compared.
fn trim_error(v: &Value) -> Value {
    json!({ "value": { "name": v["value"]["name"], "message": v["value"]["message"], "violations": v["value"]["violations"] } })
}

/// A climb to the root is the absolute path it names, on each side at its own depth (finding 6132).
#[test]
fn a_climb_out_of_the_clone_is_compared_as_the_path_it_names() {
    let nine = "../".repeat(9);
    let text = format!("  {nine}project/a.ts:3 — x\n::error file={nine}project/a.ts");
    assert_eq!(
        place::rooted(&text, 9),
        "  /project/a.ts:3 — x\n::error file=/project/a.ts"
    );
    // Another depth's climb, a climb inside a path and a shorter one are as written.
    assert_eq!(place::rooted(&text, 8), text);
    assert_eq!(place::rooted("a/../../b ../x", 2), "a/../../b ../x");
    assert_eq!(place::rooted("(../../x)", 2), "(/x)");
    assert_eq!(place::recorded_depth("/w/x/y/packages/ts", "/w/x/y"), 9);
    assert_eq!(place::recorded_depth("/tmp/q", "/w/x/y"), 2);
    assert_eq!(place::recorded_depth("/w/x/yz", "/w/x/y"), 3);
    assert_eq!(
        place::rooted_value(&json!({ "../../k": ["../../v"] }), 2),
        json!({ "/k": ["/v"] })
    );
}

#[test]
fn kernel_cases() {
    let started = Instant::now();
    let _one_at_a_time = stage_lock().expect("the lock beside the staged folders is taken");
    let dir = cases_dir();
    let root = eess_root();
    let known: Map<String, Value> = fs::read_to_string(dir.join("known-differences.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v["cases"].as_object().cloned())
        .unwrap_or_default();
    let mut known_used = known::KnownUse::new(
        "known-differences.json `cases`",
        known.keys().cloned(),
        &dir,
        &["cases"],
    );
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .map(|d| d.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default();
    // The cases written here rather than recorded from eess's suites (`written/`, finding 5972),
    // which re-merging the suites' recording leaves alone.
    files.extend(
        fs::read_dir(dir.join("written"))
            .map(|d| {
                d.filter_map(|e| e.ok().map(|e| e.path()))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default(),
    );
    files.retain(|p| {
        p.extension().is_some_and(|e| e == "json")
            && p.file_name().is_some_and(|n| {
                n != "known-differences.json" && n != "decided.json" && n != "retired.json"
            })
    });
    // Functions whose cases are replayed another way (`retired.json`): counted, with the reason.
    let retired: Map<String, Value> = fs::read_to_string(dir.join("retired.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v["functions"].as_object().cloned())
        .unwrap_or_default();
    files.sort();
    assert!(!files.is_empty(), "no cases under {}", dir.display());
    let mut rows = Vec::new();
    let mut per: BTreeMap<String, [usize; 5]> = BTreeMap::new(); // judged, identical, differing, declined, retired
    let mut unexplained = Vec::new();
    // Put the clone's real place for <EESS>, in the input and the recorded answer alike.
    let mut all: Vec<Value> = Vec::new();
    for file in &files {
        let text = fs::read_to_string(file)
            .expect("case file")
            .replace(TOKEN, &root);
        let doc: Value = serde_json::from_str(&text).expect("case json");
        all.extend(doc["cases"].as_array().cloned().unwrap_or_default());
    }
    let sequences: Map<String, Value> = fs::read_to_string(dir.join("../kernel.sequences.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t.replace(TOKEN, &root)).ok())
        .and_then(|v| v["files"].as_object().cloned())
        .unwrap_or_default();
    let mut at = std::collections::HashMap::new();
    for (file, seq) in &sequences {
        for (pos, e) in seq.as_array().into_iter().flatten().enumerate() {
            if let Some(k) = e["key"].as_str() {
                at.entry(k.to_string()).or_insert((file.clone(), pos));
            }
        }
    }
    let ctx = Ctx {
        cases: all
            .iter()
            .map(|c| (c["key"].as_str().unwrap_or_default().to_string(), c.clone()))
            .collect(),
        at,
        sequences,
    };
    {
        for case in &all {
            let name = case["function"].as_str().unwrap_or_default().to_string();
            let key = case["key"].as_str().unwrap_or_default().to_string();
            let tally = per.entry(name.clone()).or_default();
            let retire = retired.get(&name).filter(|r| {
                case["tests"]
                    .as_array()
                    .is_some_and(|t| !t.is_empty() && t.iter().all(|t| t["file"] == r["testFile"]))
            });
            if let Some(r) = retire {
                tally[4] += 1;
                rows.push(json!({ "function": name, "key": key, "status": "retired", "detail": r["reason"], "test": case["tests"][0] }));
                continue;
            }
            // A `withBaseline` case carries the `Baseline` stock made of the same file, where a
            // later call of its test asked it (by test and folder; one only).
            let with_stock;
            let case = if name == "withBaseline" {
                with_stock = stock_made(case, &all);
                &with_stock
            } else {
                case
            };
            let (status, detail) = match run(case, &ctx) {
                Verdict::Declined(why) => {
                    tally[3] += 1;
                    ("declined", json!(why))
                }
                Verdict::Judged { native, recorded } => {
                    tally[0] += 1;
                    let (native, recorded) = if name == "new ArchRuleError" {
                        (native, trim_error(&recorded))
                    } else {
                        (native, recorded)
                    };
                    // A path that climbs from the working folder out of the clone to the root is
                    // compared as the absolute path it names (finding 6132).
                    let cwd = case["cwd"].as_str().unwrap_or("/");
                    let native = place::rooted_value(&native, place::folders(cwd));
                    let recorded =
                        place::rooted_value(&recorded, place::recorded_depth(cwd, &root));
                    let (a, b) = (canon(&native), canon(&recorded));
                    if a == b {
                        tally[1] += 1;
                        ("identical", Value::Null)
                    } else {
                        tally[2] += 1;
                        if !known.contains_key(&key) && !known_used.is_decided(&key) {
                            unexplained.push(format!("{name} {key}"));
                        }
                        (
                            "different",
                            json!({ "native": a, "recorded": b, "known": known.get(&key) }),
                        )
                    }
                }
            };
            known_used.saw(
                &key,
                match status {
                    "identical" => Ok(false),
                    "different" => Ok(true),
                    _ => Err(detail.as_str().unwrap_or(status)),
                },
                &|| detail["native"].clone(),
            );
            rows.push(json!({ "function": name, "key": key, "status": status, "detail": detail, "test": case["tests"][0] }));
        }
    }
    let seconds = started.elapsed().as_secs_f64();
    println!(
        "{:<32} {:>6} {:>6} {:>9} {:>9} {:>9} {:>8}  rust",
        "function", "cases", "judged", "identical", "differing", "declined", "retired"
    );
    for (name, [j, i, d, x, r]) in &per {
        let rust = MAPPED.iter().find(|(n, _)| n == name).map_or(
            if *r > 0 {
                "retired: see retired.json"
            } else {
                "none yet"
            },
            |(_, r)| r,
        );
        println!(
            "{name:<32} {:>6} {j:>6} {i:>9} {d:>9} {x:>9} {r:>8}  {rust}",
            j + x + r
        );
    }
    let total = |k: usize| per.values().map(|t| t[k]).sum::<usize>();
    println!(
        "cases {}; judged {}; identical {}; differing {} (unexplained {}); declined {}; retired {}; {seconds:.2} s",
        rows.len(),
        total(0),
        total(1),
        total(2),
        unexplained.len(),
        total(3),
        total(4)
    );
    let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
    for r in rows.iter().filter(|r| r["status"] == "declined") {
        *reasons
            .entry(
                r["detail"]
                    .as_str()
                    .unwrap_or_default()
                    .split(':')
                    .next()
                    .unwrap_or_default()
                    .to_string(),
            )
            .or_default() += 1;
    }
    println!("declined by reason: {reasons:?}");
    if let Ok(out) = std::env::var("CONFORMANCE_REPORT") {
        fs::write(
            out,
            serde_json::to_string_pretty(&json!({ "seconds": seconds, "rows": rows })).unwrap(),
        )
        .expect("report");
    }
    assert!(
        unexplained.is_empty(),
        "{} judged cases differ and are not in known-differences.json: {:?}",
        unexplained.len(),
        &unexplained[..unexplained.len().min(20)]
    );
    known_used.check(true);
}

/// A violation the kernel makes is written in its constructor's key order (finding 4357): the
/// recorded `noReceiptViolation` (`emitterFinding`), whose output the recording keeps in eess's order.
#[test]
fn a_violation_the_kernel_makes_keeps_its_constructors_key_order() {
    let text = std::fs::read_to_string(cases_dir().join("noReceiptViolation.json"))
        .expect("the recorded noReceiptViolation cases");
    let file: Value = serde_json::from_str(&text).expect("cases are JSON");
    let host = eess_kernel::violation::host_object(&eess_kernel::emitter::no_receipt_violation());
    let native: Vec<&String> = host.as_object().expect("an object").keys().collect();
    let cases = file["cases"].as_array().expect("cases");
    assert!(!cases.is_empty());
    for case in cases {
        let recorded: Vec<&String> = case["output"]
            .as_object()
            .expect("a recorded violation")
            .keys()
            .collect();
        assert_eq!(native, recorded, "{}", case["key"]);
    }
}
