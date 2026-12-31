//! An `onlyImportFrom()` or an `onlyBeImportedVia()` that can find nothing, for another of its globs allows all that a `!…` in it
//! names (bugs 1260 and 1222).
//!
//! An import, or a file that imports, is allowed where any one of the globs allows it. So the step finds what every `!…` names and no other glob
//! allows, and `'src/**', '!src/infra/**'` finds nothing: `'src/**'` allows all that `'!src/infra/**'` was to take out.
//!
//! **It is told where the text of the globs proves it, and nowhere else** ([`read`] and [`covers`]), since the finding is about a rule and
//! nothing waives it. `'!src/infra/**', '**/index.ts'` is a rule that finds imports, whatever its author meant by it. Of
//! `'!src/a/**', '!src/b/**'` nothing is said: an import has two names, of the package or alias it is written as and of the file
//! it leads to, and by them it may be in both.
use std::collections::HashSet;

use eess_kernel::glob::negation;
use eess_kernel::violation::UNSUPPRESSABLE;

use super::bare_folder::{as_folder, as_folder_of_importers, as_scope, meets_importer};
use super::by_text::Told;
use super::{Cond, Context, PathGlob, Rule, Target};
use crate::misread::{as_glob, quoted};
use crate::vacuity::Kind;

/// What a step lets through where any one of its globs matches it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Thing {
    /// An import, of `onlyImportFrom()`; whether it asks of type-only ones too.
    Import { types: bool },
    /// A file that imports the module, of `onlyBeImportedVia()`.
    Importer,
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

/// The names between the slashes of `glob`, or of each glob that its braces make of it. Nothing is made of a glob that is not
/// among those that are let in here, and nothing is told by it.
///
/// Between two slashes those have a plain name, `*` or `**`, or a pair of braces, one in the glob, with plain names in it. A `/`
/// before it all is an absolute path's. It is a list of what is known, for each letter has a meaning of its own beside another: a
/// star after a brace crosses no slash, `{src/,lib/}**`, and one inside a brace may match a dot before a name. In a `!…` a star may
/// be beside letters too ([`starred`]): only of the glob that allows it is asked what it matches.
fn read(glob: &str, negated: bool) -> Vec<Vec<String>> {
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
        plain(name)
            || matches!(name, "*" | "**")
            || (negated && starred(name))
            || (at == 0 && glob.starts_with('/'))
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

/// Whether the step finds an import of the project: then it is no step that finds none, whatever its text says. No `**` holds a
/// line break, and `*` does: `'zod/**', '!zod/*'` finds such a name.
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

/// What to write for a step with `allowed` and the `!…`s that `forbidden` has, always the same: the step without them, and what
/// forbids what they name. An exception to one that the author has beside it is forbidden too then, which is seen, and how to
/// keep one is said where there may be one.
fn to_write(
    thing: Thing,
    preset: bool,
    allowed: &[&str],
    forbidden: &[String],
    excepted: Option<&str>,
) -> String {
    let call = |name: &str, globs: &[&str]| {
        let globs: Vec<String> = globs.iter().map(|glob| quoted(glob)).collect();
        let globs = globs.join(", ");
        if thing == (Thing::Import { types: false }) {
            format!(".{name}WithOptions([{globs}], {{ ignoreTypeImports: true }})")
        } else {
            format!(".{name}({globs})")
        }
    };
    if thing == Thing::Importer {
        // No step forbids a file that imports, so each `!…` has one of its own.
        let name = "onlyBeImportedVia";
        let alone = |glob: &String| call(name, &[&format!("!{glob}")]);
        let steps: Vec<String> = std::iter::once(call(name, allowed))
            .chain(forbidden.iter().map(alone))
            .collect();
        let many = if forbidden.len() == 1 {
            "two".to_string()
        } else {
            steps.len().to_string()
        };
        let keeps = excepted.map(|not| {
            let keeps = call(name, &[not, "<the exception>"]);
            format!(" A step with a \"!\" keeps out all that it names. To let an exception in, write it beside that: {keeps}.")
        });
        return format!(
            "Write {many} steps: {}.{}",
            steps.join(".andShould()"),
            keeps.unwrap_or_default()
        );
    }
    let names: Vec<&str> = forbidden.iter().map(String::as_str).collect();
    let second = call("notImportFrom", &names);
    let steps = if preset {
        format!(
            "Take each glob with a \"!\" out of the preset's options, and write a rule beside it of the same modules, with {second}."
        )
    } else {
        let first = call("onlyImportFrom", allowed);
        format!("Write two steps: {first}.andShould(){second}.")
    };
    let keeps = excepted.map(|not| {
        let keeps = call("onlyImportFrom", &[not, "<the exception>"]);
        format!(
            " The last step forbids all that it names. To keep an exception, write in its place, for each \"!\", {keeps}."
        )
    });
    steps + &keeps.unwrap_or_default()
}

/// What is told of a step with `globs`, by its text alone: the `!…`, the message, and what to write.
fn of_globs(
    context: &Context,
    thing: Thing,
    preset: bool,
    globs: &[String],
) -> Option<(String, String, String)> {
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
    let word = if thing == Thing::Importer {
        "importer"
    } else {
        "import"
    };
    let message = format!(
        "A glob of this rule's {word} condition takes nothing out: an {word} is allowed where any one of the step's globs allows it. Each {word} that {} names is allowed by {}, and it allows every other, so the step can find none. {remedy} {UNSUPPRESSABLE}",
        quoted(&not),
        by.join(" or "),
    );
    Some((not, message, remedy))
}

/// What is told of each `onlyImportFrom()` and `onlyBeImportedVia()` of the rule that can find nothing for a `!…` in it.
///
/// The two presets that have the first write the folder of the rule before the caller's `shared`. Of `shared:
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
        _ => None,
    };
    let found = rule.conds.iter().filter_map(of_a_step);
    let told = found.map(|(glob, message, remedy)| Told {
        glob,
        message,
        remedy: Some(remedy),
    });
    told.collect()
}

#[cfg(test)]
mod tests;
