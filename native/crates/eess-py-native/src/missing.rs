//! What is wrong with a glob that a rule declares missing, `.expect_missing("app/v1/**")` (ADR-018 rule 3, plan 1248): a glob of its
//! `files()` that no file meets, not yet or no longer. The kernel has the words ([`eess_kernel::missing`]); here is what the rule names
//! and what of the project meets it. A dotted name that is declared is asked where names are resolved ([`crate::imports`]).
//!
//! It is asked of the files the walk kept, and of no folder it leaves out: what one checkout has there another has not.
use eess_kernel::glob::Glob;
use eess_kernel::missing::{Elsewhere, Fault, Missing, Named, elsewhere, folder_met};
use eess_kernel::words::Words;

use crate::globs::{MEND_HALF, why_dead};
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
            return Ok(Some(missing.expired_file(met, words)));
        }
        if let Some(folder) = folder_met(glob, kept.clone())? {
            return Ok(Some(missing.expired_folder(folder, glob, words)));
        }
        // The target itself is told of a fault of its own, and no declaration answers that ([`crate::imports`]).
        if why_dead(None, glob, project)?.broken {
            return Ok(None);
        }
        if let Some(there) = met_elsewhere(glob, &missing.not, project)? {
            return Ok(Some(missing.elsewhere(glob, &there, words)));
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

/// Where a file that the walk kept meets `glob` from another folder than the project's root.
fn met_elsewhere(
    glob: &str,
    not: &[String],
    project: &Project,
) -> Result<Option<Elsewhere>, String> {
    let files = project.files.iter().map(|file| Named {
        read_from: vec![file.path.as_str()],
        repository: None,
    });
    elsewhere(glob, not, files)
}

/// What to do about a target's `glob` that names nothing and is at no fault itself: correct it, to what is there where something is
/// from another folder, or declare it, with what that needs to be answered.
pub(crate) fn or_declared(glob: &str, project: &Project, words: &Words) -> Result<String, String> {
    let (correct, declared) = match met_elsewhere(glob, &[], project)? {
        Some(there) => (
            format!(
                "Correct the glob: {} names {}.",
                words.text(&there.written),
                there.place
            ),
            words.called_with_option("expectMissing", glob, "not", &[&there.answer]),
        ),
        None => (
            "Correct the glob.".to_owned(),
            words.called("expectMissing", &[glob]),
        ),
    };
    Ok(format!(
        "{correct} Where it is meant to name nothing here, declare it with .{declared}."
    ))
}

/// What to do about one `half` of the braces of a target that names nothing: a declaration is of a whole glob.
pub(crate) fn half_or_declared(half: &str, words: &Words) -> String {
    format!(
        "{MEND_HALF} Where it is meant to name nothing here, write it as a glob of its own and declare that with .{}.",
        words.called("expectMissing", &[half])
    )
}
