//! The findings eess-ts's command line makes about a rule file rather than about the code
//! (`packages/ts/src/cli/rule-file-findings.ts`): a rule file that could not be evaluated, one that
//! misconfigured a builder, and a location-less finding attributed to the file it came from. They are
//! the kernel's (`eess_kernel::rule_file`; plan 0686, task 101), which every host's command says in
//! its own words: here as eess-ts's commands say them, of a TypeScript rule file.
use eess_kernel::Violation;
use eess_kernel::rule_file::{EESS_TS, Met};
pub use eess_kernel::rule_file::{Thrown, attribute_to_rule_file};

/// `ruleFileFailure(file, error, ruleFiles)`: the configuration finding for a rule file that could
/// not be evaluated.
pub fn rule_file_failure(file: &str, error: &Thrown, rule_files: f64) -> Violation {
    EESS_TS.failure(&Met::at_first_line(file, rule_files), error)
}

/// `ruleFileTruncated(file, ruleFiles)`: a rule file whose loading threw a terminal's error stopped
/// there, so the rules it declares after that point never ran.
pub fn rule_file_truncated(file: &str, rule_files: f64) -> Violation {
    EESS_TS.truncated(&Met::at_first_line(file, rule_files))
}

/// `failureOrViolations(file, error, ruleFiles)`: a rule error's own findings, else one
/// configuration finding naming the file (or the misconfigured builder).
pub fn failure_or_violations(file: &str, error: &Thrown, rule_files: f64) -> Vec<Violation> {
    EESS_TS.failure_or_violations(&Met::at_first_line(file, rule_files), error)
}
