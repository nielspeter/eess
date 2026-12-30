//! A glob of what a module imports that is a folder's own path with no `/**`, or a scope and no package
//! of it (bug 1207). An import leads to a file and has a text, and a folder is neither, so
//! `notImportFrom('src/infra')` is green over every import from that folder.
//!
//! What such a glob matches is as it was. What is told is a rule that passes because of it, and only where
//! nobody can have meant the glob as it is: it starts at the project's folder, by letters, and no import can
//! be written that it finds. `'**/events'` is not asked: it finds `from 'events'`. Nor is anything said of
//! a step that is red, or stricter, when its glob finds nothing, nor where another glob finds the same.
//!
//! And of a `!…` beside another glob of `onlyImportFrom()`, which keeps out nothing that the other allows (bug 1260).
use std::collections::HashSet;
use std::path::Path;

use eess_kernel::glob::negation;
use eess_kernel::violation::UNSUPPRESSABLE;

use super::by_text::Told;
use super::{Cond, Context, Pred, Rule, Target, under};
use crate::eval_rest::RestCond;
use crate::misread::{as_glob, quoted};
use crate::vacuity::Kind;

/// What a glob is that is no path of letters: a set of them.
const SYNTAX: [char; 4] = ['*', '?', '[', '('];

/// The file that an import of a folder leads to.
const INDEX: [&str; 9] = [
    "index.ts",
    "index.tsx",
    "index.d.ts",
    "index.js",
    "index.jsx",
    "index.mts",
    "index.cts",
    "index.mjs",
    "index.cjs",
];

/// A step that passes modules or imports over where its globs find nothing.
struct Silent<'r> {
    /// Its globs that find nothing in silence, as written: each that it forbids or selects, or each `!…` of `onlyImportFrom()`.
    asked: Vec<&'r str>,
    /// The others of `onlyImportFrom()`, which lets through what one of them matches, and whether it reads no type-only import.
    allows: Option<(Vec<&'r str>, bool)>,
    /// What the other steps of its kind find: a rule may say a thing twice in two steps as in one.
    beside: Vec<&'r str>,
    of: &'static str,
}

impl<'r> Silent<'r> {
    /// A step that finds what `globs` name, and forbids or selects it.
    fn finding(
        globs: impl Iterator<Item = &'r str>,
        beside: Vec<&'r str>,
        of: &'static str,
    ) -> Self {
        Silent {
            asked: globs.filter(|glob| !negation(glob).1).collect(),
            allows: None,
            beside,
            of,
        }
    }
    /// What the rule finds with this step and those of its kind, each a pattern with no `!`.
    fn patterns(&self) -> impl Iterator<Item = &'r str> {
        let own = self.asked.iter().map(|glob| negation(glob).0);
        own.chain(self.beside.iter().copied())
    }
    /// What to do about a glob that names `what`: to write the first of `ways` that finds each of `things`, and that way;
    /// `meets`: whether a pattern matches one.
    fn remedy(
        &self,
        ways: &[String],
        what: &str,
        things: &[String],
        meets: impl Fn(&str, &str) -> bool,
    ) -> (Option<String>, String) {
        let finds = |way: &&String| things.iter().all(|thing| meets(way, thing));
        let Some(way) = ways.iter().find(finds) else {
            let none = "It would find none with \"/**\" either.";
            return (None, none.to_string());
        };
        let bang = if self.allows.is_some() { "!" } else { "" };
        let way = format!("{bang}{way}");
        let to_do = format!(
            "To name {what}, write {} (as it is written in a rule file's string). If a package is meant, write its name.",
            quoted(&way)
        );
        (Some(way), to_do)
    }
}

/// The predicates in `preds` that select what a module imports, each where a glob that finds nothing
/// leaves modules out: `importFrom(…)`, and not `notImportFrom(…)`, which then keeps more.
fn selecting<'r>(preds: &'r [Pred], keeps: bool, out: &mut Vec<&'r [String]>) {
    for pred in preds {
        match pred {
            Pred::Imports {
                written, negate, ..
            } if *negate != keeps => out.push(written),
            Pred::Not(inner) => selecting(std::slice::from_ref(inner), !keeps, out),
            Pred::And(list) | Pred::Or(list) => selecting(list, keeps, out),
            _ => {}
        }
    }
}

/// The steps of the rule that may pass in silence: what is forbidden, and what `onlyImportFrom('!…')` takes
/// out of what is allowed.
fn silent(rule: &Rule) -> Vec<Silent<'_>> {
    fn plain(globs: &[String]) -> impl Iterator<Item = &str> {
        let read = globs.iter().map(|glob| negation(glob));
        read.filter(|(_, negated)| !negated).map(|(glob, _)| glob)
    }
    let mut selected = Vec::new();
    selecting(&rule.preds, true, &mut selected);
    let every: Vec<&str> = selected.iter().flat_map(|globs| plain(globs)).collect();
    let mut found: Vec<Silent> = Vec::new();
    for globs in selected {
        let globs = globs.iter().map(String::as_str);
        found.push(Silent::finding(globs, every.clone(), "predicate"));
    }
    // Each step that forbids, and whether it lets a type-only import through.
    let forbids = |cond| match cond {
        &Cond::NotImportFrom {
            ref globs,
            ignore_type,
            ..
        } => Some((globs, ignore_type)),
        Cond::Rest(RestCond::TypeImportsOnly { globs, .. }) => Some((globs, true)),
        _ => None,
    };
    for cond in &rule.conds {
        found.push(if let Some((globs, types_pass)) = forbids(cond) {
            let as_strict = rule.conds.iter().filter_map(forbids);
            let as_strict = as_strict.filter(|(_, pass)| types_pass || !pass);
            let as_strict = as_strict.flat_map(|(globs, _)| plain(globs)).collect();
            Silent::finding(globs.iter().map(String::as_str), as_strict, "condition")
        } else if let Cond::OnlyImportFrom {
            globs, ignore_type, ..
        } = cond
        {
            let globs = globs.iter().map(String::as_str);
            let (mut asked, allowed): (Vec<_>, _) = globs.partition(|glob| negation(glob).1);
            let mut had = HashSet::new();
            asked.retain(|glob| had.insert(*glob));
            Silent {
                asked,
                allows: Some((allowed, *ignore_type)),
                beside: Vec::new(),
                of: "condition",
            }
        } else {
            continue;
        });
    }
    found
}

/// Whether `name` is written in letters, each what it stands for: what is escaped is one, and braces are a
/// few such names.
fn in_letters(name: &str) -> bool {
    let mut letters = name.chars();
    while let Some(letter) = letters.next() {
        if letter == '\\' {
            letters.next();
        } else if SYNTAX.contains(&letter) {
            return false;
        }
    }
    true
}

/// `pattern` where it can be a folder's own path from the project's folder, and no more than that: its first
/// and its last name are written in letters. One name alone is a package's, but for a `/` after it. One that goes
/// up (`../x`) is asked by the text of an import (bug 1181).
fn as_folder(pattern: &str) -> Option<&str> {
    let folder = pattern.trim_end_matches('/');
    if !folder.contains('/') && folder.len() == pattern.len() {
        return None;
    }
    let mut names = folder.split('/');
    let last = names.clone().next_back()?;
    if names.clone().any(|name| name == "..") {
        return None;
    }
    let first = names.find(|name| !matches!(*name, "" | "."))?;
    (in_letters(first) && in_letters(last)).then_some(folder)
}

/// `pattern` where it is a scope, `@name`, and nothing more.
fn as_scope(pattern: &str) -> Option<&str> {
    let scope = pattern.trim_end_matches('/');
    let name = scope.strip_prefix('@')?;
    (!name.is_empty() && !name.contains(['/', '{']) && in_letters(name)).then_some(scope)
}

/// Whether an import may be written `name` by `key`, a key of the tsconfig's `paths` or the name in a
/// `declare module`, where that has a `*`.
fn takes(key: &str, name: &str) -> bool {
    let starred = key.split_once('*');
    let rest = starred.and_then(|(before, after)| Some((name.strip_prefix(before)?, after)));
    rest.is_some_and(|(rest, after)| rest.ends_with(after))
}

/// The names of the modules that the project's own files declare: `declare module '@env'`.
fn declared_modules<'p>(context: &Context<'p>) -> impl Iterator<Item = &'p str> {
    let sources = context.project.files.iter().map(|file| &file.facts.source);
    let after = sources.flat_map(|source| source.split("declare module").skip(1));
    after.filter_map(|text| {
        let text = text.trim_start();
        let quote = text.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
        text[1..].split(quote).next()
    })
}

/// The names of the packages in `modules`, a `node_modules`.
fn packages_in(modules: &Path) -> Vec<String> {
    let names = |folder: &Path| -> Vec<String> {
        let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
        entries
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect()
    };
    let each = names(modules).into_iter().flat_map(|name| {
        if name.starts_with('@') {
            let scoped = names(&modules.join(&name)).into_iter();
            scoped.map(|of| format!("{name}/{of}")).collect()
        } else {
            vec![name]
        }
    });
    each.collect()
}

/// The names of the packages that the `package.json` in `folder` asks for: one may be in no `node_modules`, where
/// nothing is installed yet, or by Yarn's Plug'n'Play.
fn packages_asked_for(folder: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(folder.join("package.json")).unwrap_or_default();
    crate::node_names::packages_asked_for(&text)
}

/// Whether a file of the project may import a package that `first` matches: one in a `node_modules` beside or above it,
/// where Node looks, or in a `package.json` there.
fn is_a_package(context: &Context, first: &str) -> bool {
    let Ok(target) = Target::import(first) else {
        return true;
    };
    // The types of a package that is imported by its own name: `@types/acme__kit` is `@acme/kit`.
    let named = |package: String| {
        let of = package.strip_prefix("@types/");
        let scoped = of.and_then(|of| of.split_once("__"));
        let name = scoped.map(|(scope, of)| format!("@{scope}/{of}"));
        let name = name.unwrap_or_else(|| of.unwrap_or(&package).to_string());
        target.target(None, Some(name.as_str())).is_some()
    };
    let mut seen = HashSet::new();
    let mut files = context.project.files.iter();
    files.any(|file| {
        let above = Path::new(&file.path).ancestors();
        let mut new = above.take_while(|folder| seen.insert(*folder));
        new.any(|folder| {
            let installed = packages_in(&folder.join("node_modules"));
            let mut packages = installed.into_iter().chain(packages_asked_for(folder));
            packages.any(named)
        })
    })
}

/// Whether `pattern` finds an import of the project, or would find one that may be written, by the tsconfig's
/// `paths` or by a module that is declared; `names`: what it is the name of.
fn is_live(context: &Context, pattern: &str, names: &[&str]) -> bool {
    let Ok(target) = Target::import(pattern) else {
        return true;
    };
    let one = std::slice::from_ref(&target);
    let may_be = |key: &str| {
        target.target(None, Some(key)).is_some() || names.iter().any(|name| takes(key, name))
    };
    context.project.files.iter().any(|file| {
        let mut edges = file.edges.iter();
        edges.any(|edge| context.target(&file.path, edge, one).is_some())
    }) || {
        let keys = context.world.paths_keys();
        keys.iter().any(|key| may_be(key))
    } || declared_modules(context).any(may_be)
}

/// [`is_live`], of the path of `folders`: by its path from `baseUrl` too, or as the subpath of a package, one that
/// is installed or one of Node's own.
fn is_live_path(context: &Context, pattern: &str, folders: &[(String, String)]) -> bool {
    let mut names = pattern.split('/').filter(|name| !matches!(*name, "" | "."));
    let mut first = names.next().unwrap_or_default().to_string();
    if first.starts_with('@') {
        first = format!("{first}/{}", names.next().unwrap_or("*"));
    }
    let named = |text: &str| {
        Target::import(pattern).is_ok_and(|target| target.target(None, Some(text)).is_some())
    };
    let builtin = |name: &str| {
        Target::import(&first).is_ok_and(|target| target.target(None, Some(name)).is_some())
    };
    let shown: Vec<&str> = folders.iter().map(|(_, name)| name.as_str()).collect();
    is_live(context, pattern, &shown)
        || folders.iter().any(|(folder, _)| {
            let from_base = context.world.from_base(folder);
            from_base.is_some_and(|name| named(&name))
        })
        || crate::node_names::bare_names().any(builtin)
        || is_a_package(context, &first)
}

/// What is told of a glob.
struct Said {
    message: String,
    /// The glob to write in its place, where one was found.
    way: Option<String>,
    to_do: String,
}

/// What is said of `glob` where it is the path of a folder. What it says to write has been tried: the glob with `/**`,
/// or else the folder's own path with it, over a file of each folder.
fn folder(context: &Context, step: &Silent, glob: &str) -> Option<Said> {
    let (pattern, _) = negation(glob);
    let named = as_folder(pattern)?;
    let ground = context.world.ground();
    let paths = context.project.files.iter().flat_map(|file| &file.edges);
    let paths: HashSet<&str> = paths.filter_map(|edge| edge.path()).collect();
    let folders = ground.folders_named(named, &paths);
    if folders.is_empty() || is_live_path(context, pattern, &folders) {
        return None;
    }
    let globs = step.patterns();
    let globs: Vec<_> = globs.map(|one| ground.matcher(one, Kind::Other)).collect();
    let found = |file: &str| globs.iter().any(|finds| finds(file));
    let (_, shown) = folders.iter().find(|(folder, _)| {
        let mut inside = ground.files_in(folder, &paths).peekable();
        // The folder's index may be all that is forbidden, with an import past it allowed.
        let mut index = ground.files_in(folder, &paths).filter(|file| {
            let name = file.strip_prefix(folder.as_str()).unwrap_or(file);
            INDEX.contains(&name.trim_start_matches('/'))
        });
        inside.peek().is_none() || !(inside.all(found) || index.any(found))
    })?;
    let of_each = folders.iter().map(|(folder, _)| {
        let inside = ground.files_in(folder, &paths).next();
        inside.map_or_else(|| format!("{folder}/x.ts"), str::to_string)
    });
    let of_each: Vec<String> = of_each.collect();
    let meets = |one: &str, file: &str| ground.matcher(one, Kind::Other)(file);
    let ways = [format!("{named}/**"), format!("{}/**", as_glob(shown))];
    let (way, to_do) = step.remedy(&ways, "what is in it", &of_each, meets);
    let message = format!(
        "A glob of this rule's import {} names a folder, and an import leads to a file: {} matches the folder {}, which exists, and no file, so it finds no import of what is in it. {to_do} {UNSUPPRESSABLE}",
        step.of,
        quoted(glob),
        quoted(shown),
    );
    Some(Said {
        message,
        way,
        to_do,
    })
}

/// What is said of `glob` where it is a scope alone.
fn scope(context: &Context, step: &Silent, glob: &str) -> Option<Said> {
    let (pattern, _) = negation(glob);
    let named = as_scope(pattern)?;
    let package = format!("{named}/x");
    let meets = |one: &str, package: &str| {
        Target::import(one).is_ok_and(|to| to.target(None, Some(package)).is_some())
    };
    if step.patterns().any(|one| meets(one, &package)) || is_live(context, pattern, &[named]) {
        return None;
    }
    let ways = [format!("{named}/**")];
    let (way, to_do) = step.remedy(&ways, "the packages of it", &[package], meets);
    let message = format!(
        "A glob of this rule's import {} names a scope, and an import names a package of one: no import is written {}, so it finds none. {to_do} {UNSUPPRESSABLE}",
        step.of,
        quoted(glob),
    );
    Some(Said {
        message,
        way,
        to_do,
    })
}

/// What is said of `glob`, a folder's own path or a scope.
fn alone(context: &Context, step: &Silent, glob: &str) -> Option<Said> {
    if as_scope(negation(glob).0).is_some() {
        scope(context, step, glob)
    } else {
        folder(context, step, glob)
    }
}

/// Whether `inner` names a part of what `outer` does, and not all of it: `'src/infra/index.ts'` of `'src/infra/**'`. Asked of
/// paths made of each, where a `**` is one name or two.
fn is_a_part(inner: &str, outer: &str) -> bool {
    let holds = |glob: &str, of: &str| {
        let target = Target::import(glob);
        ["x", "x/x"].iter().all(|deep| {
            let path = of.replace("**", deep);
            let target = target.as_ref();
            target.is_ok_and(|to| to.target(None, Some(path.as_str())).is_some())
        })
    };
    holds(outer, inner) && !holds(inner, outer)
}

/// What is told of `onlyImportFrom()` with a `!…` beside another glob: an import that one of them allows is allowed, so
/// `'src/**', '!src/infra/**'` allows every import. What it says to write is two steps, with each folder and scope named as a
/// step that forbids is to name it.
///
/// Nothing where each other glob is a part of what the one `!…` names. `'!src/infra/**', 'src/infra/index.ts'` allows all but that
/// folder, and its index: it is right as it is written.
fn keeps_nothing_out(rule: &Rule, context: &Context, step: &Silent) -> Option<Told> {
    let (allowed, ignore_type) = step.allows.as_ref()?;
    let (first, more) = step.asked.split_first()?;
    let forbidden = step.asked.iter().map(|glob| {
        let glob = negation(glob).0;
        let step = Silent::finding(std::iter::once(glob), Vec::new(), step.of);
        let said = alone(context, &step, glob);
        said.and_then(|said| said.way)
            .unwrap_or_else(|| glob.to_string())
    });
    let forbidden: Vec<String> = forbidden.collect();
    let mut others = allowed.iter().map(|glob| negation(glob).0);
    // `strictBoundaries()` writes a boundary's folder whole, from the disk's root.
    let from_root = |glob: &str| {
        let root = context.root_of(glob);
        let named = root.and_then(|root| under(root, glob));
        named.unwrap_or(glob).to_string()
    };
    let the_one = from_root(&forbidden[0]);
    if more.is_empty() && others.all(|glob| is_a_part(&from_root(glob), &the_one)) {
        return None;
    }
    let call = |name: &str, globs: &mut dyn Iterator<Item = &str>| {
        let globs = globs.map(quoted).collect::<Vec<_>>().join(", ");
        if *ignore_type {
            format!(".{name}WithOptions([{globs}], {{ ignoreTypeImports: true }})")
        } else {
            format!(".{name}({globs})")
        }
    };
    let forbid = call("notImportFrom", &mut forbidden.iter().map(String::as_str));
    let of_a_preset = rule
        .named
        .as_deref()
        .is_some_and(|id| id.starts_with("preset/"));
    let remedy = if of_a_preset {
        format!(
            "Take each glob with a \"!\" out of the preset's options, and write a rule beside it of the same modules, with {forbid}."
        )
    } else if allowed.is_empty() {
        format!("Write {forbid} in the place of the step.")
    } else {
        let only = call("onlyImportFrom", &mut allowed.iter().copied());
        format!("Write two steps: {only}.andShould(){forbid}.")
    };
    let message = format!(
        "A glob of this rule's import {} takes nothing out: an import is allowed where any one of the step's globs allows it. Beside another glob, {} keeps out no import that the other allows, and allows each that it does not name. {remedy} {UNSUPPRESSABLE}",
        step.of,
        quoted(first),
    );
    Some(Told {
        glob: (*first).to_string(),
        message,
        remedy: Some(remedy),
    })
}

/// What is told of the rule's globs that are a folder or a scope and nothing more, once for each text, and of each
/// `onlyImportFrom()` that has a `!…` beside another glob.
///
/// Nothing of `layeredArchitecture()`'s `restrictedPackages`: it makes a rule of each package, so of
/// `['@acme', '@acme/**']` the first rule does not know that the second says it.
pub(super) fn of(rule: &Rule, context: &Context) -> Vec<Told> {
    if rule.named.as_deref() == Some(crate::presets::RESTRICTED_PACKAGES) {
        return Vec::new();
    }
    let mut had = HashSet::new();
    let mut told = Vec::new();
    for step in silent(rule) {
        if let Some(of_the_step) = keeps_nothing_out(rule, context, &step) {
            told.push(of_the_step);
            continue;
        }
        for glob in &step.asked {
            let said = alone(context, &step, glob).filter(|_| had.insert(*glob));
            told.extend(said.map(|said| Told {
                glob: (*glob).to_string(),
                message: said.message,
                remedy: said.way.map(|_| said.to_do),
            }));
        }
    }
    told
}

#[cfg(test)]
mod tests;
