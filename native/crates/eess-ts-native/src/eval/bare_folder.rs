//! A glob of what a module imports that is a folder's own path with no `/**`, or a scope and no package
//! of it (bug 1207). An import leads to a file and has a text, and a folder is neither, so
//! `notImportFrom('src/infra')` is green over every import from that folder.
//!
//! What such a glob matches is as it was. What is told is a rule that passes because of it, and only where
//! nobody can have meant the glob as it is: it starts at the project's folder, by letters, and no import can
//! be written that it finds. `'**/events'` is not asked: it finds `from 'events'`. Nor is anything said of
//! a step that is red, or stricter, when its glob finds nothing, nor where another glob finds the same.
use std::collections::HashSet;
use std::path::Path;

use eess_kernel::glob::negation;
use eess_kernel::violation::UNSUPPRESSABLE;

use super::by_text::Told;
use super::{Cond, Context, Pred, Rule, Target};
use crate::eval_rest::RestCond;
use crate::misread::{as_glob, quoted};
use crate::vacuity::Kind;

/// What a glob is that is no path of letters: a set of them.
const SYNTAX: [char; 4] = ['*', '?', '[', '('];

/// The modules of Node that are imported by a name with no `node:` before it. Node gives none added since
/// such a name (`node:test`), so the list is closed.
const BUILTIN: [&str; 42] = [
    "assert",
    "async_hooks",
    "buffer",
    "child_process",
    "cluster",
    "console",
    "constants",
    "crypto",
    "dgram",
    "diagnostics_channel",
    "dns",
    "domain",
    "events",
    "fs",
    "http",
    "http2",
    "https",
    "inspector",
    "module",
    "net",
    "os",
    "path",
    "perf_hooks",
    "process",
    "punycode",
    "querystring",
    "readline",
    "repl",
    "stream",
    "string_decoder",
    "sys",
    "timers",
    "tls",
    "trace_events",
    "tty",
    "url",
    "util",
    "v8",
    "vm",
    "wasi",
    "worker_threads",
    "zlib",
];

/// A step that passes modules or imports over where its globs find nothing.
struct Silent<'r> {
    /// All of its globs, as written.
    all: &'r [String],
    /// Whether it lets through what one of them matches (`onlyImportFrom()`): a `!…` that finds nothing is
    /// then the silent one.
    allows: bool,
    /// What the other steps of its kind find: a rule may say a thing twice in two steps as in one.
    beside: Vec<&'r str>,
    of: &'static str,
}

impl<'r> Silent<'r> {
    /// The globs that find nothing in silence, as written.
    fn asked(&self) -> impl Iterator<Item = &'r str> + use<'r> {
        let allows = self.allows;
        let all = self.all.iter().map(String::as_str);
        all.filter(move |glob| negation(glob).1 == allows)
    }
    /// What the rule finds with this step and those of its kind, each a pattern with no `!`.
    fn patterns(&self) -> impl Iterator<Item = &'r str> {
        let own = self.asked().map(|glob| negation(glob).0);
        own.chain(self.beside.iter().copied())
    }
    /// What is said where no glob that names the folder or the scope is found by the step.
    fn no_way(&self) -> &'static str {
        if self.allows {
            "Its \"!\" takes nothing out with \"/**\" either: an import is allowed where any one of the step's globs allows it."
        } else {
            "It would find none with \"/**\" either."
        }
    }
    /// Whether the step finds a thing with `way` in the place of `glob`; `hits`: whether a pattern matches it.
    fn finds(&self, glob: &str, way: &str, hits: impl Fn(&str) -> bool) -> bool {
        if !self.allows {
            return hits(way);
        }
        let mut read = self
            .all
            .iter()
            .map(|one| if one == glob { way } else { one });
        !read.any(|one| {
            let (pattern, negated) = negation(one);
            hits(pattern) != negated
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
    for all in selected {
        found.push(Silent {
            all,
            allows: false,
            beside: every.clone(),
            of: "predicate",
        });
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
        found.push(if let Some((all, types_pass)) = forbids(cond) {
            let as_strict = rule.conds.iter().filter_map(forbids);
            let as_strict = as_strict.filter(|(_, pass)| types_pass || !pass);
            Silent {
                all,
                allows: false,
                beside: as_strict.flat_map(|(globs, _)| plain(globs)).collect(),
                of: "condition",
            }
        } else if let Cond::OnlyImportFrom { globs, .. } = cond {
            Silent {
                all: globs,
                allows: true,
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
/// up (`../x`) is asked by the text of an import (bug 1181), and one that ends in dots is bug 1194's.
fn as_folder(pattern: &str) -> Option<&str> {
    let folder = pattern.trim_end_matches('/');
    if !folder.contains('/') && folder.len() == pattern.len() {
        return None;
    }
    let mut names = folder.split('/');
    let last = names.clone().next_back()?;
    if matches!(last, "" | ".") || names.clone().any(|name| name == "..") {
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

/// Whether a name that `glob` stands for may be written through `key`, one of the tsconfig's `paths` with a `*`.
/// Of a glob that is a set, the part before its first pattern is asked.
fn takes(key: &str, glob: &str) -> bool {
    let Some((before, after)) = key.split_once('*') else {
        return false;
    };
    if let Some(end) = glob.find(['*', '?', '[', '(', '{', '\\']) {
        let head = &glob[..end];
        return head.starts_with(before) || before.starts_with(head);
    }
    glob.len() >= before.len() + after.len() && glob.starts_with(before) && glob.ends_with(after)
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

/// Whether a package that `first` matches is installed for a file of the project: in a `node_modules` beside or
/// above one, where Node looks.
fn is_installed(context: &Context, first: &str) -> bool {
    let Ok(target) = Target::import(first) else {
        return true;
    };
    let named = |name: &str| target.target(None, Some(name)).is_some();
    let names = |folder: &Path| {
        let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
        entries
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect::<Vec<String>>()
    };
    let holds = |modules: &Path| {
        names(modules).into_iter().any(|name| match name.as_str() {
            // The types of a package that is imported by its own name: `@types/acme__kit` is `@acme/kit`.
            "@types" => names(&modules.join(&name)).iter().any(|of| {
                let scoped = of.split_once("__");
                named(&scoped.map_or_else(|| of.clone(), |(scope, of)| format!("@{scope}/{of}")))
            }),
            _ if name.starts_with('@') => {
                let mut scoped = names(&modules.join(&name)).into_iter();
                scoped.any(|package| named(&format!("{name}/{package}")))
            }
            _ => named(&name),
        })
    };
    let mut seen = HashSet::new();
    let files = context.project.files.iter().map(|file| file.path.as_str());
    let roots = context.project.roots.iter().map(String::as_str);
    files.chain(roots).any(|path| {
        let above = Path::new(path).ancestors();
        let mut new = above.take_while(|folder| seen.insert(*folder));
        new.any(|folder| holds(&folder.join("node_modules")))
    })
}

/// Whether `pattern` finds an import of the project, or would find one that may be written, by the tsconfig's
/// `paths` or by a module that is declared.
fn is_live(context: &Context, pattern: &str) -> bool {
    let Ok(target) = Target::import(pattern) else {
        return true;
    };
    let one = std::slice::from_ref(&target);
    let written = pattern.trim_start_matches("./").trim_end_matches('/');
    context.project.files.iter().any(|file| {
        let mut edges = file.edges.iter();
        edges.any(|edge| context.target(&file.path, edge, one).is_some())
    }) || {
        let keys = context.world.paths_keys();
        let mut keys = keys.iter();
        keys.any(|key| takes(key, written) || target.target(None, Some(key)).is_some())
    } || declared_modules(context).any(|name| target.target(None, Some(name)).is_some())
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
    let builtin = |name: &&str| {
        Target::import(&first).is_ok_and(|target| target.target(None, Some(name)).is_some())
    };
    is_live(context, pattern)
        || folders.iter().any(|(folder, _)| {
            let from_base = context.world.from_base(folder);
            from_base.is_some_and(|name| named(&name))
        })
        || BUILTIN.iter().any(builtin)
        || is_installed(context, &first)
}

/// What is told of a glob, and the remedy where there is one.
type Said = (String, Option<String>);

/// The remedy that names `way`, as a rule file's string holds it.
fn write(what: &str, way: &str) -> String {
    format!(
        "To name {what}, write {} (as it is written in a rule file's string). If a package is meant, write its name.",
        quoted(way)
    )
}

/// What is said of `glob` where it is the path of a folder. The glob to write is one that has been tried: with it
/// the step finds a file of each folder. Where neither the glob with `/**` nor the folder's own path does, none is
/// offered.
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
        inside.peek().is_none() || !inside.all(found)
    })?;
    let bites = |way: &String| {
        folders.iter().all(|(folder, _)| {
            let inside = ground.files_in(folder, &paths).next();
            let file = inside.map_or_else(|| format!("{folder}/x.ts"), str::to_string);
            step.finds(glob, way, |one| ground.matcher(one, Kind::Other)(&file))
        })
    };
    let bang = &glob[..glob.len() - pattern.len()];
    let as_written = format!("{bang}{named}/**");
    let by_path = format!("{bang}{}/**", as_glob(shown));
    let mut ways = [as_written, by_path].into_iter();
    let remedy = ways.find(bites).map(|way| write("what is in it", &way));
    let of = step.of;
    let message = format!(
        "A glob of this rule's import {of} names a folder, and an import leads to a file: {} matches the folder {}, which exists, and no file, so it finds no import of what is in it. {} {UNSUPPRESSABLE}",
        quoted(glob),
        quoted(shown),
        remedy.as_deref().unwrap_or_else(|| step.no_way()),
    );
    Some((message, remedy))
}

/// What is said of `glob` where it is a scope alone.
fn scope(context: &Context, step: &Silent, glob: &str) -> Option<Said> {
    let (pattern, _) = negation(glob);
    let named = as_scope(pattern)?;
    let package = format!("{named}/x");
    let finds =
        |one: &str| Target::import(one).is_ok_and(|to| to.target(None, Some(&package)).is_some());
    if step.patterns().any(finds) || is_live(context, pattern) {
        return None;
    }
    let way = format!("{}{named}/**", &glob[..glob.len() - pattern.len()]);
    let remedy = step
        .finds(glob, &way, finds)
        .then(|| write("the packages of it", &way));
    let of = step.of;
    let message = format!(
        "A glob of this rule's import {of} names a scope, and an import names a package of one: no import is written {}, so it finds none. {} {UNSUPPRESSABLE}",
        quoted(glob),
        remedy.as_deref().unwrap_or_else(|| step.no_way()),
    );
    Some((message, remedy))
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
        for glob in step.asked() {
            let found = if as_scope(negation(glob).0).is_some() {
                scope(context, &step, glob)
            } else {
                folder(context, &step, glob)
            };
            if let Some((message, remedy)) = found.filter(|_| said.insert(glob)) {
                told.push(Told {
                    glob: glob.to_string(),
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
