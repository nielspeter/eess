//! What is wrong with a glob that a rule declares missing, `.expect_missing("app/v1/**")` (ADR-018 rule 3, plan 1248): a glob of its
//! `files()` that no file meets, not yet or no longer. The kernel has the words ([`eess_kernel::missing`]); here is what the rule names
//! and what of the project meets it. A dotted name that is declared is asked where names are resolved ([`crate::imports`]).
//!
//! It is asked of the files the walk kept, and of no folder it leaves out: what one checkout has there another has not.
use eess_kernel::glob::Glob;
use eess_kernel::missing::{Fault, Missing, folder_met};
use eess_kernel::words::Words;

use crate::project::Project;

/// What is wrong with each of the globs `declared`, of a rule that has `globs` in its `files()`.
pub(crate) fn faults<'r>(
    declared: impl Iterator<Item = &'r Missing>,
    globs: &[&str],
    project: &Project,
    words: &Words,
) -> Result<Vec<Fault>, String> {
    let kept = project.files.iter().map(|file| file.path.as_str());
    let fault = |missing: &Missing| -> Result<Option<Fault>, String> {
        let glob = missing.text.as_str();
        if !globs.contains(&glob) {
            return Ok(Some(missing.stale(globs, words)));
        }
        let read = Glob::new(glob, false)?;
        if let Some(met) = kept.clone().find(|path| read.is_match(path)) {
            return Ok(Some(missing.expired(met, words)));
        }
        if let Some(folder) = folder_met(glob, kept.clone())? {
            return Ok(Some(missing.expired_folder(folder, glob, words)));
        }
        let Some(near) = missing.unanswered(glob, &kept)? else {
            return Ok(None);
        };
        let whole = Glob::new(&near.whole, false)?;
        let met = kept.clone().any(|path| whole.is_match(path));
        Ok(Some(missing.near(&near, met, words)))
    };
    declared
        .filter_map(|missing| fault(missing).transpose())
        .collect()
}
