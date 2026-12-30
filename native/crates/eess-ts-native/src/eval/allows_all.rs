//! An `onlyImportFrom()` that can find nothing, for another of its globs allows all that a `!…` in it names (bug 1260).
//!
//! An import is allowed where any one of the globs allows it. So the step finds what every `!…` names and no other glob
//! allows, and `'src/**', '!src/infra/**'` finds nothing: `'src/**'` allows all that `'!src/infra/**'` was to take out.
//!
//! **It is told where the text of the globs proves it, and nowhere else** ([`read`] and [`covers`]), since the finding is about a rule and
//! nothing waives it. `'!src/infra/**', '**/index.ts'` is a rule that finds imports, whatever its author meant by it. Of
//! `'!src/a/**', '!src/b/**'` nothing is said: an import has two names, of the package or alias it is written as and of the file
//! it leads to, and by them it may be in both.
use std::collections::HashSet;

use eess_kernel::glob::negation;
use eess_kernel::violation::UNSUPPRESSABLE;

use super::bare_folder::{as_folder, as_scope};
use super::by_text::Told;
use super::{Cond, Context, Rule, Target};
use crate::misread::{as_glob, quoted};
use crate::vacuity::Kind;

/// Whether each letter of `name` stands for itself in a glob, whatever is beside it.
fn plain(name: &str) -> bool {
    let known = |letter: char| letter.is_alphanumeric() || "-_.@:#~$".contains(letter);
    !name.is_empty() && name != "." && !name.contains("..") && name.chars().all(known)
}

/// The names between the slashes of `glob`, or of each glob that its braces make of it. Nothing is made of a glob that is not
/// among those that are let in here, and nothing is told by it.
///
/// Between two slashes those have a plain name, `*` or `**`, or a pair of braces, one in the glob, with plain names in it. A `/`
/// before it all is an absolute path's. It is a list of what is known, for each letter has a meaning of its own beside another: a
/// star after a brace crosses no slash, `{src/,lib/}**`, and one inside a brace may match a dot before a name.
fn read(glob: &str) -> Vec<Vec<String>> {
    let braces = glob.split_once('{').and_then(|(before, rest)| {
        let (parts, after) = rest.split_once('}')?;
        let whole = (before.is_empty() || before.ends_with('/'))
            && (after.is_empty() || after.starts_with('/'));
        // With a brace before it `C:/p` is no absolute path.
        let known = |part: &str| !part.contains(':') && part.split('/').all(plain);
        let made = || {
            parts
                .split(',')
                .map(|part| format!("{before}{part}{after}"))
        };
        (whole && parts.contains(',') && parts.split(',').all(known)).then(|| made().collect())
    });
    let globs: Vec<String> = braces.unwrap_or_else(|| vec![glob.to_string()]);
    let known = |(at, name): (usize, &str)| {
        plain(name) || matches!(name, "*" | "**") || (at == 0 && glob.starts_with('/'))
    };
    if !globs
        .iter()
        .all(|one| one.split('/').enumerate().all(known))
    {
        return Vec::new();
    }
    let names = |one: &String| one.split('/').map(str::to_string).collect();
    globs.iter().map(names).collect()
}

/// Whether `glob` matches each name that `of` does: it closes in `/**`, and `of` goes on from what stands before that.
fn covers(glob: &[String], of: &[String]) -> bool {
    let Some((last, above)) = glob.split_last() else {
        return false;
    };
    last == "**" && of.len() > above.len() && of.starts_with(above)
}

/// Which of `allowed` allow all that `forbidden` names between them.
fn covering<'g>(forbidden: &str, allowed: &[&'g str]) -> Option<Vec<&'g str>> {
    let whole = |of: &Vec<String>| {
        let mut allowed = allowed.iter().copied();
        allowed.find(|glob| read(negation(glob).0).iter().any(|glob| covers(glob, of)))
    };
    let mut by: Vec<&str> = read(forbidden).iter().map(whole).collect::<Option<_>>()?;
    by.sort_unstable();
    by.dedup();
    (!by.is_empty()).then_some(by)
}

/// `glob` as it is to name what is in a folder, or the packages of a scope, where it is the path of the one or the name of the
/// other and no more: an import is of neither by itself (bug 1207). `/src/infra` with `/**` is the path of no file, so the
/// folder's own is written there.
fn with_stars(context: &Context, glob: &str) -> String {
    if let Some(scope) = as_scope(glob) {
        return format!("{scope}/**");
    }
    let edges = context.project.files.iter().flat_map(|file| &file.edges);
    let paths: HashSet<&str> = edges.filter_map(|edge| edge.path()).collect();
    let ground = context.world.ground();
    let folders = as_folder(glob).map(|named| (named, ground.folders_named(named, &paths)));
    let Some((named, Some((folder, shown)))) =
        folders.map(|(named, folders)| (named, folders.into_iter().next()))
    else {
        return glob.to_string();
    };
    let written = format!("{named}/**");
    let inside = format!("{folder}/x.ts");
    if ground.matcher(&written, Kind::Other)(&inside) {
        written
    } else {
        format!("{}/**", as_glob(&shown))
    }
}

/// Whether the step finds an import of the project: then it is no step that finds none, whatever its text says. No `**` holds a
/// line break, and `*` does: `'zod/**', '!zod/*'` finds such a name.
fn finds_one(context: &Context, matchers: &[Target]) -> bool {
    context.project.files.iter().any(|file| {
        let mut edges = file.edges.iter();
        edges.any(|edge| context.target(&file.path, edge, matchers).is_none())
    })
}

/// What is told of an `onlyImportFrom()` with `globs`, by its text alone: the `!…`, the message, and what to write.
///
/// That is always the same: the step without its `!…`s, and one that forbids what they name. An exception to one that the author
/// has beside it is forbidden too then, which is seen, and how to keep one is said where there may be one.
fn of_globs(
    context: &Context,
    preset: bool,
    globs: &[String],
    types: bool,
) -> Option<(String, String, String)> {
    let globs = globs.iter().map(String::as_str);
    let (negated, allowed): (Vec<&str>, Vec<&str>) = globs.partition(|glob| negation(glob).1);
    let (mut forbidden, mut had): (Vec<String>, HashSet<String>) = (Vec::new(), HashSet::new());
    for glob in negated {
        let glob = with_stars(context, negation(glob).0);
        if had.insert(glob.clone()) {
            forbidden.push(glob);
        }
    }
    let found = |of: &String| covering(of, &allowed).map(|by| (of.clone(), by));
    let (of, by) = forbidden.iter().find_map(found)?;
    let call = |name: &str, globs: &[&str]| {
        let globs: Vec<String> = globs.iter().map(|glob| quoted(glob)).collect();
        let globs = globs.join(", ");
        if types {
            format!(".{name}({globs})")
        } else {
            format!(".{name}WithOptions([{globs}], {{ ignoreTypeImports: true }})")
        }
    };
    let names: Vec<&str> = forbidden.iter().map(String::as_str).collect();
    let second = call("notImportFrom", &names);
    let mut remedy = if preset {
        format!(
            "Take each glob with a \"!\" out of the preset's options, and write a rule beside it of the same modules, with {second}."
        )
    } else {
        let first = call("onlyImportFrom", &allowed);
        format!("Write two steps: {first}.andShould(){second}.")
    };
    let not = format!("!{of}");
    if allowed.len() > by.len() {
        let keeps = call("onlyImportFrom", &[&not, "<the exception>"]);
        remedy += &format!(
            " The last step forbids all that it names. To keep an exception, write in its place, for each \"!\", {keeps}."
        );
    }
    let by: Vec<String> = by.iter().map(|by| quoted(by)).collect();
    let message = format!(
        "A glob of this rule's import condition takes nothing out: an import is allowed where any one of the step's globs allows it. Each import that {} names is allowed by {}, and it allows every other, so the step can find none. {remedy} {UNSUPPRESSABLE}",
        quoted(&not),
        by.join(" or "),
    );
    Some((not, message, remedy))
}

/// What is told of each `onlyImportFrom()` of the rule that can find nothing for a `!…` in it.
///
/// The two presets that have the step write the folder of the rule before the caller's `shared`. Of `shared:
/// ['!src/features/**']` the rule of `src/features` finds nothing, and those of the others find each import of it. So the
/// folder is not asked: what is told is told of the caller's own globs.
pub(super) fn of(rule: &Rule, context: &Context) -> Vec<Told> {
    let id = rule.named.as_deref();
    let preset = id.is_some_and(|id| crate::presets::OWN_FOLDER_FIRST.contains(&id));
    let mut told = Vec::new();
    for cond in &rule.conds {
        let Cond::OnlyImportFrom {
            globs,
            matchers,
            ignore_type,
        } = cond
        else {
            continue;
        };
        let asked = globs.get(usize::from(preset)..).unwrap_or_default();
        let found = of_globs(context, preset, asked, !ignore_type);
        if let Some((glob, message, remedy)) = found.filter(|_| !finds_one(context, matchers)) {
            told.push(Told {
                glob,
                message,
                remedy: Some(remedy),
            });
        }
    }
    told
}

#[cfg(test)]
mod tests;
