//! `errors.ts`'s `ArchConfigError` and the two guards, and `report.ts`'s `readReportMode`.
//!
//! A configuration error is the caller's mistake, named by the call that refused it (`subject`).
//! The guards read an error that crossed a boundary (another kernel copy, another realm, a
//! recording) as `errors.ts` does: by its name and the field its class adds.
use std::fmt;

use crate::report::{ReportMode, RuleError};
use crate::violation::Violation;

/// `ArchConfigError`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigError {
    pub subject: String,
    pub message: String,
}

impl ConfigError {
    pub fn new(subject: &str, message: impl Into<String>) -> Self {
        Self {
            subject: subject.to_string(),
            message: message.into(),
        }
    }
}

/// `Error.prototype.toString`: the name, then the message.
impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.message.is_empty() {
            return f.write_str("ArchConfigError");
        }
        write!(f, "ArchConfigError: {}", self.message)
    }
}

/// An error as it reaches a guard from outside the native types: its `name`, and the two fields
/// the kernel's error classes add, when it has them.
pub struct Foreign<'a> {
    pub name: &'a str,
    pub message: &'a str,
    /// `subject`, when it is a string.
    pub subject: Option<&'a str>,
    /// `violations`, when it is an array of violations.
    pub violations: Option<Vec<Violation>>,
}

/// What a terminal or a reader throws, as the kernel knows it.
pub enum Thrown {
    Rule(RuleError),
    Config(ConfigError),
    Other { name: String, message: String },
}

impl Thrown {
    /// Read a foreign error as `isArchRuleError` and `isArchConfigError` read it: an `Error` named
    /// `ArchRuleError` with an array of violations is one, one named `ArchConfigError` with a string
    /// `subject` is the other; anything else is some other error.
    pub fn read(e: Foreign) -> Self {
        match (e.name, e.subject, e.violations) {
            ("ArchRuleError", _, Some(violations)) => Thrown::Rule(RuleError {
                violations,
                reason: None,
                evidence: None,
            }),
            ("ArchConfigError", Some(subject), _) => {
                Thrown::Config(ConfigError::new(subject, e.message))
            }
            (name, _, _) => Thrown::Other {
                name: name.to_string(),
                message: e.message.to_string(),
            },
        }
    }
}

/// `isArchRuleError`
pub fn is_arch_rule_error(e: &Thrown) -> bool {
    matches!(e, Thrown::Rule(_))
}

/// `isArchConfigError`
pub fn is_arch_config_error(e: &Thrown) -> bool {
    matches!(e, Thrown::Config(_))
}

/// A report mode as a caller passes it, before it is read.
pub enum ModeValue<'a> {
    /// `undefined` or `null`: the default.
    Absent,
    Text(&'a str),
    Bool(bool),
    /// A number, as JavaScript's `String(n)` writes it.
    Number(String),
    /// Any other value, by its `typeof`.
    Other(&'static str),
}

/// A mode `readReportMode` accepts: one of `ReportMode`, or one of the dialect's own by its index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadMode {
    Mode(ReportMode),
    Extra(usize),
}

const REPORT_MODES: [(&str, ReportMode); 3] = [
    ("throw", ReportMode::Throw),
    ("return", ReportMode::Return),
    ("warn", ReportMode::Warn),
];

/// `readReportMode(value, extraModes)` (bug 0508): the default for none, a known mode, a dialect's
/// own, or the refusal listing every mode this door accepts.
pub fn read_report_mode(value: &ModeValue, extra: &[&str]) -> Result<ReadMode, ConfigError> {
    if let ModeValue::Absent = value {
        return Ok(ReadMode::Mode(ReportMode::Throw));
    }
    if let ModeValue::Text(t) = value {
        if let Some((_, m)) = REPORT_MODES.iter().find(|(n, _)| n == t) {
            return Ok(ReadMode::Mode(*m));
        }
        if let Some(i) = extra.iter().position(|e| e == t) {
            return Ok(ReadMode::Extra(i));
        }
    }
    let shown = match value {
        ModeValue::Text(t) => format!("'{t}'"),
        ModeValue::Bool(b) => b.to_string(),
        ModeValue::Number(n) => n.clone(),
        ModeValue::Other(kind) => format!("a value of type {kind}"),
        ModeValue::Absent => String::new(),
    };
    let modes: Vec<String> = REPORT_MODES
        .iter()
        .map(|(n, _)| *n)
        .chain(extra.iter().copied())
        .map(|m| format!("'{m}'"))
        .collect();
    Err(ConfigError::new(
        "report",
        format!(
            "report: {shown} is not a report mode; the modes are {}. An unknown mode used to print the violations and pass.",
            modes.join(", ")
        ),
    ))
}

/// Where a tsconfig a project is loaded from is asked for (`project.ts`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TsconfigDoor {
    /// `project(tsConfigPath)`
    Project,
    /// `workspace(tsConfigPaths)`
    Workspace,
}

/// The refusal of the first resolved tsconfig path that does not exist on disk (`fs.existsSync`), in
/// the words of the door that loads it; `None` when every one exists.
pub fn tsconfig_not_found(door: TsconfigDoor, resolved: &[String]) -> Option<ConfigError> {
    let missing = resolved
        .iter()
        .find(|p| !std::path::Path::new(p.as_str()).exists())?;
    Some(match door {
        TsconfigDoor::Project => ConfigError::new(
            "project",
            format!(
                "tsconfig not found: {missing}\nProvide a valid path to tsconfig.json, e.g. project('tsconfig.json') or project('./packages/app/tsconfig.json')"
            ),
        ),
        TsconfigDoor::Workspace => ConfigError::new(
            "workspace",
            format!(
                "tsconfig not found: {missing}\nProvide valid paths to tsconfig.json files in the workspace() call."
            ),
        ),
    })
}
