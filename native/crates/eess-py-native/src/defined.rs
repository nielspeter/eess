//! What is wrong with a dotted name that a rule asks for (`notCall`, `notRead`, `call`, `haveDecorator`; plan 0686, task 39):
//! one that names nothing can match nothing, so the rule that asks for it passes for ever. A name is asked of as far as
//! its first part past its module, and under a class as far as the class's source says what an object of it has
//! ([`crate::classes`]): a rule that asks for that passes over each object (bug 0898).
//!
//! And what to do about it. A name whose first part something holds is a mistake, so the fix corrects it, by what its module
//! has: declared missing, it would leave the rule green over the code it was written for (the adopter's review of task 43, its
//! finding 1). Only what nothing holds may be another environment's, which the rule may declare.
use eess_kernel::missing::distance;
use eess_kernel::undecided::advised;
use eess_kernel::words::Words;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::bindings::{OF_EVERY_MODULE, is_set_elsewhere, is_symbol};
use crate::classes::{Under, under_a_class};
use crate::facts::DefKind;

use crate::compiled::{OfPython, of_python};
use crate::heritage::Extends;
use crate::imports::Fault;
use crate::modules::{INSTALL_OR_CORRECT, Modules, held_by_nothing, only_another_run_finds};
use crate::names::{Asked, Asks, Meant, Other, Valued, prefixes};
use crate::project::Read;
use crate::resolve::{Found, ModuleOrigin, Order, first_name};
use crate::scopes::Scope;
use crate::variables;
use crate::words::{declared_where, listed, or_declared, or_else, or_its_folder, parted};

/// How many names of a module a fix names, the nearest to what was written first.
const NAMED: usize = 5;

/// A step's name, and what it may be.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Wanted<'r> {
    pub step: &'r str,
    pub name: &'r str,
    /// Whether it is called or extended, as no module is.
    pub called: bool,
    /// Whether it is a class's base, as no function is.
    pub extended: bool,
    /// Whether it may be a module's own name as it is written there (`name.setter`).
    pub as_written: bool,
    /// Whether the rule declares that it names nothing (`.expectMissing()`).
    pub missing: bool,
    /// The option of the step that names it, where it is no argument of its own. A rule declares none missing.
    pub option: Option<&'r str>,
}

impl Wanted<'_> {
    /// Why a module is not what is meant.
    fn never(self) -> &'static str {
        if self.extended {
            "no class extends"
        } else {
            "nothing calls"
        }
    }
}

/// What a name of a compiled module of Python's is that the interpreter knows no class by.
const NO_CLASS: &str = "no class";

/// What the name `name` is that no class extends: a function, whatever else defines it, or something of a compiled module of
/// Python's that is no class.
fn is_no_class(name: &str, modules: &Modules<'_>) -> Option<&'static str> {
    // Whoever's it is, as far as a source says.
    let modules = &modules.reading_all();
    let meant = Meant::of_a_name(name, modules);
    let defined = meant.definitions();
    let mut each = defined.iter().map(|(path, name)| {
        let facts = modules.any_facts_at(path);
        facts.is_some_and(|facts| {
            let mut of_the_name = facts.defs.iter().filter(|def| def.qualname == **name);
            of_the_name.all(|def| matches!(def.kind, DefKind::Function { .. }))
        })
    });
    let is_a_function = each.all(|is_one| is_one);
    if meant.valued() == Valued::No && !defined.is_empty() && is_a_function {
        return Some("a function");
    }
    let ends = meant.it_or_ours(&Asked::of(&[], std::iter::empty(), Asks::ItOrOurs, modules));
    let of_python = |other: &Other| match other {
        Other::Named(name) => of_python(name, modules),
        _ => None,
    };
    // A name that ends at none of the project's or a package's classes ends at something else, if only at itself.
    let mut others = ends.others.iter().map(of_python);
    let is_none = others.all(|other| other == Some(OfPython::Another));
    (ends.ours.is_empty() && is_none).then_some(NO_CLASS)
}

/// That the name a rule asks the heirs of is no class, where that is known.
fn under_nothing(wanted: Wanted<'_>, modules: &Modules<'_>) -> Option<Is> {
    let what = wanted
        .extended
        .then(|| is_no_class(wanted.name, modules))??;
    let so = if what == NO_CLASS {
        ", so none extends it"
    } else {
        ", which no class extends"
    };
    Some(Is::Nowhere(
        format!("`{}` is {what}{so}", wanted.name),
        "Name a class, or what a module binds to one.".to_owned(),
        Part::Itself(what.to_owned()),
    ))
}

/// Whether a name names something.
enum Is {
    /// What it is, as an expired declaration says it, and as far as which of its names that was asked, where it goes on.
    There(String, Option<String>),
    /// Why it names nothing, the fix, and what of it is there.
    Nowhere(String, String, Part),
    /// What an object has, as a rule says it: found on none.
    OfAnObject(String),
    /// Why that is not known, and what to do.
    Unknown(String),
    /// Not known, and no cause: what this module holds is in no source.
    Unsaid(String),
}

/// What is there of a name that names nothing.
enum Part {
    Nothing,
    /// This module, or this class of one, which has no such name.
    Holder(String),
    /// All of it: it is a module, and the rule asks who calls it. What it is, as a declaration that it is missing is told.
    Itself(String),
}

/// What of a `name` the rule asks for no source says: disclosed, and no finding (`judge/rests.rs`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unchecked {
    pub name: String,
    pub what: String,
}

impl Unchecked {
    fn of(name: &str, what: String) -> Unchecked {
        Unchecked {
            name: name.to_owned(),
            what,
        }
    }

    /// Whether `within`, which is there, has the rest of `name`; and why that is not known, where there is more to say.
    fn past(name: &str, within: &str, why: &str) -> Unchecked {
        let past = rest_past(name, within);
        Unchecked::of(name, format!("whether `{within}` has a `{past}`{why}"))
    }

    /// `name`, which the rule declares missing, from `module` where that is there: a ban may outlive what it bans, and a name
    /// written wrong passes as well (bug 0857).
    fn declared(name: &str, module: Option<&str>) -> Unchecked {
        let from = module.map_or_else(String::new, |module| format!(" from `{module}`"));
        Unchecked::of(
            name,
            format!("`{name}`, which the rule declares missing{from}"),
        )
    }
}

/// The rest of `name` past `within`, which it starts with; a builtin's may be written past `builtins`.
fn rest_past<'n>(name: &'n str, within: &str) -> &'n str {
    let of_builtins = || name.strip_prefix("builtins.")?.strip_prefix(within);
    let past = name.strip_prefix(within).or_else(of_builtins);
    past.unwrap_or(name).trim_start_matches('.')
}

/// How much of `name` is a module that is there: the length of the longest one's name.
pub(crate) fn found_of(name: &str, modules: &Modules<'_>) -> usize {
    longest(name, modules).map_or(0, |(module, _)| module.len())
}

/// What is wrong with the name `wanted`, if anything, in one run: a name that is not known to be there is a cause only where what
/// may serve its module is not read, as a `modulesNamed`'s is.
pub(crate) fn fault(wanted: Wanted<'_>, modules: &Modules<'_>, words: &Words) -> Option<Fault> {
    let Wanted { step, name, .. } = wanted;
    let target = wanted.option.map_or_else(
        || words.called(step, &[name]),
        |option| words.with_list(step, option, &[name]),
    );
    let declared = words.called("expectMissing", &[name]);
    let may_declare = wanted.option.is_none().then_some(&*declared);
    if wanted.option.is_some() && is_taken_at_its_word(name, modules) {
        return None;
    }
    match (is_there(wanted, modules, may_declare), wanted.missing) {
        (Is::There(..) | Is::Unsaid(_), false) if wanted.option.is_some() => {
            no_enumeration(&target, name, modules)
        }
        (Is::Nowhere(why, fix, _), false) => Some(Fault::Dead {
            message: format!("{target} names nothing: {why}"),
            fix,
            found: found_of(name, modules),
        }),
        (Is::OfAnObject(what), false) => Some(Fault::Dead {
            message: format!(
                "{target} passes over every object: `{name}` is {what}, and eess-py does not follow which class an object is of"
            ),
            fix: format!(
                "Name an object that a module binds, by that module (`app.db.session.commit`), or take `{name}` out: no rule of eess-py asks it of every object."
            ),
            found: name.len(),
        }),
        (Is::Unknown(why), false) => Some(Fault::Open(format!(
            "whether the target {target} names anything is not known: {why}"
        ))),
        (Is::There(what, None) | Is::OfAnObject(what), true) => {
            Some(expired(&declared, name, &what))
        }
        (Is::There(_, Some(as_far)), true) => {
            let past = rest_past(name, &as_far);
            Some(Fault::Expired(format!(
                ".{declared} has expired: `{as_far}` is there, and whether it has a `{past}` is not checked."
            )))
        }
        // A declaration that a module is missing is false where the module is there, whatever asks for its name (bug 0857). One
        // that is not there is no better: a module never comes to be called, so the declaration would never expire (bug 0914).
        (Is::Nowhere(_, _, Part::Itself(what)), true) => Some(expired(&declared, name, &what)),
        (Is::Nowhere(_, _, Part::Holder(holder)) | Is::Unsaid(holder), true) => {
            Some(Fault::NotChecked(Unchecked::declared(name, Some(&holder))))
        }
        (Is::Nowhere(_, _, Part::Nothing) | Is::Unknown(_), true) => {
            Some(Fault::NotChecked(Unchecked::declared(name, None)))
        }
        (Is::There(_, Some(as_far)), false) => {
            Some(Fault::NotChecked(Unchecked::past(name, &as_far, "")))
        }
        (Is::Unsaid(module), false) => Some(Fault::NotChecked(Unchecked::past(
            name,
            &module,
            ", which its source alone does not say",
        ))),
        (Is::There(_, None), false) => None,
    }
}

/// Whether nothing here holds `name`, whose package the project imports: what it names only an environment with the package says.
pub(crate) fn is_taken_at_its_word(name: &str, modules: &Modules<'_>) -> bool {
    found_of(name, modules) == 0
        && !modules.imports_module(name)
        && prefixes(name).any(|over| modules.imports_module(over))
}

/// What is wrong with `name`, which something here holds, as an enumeration that the rule's `target` names: that it is known to be
/// none, or not known to be one.
fn no_enumeration(target: &str, name: &str, modules: &Modules<'_>) -> Option<Fault> {
    let held = longest(name, modules);
    let found = found_of(name, modules);
    if held.is_some_and(|(_, found)| is_ours(&found, modules)) {
        return Some(Fault::Dead {
            message: format!(
                "{target} names no class of a package: `{name}` is the project's own, and what that extends is read"
            ),
            fix: "Take it out. Where it extends an enumeration of a package that is not installed, name that one.".to_owned(),
            found,
        });
    }
    match variables::is_an_enumeration(name, modules) {
        (Extends::Yes, _) => None,
        (Extends::No, _) => Some(Fault::Dead {
            message: format!(
                "{target} names no enumeration: `{name}` does not extend `enum.Enum`"
            ),
            fix: "Take it out: what is bound in a class under it is asked for its hint, as in any other.".to_owned(),
            found,
        }),
        (Extends::NotKnown, why) => {
            let why = why.unwrap_or_else(|| {
                format!("`{name}` may be more than one thing, and not each of them extends `enum.Enum`")
            });
            let why = match parted(&why).1 {
                Some(_) => why,
                None => or_else(&why, "take it out"),
            };
            Some(Fault::Open(format!(
                "whether the target {target} names an enumeration is not known: {why}"
            )))
        }
    }
}

/// That the rule's `declared` has expired, for `name` is `what`.
pub(crate) fn expired(declared: &str, name: &str, what: &str) -> Fault {
    Fault::Expired(format!(".{declared} has expired: `{name}` is {what}."))
}

/// That a module's `name`, which the rule declares missing and nothing has, is not checked; but one the project imports is spelt
/// as its files spell it.
pub(crate) fn declared_module(name: &str, modules: &Modules<'_>) -> Option<Unchecked> {
    let held = longest(name, modules).filter(|(_, found)| !is_open(found, modules));
    let module = held.as_ref().map(|(module, _)| *module);
    (!modules.imports_module(name)).then(|| Unchecked::declared(name, module))
}

fn is_there(wanted: Wanted<'_>, modules: &Modules<'_>, declared: Option<&str>) -> Is {
    let name = wanted.name;
    let builtin = name.strip_prefix("builtins.").unwrap_or(name);
    let known = &modules.resolver.environment().builtin_names;
    let first = first_name(builtin);
    // A module of the project of the name hides no builtin from another's code, but a dotted name of it is the module's.
    let of_a_module = builtin.contains('.') && modules.find_named(&first) != Found::NotFound;
    if known.contains(&first) && !of_a_module {
        if let Some(nothing) = under_nothing(wanted, modules) {
            return nothing;
        }
        let as_far = (first != builtin).then(|| first.clone());
        return Is::There("a builtin".to_owned(), as_far);
    }
    // An import of the project's says that the name is a module, whatever holds it, or holds the package it is under.
    let imported = wanted.called && modules.imports_module(name);
    let of_the_project = || {
        called_itself(
            wanted,
            name,
            None,
            "a module that the project imports".to_owned(),
        )
    };
    let mut declined = None;
    for module in prefixes(name) {
        match modules.find_named(module) {
            Found::NotFound => {}
            Found::Declined { reason, by } => {
                declined = declined.or_else(|| Some(reason.why(module, &by, modules.words)));
            }
            _ if imported && module != name => return of_the_project(),
            found => return of_the_module(wanted, (module, &found), modules, declared),
        }
    }
    if wanted.as_written && is_bound_somewhere(&first, modules) {
        return Is::There("a name of the project's".to_owned(), None);
    }
    if imported {
        return of_the_project();
    }
    match declined {
        Some(why) => Is::Unknown(or_declared(&why, declared)),
        None if name.contains('.') => {
            let (why, fix) = of_nobody(&first_name(name), modules, declared);
            Is::Nowhere(why, fix, Part::Nothing)
        }
        None => {
            let why = format!("`{name}` is no builtin, and no module is named so");
            let fix = if wanted.called {
                // No module is called, so none would be what it means.
                meant_for_nothing(declared)
            } else {
                of_nobody(name, modules, declared).1
            };
            Is::Nowhere(why, fix, Part::Nothing)
        }
    }
}

/// That the name a rule asks the calls of is the module `module`'s, with `such` as it defines; `what` it is, for a declaration
/// that it is missing. What to do is to name one of those, wherever the module is: no declaration makes a call of it.
fn called_itself(wanted: Wanted<'_>, module: &str, such: Option<String>, what: String) -> Is {
    let such = such.map_or(format!(" (`{module}.…`)"), |name| {
        format!(", such as `{name}`")
    });
    Is::Nowhere(
        format!("`{module}` is a module, which {}", wanted.never()),
        format!("Name what the module defines{such}."),
        Part::Itself(what),
    )
}

/// That nothing holds the module `absent`, with what of the project's bears the name, and what to do: only here may the rule
/// declare that its name is another environment's.
fn of_nobody(absent: &str, modules: &Modules<'_>, declared: Option<&str>) -> (String, String) {
    let other = modules.held_elsewhere(absent);
    if !other.is_empty() {
        // Only where that run is not asked, for the rule selects no file there ([`crate::imports::of_the_runs`]).
        return (
            format!(
                "{}, and this rule selects no file there",
                only_another_run_finds(absent, &other)
            ),
            declared_where(
                "Correct the name, or select files of that run too.".to_owned(),
                "no module this rule selects is meant to find it",
                declared,
            ),
        );
    }
    let borne = modules.bears(absent);
    let why = held_by_nothing(absent);
    let why = borne.as_ref().map_or(why.clone(), |borne| {
        format!("{why}, {}", borne.said(modules))
    });
    let folder = borne.as_ref().and_then(|borne| borne.folder.as_deref());
    let to_do = advised(&or_its_folder(INSTALL_OR_CORRECT, folder, modules.words));
    let fix = declared_where(to_do, "no environment is meant to hold it", declared);
    (why, fix)
}

/// What to do about a name that only a folder with no Python in it has: Python imports such a folder, so the name is there, and a
/// declaration that it is missing would have expired (spike 1048, a declared target).
const ONLY_A_FOLDER: &str = "Correct the name, or take the target out: Python imports a folder with no Python in it, so the name cannot be declared missing.";

/// What to do about a name that nothing here could hold, installed or not.
fn meant_for_nothing(declared: Option<&str>) -> String {
    let that = "it is meant to name nothing here";
    declared_where("Correct the name.".to_owned(), that, declared)
}

/// What is wrong with the name `name` of a `modulesNamed`, which no module has, and what to do.
pub(crate) fn no_module(name: &str, modules: &Modules<'_>, declared: &str) -> (String, String) {
    let empty = modules.empty_in_any(name).map(|folder| {
        let folder = modules.shown(&folder);
        format!("the folder `{folder}` holds no Python")
    });
    match (longest(name, modules), empty) {
        (Some((module, found)), empty) if !is_open(&found, modules) => {
            let first = part_past(name, module);
            let why = empty.unwrap_or_else(|| format!("`{module}` has no module `{first}`"));
            (
                why,
                advised(&correct((module, &found), first, true, modules)),
            )
        }
        (_, Some(empty)) => (empty, ONLY_A_FOLDER.to_owned()),
        (held, None) => {
            let absent = held.map_or_else(
                || first_name(name),
                |(module, _)| format!("{module}.{}", part_past(name, module)),
            );
            of_nobody(&absent, modules, Some(declared))
        }
    }
}

/// Why it is not known whether the name `name` of a `modulesNamed` has a module, `why` with what to do about that; and to
/// correct the name, by what the module over it has, or, where nothing holds that, to declare it missing.
pub(crate) fn perhaps_a_module(
    name: &str,
    why: &str,
    modules: &Modules<'_>,
    declared: &str,
) -> String {
    let Some((module, found)) = longest(name, modules) else {
        return or_declared(why, Some(declared));
    };
    let (why, to_do) = parted(why);
    let correct = correct((module, &found), part_past(name, module), true, modules);
    let or = to_do.map_or_else(String::new, |to_do| {
        format!(", or, if it is right, {to_do}")
    });
    format!("{why}; {correct}{or}")
}

/// The longest module that `name` starts with and something holds, and what it is found as.
fn longest<'n>(name: &'n str, modules: &Modules<'_>) -> Option<(&'n str, Found)> {
    prefixes(name).find_map(|module| match modules.find_named(module) {
        Found::NotFound | Found::Declined { .. } => None,
        found => Some((module, found)),
    })
}

/// The first part of `name` past the module `module` it starts with; empty where it is that module's.
fn part_past<'n>(name: &'n str, module: &str) -> &'n str {
    let inside = name[module.len()..].trim_start_matches('.');
    inside.split('.').next().unwrap_or_default()
}

/// Whether what is installed may add a module to the one found: a namespace package, but one whose folders are the project's.
fn is_open(found: &Found, modules: &Modules<'_>) -> bool {
    matches!(found, Found::Namespace { .. }) && !is_ours(found, modules)
}

/// Whether what is found lies in the project, every folder of it.
pub(crate) fn is_ours(found: &Found, modules: &Modules<'_>) -> bool {
    let ours =
        |at: &Path, folder: bool| modules.place(at, folder).owner == Some(ModuleOrigin::Project);
    match found {
        Found::File { path, .. } => ours(path, false),
        Found::Namespace { portions } => portions.iter().all(|at| ours(at, true)),
        _ => false,
    }
}

/// To correct the name, by what `module` has that is nearest to `written`, where its source, its folder or the interpreter
/// says; `of_modules`: of modules alone.
fn correct(
    (module, found): (&str, &Found),
    written: &str,
    of_modules: bool,
    modules: &Modules<'_>,
) -> String {
    let has = held_by((module, found), of_modules, modules);
    let public = |name: &&String| !name.starts_with('_') || written.starts_with('_');
    let mut near: Vec<&str> = has.iter().filter(public).map(String::as_str).collect();
    near.sort_by_cached_key(|name| (distance(written, name), name.to_owned()));
    let others = if near.len() > NAMED {
        ", among others"
    } else {
        ""
    };
    near.truncate(NAMED);
    if near.is_empty() {
        return "correct the name".to_owned();
    }
    format!("correct the name: `{module}` has {}{others}", listed(&near))
}

/// The names in a module: what a module of the project's binds and the modules in it, and what the interpreter says of the
/// standard library's. None of what is installed, which says nothing here.
fn held_by(
    (module, found): (&str, &Found),
    of_modules: bool,
    modules: &Modules<'_>,
) -> BTreeSet<String> {
    if is_of_python(module, found, modules) {
        let said = modules
            .named_stdlib_modules
            .get(module)
            .filter(|_| !of_modules);
        return said.cloned().flatten().unwrap_or_default();
    }
    if !is_ours(found, modules) {
        return BTreeSet::new();
    }
    let mut names = modules.resolver.children(found);
    names.retain(|name| {
        let inside = modules.find_named(&format!("{module}.{name}"));
        matches!(inside, Found::File { .. } | Found::Namespace { .. })
    });
    if let (false, Found::File { path, .. }) = (of_modules, found)
        && let Some(facts) = modules.any_facts_at(path)
    {
        let bound = facts.scopes.symbols.iter().filter(|symbol| {
            let bound = |flag: &&str| matches!(*flag, "assigned" | "imported");
            symbol.flags.iter().any(bound)
        });
        names.extend(bound.map(|symbol| symbol.name.clone()));
    }
    names
}

/// The first function or class that a module of the project's defines, by its full name: what a rule may have meant by a module
/// that nothing calls.
fn defined_in(
    wanted: Wanted<'_>,
    module: &str,
    found: &Found,
    modules: &Modules<'_>,
) -> Option<String> {
    let Found::File { path, .. } = found else {
        return None;
    };
    if !is_ours(found, modules) {
        return None;
    }
    let facts = modules.any_facts_at(path)?;
    let mut defs = facts.defs.iter();
    let own = defs.find(|def| {
        let fits = !wanted.extended || matches!(def.kind, DefKind::Class { .. });
        fits && !def.qualname.contains('.') && !def.name.starts_with('_')
    })?;
    Some(format!("{module}.{}", own.name))
}

/// What the longest module `module` of the name says of the rest of it.
fn of_the_module(
    wanted: Wanted<'_>,
    (module, found): (&str, &Found),
    modules: &Modules<'_>,
    declared: Option<&str>,
) -> Is {
    let first = part_past(wanted.name, module);
    // What the standard library's hold, the interpreter says: much of it is compiled, or put together as it runs.
    let of_python = is_of_python(module, found, modules);
    let said = modules.named_stdlib_modules;
    // One under a module that cannot be imported cannot be either.
    let over = prefixes(module).find(|over| said.get(*over) == Some(&None));
    let module_or_over = over.unwrap_or(module);
    let itself = first.is_empty() && wanted.called;
    match said.get(module_or_over).filter(|_| of_python && !itself) {
        Some(None) => {
            let why = format!(
                "`{module_or_over}` is a module of the standard library that this Python cannot import, as one of another platform"
            );
            return Is::Nowhere(why, meant_for_nothing(declared), Part::Nothing);
        }
        None if of_python && !first.is_empty() => {
            return Is::Unknown(format!(
                "the environment does not say what `{module}` holds (`named_stdlib_modules`); send what the interpreter the rules run in says of it"
            ));
        }
        _ => {}
    }
    if first.is_empty() {
        if !wanted.called {
            return Is::There(format!("the module `{module}`"), None);
        }
        let such = defined_in(wanted, module, found, modules);
        return called_itself(wanted, module, such, format!("the module `{module}`"));
    }
    if let Some(why) = bound_on_some_ways(module, found, first, modules) {
        return Is::Unknown(why);
    }
    let (class, attribute) = wanted.name.rsplit_once('.').unwrap_or_default();
    let inside = wanted.name[module.len()..].trim_start_matches('.');
    match under_a_class(module, found, inside, modules) {
        Some(Under::OfAnObject(what)) => {
            return Is::OfAnObject(format!("{} of `{class}`'s objects", what.shown()));
        }
        Some(Under::Nothing) => {
            return Is::Nowhere(
                format!("the source of `{class}` gives it no `{attribute}`"),
                advised("correct the name"),
                Part::Holder(class.to_owned()),
            );
        }
        None => {}
    }
    if let Some(nothing) = under_nothing(wanted, modules) {
        return nothing;
    }
    match holds(module, found, first, modules, &mut BTreeSet::new()) {
        Some(true) => {
            let as_far = (first != inside).then(|| format!("{module}.{first}"));
            Is::There(format!("`{module}`'s `{first}`"), as_far)
        }
        Some(false) if is_open(found, modules) => {
            let (why, fix) = of_nobody(&format!("{module}.{first}"), modules, declared);
            Is::Nowhere(why, fix, Part::Nothing)
        }
        Some(false) => {
            let fix = advised(&correct((module, found), first, false, modules));
            // What the interpreter says of the standard library is of this platform's (`os.startfile`).
            let of_another = declared.filter(|_| of_python);
            Is::Nowhere(
                format!("`{module}` binds no `{first}`"),
                declared_where(fix, "another platform's Python has it", of_another),
                Part::Holder(module.to_owned()),
            )
        }
        None => Is::Unsaid(module.to_owned()),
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
    some_ways.then(|| {
        format!(
            "`{module}` binds `{first}` only on some ways through it; correct the name, or bind it on every way"
        )
    })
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
        known: !is_symbol(&facts, "__getattr__"),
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

#[cfg(test)]
mod tests {
    use crate::modules::folder_over;

    /// The folder that a module would be imported from is the one its name is written from, and no other.
    #[test]
    fn the_folder_that_a_name_is_written_from() {
        for (path, name, folder) in [
            ("deploy/settings.py", "settings", Some("deploy")),
            ("settings.py", "settings", Some(".")),
            ("a/src/app/db.py", "app.db", Some("a/src")),
            ("a/src/app/__init__.py", "app", Some("a/src")),
            ("docs/yaml", "yaml", Some("docs")),
            // By a name its place does not give it, as a build's own name of a folder.
            ("lib/db.py", "app.db", None),
            ("db.py", "app.db", None),
        ] {
            assert_eq!(folder_over(path, name).as_deref(), folder, "{path} {name}");
        }
    }
}
