//! What is wrong with what a rule declares missing, `.expectMissing()` (ADR-018 rule 3, plan 1248). The rule names a glob that it
//! forbids an import by, or a layer; the declaration says that nothing is there yet, or nothing any more. The kernel has the words
//! ([`eess_kernel::missing`]); here is what a rule names and what of the project meets it.
//!
//! It is asked of what the project reads and imports, and of no disk: a folder that a build makes is on one machine's and not on
//! another's, and the answer would be too.
use std::collections::BTreeSet;

use eess_kernel::glob::negation;
use eess_kernel::missing::{
    Declared, Declares, Elsewhere, Fault, Missing, Named, elsewhere, folder_met,
};
use eess_kernel::violation::UNSUPPRESSABLE;
use eess_kernel::words::TYPESCRIPT;

use super::{Cond, Context, Finding, NO_ID, Rule, Target, described};
use crate::eval_rest::{Discovery, RestCond, SliceCond, Whole};
use crate::misread::quoted;
use crate::vacuity::Kind;

/// The conditions of a rule over modules that forbid an import by globs; each glob as written.
fn forbidden(rule: &Rule) -> Vec<&str> {
    let globs = rule.conds.iter().filter_map(|cond| match cond {
        Cond::NotImportFrom { globs, .. } | Cond::Rest(RestCond::TypeImportsOnly { globs, .. }) => {
            Some(globs)
        }
        _ => None,
    });
    let globs = globs.flatten().map(String::as_str);
    globs.filter(|glob| !negation(glob).1).collect()
}

/// Whether `text` is the name of a package, `knex`, `@scope/name` or `node:fs`. A ban on one is never held to be dead, installed or
/// not and imported or not.
pub(super) fn is_a_package(text: &str) -> bool {
    let scoped = text.strip_prefix('@').and_then(|text| text.split_once('/'));
    let scoped = scoped.filter(|(scope, _)| !scope.is_empty());
    let name = scoped.map_or(text, |(_, name)| name);
    let letters = |c: char| c.is_ascii_alphanumeric() || "-_.:~".contains(c);
    // A file beside the tsconfig, of TypeScript's own ending: a package may be `chart.js`.
    let file = [".ts", ".tsx", ".mts", ".cts"]
        .iter()
        .any(|end| name.ends_with(end));
    !file && !name.is_empty() && !name.starts_with('.') && name.chars().all(letters)
}

/// That `rule`, over modules, declares no package missing that it forbids. A name that it does not have is another matter: `legacy`,
/// said of `src/legacy/**`, is stale ([`of`]), and what the author meant is to be declared.
pub(super) fn declares_no_package(rule: &Rule) -> Result<(), String> {
    let globs = forbidden(rule);
    let texts = rule.missing.iter().map(|missing| missing.text.as_str());
    let mut texts = texts.filter(|text| globs.contains(text));
    texts.find(|text| is_a_package(text)).map_or(Ok(()), |text| {
        Err(format!(
            "expectMissing({}) names a package, and a ban on a package is never held to be dead, so there is nothing to declare; remove it",
            TYPESCRIPT.text(text)
        ))
    })
}

/// Whether each pair of the layers of `rule` has one that it declares missing: it compares nothing then, and says why. A pair with
/// none answers for itself. A rule with one layer, which has no pair, is not read.
pub(super) fn compares_nothing(rule: &Rule) -> bool {
    matches!(rule.whole, Some(Whole::CrossLayer { .. }))
        && super::unpaired::compared(rule).is_empty()
}

/// What of the project may meet a declared text.
#[derive(Clone, Copy, PartialEq)]
enum Asked {
    /// A file that it reads, or an import of it: what a condition forbids.
    Imports,
    /// A file that it reads: what a layer holds.
    Files,
    /// A slice of the rule's own, by its name: after `matching()` those are the folders there are.
    Slices,
}

/// The texts that `rule` may declare missing, each with the glob it stands for, and what may meet one.
fn named(rule: &Rule) -> (Asked, Vec<(&str, &str)>) {
    fn of(entries: &[(String, String)]) -> Vec<(&str, &str)> {
        let entries = entries.iter();
        entries.map(|(name, glob)| (&**name, &**glob)).collect()
    }
    match &rule.whole {
        None => (
            Asked::Imports,
            forbidden(rule)
                .into_iter()
                .map(|glob| (glob, glob))
                .collect(),
        ),
        Some(Whole::CrossLayer { layers, .. }) => (Asked::Files, of(layers)),
        Some(Whole::Slices {
            discovery: Some(Discovery::Assigned(entries)),
            ..
        }) => (Asked::Files, of(entries)),
        Some(Whole::Slices { conds, .. }) => {
            let names = conds.iter().flat_map(SliceCond::names);
            (
                Asked::Slices,
                names.map(|name| (&**name, &**name)).collect(),
            )
        }
        Some(Whole::Tsconfig { .. }) => (Asked::Slices, Vec::new()),
    }
}

/// The paths of the files that the project reads and, for what a condition forbids, imports. A package's own folders are no name
/// that the author slipped on, nor a place that the glob was reckoned from.
fn files<'c>(context: &'c Context<'_>, asked: Asked) -> impl Iterator<Item = &'c str> {
    let files = context.project.files.iter();
    let edges = files.clone().flat_map(|file| &file.edges);
    let imported = edges.filter(move |_| asked == Asked::Imports);
    let imported = imported.filter_map(|edge| edge.path());
    let imported = imported.filter(|path| !path.contains("/node_modules/"));
    files.map(|file| file.path.as_str()).chain(imported)
}

/// Every name of what the project reads and, for what a condition forbids, imports: a file's paths from the project's folder and
/// the repository's, and the text of an import. After `matching()`, the slices.
fn there(rule: &Rule, context: &Context, asked: Asked) -> BTreeSet<String> {
    if asked == Asked::Slices {
        let Some(Whole::Slices {
            discovery: Some(discovery),
            ..
        }) = &rule.whole
        else {
            return BTreeSet::new();
        };
        let slices = crate::eval_rest::resolve_slices(context, discovery);
        return slices.into_iter().map(|slice| slice.name).collect();
    }
    names_of(context, asked)
}

/// [`there`], of the project's files and imports.
fn names_of(context: &Context, asked: Asked) -> BTreeSet<String> {
    let ground = context.world.ground();
    let edges = context.project.files.iter().flat_map(|file| &file.edges);
    let edges = edges.filter(|_| asked == Asked::Imports);
    let texts = edges.map(|edge| edge.specifier.as_str());
    let names = files(context, asked).flat_map(|path| ground.names_in_the_project(path));
    names.chain(texts).map(str::to_string).collect()
}

/// Every name of what the project reads and imports ([`there`]).
pub(super) fn imports_and_files(context: &Context) -> BTreeSet<String> {
    names_of(context, Asked::Imports)
}

/// What meets a glob, as a finding names it.
enum Met {
    File(String),
    Import(String),
}

/// What of the project meets `glob`: the first file that it reads, or an import of it.
fn meets(context: &Context, glob: &str, asked: Asked) -> Option<Met> {
    if let Some(file) = file_that_meets(context, glob) {
        return Some(Met::File(file.to_string()));
    }
    let import = (asked == Asked::Imports).then(|| import_that_meets(context, glob))?;
    import.map(|import| Met::Import(format!("{import},")))
}

/// What `glob` hides, declared missing, of what the project reads and imports.
pub(super) fn an_import_elsewhere(context: &Context, glob: &str) -> Option<Elsewhere> {
    met_elsewhere(context, (glob, &[]), Asked::Imports)
}

/// Where what `asked` says may meet a glob meets this one from another folder, but for what `not` answers ([`elsewhere`]).
fn met_elsewhere(
    context: &Context,
    (glob, not): (&str, &[String]),
    asked: Asked,
) -> Option<Elsewhere> {
    let ground = context.world.ground();
    let files = files(context, asked).map(|path| {
        let (read_from, repository) = ground.names_from_roots(path);
        Named {
            read_from,
            repository,
        }
    });
    elsewhere(glob, not, files).ok().flatten()
}

/// The first file of the project that `glob` matches, by the name that a finding gives it.
pub(super) fn file_that_meets<'p>(context: &Context<'p>, glob: &str) -> Option<&'p str> {
    let ground = context.world.ground();
    let holds = ground.matcher(glob, Kind::Other);
    let mut files = context.project.files.iter();
    let file = files.find(|file| holds(&file.path))?;
    Some(ground.named(&file.path))
}

/// The first import of the project that `glob` matches, by its path or its text, and where it stands.
pub(super) fn import_that_meets(context: &Context, glob: &str) -> Option<String> {
    let ground = context.world.ground();
    let target = [Target::import(glob).ok()?];
    context.project.files.iter().find_map(|file| {
        let mut edges = file.edges.iter();
        let edge = edges.find(|edge| context.target(&file.path, edge, &target).is_some())?;
        let (from, line) = (ground.named(&file.path), edge.line);
        Some(format!(
            "{}, which {from}:{line} imports",
            quoted(&edge.specifier)
        ))
    })
}

/// What `rule` declares missing, for its receipt: one line, or none.
pub(super) fn declares(rule: &Rule, examined: i64, context: &Context) -> Option<Box<Declared>> {
    if rule.missing.is_empty() {
        return None;
    }
    let named = rule.id != NO_ID;
    let texts = rule.missing.iter().map(|missing| missing.text.clone());
    // The words of a rule over slices name those that are found, so they are made as it runs.
    let slices = crate::eval_rest::slices_read(context, rule).map(|(words, _)| words);
    let words = || {
        if named {
            rule.sentence.clone()
        } else {
            described(rule)
        }
    };
    Declared::of(vec![Declares {
        rule: slices.unwrap_or_else(words),
        rule_id: named.then(|| rule.id.clone()),
        examined,
        missing: texts.collect(),
    }])
}

/// What is wrong with each declaration of `rule`, each a finding of the rule itself that nothing suppresses.
pub(super) fn of(rule: &Rule, context: &Context) -> Vec<Finding> {
    if rule.missing.is_empty() {
        return Vec::new();
    }
    let (asked, named) = named(rule);
    let there = there(rule, context, asked);
    let fault = |missing: &Missing| {
        let Some((_, glob)) = named.iter().find(|(name, _)| *name == missing.text) else {
            let names: Vec<&str> = named.iter().map(|(name, _)| *name).collect();
            return Some(missing.stale(&names, &TYPESCRIPT));
        };
        let by = if asked == Asked::Slices {
            there.get(*glob).map(|slice| Met::Import(quoted(slice)))
        } else {
            meets(context, glob, asked)
        };
        match by {
            Some(Met::File(file)) => return Some(missing.expired_file(&file, &TYPESCRIPT)),
            Some(Met::Import(by)) => return Some(missing.expired(&by, &TYPESCRIPT)),
            None => {}
        }
        // A glob that is none was declined when the rule was read.
        let paths = there.iter().map(String::as_str);
        if let Ok(Some(folder)) = folder_met(glob, paths.clone()) {
            return Some(missing.expired_folder(folder, glob, &TYPESCRIPT));
        }
        // A slice is no path: its name is all of it.
        if asked != Asked::Slices
            && let Some(there) = met_elsewhere(context, (glob, &missing.not), asked)
        {
            return Some(missing.elsewhere(glob, &there, &TYPESCRIPT));
        }
        let near = missing.unanswered(glob, &paths).ok().flatten()?;
        let met = if asked == Asked::Slices {
            there.contains(&near.whole)
        } else {
            meets(context, &near.whole, asked).is_some()
        };
        Some(missing.near(&near, met, &TYPESCRIPT))
    };
    let faults = rule.missing.iter().filter_map(fault);
    faults
        .map(|Fault { message, fix }| {
            let message = format!("This rule's {message}. {fix} {UNSUPPRESSABLE}");
            super::judge::vacuity(rule, &rule.id, &rule.id, message, fix)
        })
        .collect()
}

#[cfg(test)]
mod tests;
