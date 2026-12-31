//! An `onlyImportFrom()` or an `onlyBeImportedVia()` that can find nothing, for another of its globs allows all that a `!…` in it
//! names (bugs 1260 and 1222), and a `dependOn()` or a selection by `notImportFrom()` that each import passes for the same reason (bug 1223).
//!
//! An import, or a file that imports, is allowed where any one of the globs allows it. So the step finds what every `!…` names and no other glob
//! allows, and `'src/**', '!src/infra/**'` finds nothing: `'src/**'` allows all that `'!src/infra/**'` was to take out.
//!
//! **It is told where the text of the globs proves it, and nowhere else** ([`read`] and [`covers`]), since the finding is about a rule and
//! nothing waives it. `'!src/infra/**', '**/index.ts'` is a rule that finds imports, whatever its author meant by it. Of
//! `'!src/a/**', '!src/b/**'` nothing is said: an import has two names, of the package or alias it is written as and of the file
//! it leads to, and by them it may be in both.
//!
//! `dependOn()` is met by an import that any one of its globs matches, and a selection by `notImportFrom()` leaves out a module with one. So
//! with such a list the one finds a module that imports nothing and no other, and the other keeps no other. That is said, for it is no rule
//! that finds nothing: a module with no import is no proof against it.
use std::collections::HashSet;

use eess_kernel::glob::negation;
use eess_kernel::glob_syntax::globs_of_braces;
use eess_kernel::violation::UNSUPPRESSABLE;

use super::bare_folder::{as_folder, as_folder_of_importers, as_scope, meets_importer};
use super::by_text::Told;
use super::{Cond, Context, PathGlob, Pred, Rule, Target};
use crate::misread::{as_glob, quoted};
use crate::vacuity::Kind;

/// What a step lets through where any one of its globs matches it, or what is asked of a module that has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Thing {
    /// An import, of `onlyImportFrom()`; whether it asks of type-only ones too.
    Import { types: bool },
    /// A file that imports the module, of `onlyBeImportedVia()`.
    Importer,
    /// An import that a module is to have, of `dependOn()`.
    Needed { types: bool },
    /// An import that no module selected has, of `notImportFrom()`, or of `importFrom()` in a `not()`.
    LeftOut { types: bool, by_not: bool },
}

/// Whether each letter of `name` stands for itself in a glob, whatever is beside it.
fn plain(name: &str) -> bool {
    let known = |letter: char| letter.is_alphanumeric() || "-_.@:#~$".contains(letter);
    !name.is_empty() && name != "." && !name.contains("..") && name.chars().all(known)
}

/// Whether `name` is letters that stand for themselves and a star beside them, `*.test.ts`. Such a star crosses no slash, and one
/// that is first takes no dot (`.*` may be `..`), so what it matches is one name that a `**` matches too.
fn starred(name: &str) -> bool {
    !name.contains("**") && !name.starts_with('.') && plain(&name.replace('*', "x"))
}

/// The names between the slashes of `glob`, or of each glob that its braces make of it, which is no more than they stand for.
///
/// Between two slashes those have a plain name, `*` or `**`. A `/` before it all is an absolute path's. It is a list of what is known,
/// for each letter has a meaning of its own beside another, and nothing is told by a glob that is not among those let in here.
///
/// A glob holds for what each of those that its braces make holds for by itself, so one that is `negated` false is read by those that
/// are known, whatever the others are: `{src/,lib/}**` allows all that `src/**` does (bug 1225). Of a `!…` all are to be known, and it
/// holds for what it does as written too, where a star in braces may match a dot before a name. So it has one pair of braces at the
/// most, between two slashes and with plain names in it: those match as written what they do by themselves. In a `!…` a star may be
/// beside letters too ([`starred`]): only of the glob that allows it is asked what it matches.
fn read(glob: &str, negated: bool) -> Vec<Vec<String>> {
    let globs = globs_of_braces(glob).unwrap_or_default();
    let known = |one: &&String| {
        one.split('/').enumerate().all(|(at, name)| {
            plain(name)
                || matches!(name, "*" | "**")
                || (negated && starred(name))
                || (at == 0 && one.starts_with('/'))
        })
    };
    let read: Vec<&String> = globs.iter().filter(known).collect();
    let has_braces = globs != [glob];
    if negated && (read.len() < globs.len() || (has_braces && !has_plain_braces(glob))) {
        return Vec::new();
    }
    let names = |one: &String| one.split('/').map(str::to_string).collect();
    read.into_iter().map(names).collect()
}

/// Whether `glob` has one pair of braces, between two slashes, with plain names in it.
fn has_plain_braces(glob: &str) -> bool {
    let braces = glob.split_once('{').and_then(|(before, rest)| {
        let (parts, after) = rest.split_once('}')?;
        Some((before, parts, after))
    });
    braces.is_some_and(|(before, parts, after)| {
        // With a brace before it `C:/p` is no absolute path.
        let known = |part: &str| !part.contains(':') && part.split('/').all(plain);
        (before.is_empty() || before.ends_with('/'))
            && (after.is_empty() || after.starts_with('/'))
            && !after.contains('{')
            && parts.split(',').all(known)
    })
}

/// Whether `glob` matches each name that `of` does: it closes in `/**`, and `of` goes on from what stands before that. No star
/// matches a name with a dot before it, `src/.gen`, of a file that imports, so `of` is to have none there.
fn covers(thing: Thing, glob: &[String], of: &[String]) -> bool {
    let Some((last, above)) = glob.split_last() else {
        return false;
    };
    last == "**"
        && of.len() > above.len()
        && of.starts_with(above)
        && !(thing == Thing::Importer && of[above.len()..].iter().any(|name| name.starts_with('.')))
}

/// Which of `allowed` allow all that `forbidden` names between them.
fn covering<'g>(thing: Thing, forbidden: &str, allowed: &[&'g str]) -> Option<Vec<&'g str>> {
    let whole = |of: &Vec<String>| {
        let mut allowed = allowed.iter().copied();
        allowed.find(|glob| {
            read(negation(glob).0, false)
                .iter()
                .any(|glob| covers(thing, glob, of))
        })
    };
    let mut by: Vec<&str> = read(forbidden, true)
        .iter()
        .map(whole)
        .collect::<Option<_>>()?;
    by.sort_unstable();
    by.dedup();
    (!by.is_empty()).then_some(by)
}

/// `glob` as it is to name what is in a folder, or the packages of a scope, where it is the path of the one or the name of the
/// other and no more: an import is of neither by itself (bug 1207). `/src/infra` with `/**` is the path of no file, so the
/// folder's own is written there.
fn with_stars(context: &Context, thing: Thing, glob: &str) -> String {
    // A file that imports is of no scope, and is asked in no other way than by its path.
    let named = if thing == Thing::Importer {
        as_folder_of_importers(glob)
    } else if let Some(scope) = as_scope(glob) {
        return format!("{scope}/**");
    } else {
        as_folder(glob)
    };
    let edges = context.project.files.iter().flat_map(|file| &file.edges);
    let paths: HashSet<&str> = edges.filter_map(|edge| edge.path()).collect();
    let ground = context.world.ground();
    let folders = named.map(|named| (named, ground.folders_named(named, &paths)));
    let Some((named, Some((folder, shown)))) =
        folders.map(|(named, folders)| (named, folders.into_iter().next()))
    else {
        return glob.to_string();
    };
    let written = format!("{named}/**");
    let inside = format!("{folder}/x.ts");
    let meets = if thing == Thing::Importer {
        meets_importer(context, &written, &inside)
    } else {
        ground.matcher(&written, Kind::Other)(&inside)
    };
    if meets {
        written
    } else {
        format!("{}/**", as_glob(&shown))
    }
}

/// Whether an import of the project is one that no glob of the step matches: then its text says too much. No `**` holds a line
/// break, and `*` does: `'zod/**', '!zod/*'` finds such a name.
fn finds_one(context: &Context, matchers: &[Target]) -> bool {
    context.project.files.iter().any(|file| {
        let mut edges = file.edges.iter();
        edges.any(|edge| context.target(&file.path, edge, matchers).is_none())
    })
}

/// [`finds_one`], of the files of the project that import another.
fn finds_an_importer(context: &Context, matchers: &[PathGlob]) -> bool {
    let mut files = context.project.files.iter();
    files.any(|file| {
        let allows = |glob: &PathGlob| context.matches_path(glob, &file.path, &file.path);
        file.edges.iter().any(|edge| edge.path().is_some()) && !matchers.iter().any(allows)
    })
}

/// `name("a", "b")`, and with the option that passes over type-only imports where they are not asked of.
fn call(name: &str, globs: &[&str], types: bool) -> String {
    let globs: Vec<String> = globs.iter().map(|glob| quoted(glob)).collect();
    let globs = globs.join(", ");
    if types {
        format!("{name}({globs})")
    } else {
        format!("{name}([{globs}], {{ ignoreTypeImports: true }})")
    }
}

/// [`call`], of a step of the rule, which has the option in a method of its own.
fn step(name: &str, globs: &[&str], types: bool) -> String {
    let of = if types { "" } else { "WithOptions" };
    call(&format!(".{name}{of}"), globs, types)
}

/// Of who may import: no step forbids a file that imports, so each `!…` has one of its own.
fn importers_to_write(allowed: &[&str], forbidden: &[String], excepted: Option<&str>) -> String {
    let only = |globs: &[&str]| step("onlyBeImportedVia", globs, true);
    let alone = |glob: &String| only(&[&format!("!{glob}")]);
    let steps: Vec<String> = std::iter::once(only(allowed))
        .chain(forbidden.iter().map(alone))
        .collect();
    let many = if forbidden.len() == 1 {
        "two".to_string()
    } else {
        steps.len().to_string()
    };
    let keeps = excepted.map(|not| {
        let keeps = only(&[not, "<the exception>"]);
        format!(" A step with a \"!\" keeps out all that it names. To let an exception in, write it beside that: {keeps}.")
    });
    format!(
        "Write {many} steps: {}.{}",
        steps.join(".andShould()"),
        keeps.unwrap_or_default()
    )
}

/// What to write for a step with `allowed` and the `!…`s that `forbidden` has, always the same: the step without them, and what
/// forbids what they name. An exception to one that the author has beside it is forbidden too then, which is seen, and how to
/// keep one is said where there may be one.
///
/// Of a module with one import the steps for a `dependOn()`, and the selection for a `notImportFrom()`, say what the list was to say. Of one
/// that has more they are stricter and wider, for no step asks two things of one import, and that is said too.
pub(super) fn to_write(
    thing: Thing,
    preset: bool,
    allowed: &[&str],
    forbidden: &[String],
    excepted: Option<&str>,
) -> String {
    let names: Vec<&str> = forbidden.iter().map(String::as_str).collect();
    let (types, steps) = match thing {
        Thing::Importer => return importers_to_write(allowed, forbidden, excepted),
        Thing::LeftOut { types, .. } => {
            let none = call("predicateNotImportFrom", allowed, types);
            let some = call("importFrom", &names, types);
            return format!(
                "Write .satisfy(or({none}, {some})) in its place. It also selects a module that imports both: something that a \"!\" names, and something that is left out."
            );
        }
        Thing::Needed { types } => {
            let first = call("dependOn", allowed, types);
            let second = step("notImportFrom", &names, types);
            let steps = format!(
                "Write two steps: .satisfy({first}).andShould(){second}. They also find a module that imports both: something that counts, and something that a \"!\" names."
            );
            (types, steps)
        }
        Thing::Import { types } => {
            let second = step("notImportFrom", &names, types);
            let steps = if preset {
                format!(
                    "Take each glob with a \"!\" out of the preset's options, and write a rule beside it of the same modules, with {second}."
                )
            } else {
                let first = step("onlyImportFrom", allowed, types);
                format!("Write two steps: {first}.andShould(){second}.")
            };
            (types, steps)
        }
    };
    let keeps = excepted.map(|not| {
        let keeps = step("onlyImportFrom", &[not, "<the exception>"], types);
        format!(
            " The last step forbids all that it names. To keep an exception, write in its place, for each \"!\", {keeps}."
        )
    });
    steps + &keeps.unwrap_or_default()
}

/// What is said of a list in which `by` matches all that `not` names: that `not` takes nothing out, and what the rule still does.
fn said(thing: Thing, not: &str, by: &str) -> String {
    let but = |types: bool| if types { "" } else { " but types" };
    match thing {
        Thing::Import { .. } | Thing::Importer => {
            let word = if thing == Thing::Importer {
                "importer"
            } else {
                "import"
            };
            format!(
                "A glob of this rule's {word} condition takes nothing out: an {word} is allowed where any one of the step's globs allows it. Each {word} that {not} names is allowed by {by}, and it allows every other, so the step can find none."
            )
        }
        Thing::Needed { types } => format!(
            "A glob of this rule's dependOn() takes nothing out: an import meets it where any one of its globs matches. Each import that {not} names is matched by {by}, and it matches every other, so every import meets it, and it finds only a module that imports nothing{}.",
            but(types)
        ),
        Thing::LeftOut { types, by_not } => {
            let word = if by_not {
                "not(importFrom())"
            } else {
                "notImportFrom()"
            };
            format!(
                "A glob of this rule's selection by {word} takes nothing out: a module is left out where any one of the globs matches an import of it. Each import that {not} names is matched by {by}, and it matches every other, so every import leaves its module out, and it keeps only the modules that import nothing{}.",
                but(types)
            )
        }
    }
}

/// What is told of a step with `globs`, by its text alone: the `!…`, the message, and what to write.
fn of_globs(context: &Context, thing: Thing, preset: bool, globs: &[String]) -> Option<Told> {
    let globs = globs.iter().map(String::as_str);
    let (negated, allowed): (Vec<&str>, Vec<&str>) = globs.partition(|glob| negation(glob).1);
    let (mut forbidden, mut had): (Vec<String>, HashSet<String>) = (Vec::new(), HashSet::new());
    for glob in negated {
        let glob = with_stars(context, thing, negation(glob).0);
        if had.insert(glob.clone()) {
            forbidden.push(glob);
        }
    }
    let found = |of: &String| covering(thing, of, &allowed).map(|by| (of.clone(), by));
    let (of, by) = forbidden.iter().find_map(found)?;
    let not = format!("!{of}");
    let excepted = (allowed.len() > by.len()).then_some(not.as_str());
    let remedy = to_write(thing, preset, &allowed, &forbidden, excepted);
    let by: Vec<String> = by.iter().map(|by| quoted(by)).collect();
    let said = said(thing, &quoted(&not), &by.join(" or "));
    Some(Told {
        message: format!("{said} {remedy} {UNSUPPRESSABLE}"),
        remedy: Some(remedy),
        glob: not,
    })
}

/// The predicates in `preds` that leave out a module for what it imports, each with its globs, as written and compiled. What another selects by
/// an import is selected too where a `!…` in it takes nothing out, which is seen.
pub(super) fn leaving<'r>(preds: &'r [Pred], out: &mut Vec<(&'r [String], &'r [Target], Thing)>) {
    for pred in preds {
        let (inner, by_not) = match pred {
            Pred::And(list) | Pred::Or(list) => {
                leaving(list, out);
                continue;
            }
            Pred::Not(inner) => (&**inner, true),
            other => (other, false),
        };
        if let Pred::Imports {
            written,
            globs,
            ignore_type,
            negate,
        } = inner
            && *negate != by_not
        {
            let types = !ignore_type;
            out.push((written, globs, Thing::LeftOut { types, by_not }));
        }
    }
}

/// What is told of each step of the rule in which a `!…` takes nothing out, the selections first.
///
/// The two presets that have an `onlyImportFrom()` write the folder of the rule before the caller's `shared`. Of `shared:
/// ['!src/features/**']` the rule of `src/features` finds nothing, and those of the others find each import of it. So the
/// folder is not asked: what is told is told of the caller's own globs.
pub(super) fn of(rule: &Rule, context: &Context) -> Vec<Told> {
    let id = rule.named.as_deref();
    let preset = id.is_some_and(|id| crate::presets::OWN_FOLDER_FIRST.contains(&id));
    let of_a_step = |cond: &Cond| match cond {
        Cond::OnlyImportFrom {
            globs,
            matchers,
            ignore_type,
        } => {
            let types = !ignore_type;
            let asked = globs.get(usize::from(preset)..).unwrap_or_default();
            let found = of_globs(context, Thing::Import { types }, preset, asked);
            found.filter(|_| !finds_one(context, matchers))
        }
        Cond::OnlyBeImportedVia { globs, matchers } => {
            let found = of_globs(context, Thing::Importer, false, globs);
            found.filter(|_| !finds_an_importer(context, matchers))
        }
        Cond::DependOn {
            globs,
            matchers,
            ignore_type,
        } => {
            let types = !ignore_type;
            let found = of_globs(context, Thing::Needed { types }, false, globs);
            found.filter(|_| !finds_one(context, matchers))
        }
        _ => None,
    };
    let mut selections = Vec::new();
    leaving(&rule.preds, &mut selections);
    let of_a_selection = |(written, globs, thing): (&[String], &[Target], Thing)| {
        let found = of_globs(context, thing, false, written);
        found.filter(|_| !finds_one(context, globs))
    };
    let told = selections.into_iter().filter_map(of_a_selection);
    told.chain(rule.conds.iter().filter_map(of_a_step))
        .collect()
}

#[cfg(test)]
mod tests;
