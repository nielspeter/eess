//! `files.ts`: a set of files as one side of a correspondence. Paths only; no content is read.
use eess_kernel::glob::Glob;
use eess_kernel::{js, paths};

use crate::md::walk_files;

const BUILTIN_IGNORE_DIRS: [&str; 7] = [
    "node_modules",
    ".git",
    "dist",
    "coverage",
    ".output",
    ".nuxt",
    ".vercel",
];

pub struct Selected {
    /// (path, absPath)
    pub elements: Vec<(String, String)>,
    pub source_empty: bool,
}

/// `files({ glob, cwd, ignore })`
/// A glob this reader cannot compile is an error naming it.
/// Run in the working directory `from` (finding 4153): `cwd` absent is `from`; a relative one is read
/// from there.
pub fn files(
    globs: &[String],
    cwd: Option<&str>,
    ignore: &[String],
    from: &str,
) -> Result<Selected, String> {
    let root = cwd.map_or_else(|| from.to_string(), str::to_string);
    // An empty `cwd` names no folder (finding 5993): refused by name, never walked.
    if let Some(why) = eess_kernel::file_walk::empty_folder_refusal("files()'s cwd", &root) {
        return Err(why);
    }
    let all = walk_files(from, &root, &BUILTIN_IGNORE_DIRS);
    let matchers: Vec<Glob> = globs
        .iter()
        .map(|g| Glob::negatable(g, false))
        .collect::<Result<_, _>>()?;
    let ignores: Vec<Glob> = ignore
        .iter()
        .map(|g| Glob::negatable(g, false))
        .collect::<Result<_, _>>()?;
    let mut kept: Vec<String> = all
        .iter()
        .filter(|rel| {
            matchers.iter().any(|g| g.is_match(rel)) && !ignores.iter().any(|g| g.is_match(rel))
        })
        .cloned()
        .collect();
    kept.sort_by(|a, b| js::compare(a, b));
    Ok(Selected {
        elements: kept
            .into_iter()
            .map(|rel| (rel.clone(), paths::join(&[&root, &rel])))
            .collect(),
        source_empty: all.is_empty(),
    })
}

#[cfg(test)]
mod tests {
    /// An empty `cwd` names no folder: `files()` refuses it by name rather than walking nothing or
    /// the working directory (finding 5993); a named one is walked.
    #[test]
    fn an_empty_cwd_is_refused_by_name() {
        let here = env!("CARGO_MANIFEST_DIR");
        let refused = super::files(&["**/*.rs".to_string()], Some(""), &[], here).err();
        assert_eq!(
            refused.as_deref(),
            Some(
                "files()'s cwd is an empty text, which names no folder: give the folder, or leave it out for the working directory"
            )
        );
        assert!(super::files(&["**/*.rs".to_string()], Some("src"), &[], here).is_ok());
    }
}
