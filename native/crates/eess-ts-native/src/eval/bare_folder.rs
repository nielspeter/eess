//! A glob of what a module imports that is a folder's own path with no `/**`, or a scope and no package
//! of it (bug 1207). An import leads to a file and has a text, and a folder is neither, so
//! `notImportFrom('src/infra')` is green over every import from that folder.
//!
//! What such a glob matches is as it was. What is told is a rule that passes because of it: nothing is
//! said of a step that is red, or stricter, when its glob finds nothing, nor where another glob of the
//! step finds what is in the folder, nor where an import may be written so that the glob finds it:
//! `from 'src/infra'` under a `baseUrl` or by an alias, or a package of the folder's name.
use std::collections::HashSet;
use std::path::Path;

use eess_kernel::glob::negation;
use eess_kernel::violation::UNSUPPRESSABLE;

use super::by_text::Told;
use super::{Cond, Context, Pred, Rule, Target};
use crate::eval_rest::RestCond;
use crate::misread::quoted;
use crate::vacuity::Kind;

/// A step that passes modules or imports over where its globs find nothing: those globs, each as it is
/// written, and what the step is.
struct Silent<'r> {
    globs: Vec<&'r str>,
    of: &'static str,
}

impl<'r> Silent<'r> {
    fn of(globs: &'r [String], negated: bool, of: &'static str) -> Silent<'r> {
        let asked = globs.iter().filter(|glob| negation(glob).1 == negated);
        Silent {
            globs: asked.map(String::as_str).collect(),
            of,
        }
    }
    /// What the step's globs name: one that finds nothing has no say where another finds what it is for.
    fn patterns(&self) -> impl Iterator<Item = &'r str> {
        self.globs.iter().map(|glob| negation(glob).0)
    }
}

/// The predicates in `preds` that select what a module imports, each where a glob that finds nothing
/// leaves modules out: `importFrom(…)`, and not `notImportFrom(…)`, which then keeps more.
fn selecting<'r>(preds: &'r [Pred], keeps: bool, out: &mut Vec<Silent<'r>>) {
    for pred in preds {
        match pred {
            Pred::Imports {
                written, negate, ..
            } if *negate != keeps => out.push(Silent::of(written, false, "predicate")),
            Pred::Not(inner) => selecting(std::slice::from_ref(inner), !keeps, out),
            Pred::And(list) | Pred::Or(list) => selecting(list, keeps, out),
            _ => {}
        }
    }
}

/// The steps of the rule that may pass in silence: what is forbidden, and what `onlyImportFrom('!…')` takes
/// out of what is allowed.
fn silent(rule: &Rule) -> Vec<Silent<'_>> {
    let mut found = Vec::new();
    selecting(&rule.preds, true, &mut found);
    for cond in &rule.conds {
        found.push(match cond {
            Cond::NotImportFrom { globs, .. }
            | Cond::Rest(RestCond::TypeImportsOnly { globs, .. }) => {
                Silent::of(globs, false, "condition")
            }
            Cond::OnlyImportFrom { globs, .. } => Silent::of(globs, true, "condition"),
            _ => continue,
        });
    }
    found
}

/// `pattern` where it can be a folder's own path: more than one name, for a package has one, or a `/`
/// at its end, and a name last, with no wildcard in it. One that goes up (`../x`) is asked by the text of an
/// import (bug 1181), and one that ends in dots is bug 1194's.
fn as_folder(pattern: &str) -> Option<&str> {
    let folder = pattern.trim_end_matches('/');
    if !folder.contains('/') && folder.len() == pattern.len() {
        return None;
    }
    let last = folder.rsplit('/').next().unwrap_or(folder);
    if matches!(last, "" | ".") || folder.split('/').any(|name| name == "..") {
        return None;
    }
    let mut letters = last.chars();
    while let Some(letter) = letters.next() {
        match letter {
            // What is escaped is a letter of the name.
            '\\' => {
                letters.next();
            }
            '*' | '?' | '[' | '(' => return None,
            _ => {}
        }
    }
    Some(folder)
}

/// `pattern` where it is a scope, `@name`, and nothing more. `@(a|b)` is no scope.
fn as_scope(pattern: &str) -> Option<&str> {
    let scope = pattern.trim_end_matches('/');
    let name = scope
        .strip_prefix("**/")
        .unwrap_or(scope)
        .strip_prefix('@')?;
    (!name.is_empty() && !name.contains(['/', '(', '{'])).then_some(scope)
}

/// The names of the packages that are installed where `roots` look for them, up to the repository's root.
fn installed(roots: &[String], repo_root: Option<&str>) -> Vec<String> {
    let names = |folder: &Path| {
        let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
        entries
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect::<Vec<String>>()
    };
    let mut found = Vec::new();
    for root in roots {
        for above in Path::new(root).ancestors() {
            let modules = above.join("node_modules");
            for name in names(&modules) {
                if name.starts_with('@') {
                    let scoped = names(&modules.join(&name)).into_iter();
                    found.extend(scoped.map(|package| format!("{name}/{package}")));
                } else {
                    found.push(name);
                }
            }
            if repo_root.is_none_or(|repo| above == Path::new(repo)) {
                break;
            }
        }
    }
    found
}

/// Whether `pattern` finds an import of the project, or would find one that may be written: of one of
/// `folders` by a name that the tsconfig gives it, or of a package that is installed, by its name.
fn may_find(context: &Context, pattern: &str, folders: &[(String, String)]) -> bool {
    let Ok(target) = Target::import(pattern) else {
        return true;
    };
    let one = std::slice::from_ref(&target);
    let named = |text: &String| target.target(None, Some(text)).is_some();
    context.project.files.iter().any(|file| {
        let mut edges = file.edges.iter();
        edges.any(|edge| context.target(&file.path, edge, one).is_some())
    }) || {
        // A scope is no folder; an import may still be written so by a `paths` key of that name.
        let folders = folders.iter().map(|(folder, _)| folder.as_str());
        let mut or_none = folders.chain(std::iter::once(""));
        or_none.any(|folder| context.world.named_by_options(folder).iter().any(named))
    } || {
        let packages = installed(&context.project.roots, context.repo_root.as_deref());
        packages.iter().any(named)
    }
}

/// What is said of `glob` where it is the path of a folder.
fn folder(context: &Context, step: &Silent, glob: &str) -> Option<(String, String)> {
    let (pattern, _) = negation(glob);
    let named = as_folder(pattern)?;
    let ground = context.world.ground();
    let paths = context.project.files.iter().flat_map(|file| &file.edges);
    let paths: HashSet<&str> = paths.filter_map(|edge| edge.path()).collect();
    let folders = ground.folders_named(named, &paths);
    if folders.is_empty() || may_find(context, pattern, &folders) {
        return None;
    }
    let globs = step.patterns();
    let globs: Vec<_> = globs.map(|one| ground.matcher(one, Kind::Other)).collect();
    let found = |file: &str| globs.iter().any(|finds| finds(file));
    let (_, shown) = folders.iter().find(|(folder, _)| {
        let mut inside = ground.files_in(folder, &paths).peekable();
        inside.peek().is_none() || !inside.all(found)
    })?;
    let of = step.of;
    let way = format!("{}{named}/**", &glob[..glob.len() - pattern.len()]);
    let remedy = format!(
        "To name what is in it, write {} (as it is written in a rule file's string).",
        quoted(&way)
    );
    let message = format!(
        "A glob of this rule's import {of} names a folder, and an import leads to a file: {} matches the folder {}, which exists, and no file, so it finds no import of what is in it. {remedy} {UNSUPPRESSABLE}",
        quoted(glob),
        quoted(shown),
    );
    Some((message, remedy))
}

/// What is said of `glob` where it is a scope alone.
fn scope(context: &Context, step: &Silent, glob: &str) -> Option<(String, String)> {
    let (pattern, _) = negation(glob);
    let named = as_scope(pattern)?;
    let package = format!("{}/x", named.replace("**/", "").replace('*', "x"));
    let finds = |one| Target::import(one).is_ok_and(|to| to.target(None, Some(&package)).is_some());
    if step.patterns().any(finds) || may_find(context, pattern, &[]) {
        return None;
    }
    let of = step.of;
    let way = format!("{}{named}/**", &glob[..glob.len() - pattern.len()]);
    let remedy = format!(
        "To name the packages of it, write {} (as it is written in a rule file's string).",
        quoted(&way)
    );
    let message = format!(
        "A glob of this rule's import {of} names a scope, and an import names a package of one: no import is written {}, so it finds none. {remedy} {UNSUPPRESSABLE}",
        quoted(glob),
    );
    Some((message, remedy))
}

/// What is told of the rule's globs that are a folder or a scope and nothing more, once for each text.
pub(super) fn of(rule: &Rule, context: &Context) -> Vec<Told> {
    let mut said = HashSet::new();
    let mut told = Vec::new();
    for step in silent(rule) {
        for glob in &step.globs {
            let found = if as_scope(negation(glob).0).is_some() {
                scope(context, &step, glob)
            } else {
                folder(context, &step, glob)
            };
            if let Some((message, remedy)) = found.filter(|_| said.insert(*glob)) {
                told.push(Told {
                    glob: (*glob).to_string(),
                    message,
                    remedy,
                });
            }
        }
    }
    told
}

#[cfg(test)]
mod tests;
