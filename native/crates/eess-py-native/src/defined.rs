//! What is wrong with a dotted name that a rule asks for (`notCall`, `notRead`, `haveDecorator`; plan 0686, task 39):
//! one that names nothing can match nothing, so the rule that asks for it passes for ever. A name is asked of as far as
//! its first part past its module, and under a class as far as the class's source says what an object of it has
//! ([`crate::classes`]): a rule that asks for that passes over each object (bug 0898).
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::bindings::{OF_EVERY_MODULE, is_set_elsewhere, is_symbol};
use crate::classes::{Under, under_a_class};
use crate::facts::{Facts, Reference};
use crate::imports::Fault;
use crate::modules::Modules;
use crate::names::prefixes;
use crate::project::Read;
use crate::resolve::{Found, ModuleOrigin, Order, first_name};
use crate::scopes::Scope;

/// A step's name, and what it may be.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Wanted<'r> {
    pub step: &'r str,
    pub name: &'r str,
    /// Whether it is called, as no module is.
    pub called: bool,
    /// Whether it may be a module's own name as it is written there (`name.setter`).
    pub as_written: bool,
    /// Whether the rule declares that it names nothing (`.expectMissing()`).
    pub missing: bool,
}

/// Whether a name names something.
enum Is {
    /// What it is, as an expired declaration says it.
    There(String),
    /// Why it names nothing.
    Nowhere(String),
    /// What an object has, as a rule says it: found on none.
    OfAnObject(String),
    /// Why that is not known, and what would say it.
    Unknown(String),
    /// Not known, and nothing to say of it: what its module holds is in no source.
    Unsaid,
}

/// What is wrong with the name `wanted`, if anything: a name that is not known to be there is a cause only where what
/// may serve its module is not read, as a `modulesNamed`'s is.
pub(crate) fn fault(wanted: Wanted<'_>, modules: &Modules<'_>) -> Option<Fault> {
    let Wanted { step, name, .. } = wanted;
    match (is_there(wanted, modules), wanted.missing) {
        (Is::Nowhere(why), false) => Some(Fault::Dead {
            message: format!("{step}('{name}') names nothing: {why}"),
            fix: format!(
                "Correct the name; where no environment is meant to hold it, declare it with .expectMissing('{name}')."
            ),
        }),
        (Is::OfAnObject(what), false) => Some(Fault::Dead {
            message: format!(
                "{step}('{name}') passes over every object: `{name}` is {what}, and eess-py does not follow which class an object is of"
            ),
            fix: format!(
                "Name an object that a module binds, by that module (`app.db.session.commit`), or take '{name}' out: no rule of eess-py asks it of every object."
            ),
        }),
        (Is::OfAnObject(what), true) => Some(Fault::Expired(format!(
            ".expectMissing('{name}') has expired: `{name}` is {what}."
        ))),
        (Is::Unknown(why), false) => Some(Fault::Open(format!(
            "whether the target {step}('{name}') names anything is not known: {why}, or declare it with .expectMissing('{name}')"
        ))),
        (Is::There(what), true) => Some(Fault::Expired(format!(
            ".expectMissing('{name}') has expired: `{name}` is {what}."
        ))),
        _ => None,
    }
}

fn is_there(wanted: Wanted<'_>, modules: &Modules<'_>) -> Is {
    let name = wanted.name;
    let builtin = name.strip_prefix("builtins.").unwrap_or(name);
    let known = &modules.resolver.environment().builtin_names;
    let first = first_name(builtin);
    // A module of the project of the name hides no builtin from another's code, but a dotted name of it is the module's.
    let of_a_module = builtin.contains('.') && modules.find_named(&first) != Found::NotFound;
    if known.contains(&first) && !of_a_module {
        return Is::There("a builtin".to_owned());
    }
    let mut declined = None;
    for module in prefixes(name) {
        match modules.find_named(module) {
            Found::NotFound => {}
            Found::Declined { reason, by } => {
                declined = declined.or_else(|| Some(reason.why(module, &by)));
            }
            found => return of_the_module(wanted, module, &found, modules),
        }
    }
    if wanted.as_written && is_bound_somewhere(&first, modules) {
        return Is::There("a name of the project's".to_owned());
    }
    match declined {
        Some(why) => Is::Unknown(why),
        None if name.contains('.') => {
            let module = name.rsplit_once('.').map_or(name, |(module, _)| module);
            Is::Nowhere(format!(
                "no root and no folder of the environment's path holds `{module}`"
            ))
        }
        None => Is::Nowhere(format!("`{name}` is no builtin, and no module is named so")),
    }
}

/// What the longest module `module` of the name says of the rest of it.
fn of_the_module(wanted: Wanted<'_>, module: &str, found: &Found, modules: &Modules<'_>) -> Is {
    let inside = wanted.name[module.len()..].trim_start_matches('.');
    // What the standard library's hold, the interpreter says: much of it is compiled, or put together as it runs.
    let of_python = is_of_python(module, found, modules);
    let said = modules.named_stdlib_modules;
    // One under a module that cannot be imported cannot be either.
    let over = prefixes(module).find(|over| said.get(*over) == Some(&None));
    let module_or_over = over.unwrap_or(module);
    match said.get(module_or_over).filter(|_| of_python) {
        Some(None) => {
            return Is::Nowhere(format!(
                "`{module_or_over}` is a module of the standard library that this Python cannot import, as one of another platform"
            ));
        }
        None if of_python && !inside.is_empty() => {
            return Is::Unknown(format!(
                "the environment does not say what `{module}` holds (`named_stdlib_modules`)"
            ));
        }
        _ => {}
    }
    let Some(first) = inside.split('.').next().filter(|first| !first.is_empty()) else {
        return if wanted.called {
            Is::Nowhere(format!(
                "`{module}` is a module, which nothing calls; name what it defines (`{module}.…`)"
            ))
        } else {
            Is::There(format!("the module `{module}`"))
        };
    };
    if let Some(why) = bound_on_some_ways(module, found, first, modules) {
        return Is::Unknown(why);
    }
    let (class, attribute) = wanted.name.rsplit_once('.').unwrap_or_default();
    match under_a_class(module, found, inside, modules) {
        Some(Under::OfAnObject(what)) => {
            return Is::OfAnObject(format!("{} of `{class}`'s objects", what.shown()));
        }
        Some(Under::Nothing) => {
            return Is::Nowhere(format!("the source of `{class}` gives it no `{attribute}`"));
        }
        None => {}
    }
    match holds(module, found, first, modules, &mut BTreeSet::new()) {
        Some(true) => Is::There(format!("`{module}`'s `{first}`")),
        Some(false) => Is::Nowhere(format!("`{module}` binds no `{first}`")),
        None => Is::Unsaid,
    }
}

/// Why it is not known whether the module `module`, found as `found`, binds `first`: its own statements bind it only on some ways
/// through it, under a condition, by an import that may fail, or taken away again (bug 0848, by bug 0840's reading). A name a
/// function's `global` or a `:=` sets is read as bound. Of the project's modules only.
fn bound_on_some_ways(
    module: &str,
    found: &Found,
    first: &str,
    modules: &Modules<'_>,
) -> Option<String> {
    let Found::File { path, .. } = found else {
        return None;
    };
    // Installed code is not asked: a name it binds under a condition is there, or its module does not say.
    if modules.resolver.origin_of(found) != Some(ModuleOrigin::Project) {
        return None;
    }
    let facts = modules.any_facts_at(path)?;
    let some_ways = is_symbol(&facts, first)
        && !is_set_elsewhere(&facts, first)
        && !modules.binds_on_every_way(path, first, crate::bindings::Asked::default());
    some_ways.then(|| format!("`{module}` binds `{first}` only on some ways through it"))
}

/// Whether the module `module`, found as `found`, is the standard library's, and not one of the project's by its name.
fn is_of_python(module: &str, found: &Found, modules: &Modules<'_>) -> bool {
    let of_python = modules.resolver.origin_of(found) == Some(ModuleOrigin::Stdlib);
    let names = &modules.resolver.environment().stdlib_module_names;
    of_python && names.contains(&first_name(module))
}

/// Whether the module `module`, found as `found`, binds the name `first`, where its source or the interpreter says. The
/// modules it takes `*` from wait on the heap, for a chain of them can be of any length.
pub(crate) fn holds(
    module: &str,
    found: &Found,
    first: &str,
    modules: &Modules<'_>,
    met: &mut BTreeSet<PathBuf>,
) -> Option<bool> {
    let mut waiting: Vec<Holding> = Vec::new();
    let mut given = match holding(module, found, first, modules, met) {
        Held::Said(said) => return said,
        Held::Stars(holding) => {
            waiting.push(holding);
            None
        }
    };
    while let Some(top) = waiting.last_mut() {
        let next = match given.take() {
            // One that the module takes from another decides, but where its name is private.
            Some(Some(true)) if !first.starts_with('_') => Next::Done(Some(true)),
            Some(child) => {
                top.known &= child.is_some();
                Next::Ask
            }
            None => Next::Ask,
        };
        let next = match (next, top.stars.get(top.next).cloned()) {
            (Next::Ask, None) => {
                // A module of it that something loads is a name of it too.
                let module_of_it = modules.find_named(&format!("{}.{first}", top.module));
                let loaded = !matches!(module_of_it, Found::NotFound | Found::Declined { .. });
                Next::Done(if loaded {
                    Some(true)
                } else {
                    top.known.then_some(false)
                })
            }
            (Next::Ask, Some((from, found))) => {
                top.next += 1;
                match (&found, from) {
                    // Of a module that only another platform has, as `os` takes them of `nt`.
                    (Found::Stdlib, _) => Next::Given(Some(false)),
                    (_, None) => Next::Given(None),
                    (found, Some(from)) => match holding(&from, found, first, modules, met) {
                        Held::Said(said) => Next::Given(said),
                        Held::Stars(holding) => Next::Push(holding),
                    },
                }
            }
            (next, _) => next,
        };
        match next {
            Next::Done(said) => {
                waiting.pop();
                given = Some(said);
            }
            Next::Given(said) => given = Some(said),
            Next::Push(holding) => waiting.push(holding),
            Next::Ask => {}
        }
    }
    given.flatten()
}

/// A module whose `*` imports are asked whether one binds a name.
struct Holding {
    module: String,
    stars: Vec<(Option<String>, Found)>,
    next: usize,
    /// Whether all that may bind it is read so far.
    known: bool,
}

/// What the module on top does next.
enum Next {
    Ask,
    Given(Option<bool>),
    Push(Holding),
    Done(Option<bool>),
}

/// What a module says before its `*` imports are asked, or the `*` imports to ask.
enum Held {
    Said(Option<bool>),
    Stars(Holding),
}

fn holding(
    module: &str,
    found: &Found,
    first: &str,
    modules: &Modules<'_>,
    met: &mut BTreeSet<PathBuf>,
) -> Held {
    if OF_EVERY_MODULE.contains(&first) {
        return Held::Said(Some(true));
    }
    if is_of_python(module, found, modules)
        && let Some(Some(names)) = modules.named_stdlib_modules.get(module)
    {
        return Held::Said(Some(names.contains(first)));
    }
    // A folder binds nothing: what is no module of it is not there.
    if matches!(found, Found::Namespace { .. }) {
        return Held::Said(Some(false));
    }
    let Some(path) = source(module, found, modules) else {
        return Held::Said(None);
    };
    if !met.insert(path.clone()) {
        // Modules that take all of each other: this one is asked of already.
        return Held::Said(Some(false));
    }
    let Some(facts) = modules.any_facts_at(&path) else {
        return Held::Said(None);
    };
    if is_symbol(&facts, first) || is_set_elsewhere(&facts, first) {
        return Held::Said(Some(true));
    }
    let is_init = is_init(&path);
    let stars = facts
        .imports
        .iter()
        .filter(|import| import.name.as_deref() == Some("*"));
    let stars = stars.map(|star| {
        let resolution = modules.resolve_in_it((module, is_init), star, Order::default());
        (resolution.module, resolution.found)
    });
    Held::Stars(Holding {
        module: module.to_owned(),
        stars: stars.collect(),
        next: 0,
        known: !is_symbol(&facts, "__getattr__") && !may_add(&facts),
    })
}

/// Where the source of the module `module`, found as `found`, is: one that Python holds frozen is read from its file, where a
/// folder has it.
pub(crate) fn source(module: &str, found: &Found, modules: &Modules<'_>) -> Option<PathBuf> {
    match found {
        Found::File { path, .. } => Some(path.clone()),
        _ => modules.resolver.source_of(module),
    }
}

pub(crate) fn is_init(path: &Path) -> bool {
    path.file_stem().is_some_and(|stem| stem == "__init__")
}

/// Whether a module may give itself names that nothing in it writes, by Python's data model, where a module's names are its
/// `__dict__`: by that dictionary as a whole (`globals()`, and `locals()` and `vars()` at its top); by code it runs (`exec`,
/// `eval`); by a frame's (`sys._getframe`, `inspect.currentframe`); by the module object itself, as `sys.modules`,
/// `importlib.import_module` and `__import__` give it, which `setattr`, `__dict__`, a new `__class__` or another object in its
/// place then change; or by `enum`'s way of giving a module the members of an enumeration (`ssl`, `signal`). The module
/// importing itself by its name, the last way to the object, is asked where the name is known (`what_from_takes`, bug 0842).
///
/// It is read with the module's facts ([`Facts::may_add`]) and only looked up here, for every import of a module and every name
/// asked of one turns on it (bug 0876).
pub(crate) fn may_add(facts: &Facts) -> bool {
    facts.may_add
}

#[cfg(test)]
thread_local! {
    /// How many times the reads of a module were looked at on this thread for what it may give itself (bug 0876).
    pub(crate) static READS_LOOKED_AT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// What [`may_add`] says of the module whose reads are `references`, all of them looked at.
pub(crate) fn may_add_by(references: &[Reference]) -> bool {
    #[cfg(test)]
    READS_LOOKED_AT.with(|looked| looked.set(looked.get() + 1));
    let converts = |read: &Reference| {
        let last = read.parts.last().map(String::as_str);
        matches!(last, Some("_convert_" | "_convert"))
    };
    if references.iter().any(converts) {
        return true;
    }
    let by = [
        "globals",
        "locals",
        "vars",
        "exec",
        "eval",
        "setattr",
        "sys.modules",
        "sys._getframe",
        "inspect.currentframe",
        "importlib.import_module",
        "__import__",
    ];
    references.iter().any(|read| {
        let names = read.resolved.qualified.as_deref().unwrap_or_default();
        let names = names.strip_prefix("builtins.").unwrap_or(names);
        by.iter().any(|by| {
            let rest = names.strip_prefix(by);
            rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
        })
    })
}

/// Whether some module of the project binds `name`, at any depth.
fn is_bound_somewhere(name: &str, modules: &Modules<'_>) -> bool {
    fn binds(scope: &Scope, name: &str) -> bool {
        let here = scope.symbols.iter().any(|symbol| {
            let bound = |flag: &&str| matches!(*flag, "assigned" | "imported" | "parameter");
            symbol.name == name && symbol.flags.iter().any(bound)
        });
        here || scope.children.iter().any(|inner| binds(inner, name))
    }
    modules.project.files.iter().any(|file| match &file.read {
        Read::Facts(facts) => binds(&facts.scopes, name),
        // What it binds is not read, and the file says so itself.
        _ => true,
    })
}
