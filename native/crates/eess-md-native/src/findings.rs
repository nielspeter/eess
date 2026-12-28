//! The kernel's part of a rule's run (`packages/core/src`): the finding a condition builds, the
//! undecided causes, the vacuity findings, and `applyFilters` (the stamp of the rule's metadata and
//! the `eess-exclude` waivers).
//!
//! The kernel itself is the `eess-kernel-native` crate. What is here is the gate's side of it: a
//! finding as the gate holds one (a JSON object, with members a `Violation` does not have), and
//! the hand-over of those to the kernel's `applyFilters`, vacuity findings and stderr.
use crate::num::u32_of;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use eess_kernel::exclusion_comments::parse_exclusion_comments;
use eess_kernel::filters::{Flavor, RuleContext, WaiverSource, Waivers};
use eess_kernel::vacuity::{self, RuleFacts};
use eess_kernel::violation::UNSUPPRESSABLE;
use eess_kernel::{Session, Violation};
use serde_json::{Value, json};

use crate::mention;

pub struct Ctx {
    pub rule: String,
    pub id: String,
    pub because: Option<String>,
    pub suggestion: Option<String>,
}

impl Ctx {
    pub fn new(rule: String, id: &str, because: &str, suggestion: Option<&str>) -> Self {
        Self {
            rule,
            id: id.to_string(),
            because: Some(because.to_string()),
            suggestion: suggestion.map(str::to_string),
        }
    }
    pub fn with_suggestion(&self, suggestion: &str) -> Ctx {
        Ctx {
            rule: self.rule.clone(),
            id: self.id.clone(),
            because: self.because.clone(),
            suggestion: Some(suggestion.to_string()),
        }
    }
}

/// `mdViolation`; `frame` is the document's text when the finding carries a code frame.
pub fn md_violation(
    ctx: &Ctx,
    element: &str,
    file: &str,
    line: usize,
    message: &str,
    frame: Option<&str>,
) -> Value {
    let mut v = json!({ "rule": ctx.rule, "ruleId": ctx.id, "element": element, "file": file, "line": line, "message": message });
    if let Some(because) = &ctx.because {
        v["because"] = because.clone().into();
    }
    if let Some(suggestion) = &ctx.suggestion {
        v["suggestion"] = suggestion.clone().into();
    }
    if let Some(text) = frame {
        v["codeFrame"] = mention::code_frame(text, line).into();
    }
    v
}

/// `declarationViolation`
pub fn declaration_violation(
    ctx: &Ctx,
    element: &str,
    message: &str,
    file: &str,
    line: usize,
) -> Value {
    let mut v = md_violation(ctx, element, file, line, message, None);
    v["bypassFilters"] = true.into();
    v
}

#[derive(Clone)]
pub struct Undecided {
    pub file: String,
    pub line: usize,
    pub element: String,
    pub message: String,
}

fn key_of(v: &Value) -> (String, u64, String) {
    (
        v["file"].as_str().unwrap_or("").to_string(),
        v["line"].as_u64().unwrap_or(0),
        v["message"].as_str().unwrap_or("").to_string(),
    )
}

/// `undecidedViolations`
pub fn undecided_violations(undecided: &[Undecided], ctx: &Ctx, already: &[Value]) -> Vec<Value> {
    let mut seen: HashSet<(String, u64, String)> = already
        .iter()
        .filter(|v| v["bypassFilters"] == true)
        .map(key_of)
        .collect();
    let mut out = Vec::new();
    for u in undecided {
        if !seen.insert((u.file.clone(), u.line as u64, u.message.clone())) {
            continue;
        }
        let mut v = json!({
            "rule": ctx.rule, "ruleId": ctx.id, "element": u.element, "file": u.file, "line": u.line, "message": u.message,
            "suggestion": format!("Fix the cause the message names, so the rule can judge this subject. {UNSUPPRESSABLE}"),
            "bypassFilters": true,
        });
        if let Some(because) = &ctx.because {
            v["because"] = because.clone().into();
        }
        out.push(v);
    }
    out
}

/// A kernel finding as the gate holds one.
pub fn value_of(violation: &Violation) -> Value {
    #[expect(
        clippy::expect_used,
        reason = "a Violation's Serialize is derived, with string keys only: it serialises by construction"
    )]
    serde_json::to_value(violation).expect("finding")
}

fn facts(ctx: &Ctx) -> RuleFacts<'_> {
    RuleFacts {
        words: &eess_kernel::words::TYPESCRIPT,
        rule: Some(&ctx.rule),
        id: Some(&ctx.id),
        class_name: "",
        reason: ctx.because.as_deref(),
    }
}

pub fn zero_examined(ctx: &Ctx) -> Value {
    value_of(&vacuity::zero_examined_violation(&facts(ctx)))
}

pub fn dead_glob(ctx: &Ctx, diagnosis: &str) -> Value {
    value_of(&vacuity::dead_glob_violation(&facts(ctx), diagnosis))
}

pub fn unmet_expect_non_empty(ctx: &Ctx) -> Value {
    value_of(&vacuity::unmet_expect_non_empty_violation(&facts(ctx)))
}

pub fn zero_loaded_source(ctx: &Ctx) -> Value {
    value_of(&vacuity::zero_loaded_source_violation(&facts(ctx), None))
}

/// `cardinalitySelectorFaultViolation`: an absence rule that examined nothing because a selector
/// glob is broken.
pub fn cardinality_selector_fault(ctx: &Ctx, fault: &crate::builder::SelectorFault) -> Value {
    value_of(&vacuity::cardinality_selector_fault_violation(
        &facts(ctx),
        &fault.origin,
        &fault.cause,
        &fault.remedy,
    ))
}

/// The run's kernel session: what the kernel writes to stderr while the rules run (`writeStderr`),
/// in order. The gate prints it before its own report.
static SESSION: std::sync::Mutex<Option<Session>> = std::sync::Mutex::new(None);

fn with_session<T>(work: impl FnOnce(&mut Session) -> T) -> T {
    let mut guard = SESSION
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    work(guard.get_or_insert_with(|| Session::new(String::new())))
}

pub fn note(message: String) {
    with_session(|session| session.write_stderr(&message));
}

/// A finding a waiver removed, where a rule applies its waivers itself.
pub fn record_suppression(rule_id: &str, file: &str) {
    with_session(|session| session.record_comment_suppression(rule_id, file));
}

/// Everything noted so far, as the kernel wrote it.
pub fn noted() -> String {
    with_session(|session| session.stderr.clone())
}

/// The text of a file a finding names, as `fs.readFileSync(file, 'utf-8')` gives it: from the loaded
/// documents where the file is one, else from the disk.
pub struct Texts<'a> {
    pub root: &'a str,
    pub loaded: HashMap<&'a str, &'a str>,
}

impl Texts<'_> {
    pub fn read(&self, file: &str) -> Option<std::borrow::Cow<'_, str>> {
        if file.is_empty() {
            return None;
        }
        let prefix = format!("{}/", self.root);
        let rel = file.strip_prefix(&prefix).unwrap_or(file);
        if !Path::new(rel).is_absolute()
            && let Some(text) = self.loaded.get(rel)
        {
            return Some(std::borrow::Cow::Borrowed(text));
        }
        let path = if Path::new(file).is_absolute() {
            Path::new(file).to_path_buf()
        } else {
            Path::new(self.root).join(file)
        };
        let bytes = std::fs::read(&path).ok()?;
        Some(std::borrow::Cow::Owned(
            String::from_utf8_lossy(&bytes).into_owned(),
        ))
    }
}

pub fn suppressed_nothing(id: &str, file: &str, line: usize) -> String {
    eess_kernel::filters::stale_comment_notice(id, file, u32_of(line))
}

/// A file's waivers, read from the loaded documents where the file is one.
struct TextWaivers<'a, 'b>(&'a Texts<'b>);

impl WaiverSource for TextWaivers<'_, '_> {
    fn waivers(&mut self, file: &str) -> Waivers {
        match self.0.read(file) {
            Some(text) => Waivers::Read(Arc::new(parse_exclusion_comments(&text, file, None))),
            None => Waivers::Absent,
        }
    }

    /// Not built yet: plan 1094's second pull request names this source's files.
    fn read_files(&mut self) -> eess_kernel::filters::ReadFiles {
        eess_kernel::filters::ReadFiles::NamesNone(eess_kernel::filters::NamesNone::NotBuilt)
    }
}

/// The members of a finding the kernel's filters read, with the finding's place in the list as
/// its identity: what the kernel keeps is then found again, with every member the gate gave it.
fn violation_of(v: &Value, index: usize) -> Violation {
    let text = |key: &str| v[key].as_str().map(str::to_string);
    Violation {
        rule: text("rule").unwrap_or_default(),
        rule_id: text("ruleId"),
        element: text("element").unwrap_or_default(),
        file: text("file").unwrap_or_default(),
        line: u32_of(v["line"].as_u64().unwrap_or(0)),
        message: text("message").unwrap_or_default(),
        because: text("because"),
        suggestion: text("suggestion"),
        docs: text("docs"),
        bypass_filters: v["bypassFilters"] == true,
        identity: Some(index.to_string()),
        ..Violation::default()
    }
}

fn filtered(texts: &Texts, result: Vec<Value>, context: &RuleContext) -> Vec<Value> {
    let violations: Vec<Violation> = result
        .iter()
        .enumerate()
        .map(|(i, v)| violation_of(v, i))
        .collect();
    let kept = with_session(|session| {
        eess_kernel::filters::apply_filters(
            session,
            violations,
            context,
            &mut TextWaivers(texts),
            Flavor::KERNEL,
        )
        .kept
    });
    let mut given: Vec<Option<Value>> = result.into_iter().map(Some).collect();
    kept.iter()
        .map(|k| {
            let Some(mut v) = k
                .identity
                .as_ref()
                .and_then(|i| i.parse::<usize>().ok())
                .and_then(|i| given.get_mut(i))
                .and_then(Option::take)
            else {
                // The kernel's own finding (a waiver that states no reason).
                return value_of(k);
            };
            // What the kernel stamped where the finding had none.
            for (key, stamped) in [
                ("ruleId", &k.rule_id),
                ("because", &k.because),
                ("suggestion", &k.suggestion),
                ("docs", &k.docs),
            ] {
                if let (None, Some(text)) = (v.get(key), stamped) {
                    v[key] = text.clone().into();
                }
            }
            v
        })
        .collect()
}

/// `applyFilters` for a rule with no id: nothing is stamped or waived; the kernel only writes what
/// it read of the directives in the files the findings name.
pub fn apply_filters_no_id(texts: &Texts, result: &[Value], described: &str) {
    filtered(
        texts,
        result.to_vec(),
        &RuleContext {
            describe: Some(described.to_string()),
            ..RuleContext::default()
        },
    );
}

/// `applyFilters` for a rule with an id and no `.excluding()`.
pub fn apply_filters(texts: &Texts, result: Vec<Value>, ctx: &Ctx) -> Vec<Value> {
    let context = RuleContext {
        reason: ctx.because.clone(),
        describe: Some(ctx.rule.clone()),
        id: Some(ctx.id.clone()),
        suggestion: ctx.suggestion.clone(),
        ..RuleContext::default()
    };
    filtered(texts, result, &context)
}

/// A finding as the kernel holds one, with every member the gate gave it.
pub fn full_violation(v: &Value) -> Violation {
    let mut out: Violation =
        serde_json::from_value(v.clone()).unwrap_or_else(|_| violation_of(v, 0));
    out.identity = v["identity"].as_str().map(str::to_string);
    out
}

/// What the machine-readable path gave: the report, how many findings it holds, and the message of
/// the error `finishPreset` or `reportViolations` threw, if one threw (`preset_threw`: which).
pub struct Emitted {
    pub stdout: String,
    pub count: usize,
    pub thrown: Option<String>,
    pub preset_threw: bool,
}

/// `finishPreset(mergeCollectResults(members), { report: 'return' })`: the verdict, in its order, or
/// the message of what it threw.
pub fn verdict(
    members: &[eess_kernel::collect_result::CollectResult],
    cwd: &str,
) -> Result<Vec<Violation>, String> {
    use eess_kernel::report::{PresetReportOptions, ReportMode, finish_preset};
    with_session(|session| {
        session.cwd = cwd.to_string();
        finish_preset(
            session,
            eess_kernel::collect_result::merge_collect_results(members),
            &PresetReportOptions {
                report: ReportMode::Return,
                ..PresetReportOptions::default()
            },
        )
        .map(|gated| gated.violations)
        .map_err(|error| error.message())
    })
}

/// `finishPreset(mergeCollectResults(members), { report: 'return' })`, then `reportViolations(…, { format })`.
pub fn emit(
    members: Vec<eess_kernel::collect_result::CollectResult>,
    format: eess_kernel::report::OutputFormat,
    cwd: &str,
) -> Emitted {
    use eess_kernel::report::{PresetReportOptions, ReportMode, finish_preset, report_violations};
    with_session(|session| {
        session.cwd = cwd.to_string();
        let merged = eess_kernel::collect_result::merge_collect_results(&members);
        let gated = match finish_preset(
            session,
            merged,
            &PresetReportOptions {
                report: ReportMode::Return,
                ..PresetReportOptions::default()
            },
        ) {
            Ok(gated) => gated,
            Err(error) => {
                return Emitted {
                    stdout: session.stdout.clone(),
                    count: error.violations.len(),
                    thrown: Some(error.message()),
                    preset_threw: true,
                };
            }
        };
        let count = gated.len();
        let thrown = report_violations(session, gated, format, None)
            .err()
            .map(|error| error.message());
        Emitted {
            stdout: session.stdout.clone(),
            count,
            thrown,
            preset_threw: false,
        }
    })
}
