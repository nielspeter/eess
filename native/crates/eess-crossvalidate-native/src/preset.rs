//! The report options a binding is called with, as its caller wrote them, and the kernel's
//! `finishPreset` under them.
use eess_kernel::collect_result::{CollectResult, Evidence};
use eess_kernel::notes::Looked;
use eess_kernel::report::{OutputFormat, PresetReportOptions, ReportMode};
use eess_kernel::{Session, Violation};

#[derive(Clone)]
pub struct PresetOptions {
    pub format: OutputFormat,
    pub reason: Option<String>,
    pub mode: ReportMode,
    pub expect_empty: bool,
    /// The receipt before `finishPreset`, reported by nobody here: the host's `finishPreset`
    /// reports it (a binding called through the seam, `call.rs`).
    pub unfinished: bool,
}

impl Default for PresetOptions {
    fn default() -> Self {
        Self {
            format: OutputFormat::Terminal,
            reason: None,
            mode: ReportMode::Throw,
            expect_empty: false,
            unfinished: false,
        }
    }
}

/// The gate's `--format <x>`: anything that is neither `json` nor `github` prints as the terminal does.
pub fn format_of(name: Option<&str>) -> OutputFormat {
    match name {
        Some("json") => OutputFormat::Json,
        Some("github") => OutputFormat::Github,
        _ => OutputFormat::Terminal,
    }
}

/// `violationsFor`'s keys (`shared.ts`), in its order: the host writes exactly these (finding 4596).
pub const VIOLATIONS_FOR: [&str; 7] = [
    "rule", "ruleId", "element", "file", "line", "message", "because",
];

/// The keys of the literal findings that add a `suggestion` after `because` (`md-mermaid.ts`,
/// `gherkin-ts.ts`'s stale exemption), in their order.
pub const WITH_SUGGESTION: [&str; 8] = [
    "rule",
    "ruleId",
    "element",
    "file",
    "line",
    "message",
    "because",
    "suggestion",
];

/// `finding` with the keys `shape` names (finding 4596).
pub fn shaped(mut finding: Violation, shape: &'static [&'static str]) -> Violation {
    finding.keys = Some(shape.to_vec());
    finding
}

/// `collectResult(violations, { examined })`, `looked` what the binding counts and of how many.
pub fn receipt(violations: Vec<Violation>, looked: Looked) -> CollectResult {
    CollectResult::new(violations, Evidence::looked(looked))
}

/// `finishPreset`: the gated receipt, or the message of the error it throws.
pub fn finish_preset(
    receipt: CollectResult,
    options: &PresetOptions,
    session: &mut Session,
) -> Result<CollectResult, String> {
    if options.unfinished {
        return Ok(receipt);
    }
    let kernel = PresetReportOptions {
        report: options.mode,
        expect_empty: options.expect_empty,
        format: options.format,
        reason: options.reason.as_deref(),
    };
    eess_kernel::report::finish_preset(session, receipt, &kernel).map_err(|e| e.message())
}

/// A run's streams in the working directory `cwd`, with colour off: what is written is read back
/// by a program.
pub fn session(cwd: &str) -> Session {
    Session::new(cwd)
}
