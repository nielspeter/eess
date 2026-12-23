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
struct Statements {
    /// What those made while the module loads load: one in a function has loaded nothing for a read that is made by then.
    loading: Loaded,
    every: Loaded,
    /// By the import's index in the facts.
    bases: BTreeMap<usize, Base>,
}

/// What some import statements load.
#[derive(Default)]
struct Loaded {
    /// Each module by its name, and each package over it: once it is loaded, the package over it has it.
    modules: BTreeSet<String>,
    /// What each `from` import takes of its module: a module of it, or what the package binds by that name.
    taken: BTreeSet<String>,
}

impl Loaded {
    fn add(&mut self, module: &str, taken: Option<&str>) {
        let parts = module.match_indices('.');
        let over = parts.filter_map(|(end, _)| module.get(..end).map(str::to_owned));
        self.modules.extend(over);
        self.modules.insert(module.to_owned());
        self.taken
            .extend(taken.map(|name| format!("{module}.{name}")));
    }
}

/// The reads of the module `facts`, read at `file`, that go through an import of what may be the project's: each that asks for the same
/// once, in the order they stand. `is_later`: whether what is written in a scope runs only later; `made_later`: whether an import is made
/// later, by where it stands or lazily. `ignoring`: whether what runs later is left out.
pub(super) fn through_imports<'f>(
    file: &Path,
    facts: &'f Facts,
    modules: &Modules<'_>,
    (is_later, made_later): (impl Fn(&str) -> bool, impl Fn(&Import) -> bool),
    ignoring: bool,
) -> Vec<Reading<'f>> {
    let statements = Statements::of(file, facts, modules, made_later);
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
        // What the first of those that ask the same by the same imports leads to, the next leads to as well, so it is looked into once.
        if !asked.insert((sure, later, by.clone(), rest)) {
            continue;
        }
        // Where it starts, and the names it takes one after another from there, by each import that binds its first name.
        let bases = by.iter().filter_map(|index| statements.bases.get(index));
        let of = bases.map(|(at, taken)| (at, taken.iter().chain(rest).collect()));
        let of: BTreeSet<(&String, Vec<&String>)> = of.collect();
        let counts_as = of.iter();
        let counts_as =
            counts_as.flat_map(|(at, names)| counting.taken(at, names, (read.line, later)));
        let counts_as: Vec<Import> = counts_as.collect();
        if counts_as.is_empty() {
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

impl Statements {
    fn of(
        file: &Path,
        facts: &Facts,
        modules: &Modules<'_>,
        made_later: impl Fn(&Import) -> bool,
    ) -> Statements {
        let mut statements = Statements {
            loading: Loaded::default(),
            every: Loaded::default(),
            bases: BTreeMap::new(),
        };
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
            statements.every.add(&module, taken);
            if !made_later(import) {
                statements.loading.add(&module, taken);
            }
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
    statements: &'c Statements,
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
    /// module of a package is that module, and the package's too where no statement of the file loads it: it has to be there by then.
    fn taken(&mut self, at: &str, names: &[&String], (line, later): (usize, bool)) -> Vec<Import> {
        let (mut at, mut imports) = (at.to_owned(), Vec::new());
        let statements = self.statements;
        let loaded = match later {
            true => &statements.every,
            false => &statements.loading,
        };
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
            let is_loaded =
                loaded.modules.contains(&to) || !taken.either && loaded.taken.contains(&to);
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
        let (readings, _) = self.modules.readings(self.file, takes);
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
