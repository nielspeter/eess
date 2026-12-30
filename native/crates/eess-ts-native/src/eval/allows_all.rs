//! An `onlyImportFrom()` that can find nothing, for a `!…` in it takes nothing out (bug 1260).
//!
//! An import is allowed where any one of the globs allows it. So the step finds what every `!…` names and no other glob
//! allows, and `'src/**', '!src/infra/**'` finds nothing: `'src/**'` allows all that `'!src/infra/**'` was to take out.
//!
//! **It is told of proof, and of nothing else**, since the finding is about a rule and nothing waives it. That is of a step
//! that no import can be found by, by the text of its globs: another glob allows all that a `!…` names ([`covers`]), or no
//! import has the names of two `!…`s ([`apart`]). `'!src/infra/**', '**/index.ts'` is a rule that finds imports, whatever its
//! author meant by it, and `'src/shared/**', '!src/infra/**'` is one that finds fewer than it reads as: nothing is said.
use std::collections::HashSet;

use eess_kernel::glob::{expand, negation};
use eess_kernel::violation::UNSUPPRESSABLE;

use super::bare_folder::{as_folder, as_scope};
use super::by_text::Told;
use super::{Cond, Context, Rule, Target, targets};
use crate::misread::{as_glob, quoted};
use crate::vacuity::Kind;

/// What a name in a glob is not where it stands for itself alone, or for any one name.
const SYNTAX: [char; 5] = ['(', '[', '{', '?', '\\'];

/// A glob, with no `!`, and the names between the slashes of each that its braces make of it.
struct Read {
    glob: String,
    each: Vec<Vec<String>>,
}

impl Read {
    fn of(glob: String) -> Read {
        // An escape in a glob with braces may be of a brace, and nothing is made of such a glob.
        let unread = glob.contains('\\') && glob.contains('{');
        let made = if unread { Vec::new() } else { expand(&glob) };
        let names = |one: &String| one.split('/').map(str::to_string).collect();
        Read {
            each: made.iter().map(names).collect(),
            glob,
        }
    }
}

/// Whether `glob` matches each name that `of` does: it closes in `/**`, and `of` goes on from what stands before that.
fn covers(glob: &[String], of: &[String]) -> bool {
    let Some((last, above)) = glob.split_last() else {
        return false;
    };
    // `!(x)` before a `/` is read with what comes after it, and `..` is matched by no `**`.
    let plain = |name: &String| !name.contains(['(', '[', '{']);
    last == "**"
        && above.iter().all(plain)
        && of.len() > above.len()
        && of.starts_with(above)
        && !of.iter().any(|name| matches!(name.as_str(), "." | ".."))
}

/// The first place at which `one` and `two` differ, where each is a name written in letters there: no name is matched by both.
fn differ(one: &[String], two: &[String]) -> Option<usize> {
    let one_name =
        |name: &String| !matches!(name.as_str(), "**" | "." | "..") && !name.contains(SYNTAX);
    let letters = |name: &String| one_name(name) && !name.is_empty() && !name.contains('*');
    let at = one.iter().zip(two).position(|(one, two)| one != two)?;
    let aligned = one[..at].iter().all(one_name);
    (aligned && letters(&one[at]) && letters(&two[at])).then_some(at)
}

/// Whether no import is matched by both. One has two names, of the package or alias it is written as and of the file it leads
/// to: `@acme/core` may be `packages/core/src/index.ts`. So of two globs that begin with another name nothing is known, but
/// where each is the name of a package and no more: `zod`, `react`.
fn apart(one: &[String], two: &[String]) -> bool {
    match (differ(one, two), one, two) {
        (Some(0), [one], [two]) => {
            // `fs` is `node:fs` by another name (bug 1240).
            let name = |of: &String| of.strip_prefix("node:").unwrap_or(of).to_string();
            name(one) != name(two)
        }
        (Some(at), ..) => at > 0 && !one[0].contains('*'),
        _ => false,
    }
}

/// Why a step can find nothing.
struct Proof<'r> {
    /// The `!…` that takes nothing out, with no `!`.
    of: &'r Read,
    /// What allows all that it names.
    by: Vec<String>,
    /// Whether that is another glob, and not another `!…`.
    covered: bool,
}

/// Why no import is named by each of `forbidden` and allowed by none of `allowed`.
fn proof<'r>(forbidden: &'r [Read], allowed: &[Read]) -> Option<Proof<'r>> {
    let covered = forbidden.iter().find_map(|of| {
        let covering = |one: &Vec<String>| {
            let mut allowed = allowed.iter();
            allowed.find(|by| by.each.iter().any(|by| covers(by, one)))
        };
        let by: Option<Vec<&Read>> = of.each.iter().map(covering).collect();
        let mut by: Vec<String> = by?.iter().map(|by| by.glob.clone()).collect();
        by.sort_unstable();
        by.dedup();
        (!by.is_empty()).then_some(Proof {
            of,
            by,
            covered: true,
        })
    });
    covered.or_else(|| {
        let mut pairs = forbidden
            .iter()
            .enumerate()
            .flat_map(|(at, one)| forbidden[at + 1..].iter().map(move |two| (one, two)));
        let (one, of) = pairs.find(|(one, two)| {
            let mut each = one.each.iter();
            let read = !one.each.is_empty() && !two.each.is_empty();
            read && each.all(|one| two.each.iter().all(|two| apart(one, two)))
        })?;
        Some(Proof {
            of,
            by: vec![format!("!{}", one.glob)],
            covered: false,
        })
    })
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

/// Whether the step finds an import of the project: then it is no step that finds none, whatever its text says.
fn finds_one(context: &Context, matchers: &[Target]) -> bool {
    context.project.files.iter().any(|file| {
        let mut edges = file.edges.iter();
        edges.any(|edge| context.target(&file.path, edge, matchers).is_none())
    })
}

/// Whether an import of the project is named by `of` and by `forbidden`: by an alias it may be, whatever the two texts
/// say of each other.
fn meets(context: &Context, of: &Read, forbidden: &Read) -> bool {
    let compiled = |of: &Read| targets(std::slice::from_ref(&of.glob));
    let (Ok(of), Ok(forbidden)) = (compiled(of), compiled(forbidden)) else {
        return false;
    };
    context.project.files.iter().any(|file| {
        let named = |edge, by: &[Target]| context.target(&file.path, edge, by).is_some();
        let mut edges = file.edges.iter();
        edges.any(|edge| named(edge, &of) && named(edge, &forbidden))
    })
}

/// The one glob that names what each of `globs` does.
fn as_one(globs: &[&Read]) -> String {
    match globs {
        [one] => one.glob.clone(),
        more => {
            let more: Vec<&str> = more.iter().map(|of| of.glob.as_str()).collect();
            format!("{{{}}}", more.join(","))
        }
    }
}

/// Of `allowed`, each that may be an exception to what `forbidden` names, and is to stay one.
fn exceptions<'r>(context: &Context, forbidden: &Read, allowed: &'r [Read]) -> Vec<&'r str> {
    let any = |of: &Read, holds: &dyn Fn(&[String], &[String]) -> bool| {
        let mut every = forbidden.each.iter();
        every.any(|one| of.each.iter().any(|of| holds(of, one)))
    };
    // `**/*` names all that `**` does.
    let whole = |of: &[String], one: &[String]| {
        let above = of.split_last().filter(|(last, _)| *last == "*");
        covers(of, one) || above.is_some_and(|(_, above)| covers(above, one))
    };
    let elsewhere = |of: &[String], one: &[String]| differ(of, one).is_some();
    let may_meet =
        |of: &Read| any(of, &|of, one| !elsewhere(of, one)) || meets(context, of, forbidden);
    let excepted = allowed.iter().filter(|of| !any(of, &whole) && may_meet(of));
    excepted.map(|of| of.glob.as_str()).collect()
}

/// The steps to write for one in which another glob allows what a `!…` names: `written`, as it is, and the `!…`s by themselves.
/// They are what `notImportFrom()` forbids, or beside each glob that may be an exception to them, which is allowed as it was.
fn steps(
    context: &Context,
    written: &[&str],
    forbidden: &[Read],
    allowed: &[Read],
    types: bool,
) -> (String, Vec<String>) {
    let call = |name: &str, globs: &[&str]| {
        let globs: Vec<String> = globs.iter().map(|glob| quoted(glob)).collect();
        let globs = globs.join(", ");
        if types {
            format!(".{name}({globs})")
        } else {
            format!(".{name}WithOptions([{globs}], {{ ignoreTypeImports: true }})")
        }
    };
    let mut by_exceptions: Vec<(Vec<&str>, Vec<&Read>)> = Vec::new();
    for of in forbidden {
        let excepted = exceptions(context, of, allowed);
        let mut had = by_exceptions.iter_mut();
        match had.find(|(same, _)| *same == excepted) {
            Some((_, more)) => more.push(of),
            None => by_exceptions.push((excepted, vec![of])),
        }
    }
    let more = by_exceptions.iter().map(|(excepted, forbidden)| {
        if excepted.is_empty() {
            let globs: Vec<&str> = forbidden.iter().map(|of| of.glob.as_str()).collect();
            return call("notImportFrom", &globs);
        }
        let not = format!("!{}", as_one(forbidden));
        let globs = std::iter::once(not.as_str()).chain(excepted.iter().copied());
        call("onlyImportFrom", &globs.collect::<Vec<_>>())
    });
    (call("onlyImportFrom", written), more.collect())
}

/// What is told of an `onlyImportFrom()` with `globs`, by its text alone.
fn of_globs(
    context: &Context,
    preset: bool,
    globs: &[String],
    types: bool,
) -> Option<(String, String, String)> {
    let read = globs.iter().map(|glob| (glob.as_str(), negation(glob)));
    let (negated, others): (Vec<_>, Vec<_>) = read.partition(|(_, (_, negated))| *negated);
    let (mut forbidden, mut had): (Vec<Read>, HashSet<String>) = (Vec::new(), HashSet::new());
    for (_, (glob, _)) in &negated {
        let glob = with_stars(context, glob);
        if had.insert(glob.clone()) {
            forbidden.push(Read::of(glob));
        }
    }
    let allowed: Vec<Read> = others
        .iter()
        .map(|(_, (glob, _))| Read::of((*glob).to_string()))
        .collect();
    let found = proof(&forbidden, &allowed)?;
    let remedy = if found.covered {
        let written: Vec<&str> = others.iter().map(|(written, _)| *written).collect();
        let (first, more) = steps(context, &written, &forbidden, &allowed, types);
        let many = match more.len() {
            1 => "two".to_string(),
            more => (more + 1).to_string(),
        };
        let more = more.join(".andShould()");
        if preset {
            format!(
                "Take each glob with a \"!\" out of the preset's options, and write a rule beside it of the same modules, with {more}."
            )
        } else {
            format!("Write {many} steps: {first}.andShould(){more}.")
        }
    } else {
        let one = as_one(&forbidden.iter().collect::<Vec<_>>());
        format!(
            "Write one glob in the place of those with a \"!\": {}.",
            quoted(&format!("!{one}"))
        )
    };
    let by: Vec<String> = found.by.iter().map(|by| quoted(by)).collect();
    let of = format!("!{}", found.of.glob);
    let message = format!(
        "A glob of this rule's import condition takes nothing out: an import is allowed where any one of the step's globs allows it. Each import that {} names is allowed by {}, and it allows every other, so the step can find none. {remedy} {UNSUPPRESSABLE}",
        quoted(&of),
        by.join(" or "),
    );
    Some((of, message, remedy))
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
