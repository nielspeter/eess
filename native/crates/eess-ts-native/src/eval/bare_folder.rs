//! A glob of what a module imports that is a folder's own path with no `/**`, or a scope and no package
//! of it (bug 1207). An import leads to a file and has a text, and a folder is neither, so
//! `notImportFrom('src/infra')` is green over every import from that folder.
//!
//! What such a glob matches is as it was. What is told is a rule that passes because of it, and only where
//! nobody can have meant the glob as it is: it starts at the project's folder, by letters, and no import can
//! be written that it finds. `'**/events'` is not asked: it finds `from 'events'`. Nor is anything said of
//! a step that is red, or stricter, when its glob finds nothing, nor where another glob finds the same.
//!
//! `onlyBeImportedVia('!src/old')` is told too (bug 1224). What it asks is the path of a file, which a folder has not, so its `!`
//! lets every importer in. And so are `dependOn('!src/log')`, which any import meets, and a selection by `notImportFrom('!src/log')`, which
//! any import leaves (bug 1282).
use std::collections::HashSet;
use std::path::Path;

use eess_kernel::glob::negation;
use eess_kernel::glob_syntax::globs_beside_the_braces;
use eess_kernel::violation::UNSUPPRESSABLE;

use super::allows_all::{self, Thing};
use super::by_text::{Told, in_its_place, of_the_braces};
use super::{Cond, Context, Pred, Rule, Target, path_glob};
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

/// What is asked of a step's glob: the glob without its `!`, or one that its braces make (bug 1225).
struct Asked<'g> {
    /// The glob as written.
    glob: &'g str,
    pattern: &'g str,
    is_half: bool,
}

impl Asked<'_> {
    /// It as a finding names it.
    fn shown(&self) -> String {
        if self.is_half {
            of_the_braces(self.pattern, self.glob)
        } else {
            quoted(self.glob)
        }
    }
}

/// A step that passes modules or imports over where its globs find nothing.
struct Silent<'r> {
    /// All of its globs, as written.
    all: &'r [String],
    /// What an import, or a file that imports, has that one of them matches: a `!…` that finds nothing is then the silent
    /// one. `None` of a step that forbids what they match, or selects by it.
    passes: Option<Thing>,
    /// What the other steps of its kind find: a rule may say a thing twice in two steps as in one.
    beside: Vec<&'r str>,
    of: &'static str,
}

impl<'r> Silent<'r> {
    /// The globs that find nothing in silence, as written.
    fn asked(&self) -> impl Iterator<Item = &'r str> + use<'r> {
        let allows = self.passes.is_some();
        let all = self.all.iter().map(String::as_str);
        all.filter(move |glob| negation(glob).1 == allows)
    }
    /// What the rule finds with this step and those of its kind, each a pattern with no `!`.
    fn patterns(&self) -> impl Iterator<Item = &'r str> {
        let own = self.asked().map(|glob| negation(glob).0);
        own.chain(self.beside.iter().copied())
    }
    /// Whether its globs are asked of the files that import (`onlyBeImportedVia()`), and not of what is imported.
    fn of_importers(&self) -> bool {
        self.passes == Some(Thing::Importer)
    }
    /// What comes of a glob that no import can meet; `none`: that it finds none, as a step has it that is about what is forbidden or allowed.
    /// Of one of those in braces, that it takes nothing out, for another of them may.
    fn so<'t>(&self, asked: &Asked, none: &'t str) -> &'t str {
        match self.passes {
            Some(Thing::Importer) if asked.is_half => "it keeps no importer out",
            Some(Thing::Importer) => "it lets every importer in",
            Some(Thing::Needed { .. } | Thing::LeftOut { .. }) if asked.is_half => {
                "it takes nothing out"
            }
            Some(Thing::Needed { .. }) => "any import meets it",
            Some(Thing::LeftOut { .. }) => "any import leaves its module out",
            _ => none,
        }
    }
    /// What to do about `asked`, which names `what`, and that as the message has it: to write the first of `ways` with which
    /// the step finds each of `things`; `meets`: whether a pattern matches one. In `onlyImportFrom()` a `!…` beside another
    /// glob takes nothing out, however it is written (bug 1260), so there it is another step that is offered.
    fn remedy(
        &self,
        asked: &Asked,
        ways: &[String],
        what: &str,
        things: &[String],
        meets: impl Fn(&str, &str) -> bool,
    ) -> (Option<String>, String) {
        let finds = |way: &&String| {
            let mut things = things.iter();
            things.all(|thing| self.finds(asked, way, |one| meets(one, thing)))
        };
        if let Some(way) = ways.iter().find(finds) {
            let way = if asked.is_half {
                format!("{}{}", quoted(way), in_its_place(asked.pattern))
            } else {
                let bang = if self.passes.is_some() { "!" } else { "" };
                quoted(&format!("{bang}{way}"))
            };
            let package = if self.of_importers() {
                ""
            } else {
                " If a package is meant, write its name."
            };
            let remedy = format!(
                "To name {what}, write {way} (as it is written in a rule file's string).{package}"
            );
            return (Some(remedy.clone()), remedy);
        }
        // A step that forbids has been asked each way as it is.
        let found = |way: &&String| things.iter().all(|thing| meets(way, thing));
        let Some(way) = ways.iter().find(found) else {
            let none = "It would find none with \"/**\" either.";
            return (None, none.to_string());
        };
        if let Some(thing @ (Thing::Needed { .. } | Thing::LeftOut { .. })) = self.passes {
            let remedy = self.without(asked, way, thing);
            let why = "Its \"!\" takes nothing out with \"/**\" either: another glob matches what it names, and any one is enough.";
            return (Some(remedy.clone()), format!("{why} {remedy}"));
        }
        let (word, step) = if self.of_importers() {
            let step = format!("onlyBeImportedVia({})", quoted(&format!("!{way}")));
            ("importer", step)
        } else {
            ("import", format!("notImportFrom({})", quoted(way)))
        };
        let (out, of_what) = if asked.is_half {
            (
                asked.pattern,
                format!("the braces of {}", quoted(asked.glob)),
            )
        } else {
            (asked.glob, "the step".to_string())
        };
        let remedy = format!(
            "Take {} out of {of_what}, and add .andShould().{step}.",
            quoted(out)
        );
        let why = format!(
            "Its \"!\" takes nothing out with \"/**\" either: an {word} is allowed where any one of the step's globs allows it."
        );
        (Some(remedy.clone()), format!("{why} {remedy}"))
    }
    /// What to write for the step where a `!` takes nothing out ([`allows_all::to_write`]), with `way` in the place of `asked`.
    fn without(&self, asked: &Asked, way: &str, thing: Thing) -> String {
        let all = self.all.iter().map(String::as_str);
        let (negated, allowed): (Vec<&str>, Vec<&str>) = all.partition(|one| negation(one).1);
        let of = |one: &str| {
            let pattern = negation(one).0;
            if one != asked.glob {
                return vec![pattern.to_string()];
            }
            // The others that the braces make are globs of their own beside it.
            let mut halves = globs_beside_the_braces(pattern).unwrap_or_default();
            halves.retain(|half| asked.is_half && half != asked.pattern);
            halves.insert(0, way.to_string());
            halves
        };
        let forbidden: Vec<String> = negated.into_iter().flat_map(of).collect();
        allows_all::to_write(thing, false, &allowed, &forbidden, None)
    }
    /// Whether the step finds a thing with `way`, a pattern, in the place of `asked`; `hits`: whether a pattern matches it.
    fn finds(&self, asked: &Asked, way: &str, hits: impl Fn(&str) -> bool) -> bool {
        if self.passes.is_none() {
            return hits(way);
        }
        !self.all.iter().any(|one| {
            let (pattern, negated) = negation(one);
            let hit = if one == asked.glob {
                // The others that the braces make stay as they are.
                hits(way) || asked.is_half && hits(pattern)
            } else {
                hits(pattern)
            };
            hit != negated
        })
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

/// The globs that `cond` forbids an import by, and whether it lets a type-only import through.
pub(super) fn forbids(cond: &Cond) -> Option<(&[String], bool)> {
    match cond {
        Cond::NotImportFrom {
            globs, ignore_type, ..
        } => Some((globs, *ignore_type)),
        Cond::Rest(RestCond::TypeImportsOnly { globs, .. }) => Some((globs, true)),
        _ => None,
    }
}

/// The steps of the rule that may pass in silence: what is forbidden, and what `onlyImportFrom('!…')` takes
/// out of what is allowed, or `dependOn('!…')` out of what meets it.
fn silent(rule: &Rule) -> Vec<Silent<'_>> {
    fn plain(globs: &[String]) -> impl Iterator<Item = &str> {
        let read = globs.iter().map(|glob| negation(glob));
        read.filter(|(_, negated)| !negated).map(|(glob, _)| glob)
    }
    let mut selected = Vec::new();
    selecting(&rule.preds, true, &mut selected);
    let every: Vec<&str> = selected.iter().flat_map(|globs| plain(globs)).collect();
    let mut found: Vec<Silent> = Vec::new();
    for all in selected {
        found.push(Silent {
            all,
            passes: None,
            beside: every.clone(),
            of: "predicate",
        });
    }
    let mut leaving = Vec::new();
    allows_all::leaving(&rule.preds, &mut leaving);
    for (all, _, thing) in leaving {
        found.push(Silent {
            all,
            passes: Some(thing),
            beside: Vec::new(),
            of: "predicate",
        });
    }
    for cond in &rule.conds {
        found.push(if let Some((all, types_pass)) = forbids(cond) {
            let as_strict = rule.conds.iter().filter_map(forbids);
            let as_strict = as_strict.filter(|(_, pass)| types_pass || !pass);
            Silent {
                all,
                passes: None,
                beside: as_strict.flat_map(|(globs, _)| plain(globs)).collect(),
                of: "condition",
            }
        } else {
            let (all, thing) = match cond {
                Cond::OnlyImportFrom {
                    globs, ignore_type, ..
                } => (
                    globs,
                    Thing::Import {
                        types: !ignore_type,
                    },
                ),
                Cond::DependOn {
                    globs, ignore_type, ..
                } => (
                    globs,
                    Thing::Needed {
                        types: !ignore_type,
                    },
                ),
                Cond::OnlyBeImportedVia { globs, .. } => (globs, Thing::Importer),
                _ => continue,
            };
            Silent {
                all,
                passes: Some(thing),
                beside: Vec::new(),
                of: "condition",
            }
        });
    }
    found
}

/// Whether `name` is written in letters, each what it stands for: what is escaped is one, and braces are a
/// few such names.
pub(super) fn in_letters(name: &str) -> bool {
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
pub(super) fn as_folder(pattern: &str) -> Option<&str> {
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

/// [`as_folder`], of a glob that is asked of files that import. Such a file has its path and no text, so one name alone is a
/// folder's, and so is one behind a star, `**/old`.
pub(super) fn as_folder_of_importers(pattern: &str) -> Option<&str> {
    let folder = pattern.trim_end_matches('/');
    let mut names = folder.split('/');
    let last = names.clone().next_back()?;
    let up = names.any(|name| name == "..");
    (!up && !matches!(last, "" | ".") && in_letters(last)).then_some(folder)
}

/// `pattern` where it is a scope, `@name`, and nothing more.
pub(super) fn as_scope(pattern: &str) -> Option<&str> {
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
    packages(context).any(|name| target.finds(&name))
}

/// The names of the packages that a file of the project may import ([`is_a_package`]), a folder read when it is come to.
pub(super) fn packages(context: &Context) -> impl Iterator<Item = String> {
    let packages = folders_above(context).flat_map(|folder| {
        let installed = packages_in(&folder.join("node_modules"));
        installed.into_iter().chain(packages_asked_for(folder))
    });
    packages.map(|package| imported_name(&package))
}

/// The folders that a file of the project is in or below, each once.
fn folders_above<'p>(context: &Context<'p>) -> impl Iterator<Item = &'p Path> {
    let mut seen = HashSet::new();
    context.project.files.iter().flat_map(move |file| {
        let above = Path::new(&file.path).ancestors();
        let new = above.take_while(|folder| seen.insert(*folder));
        new.collect::<Vec<_>>()
    })
}

/// The name that `package`, one in a `node_modules`, is imported by: the types in `@types/acme__kit` are of `@acme/kit`.
fn imported_name(package: &str) -> String {
    let of = package.strip_prefix("@types/");
    let scoped = of.and_then(|of| of.split_once("__"));
    let name = scoped.map(|(scope, of)| format!("@{scope}/{of}"));
    name.unwrap_or_else(|| of.unwrap_or(package).to_string())
}

/// The name of each package in a `node_modules` where a file of the project looks for one, and whether it is installed there. One
/// that is a link to a folder in no `node_modules`, as a workspace's own is, is its source (bug 1281).
pub(super) fn in_modules(context: &Context) -> impl Iterator<Item = (String, bool)> {
    // The link is followed by no path then, so an import leads to a file in `node_modules`.
    let not_followed = context.project.takes_js.preserve_symlinks;
    folders_above(context).flat_map(move |folder| {
        let modules = folder.join("node_modules");
        let packages = packages_in(&modules).into_iter();
        let packages = packages.filter(|package| !package.starts_with('.'));
        packages.map(move |package| {
            let real = std::fs::canonicalize(modules.join(&package)).unwrap_or_default();
            let installed = not_followed || real.to_string_lossy().contains("/node_modules/");
            (imported_name(&package), installed)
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
    let may_be = |key: &str| target.finds(key) || names.iter().any(|name| takes(key, name));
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
    let named = |text: &str| Target::import(pattern).is_ok_and(|target| target.finds(text));
    let builtin = |name: &str| Target::import(&first).is_ok_and(|target| target.finds(name));
    let shown: Vec<&str> = folders.iter().map(|(_, name)| name.as_str()).collect();
    is_live(context, pattern, &shown)
        || folders.iter().any(|(folder, _)| {
            let from_base = context.world.from_base(folder);
            from_base.is_some_and(|name| named(&name))
        })
        || crate::node_names::bare_names().any(builtin)
        || is_a_package(context, &first)
}

/// What is told of a glob, and the remedy where there is one.
type Said = (String, Option<String>);

/// What is said of `asked` where it is the path of a folder. What it says to write has been tried: the glob with `/**`,
/// or else the folder's own path with it, over a file of each folder.
fn folder(context: &Context, step: &Silent, asked: &Asked) -> Option<Said> {
    let pattern = asked.pattern;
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
    let (remedy, what_to_do) = step.remedy(asked, &ways, "what is in it", &of_each, meets);
    let message = format!(
        "A glob of this rule's import {} names a folder, and an import leads to a file: {} matches the folder {}, which exists, and no file, so {}. {what_to_do} {UNSUPPRESSABLE}",
        step.of,
        asked.shown(),
        quoted(shown),
        step.so(asked, "it finds no import of what is in it"),
    );
    Some((message, remedy))
}

/// Whether `pattern` matches `file` as `onlyBeImportedVia()` reads it: `./src/old/**` and `*/old/**` match no path of a project,
/// though the diagnosis of a glob that is dead reads them from its folder.
pub(super) fn meets_importer(context: &Context, pattern: &str, file: &str) -> bool {
    path_glob(pattern).is_ok_and(|glob| context.matches_path(&glob, file, file))
}

/// What is said of `asked` where it is the path of a folder and is asked of files that import: no file has that path, so its `!`
/// lets each of them in, whatever stands beside it.
fn importers(context: &Context, step: &Silent, asked: &Asked) -> Option<Said> {
    let named = as_folder_of_importers(asked.pattern)?;
    let ground = context.world.ground();
    let mut folders = ground.folders_named(named, &HashSet::new());
    let meets = |one: &str, file: &str| meets_importer(context, one, file);
    let inside = |folder: &str| format!("{folder}/x.ts");
    // A star of the rule matches no name with a dot before it: where the glob with its stars names some of the folders, it is
    // of those.
    let mut way = format!("{named}/**");
    let named_so = |(folder, _): &(String, String)| meets(&way, &inside(folder));
    if folders.iter().any(named_so) {
        folders.retain(named_so);
    } else {
        way = format!("{}/**", as_glob(&folders.first()?.1));
    }
    let (_, shown) = folders.first()?;
    let ways = [way];
    let of_each: Vec<String> = folders.iter().map(|(folder, _)| inside(folder)).collect();
    let (remedy, what_to_do) = step.remedy(asked, &ways, "what is in it", &of_each, meets);
    let message = format!(
        "A glob of this rule's importer {} names a folder, and an importer is a file: {} matches the folder {}, which exists, and no file, so {}. {what_to_do} {UNSUPPRESSABLE}",
        step.of,
        asked.shown(),
        quoted(shown),
        step.so(asked, "it finds none"),
    );
    Some((message, remedy))
}

/// What is said of `asked` where it is a scope alone.
fn scope(context: &Context, step: &Silent, asked: &Asked) -> Option<Said> {
    let pattern = asked.pattern;
    let named = as_scope(pattern)?;
    let package = format!("{named}/x");
    let meets = |one: &str, package: &str| Target::import(one).is_ok_and(|to| to.finds(package));
    if step.patterns().any(|one| meets(one, &package)) || is_live(context, pattern, &[named]) {
        return None;
    }
    let ways = [format!("{named}/**")];
    let (remedy, what_to_do) = step.remedy(asked, &ways, "the packages of it", &[package], meets);
    let message = format!(
        "A glob of this rule's import {} names a scope, and an import names a package of one: no import is written {}, so {}. {what_to_do} {UNSUPPRESSABLE}",
        step.of,
        asked.shown(),
        step.so(asked, "it finds none"),
    );
    Some((message, remedy))
}

/// What is said of `asked`, whichever it is.
fn of_one(context: &Context, step: &Silent, asked: &Asked) -> Option<Said> {
    if step.of_importers() {
        importers(context, step, asked)
    } else if as_scope(asked.pattern).is_some() {
        scope(context, step, asked)
    } else {
        folder(context, step, asked)
    }
}

/// What is told of the rule's globs that are a folder or a scope and nothing more, once for each text.
///
/// Nothing of `layeredArchitecture()`'s `restrictedPackages`: it makes a rule of each package, so of
/// `['@acme', '@acme/**']` the first rule does not know that the second says it.
pub(super) fn of(rule: &Rule, context: &Context) -> Vec<Told> {
    if rule.named.as_deref() == Some(crate::presets::RESTRICTED_PACKAGES) {
        return Vec::new();
    }
    let mut said = HashSet::new();
    let mut told = Vec::new();
    for step in silent(rule) {
        let word = step.passes.as_ref().map(std::mem::discriminant);
        for glob in step.asked() {
            if said.contains(&(word, glob)) {
                continue;
            }
            let of = |pattern: &str, is_half: bool| {
                let asked = Asked {
                    glob,
                    pattern,
                    is_half,
                };
                of_one(context, &step, &asked)
            };
            let pattern = negation(glob).0;
            let halves = globs_beside_the_braces(pattern).unwrap_or_default();
            // As one text where each of them is such a path: `{src/inf*,*/old}` only looks like one.
            let is_path = |half: &String| {
                if step.of_importers() {
                    as_folder_of_importers(half).is_some()
                } else {
                    as_folder(half).or(as_scope(half)).is_some()
                }
            };
            let whole = if halves.iter().all(is_path) {
                of(pattern, false)
            } else {
                None
            };
            let mut found = Vec::from_iter(whole);
            // Alive by one of the globs that its braces make, it may have another that is a folder.
            if found.is_empty() {
                found.extend(halves.iter().filter_map(|half| of(half, true)));
            }
            if !found.is_empty() {
                said.insert((word, glob));
            }
            told.extend(found.into_iter().map(|(message, remedy)| Told {
                glob: glob.to_string(),
                message,
                remedy,
            }));
        }
    }
    told
}

#[cfg(test)]
mod tests;
