//! What is wrong with a dotted name that a rule asks for (`notCall`, `notRead`, `haveDecorator`; plan 0686, task 39):
//! one that names nothing can match nothing, so the rule that asks for it passes for ever. A name is asked of as far as
//! its first part past its module; what is in that, no module's source says.
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::bindings::{OF_EVERY_MODULE, is_set_elsewhere, is_symbol};
use crate::facts::{Facts, Reference};
use crate::imports::Fault;
use crate::modules::Modules;
use crate::names::{prefixes, taken_in_the_project};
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
    /// Why that is not known, and what would say it.
    Unknown(String),
    /// Not known, and nothing to say of it: what its module holds is in no source.
    Unsaid,
}

/// Whether the project's modules take the name `wanted` from more others than are followed, under some order of the roots.
fn is_cut(wanted: Wanted<'_>, modules: &Modules<'_>) -> bool {
    let mut orders = modules.resolver.orders_deciding(wanted.name).into_iter();
    orders.any(|order| !taken_in_the_project(wanted.name, order, modules).every)
}

/// What is wrong with the name `wanted`, if anything: a name that is not known to be there is a cause only where what
/// may serve its module is not read, as a `modulesNamed`'s is.
pub(crate) fn fault(wanted: Wanted<'_>, modules: &Modules<'_>) -> Option<Fault> {
    let Wanted { step, name, .. } = wanted;
    let is = match is_there(wanted, modules) {
        Is::There(_) if is_cut(wanted, modules) => Is::Unknown(
            "the project's modules take it from more others than are followed".to_owned(),
        ),
        is => is,
    };
    match (is, wanted.missing) {
        (Is::Nowhere(why), false) => Some(Fault::Dead {
            message: format!("{step}('{name}') names nothing: {why}"),
            fix: format!(
                "Correct the name; where no environment is meant to hold it, declare it with .expectMissing('{name}')."
            ),
        }),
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
        // A host that does not send the builtins' names leaves a name alone.
        None if known.is_empty() => Is::Unsaid,
        None => Is::Nowhere(format!("`{name}` is no builtin, and no module is named so")),
    }
}

/// What the longest module `module` of the name says of the rest of it.
fn of_the_module(wanted: Wanted<'_>, module: &str, found: &Found, modules: &Modules<'_>) -> Is {
    let inside = wanted.name[module.len()..].trim_start_matches('.');
    // What the standard library's hold, the interpreter says: much of it is compiled, or put together as it runs.
    let environment = modules.resolver.environment();
    let of_python = is_of_python(module, found, modules);
    let said = &environment.named_stdlib_modules;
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
    match holds(module, found, first, modules, &mut BTreeSet::new()) {
        Some(true) => Is::There(format!("`{module}`'s `{first}`")),
        Some(false) => Is::Nowhere(format!("`{module}` binds no `{first}`")),
        None => Is::Unsaid,
    }
}

/// Whether the module `module`, found as `found`, is the standard library's, and not one of the project's by its name.
fn is_of_python(module: &str, found: &Found, modules: &Modules<'_>) -> bool {
    let of_python = modules.resolver.origin_of(found) == Some(ModuleOrigin::Stdlib);
    let names = &modules.resolver.environment().stdlib_module_names;
    of_python && names.contains(&first_name(module))
}

/// Whether the module `module`, found as `found`, binds the name `first`, where its source or the interpreter says.
fn holds(
    module: &str,
    found: &Found,
    first: &str,
    modules: &Modules<'_>,
    met: &mut BTreeSet<PathBuf>,
) -> Option<bool> {
    if OF_EVERY_MODULE.contains(&first) {
        return Some(true);
    }
    let environment = modules.resolver.environment();
    if is_of_python(module, found, modules)
        && let Some(Some(names)) = environment.named_stdlib_modules.get(module)
    {
        return Some(names.contains(first));
    }
    let path = match found {
        Found::File { path, .. } => path.clone(),
        // A folder binds nothing: what is no module of it is not there.
        Found::Namespace { .. } => return Some(false),
        // One that Python holds frozen is read from its source, where a folder has it.
        _ => modules.resolver.source_of(module)?,
    };
    if !met.insert(path.clone()) {
        // Modules that take all of each other: this one is asked of already.
        return Some(false);
    }
    let facts = modules.any_facts_at(&path)?;
    if is_symbol(&facts, first) || is_set_elsewhere(&facts, first) {
        return Some(true);
    }
    let is_init = is_init(&path);
    let serves = is_symbol(&facts, "__getattr__");
    let mut known = !serves && !may_add(&facts);
    for star in facts
        .imports
        .iter()
        .filter(|import| import.name.as_deref() == Some("*"))
    {
        let resolution = modules.resolve_in_it((module, is_init), star, Order::default());
        let given = match &resolution.found {
            // Of a module that only another platform has, as `os` takes them of `nt`.
            Found::Stdlib => Some(false),
            found => resolution
                .module
                .and_then(|from| holds(&from, found, first, modules, met)),
        };
        match given {
            Some(true) if !first.starts_with('_') => return Some(true),
            Some(_) => {}
            None => known = false,
        }
    }
    // A module of it that something loads is a name of it too.
    let module_of_it = modules.find_named(&format!("{module}.{first}"));
    if !matches!(module_of_it, Found::NotFound | Found::Declined { .. }) {
        return Some(true);
    }
    known.then_some(false)
}

fn is_init(path: &Path) -> bool {
    path.file_stem().is_some_and(|stem| stem == "__init__")
}

/// Whether a module may give itself names that nothing in it writes: by its names as a whole, by code it runs, or by
/// `enum`'s way of giving a module the members of an enumeration (`ssl`, `signal`).
fn may_add(facts: &Facts) -> bool {
    let converts = |read: &Reference| {
        let last = read.parts.last().map(String::as_str);
        matches!(last, Some("_convert_" | "_convert"))
    };
    if facts.references.iter().any(converts) {
        return true;
    }
    let by = [
        "globals",
        "locals",
        "vars",
        "exec",
        "setattr",
        "sys.modules",
    ];
    facts.references.iter().any(|read| {
        let names = read.resolved.qualified.as_deref().unwrap_or_default();
        by.iter().any(|by| {
            let names = names.strip_prefix("builtins.").unwrap_or(names);
            names == *by || names.starts_with(&format!("{by}."))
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
