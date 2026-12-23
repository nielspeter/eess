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
    /// Each module by its name, and each package over it: once it is loaded, the package over it has it.
    loaded: BTreeSet<String>,
    /// What each `from` import takes of its module: a module of it, or what the package binds by that name.
    taken: BTreeSet<String>,
    /// By the import's index in the facts.
    bases: BTreeMap<usize, Base>,
}

/// The reads of the module `facts`, read at `file`, that go through an import of what may be the project's: each that asks for the same
/// once, in the order they stand. `later`: whether what is written in a scope is left out, for it runs only later; `lazily`: whether an import is.
pub(super) fn through_imports<'f>(
    file: &Path,
    facts: &'f Facts,
    modules: &Modules<'_>,
    later: impl Fn(&str) -> bool,
    lazily: impl Fn(&Import) -> bool,
) -> Vec<Reading<'f>> {
    let statements = Statements::of(file, facts, modules, lazily);
    if statements.bases.is_empty() {
        return Vec::new();
    }
    let own = modules.name_of(file).unwrap_or_default();
    let mut asked = BTreeSet::new();
    let mut readings = Vec::new();
    for read in &facts.references {
        // An annotation that Python never evaluates reads nothing, nor does what stands under `if TYPE_CHECKING:`.
        if read.type_checking || read.resolved.lookup.is_none() {
            continue;
        }
        let of = statements.read_by(read);
        let sure = is_only_an_import(read);
        let by = read.resolved.imports.iter().copied();
        let by = by.filter(|index| statements.bases.contains_key(index));
        let by: Vec<usize> = by.collect();
        if of.is_empty() || later(&read.resolved.scope) {
            continue;
        }
        // What the first of those that ask the same by the same imports leads to, the next leads to as well, so it is looked into once.
        if !asked.insert((sure, by.clone(), read.parts.get(1..))) {
            continue;
        }
        let counts_as = of.iter();
        let counts_as = counts_as.flat_map(|(at, names)| {
            taken(file, modules, &statements, &own, (at, names), read.line)
        });
        let counts_as: Vec<Import> = counts_as.collect();
        if counts_as.is_empty() {
            continue;
        }
        readings.push(Reading {
            line: read.line,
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
        lazily: impl Fn(&Import) -> bool,
    ) -> Statements {
        let mut statements = Statements {
            loaded: BTreeSet::new(),
            taken: BTreeSet::new(),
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
            if !lazily(import) {
                let parts = module.match_indices('.');
                let over = parts.filter_map(|(end, _)| module.get(..end).map(str::to_owned));
                statements.loaded.extend(over);
                statements
                    .taken
                    .extend(taken.map(|name| format!("{module}.{name}")));
                statements.loaded.insert(module.clone());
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

    /// Where `read` starts, and the names it takes one after another from there, by each import that binds its first name.
    fn read_by(&self, read: &Reference) -> BTreeSet<(String, Vec<String>)> {
        let imports = read.resolved.imports.iter();
        let bases = imports.filter_map(|index| self.bases.get(index));
        let rest = read.parts.get(1..).unwrap_or_default();
        let of = bases.map(|(at, taken)| {
            let names = taken.iter().chain(rest);
            (at.clone(), names.cloned().collect())
        });
        of.collect()
    }
}

/// Whether nothing but its imports gives the first name of `read`: no assignment, and nothing that no name says.
fn is_only_an_import(read: &Reference) -> bool {
    let resolved = &read.resolved;
    resolved.aliases.is_empty() && !resolved.value
}

/// Each import that a read of `names`, one after another from the module `at`, counts as. A name of a module is that module's; a module of
/// a package is that module, and the package's too where none of the `statements` loads it: it has to be there by then. `own`:
/// the module that reads, whose packages are running while it does, whatever loads them.
fn taken(
    file: &Path,
    modules: &Modules<'_>,
    statements: &Statements,
    own: &str,
    (at, names): (&str, &[String]),
    line: usize,
) -> Vec<Import> {
    let (mut at, mut imports) = (at.to_owned(), Vec::new());
    for name in names {
        let to = format!("{at}.{name}");
        let takes = Import {
            kind: ImportKind::From,
            name: Some(name.clone()),
            ..import_of(&at, line)
        };
        let (readings, _) = modules.readings(file, &takes);
        let others = readings.iter().filter_map(|named| named.others.first());
        let others: Vec<_> = others.collect();
        let is_module = others
            .iter()
            .any(|other| matches!(other.thing, Thing::Module(_)) && other.takes != Takes::Bound);
        // A `from` import that may take what the package binds may load no module.
        let either = others.iter().any(|other| other.takes == Takes::Either);
        let is_loaded =
            statements.loaded.contains(&to) || !either && statements.taken.contains(&to);
        if !is_module || !is_loaded {
            imports.push(import_of(&at, line));
        }
        if !is_module {
            break;
        }
        let is_over = own.starts_with(&format!("{to}."));
        if !is_loaded || is_over {
            imports.push(takes);
        }
        at = to;
    }
    imports
}
