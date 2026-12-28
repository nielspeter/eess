//! What the reads of a module import, for the rule against cycles (bug 0979): a read of a name through an import counts as an import
//! of what it reads, made where the read stands. `import lib.db.db` loads `lib.db.db`, and says nothing of a package over the module it is
//! written in, which runs already; `lib.db.db` read there asks that package for the name, which it may not have yet.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::facts::{Facts, Import, ImportKind, Reference};
use crate::imports::import_of;
use crate::modules::{Modules, Takes, Thing};
use crate::resolve::{Order, first_name};
use crate::words::on_one_line;

/// A read of a name through an import.
pub(super) struct Reading<'f> {
    pub line: usize,
    /// Whether it is in a function, so that it is made only when that is called.
    pub later: bool,
    /// As it is written, on one line.
    pub written: String,
    /// The name that the import binds, where something else gives the module that name too.
    pub given: Option<&'f str>,
    /// The imports that bind it, which say where the read starts, each by its index in the facts.
    pub by: Vec<usize>,
    /// The imports it counts as.
    pub counts_as: Vec<Import>,
}

/// Where the read of a name that an import binds starts: a module, and what of it the name is, where it is not the module.
type Base = (String, Option<String>);

/// What the import statements of a module load, and what the names they bind are.
#[derive(Default)]
struct Statements<'f> {
    /// Each module that is loaded, by its name, and each package over it: once it is, the package over it has it. With the imports that
    /// load it.
    modules: BTreeMap<String, Vec<&'f Import>>,
    /// What each `from` import takes of its module: a module of it, or what the package binds by that name.
    taken: BTreeMap<String, Vec<&'f Import>>,
    /// By the import's index in the facts.
    bases: BTreeMap<usize, Base>,
}

/// The reads of the module `facts`, read at `file`, that go through an import of what may be the project's: each that asks for the same
/// once, in the order they stand. `is_later`: whether what is written in a scope runs only later; `ignoring`: whether that is left out.
pub(super) fn through_imports<'f>(
    file: &Path,
    facts: &'f Facts,
    modules: &Modules<'_>,
    is_later: impl Fn(&str) -> bool,
    ignoring: bool,
) -> Vec<Reading<'f>> {
    let statements = Statements::of(file, facts, modules);
    if statements.bases.is_empty() {
        return Vec::new();
    }
    let own = modules.name_of(file).unwrap_or_default();
    let mut counting = Counting {
        file,
        modules,
        statements: &statements,
        own,
        known: BTreeMap::new(),
    };
    let mut asked = BTreeSet::new();
    let mut readings = Vec::new();
    for read in &facts.references {
        // An annotation that Python never evaluates reads nothing, nor does what stands under `if TYPE_CHECKING:`.
        if read.type_checking || read.resolved.lookup.is_none() {
            continue;
        }
        let by = read.resolved.imports.iter().copied();
        let by = by.filter(|index| statements.bases.contains_key(index));
        let by: Vec<usize> = by.collect();
        if by.is_empty() {
            continue;
        }
        let later = is_later(&read.resolved.scope);
        if ignoring && later {
            continue;
        }
        let rest = read.parts.get(1..).unwrap_or_default();
        let sure = is_only_an_import(read);
        // Where it starts, and the names it takes one after another from there, by each import that binds its first name.
        let mut of: BTreeMap<&Base, Vec<&Import>> = BTreeMap::new();
        for index in &by {
            if let (Some(base), Some(import)) =
                (statements.bases.get(index), facts.imports.get(*index))
            {
                of.entry(base).or_default().push(import);
            }
        }
        let mut counts_as = Vec::new();
        for ((at, taken), givers) in of {
            let names: Vec<&String> = taken.iter().chain(rest).collect();
            counts_as.extend(counting.taken(at, &names, read, &givers));
        }
        // What the first of those that ask the same by the same imports leads to, the next leads to as well, so it is looked into once.
        let asks = |import: &Import| (import.module.clone(), import.name.clone());
        let asks: Vec<_> = counts_as.iter().map(asks).collect();
        if asks.is_empty() || !asked.insert((sure, later, by.clone(), asks)) {
            continue;
        }
        readings.push(Reading {
            line: read.line,
            later,
            written: on_one_line(&read.name, &read.parts),
            given: read.parts.first().map(String::as_str).filter(|_| !sure),
            by,
            counts_as,
        });
    }
    readings
}

impl<'f> Statements<'f> {
    fn of(file: &Path, facts: &'f Facts, modules: &Modules<'_>) -> Statements<'f> {
        let mut statements = Statements::default();
        for (index, import) in facts.imports.iter().enumerate() {
            // One for type checking alone never runs.
            if import.context.type_checking {
                continue;
            }
            let located = modules.located(file, import);
            let Some(module) = modules.resolve(file, &located, Order::default()).module else {
                continue;
            };
            let taken = import.name.as_deref().filter(|name| *name != "*");
            statements.add(import, &module, taken);
            // `import a.b` binds `a`, and `import a.b as c` the module `a.b`.
            let base = match (&import.name, &import.asname) {
                (None, None) => first_name(&module),
                _ => module,
            };
            // What is installed, and the standard library, import none of the project's: a read of those is not looked into.
            if modules.is_from_the_project(file, &import_of(&base, import.line)) {
                statements
                    .bases
                    .insert(index, (base, taken.map(str::to_owned)));
            }
        }
        statements
    }

    /// `import`, which loads `module` and takes `taken` of it.
    fn add(&mut self, import: &'f Import, module: &str, taken: Option<&str>) {
        let parts = module.match_indices('.');
        let over = parts.filter_map(|(end, _)| module.get(..end));
        for loaded in over.chain([module]) {
            let by = self.modules.entry(loaded.to_owned()).or_default();
            by.push(import);
        }
        if let Some(name) = taken {
            let by = self.taken.entry(format!("{module}.{name}")).or_default();
            by.push(import);
        }
    }
}

/// Whether each of `givers`, the imports that give a read its name, is one of those of the name `to` in `loads`: the read goes by one of
/// them, which has then been made, wherever it stands.
fn is_given(loads: [&BTreeMap<String, Vec<&Import>>; 2], to: &str, givers: &[&Import]) -> bool {
    let by = loads.map(|names| names.get(to));
    let by = || by.iter().flatten().flat_map(|by| by.iter());
    (givers.iter()).all(|giver| by().any(|import| std::ptr::eq(*import, *giver)))
}

/// Whether one of the imports `by` has always been made before `read`: it stands above it, in the same block or in one around that, or in the
/// body of the `try` whose `else` reads. One in another function, below, or on one way only (under an `if`), may have loaded nothing by then.
fn is_made(by: Option<&Vec<&Import>>, read: &Reference) -> bool {
    let mut by = by.into_iter().flatten().flat_map(|import| &import.made);
    by.any(|made| made.contains(&read.at))
}

/// Whether nothing but its imports gives the first name of `read`: no assignment, and nothing that no name says.
fn is_only_an_import(read: &Reference) -> bool {
    let resolved = &read.resolved;
    resolved.aliases.is_empty() && !resolved.value
}

/// What the reads of one file count as.
struct Counting<'c, 'p> {
    file: &'c Path,
    modules: &'c Modules<'p>,
    statements: &'c Statements<'c>,
    /// The module that reads, whose packages are running while it does, whatever loads them.
    own: String,
    /// What each name of a package that was asked for is.
    known: BTreeMap<String, Taken>,
}

/// What a package has by a name.
#[derive(Clone, Copy)]
struct Taken {
    /// Whether it may be its module of the name.
    is_module: bool,
    /// Whether it may be something else that the package binds, so that a `from` import of it may load no module.
    either: bool,
}

impl Counting<'_, '_> {
    /// Each import that a read of `names`, one after another from the module `at`, counts as. A name of a module is that module's; a
    /// module of a package is that module, and the package's too where no statement has loaded it by then: it has to be there. `givers`: the imports that give the first name.
    fn taken(
        &mut self,
        at: &str,
        names: &[&String],
        read: &Reference,
        givers: &[&Import],
    ) -> Vec<Import> {
        let (mut at, mut imports) = (at.to_owned(), Vec::new());
        let (statements, line) = (self.statements, read.line);
        for name in names {
            let to = format!("{at}.{name}");
            let takes = Import {
                kind: ImportKind::From,
                name: Some((*name).clone()),
                ..import_of(&at, line)
            };
            let known = self.known.get(&to).copied();
            let taken = known.unwrap_or_else(|| self.asked(&to, &takes));
            self.known.insert(to.clone(), taken);
            let is_loaded = is_made(statements.modules.get(&to), read)
                || !taken.either && is_made(statements.taken.get(&to), read)
                || is_given([&statements.modules, &statements.taken], &to, givers);
            if !taken.is_module || !is_loaded {
                imports.push(import_of(&at, line));
            }
            if !taken.is_module {
                break;
            }
            // What a statement has loaded is what its package has by that name, whatever the package bound before. A package over the
            // module that reads is still running, and no statement loads it.
            let is_over = self.own.starts_with(&format!("{to}."));
            if !is_loaded || is_over {
                imports.push(takes);
            }
            at = to;
        }
        imports
    }

    /// What the package has by the name `to`, which `takes` takes of it.
    fn asked(&self, to: &str, takes: &Import) -> Taken {
        // What a module binds takes long to work out, and what no order of the roots finds is no module, whatever binds the name.
        if self.modules.resolver.found_in_any(to).is_empty() {
            return Taken {
                is_module: false,
                either: false,
            };
        }
        let kept = self.modules.readings(self.file, takes);
        let readings = &kept.0;
        let others = readings.iter().filter_map(|named| named.others.first());
        let others: Vec<_> = others.collect();
        let is_module = others
            .iter()
            .any(|other| matches!(other.thing, Thing::Module(_)) && other.takes != Takes::Bound);
        Taken {
            is_module,
            either: others.iter().any(|other| other.takes == Takes::Either),
        }
    }
}
