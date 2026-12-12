//! `eess-ts check --fix [--apply]` (`runFix` in `packages/ts/src/cli/commands/check.ts`): apply the
//! deterministic fixes the findings carry, and say what is left.
//!
//! No condition of eess-ts attaches a fix to a finding (a fix comes only from eess-md's links and
//! pointers, whose rules this engine does not read and declines), and a hand-written builder this
//! engine stands in for returns no finding. So every finding this engine reports has no automatic
//! fix: `applyFixes` applies nothing and writes nothing, and the run lists each finding as one that
//! remains, exactly as eess-ts does over the same findings.
use eess_kernel::CollectResult;
use eess_kernel::Session;
use eess_kernel::cli::RuleFile;
use eess_kernel::violation::Violation;

/// Each rule file: its builders run to their receipts, or, when its import threw, the findings
/// `failureOrViolations` made of that.
pub type Files = Vec<(String, Result<Vec<CollectResult>, Vec<Violation>>)>;

/// `runFix`, over each rule file's builders already run to their receipts: the kernel's
/// (`eess_kernel::cli::run_fix_found`, which eess-ts's host asks too). Returns the exit code
/// `handleCheck` gives it (`failures > 0 ? 1 : 0`).
pub fn run(session: &mut Session, files: Files, write: bool) -> i32 {
    let found = files
        .into_iter()
        .map(|(file, builders)| {
            let found = match builders {
                Ok(builders) => RuleFile::Loaded(builders.into_iter().map(Ok).collect()),
                Err(findings) => RuleFile::Failed(findings),
            };
            (file, found)
        })
        .collect();
    let cwd = std::path::PathBuf::from(&session.cwd);
    match eess_kernel::cli::run_fix_found(session, "eess-ts", found, write, &cwd) {
        Ok(count) => i32::from(count > 0),
        // No finding this engine reports carries a fix (above), so no file is read or written.
        Err(error) => {
            session.write_stderr(&error.to_string());
            1
        }
    }
}
