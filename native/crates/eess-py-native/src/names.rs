//! What a name in the project's code may name, for a filter or a condition that asks by name (plan 0686, tasks 35
//! and 39): the dotted names the scopes, the imports and the assignments give it, each module among them by every name
//! its file has ([`crate::modules`]), and whether one of them is certain.
//!
//! A name is followed through an import, through the assignment of another name (`get = os.getenv`), and through each
//! module of the project that takes it from elsewhere (`from app.compat import getenv`). It is not followed through an
//! object (`self.get`), a parameter and its default, nor a module that is not the project's, whose source is not read.
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::bindings::{Binds, is_set_elsewhere, is_symbol};
use crate::facts::{Call, Facts, Import, ImportKind, Reference, Resolution};
use crate::imports::import_of;
use crate::modules::{Modules, Named, Thing, Written, not_read};
use crate::resolve::{Found, ModuleOrigin, Order, first_name};

/// How many names one is followed to through the modules that take it from elsewhere, before it is said that more may be.
const MOST: usize = 256;

/// The builtins that no module of the standard library but `builtins` gives to a `*` import, on any Python that eess-py reads:
/// each module of each is asked by the wide run (`conformance/record/py/wide_names.py`).
const OF_BUILTINS_ALONE: [&str; 2] = ["Exception", "BaseException"];

/// How many parts a name may be given by assignments that come back to it: `node = node.next` has no end. What is further
/// ends in more parts than this, each of them one that was taken on the way, so it is not known where a name that ends so is
/// asked for, and only there.
const TAKEN: usize = 4;

/// How many reads a name is followed to through assignments, before one that was followed to already, for what else was taken
/// of it, is not again: a walk of a tree (`node = node.left`, `node = node.right`) has as many ways as steps. What is left
/// out ends in a part that is taken on the way, so it is not known where a name that ends in one is asked for, and only there.
const READS: usize = 512;

/// The reads that a name was followed to through assignments, each by its index and what is taken of it (`after`): each
/// is followed once, for names that are given each other come back to one another in more ways than can be walked.
#[derive(Default)]
struct Followed {
    after: Vec<String>,
    met: BTreeSet<(usize, Vec<String>)>,
    seen: BTreeSet<usize>,
    /// The reads on the way to this one, and how many parts were taken by coming back to one of them.
    way: Vec<usize>,
    taken: usize,
}

impl Followed {
    /// Whether the read `at` was followed to already, and as many were as are followed more than once.
    fn is_enough(&self, at: usize) -> bool {
        self.met.len() >= READS && self.seen.contains(&at)
    }

    /// What `held` gives for the read `at`, of which `rest` is taken, where it was not followed to so already.
    fn to(&mut self, at: usize, rest: &[String], held: impl FnOnce(&mut Self) -> Held) -> Held {
        let after = [rest, &self.after].concat();
        let comes_back = self.way.contains(&at);
        let taken = self.taken + if comes_back { rest.len() } else { 0 };
        if taken > TAKEN {
            return Held {
                long: after.into_iter().collect(),
                ..Held::default()
            };
        }
        self.seen.insert(at);
        if !self.met.insert((at, after.clone())) {
            return Held::default();
        }
        let before = (
            std::mem::replace(&mut self.after, after),
            std::mem::replace(&mut self.taken, taken),
        );
        self.way.push(at);
        let held = held(self);
        self.way.pop();
        (self.after, self.taken) = before;
        held.of(rest)
    }
}

/// A dotted name as a module reads it: its parts, and what binds the first.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Read<'f> {
    pub parts: &'f [String],
    pub resolved: &'f Resolution,
}

impl<'f> From<&'f Reference> for Read<'f> {
    fn from(read: &'f Reference) -> Self {
        Read {
            parts: &read.parts,
            resolved: &read.resolved,
        }
    }
}

impl<'f> Read<'f> {
    /// What `call` calls, where that is a dotted name: what another gives (`f()()`, `names[0]()`) is none.
    pub(crate) fn of_call(call: &'f Call) -> Option<Self> {
        Some(Read {
            parts: call.parts.as_ref()?,
            resolved: &call.resolved,
        })
    }
}

/// Whether a read names what is asked for where it names it alone, or where it names what is in it too: `os.environ.get`
/// reads `os.environ`, and calls nothing of that name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Asks {
    It,
    WhatItHolds,
}

/// The names a rule asks for, each module among them by every name its file has.
#[derive(Debug)]
pub(crate) struct Asked {
    names: Vec<String>,
    /// Each name a read may have of them, with the one it is.
    spelled: BTreeMap<String, usize>,
    /// The module each lies in.
    held: Vec<String>,
    /// Those of them that the rule declares missing (`.expectMissing()`).
    missing: BTreeSet<String>,
    /// Each name that one of them may be, where the project's modules take it from one of several, with why that is not known.
    perhaps: BTreeMap<String, String>,
    asks: Asks,
}

impl Asked {
    /// `missing`: the names that the rule declares missing.
    pub(crate) fn of<'m>(
        names: &[String],
        missing: impl Iterator<Item = &'m String>,
        asks: Asks,
        modules: &Modules<'_>,
    ) -> Asked {
        let (mut all, mut may) = (BTreeMap::new(), BTreeMap::new());
        for (at, name) in names.iter().enumerate() {
            for order in modules.resolver.orders_deciding(name) {
                for spelled in spelled(name, order, modules) {
                    all.entry(plain(&spelled).to_owned()).or_insert(at);
                }
                // And by what the project's own modules take it from: one function, whichever of them is asked for.
                let taken = taken_in_the_project(name, order, modules);
                for taken in taken.certain {
                    for spelled in spelled(&taken, order, modules) {
                        all.entry(plain(&spelled).to_owned()).or_insert(at);
                    }
                }
                for (taken, why) in taken.perhaps {
                    let why = format!("the rule asks for `{name}`, and {why}");
                    let spelled = spelled(&taken, order, modules).into_iter();
                    may_be(
                        &mut may,
                        spelled.map(|name| (plain(&name).to_owned(), why.clone())),
                    );
                }
            }
        }
        let missing = missing.filter(|name| names.contains(name));
        Asked {
            names: names.to_vec(),
            spelled: all,
            held: names
                .iter()
                .map(|name| module_of_name(name, modules))
                .collect(),
            missing: missing.map(|name| module_of_name(name, modules)).collect(),
            perhaps: may,
            asks,
        }
    }

    /// The one of them that `name` is.
    pub(crate) fn named(&self, name: &str) -> Option<&str> {
        let held = match self.asks {
            Asks::It => self.spelled.get(plain(name)),
            Asks::WhatItHolds => prefixes(plain(name)).find_map(|name| self.spelled.get(name)),
        };
        held.and_then(|at| self.names.get(*at)).map(String::as_str)
    }

    /// Why one of them may be the one that `name` is, where it is not known.
    fn may_be_named(&self, name: &str) -> Option<&String> {
        match self.asks {
            Asks::It => self.perhaps.get(plain(name)),
            Asks::WhatItHolds => prefixes(plain(name)).find_map(|name| self.perhaps.get(name)),
        }
    }

    /// Whether one of them may be what a name of these parts defines, whatever module it is of.
    fn may_end(&self, parts: &[String]) -> bool {
        !self.held_of(parts).is_empty()
    }

    /// The modules of those of them that a name of these parts may be.
    fn held_of(&self, parts: &[String]) -> Vec<String> {
        let may_be = |name: &String| match self.asks {
            Asks::It => parts.last().is_some_and(|part| part == last_part(name)),
            Asks::WhatItHolds => parts.iter().any(|part| part == last_part(name)),
        };
        let held = self.names.iter().zip(&self.held);
        held.filter(|(name, _)| may_be(name))
            .map(|(_, held)| held.clone())
            .collect()
    }
}

/// The dotted names one read may name.
#[derive(Debug, Default)]
pub(crate) struct Candidates {
    /// The names, under each order of the roots that can be.
    readings: Vec<BTreeSet<String>>,
    /// Why which of them it names is not known; `None` where it names them all alike.
    open: Option<String>,
    /// Why more was not tried, where it was not: what is named may then be any name.
    cut: Option<String>,
    /// The parts that are taken of it by way of itself, where that goes further than it is followed.
    long: BTreeSet<String>,
    /// The parts that may be taken of it on ways that were not followed, where not all were.
    spread: BTreeSet<String>,
    /// Each name it may have, with why that is not known.
    perhaps: BTreeMap<String, String>,
    /// What it names of a module that has no name here: an import past the top-level package.
    unnamed: BTreeSet<Vec<String>>,
    /// Each module it is imported from that nothing holds, or that may be another.
    gone: Vec<Gone>,
}

/// A module that a name is imported from, and that is not known.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Gone {
    module: String,
    /// Whether the module's name may settle what it is not ([`Modules::settles`]).
    missing: bool,
    /// Why it is not known.
    why: String,
    /// What the name names of it: whatever the module is, this it defines.
    parts: Vec<String>,
}

/// The last part of a dotted name.
pub(crate) fn last_part(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

/// `builtins.x` and `x` are one name.
fn plain(name: &str) -> &str {
    name.strip_prefix("builtins.").unwrap_or(name)
}

/// Whether a read names what is asked for.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Names {
    /// The one it names, as the rule writes it.
    Yes(String),
    No,
    /// It may, and why that is not known.
    Open(String),
}

impl Candidates {
    /// Whether it names one of `asked` whichever of its names it is by, so that nothing turns on which, nor on whether the
    /// module of one is found here (`typing_extensions` beside `typing`). A name by which a module of the project hands on
    /// what it imports is none of its own: what it imports is among the others.
    pub(crate) fn is_always_one_of(
        &self,
        asked: &Asked,
        file: &Path,
        modules: &Modules<'_>,
    ) -> bool {
        let every = self.every().into_iter();
        let mut own = every
            .filter(|name| !is_handed_on(name, file, modules))
            .peekable();
        self.are_all_known() && own.peek().is_some() && own.all(|name| asked.named(name).is_some())
    }

    /// Whether its names are all that it may have.
    pub(crate) fn are_all_known(&self) -> bool {
        self.cut.is_none() && self.unnamed.is_empty()
    }

    /// The names it may have, each once.
    pub(crate) fn every(&self) -> BTreeSet<&String> {
        self.readings
            .iter()
            .flatten()
            .chain(self.perhaps.keys())
            .collect()
    }

    fn named(&self, asked: &Asked) -> Names {
        if let Some(why) = &self.cut {
            return Names::Open(why.clone());
        }
        let held = self
            .readings
            .iter()
            .filter_map(|names| names.iter().find_map(|name| asked.named(name)));
        let held: Vec<&str> = held.collect();
        let unnamed = || self.unnamed.iter().any(|parts| asked.may_end(parts));
        match (&self.open, held.first()) {
            (Some(why), first) if first.is_some() || unnamed() => Names::Open(why.clone()),
            (None, Some(name)) if held.len() == self.readings.len() => {
                Names::Yes((*name).to_owned())
            }
            (None, Some(_)) => {
                Names::Open("which module it comes from turns on which root comes first".to_owned())
            }
            _ => {
                let perhaps = self.perhaps.iter();
                let why = perhaps
                    .filter(|(name, _)| asked.named(name).is_some())
                    .map(|(_, why)| why);
                let read = self.readings.iter().flatten().chain(self.perhaps.keys());
                let asked_of = read.filter_map(|name| asked.may_be_named(name));
                let why = why.chain(asked_of).min().cloned();
                // What is taken of a name by way of itself names only what has more parts than were followed.
                let is_further = |name: &String| {
                    let mut last = name.rsplit('.').take(TAKEN + 1);
                    name.split('.').count() > TAKEN + 1 && last.all(|part| self.long.contains(part))
                };
                let is_one_left = |name: &String| self.spread.contains(last_part(name));
                let is_further = |name: &String| is_further(name) || is_one_left(name);
                let further = asked
                    .names
                    .iter()
                    .any(is_further)
                    .then(|| "it may be more names than are followed".to_owned());
                why.or(further).map_or(Names::No, Names::Open)
            }
        }
    }
}

/// Whether `read`, in the file at `file`, names one of `asked`, each module among either by every name its
/// file has. A name imported from a module nothing holds may be one of them, where the module defines what
/// is asked for by another name of its own, but where that name settles that it does not.
pub(crate) fn names_one_of(asked: &Asked, candidates: &Candidates, modules: &Modules<'_>) -> Names {
    match candidates.named(asked) {
        Names::No => {}
        answer => return answer,
    }
    let open = candidates.gone.iter().find(|gone| {
        let held = asked.held_of(&gone.parts);
        !held.is_empty()
            && !(gone.missing
                && modules.settles(&held, &first_name(&gone.module), &|name| {
                    asked.missing.contains(name)
                }))
    });
    open.map_or(Names::No, |gone| Names::Open(gone.why.clone()))
}

/// A module of the project by its facts and its file; `None` for one whose source is not read.
pub(crate) type Ours = Option<(Rc<Facts>, PathBuf)>;

/// The modules of the project that the dotted name `name`, met in the file at `file`, may be one of, each once, with where it
/// is, and its name there: what its module is found as under each order of the roots that can decide it. `None` among them
/// for one whose source is not read; and none at all where no order finds the project's.
pub(crate) fn in_its_modules<'n>(
    name: &'n str,
    file: &Path,
    modules: &Modules<'_>,
) -> (Vec<Ours>, &'n str) {
    let Some((module, last)) = name.rsplit_once('.') else {
        return (Vec::new(), name);
    };
    let found = modules.under_orders(file, false, |order| {
        match modules.resolver.find_in(module, order) {
            Found::File { path, .. } => Some(path),
            _ => None,
        }
    });
    let found: BTreeSet<Option<PathBuf>> = found.unwrap_or_default().0.into_iter().collect();
    let is_ours = |path: &PathBuf| {
        let place = modules.place(path, false);
        place.owner == Some(ModuleOrigin::Project) || !place.paths.is_empty()
    };
    if !found.iter().flatten().any(is_ours) {
        return (Vec::new(), last);
    }
    let read = |path: Option<PathBuf>| {
        let path = path.filter(is_ours)?;
        Some((modules.facts_at(&path)?, path))
    };
    (found.into_iter().map(read).collect(), last)
}

/// Whether the dotted name `name`, met in the file at `file`, is what a module of the project takes from elsewhere, under the
/// name that it has there ([`hands_on`]), whichever of them it is found as.
fn is_handed_on(name: &str, file: &Path, modules: &Modules<'_>) -> bool {
    let (found, last) = in_its_modules(name, file, modules);
    let hands_on = |found: &Ours| {
        found
            .as_ref()
            .is_some_and(|(facts, _)| hands_on(facts, last))
    };
    !found.is_empty() && found.iter().all(hands_on)
}

/// Whether the module of `facts` takes what it calls `name` from elsewhere: by an import, as another name's value, or of a
/// `*` import, where nothing else in the module binds it.
pub(crate) fn hands_on(facts: &Facts, name: &str) -> bool {
    let imported = facts.imported.iter().any(|given| given.name == name);
    let assigned = facts.aliases.iter().any(|alias| alias.name == name);
    imported || assigned || !is_bound(facts, name) && stars_of(facts).next().is_some()
}

/// Whether the module of `facts` binds `name` itself, and not by a `*` import alone.
fn is_bound(facts: &Facts, name: &str) -> bool {
    is_symbol(facts, name) || is_set_elsewhere(facts, name)
}

/// Whether the module of `facts` says nothing of `name`: it binds no such name, and has no `*` import that may. A
/// `__getattr__` may give it, or another module.
pub(crate) fn is_unheard_of(facts: &Facts, name: &str) -> bool {
    !is_bound(facts, name) && stars_of(facts).next().is_none()
}

/// Whether a `*` import of the module of `facts`, whose file is at `file`, may bind a name that the module binds too, but of a
/// module that it imports the name from by itself.
pub(crate) fn a_star_may_bind_too(
    facts: &Facts,
    file: &Path,
    name: &str,
    modules: &Modules<'_>,
) -> bool {
    if stars_of(facts).next().is_none() || !is_bound(facts, name) {
        return false;
    }
    let reading = Reading {
        facts,
        file,
        modules,
    };
    let given = facts.imported.iter().filter(|given| given.name == name);
    let given: Vec<&Import> = given
        .filter_map(|given| facts.imports.get(given.import))
        .filter(|import| import.name.as_deref() == Some(name))
        .collect();
    let may_bind = |order| {
        let module_of = |import: &Import| {
            let located = modules.located(file, import);
            modules.resolve(file, &located, order).module
        };
        let given: Vec<Option<String>> = given.iter().map(|import| module_of(import)).collect();
        stars_of(facts).any(|star| {
            let located = modules.located(file, star);
            let found = modules.resolve(file, &located, order);
            let binds =
                |module: &String| reading.star_binds(&located, module, &found.found, order, name);
            let is_given = found.module.is_some() && given.contains(&found.module);
            !is_given && !matches!(found.module.as_ref().map(binds), Some(Binds::No))
        })
    };
    let found = modules.under_orders(file, false, may_bind);
    found.is_none_or(|(each, every)| !every || each.contains(&true))
}

/// The module a dotted name a rule writes lies in: the longest one that is found, or all but its last part.
fn module_of_name(name: &str, modules: &Modules<'_>) -> String {
    let builtins = &modules.resolver.environment().builtin_names;
    let first = first_name(plain(name));
    // A dotted name of a module that is found is that module's, whatever builtin the module is named as (`format.py`).
    let of_a_module = name.contains('.') && !matches!(modules.find_named(&first), Found::NotFound);
    if builtins.contains(&first) && !of_a_module || first == "__builtins__" {
        return "builtins".to_owned();
    }
    let held = prefixes(name).find(|prefix| {
        !matches!(
            modules.find_named(prefix),
            Found::NotFound | Found::Declined { .. }
        )
    });
    held.or(name.rsplit_once('.').map(|(module, _)| module))
        .unwrap_or(name)
        .to_owned()
}

/// A dotted name and each it starts with, the longest first.
pub(crate) fn prefixes(name: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(name), |name| {
        name.rsplit_once('.').map(|(prefix, _)| prefix)
    })
}

/// Every name `name` has: the longest module it starts with, by each name of that module's file.
fn spelled(name: &str, order: Order, modules: &Modules<'_>) -> BTreeSet<String> {
    let mut names = BTreeSet::from([name.to_owned()]);
    for prefix in prefixes(name) {
        let found = modules.resolver.find_in(prefix, order);
        if matches!(found, Found::File { .. } | Found::Namespace { .. }) {
            let rest = &name[prefix.len()..];
            let module = modules.module(prefix, &found);
            names.extend(module.names.iter().map(|module| format!("{module}{rest}")));
            break;
        }
    }
    names
}

/// How a name that the module itself binds, and that no import and no other name gives it, is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum OfItsOwn {
    /// As it is written too, for a rule may ask for it so (`name.setter`).
    AsWritten,
    /// By the module's name alone: a local `get` is none of what a rule asks for by another module's.
    ByItsModule,
}

/// What `read`, in the file at `file`, may name under each order of the roots: the name its import gives it, each place
/// a name imported twice comes from, the names its assignments give it, the name of a `*` import's module, or, for a name the
/// module itself binds, the module's own; each module among them by every name its file has.
pub(crate) fn candidates(
    read: Read<'_>,
    facts: &Facts,
    file: &Path,
    modules: &Modules<'_>,
    own: OfItsOwn,
) -> Candidates {
    let reading = Reading {
        facts,
        file,
        modules,
    };
    let written = read.parts.join(".");
    under_the_orders(file, modules, &written, |order| {
        let mut held = reading.held(read, order, own, &mut Followed::default());
        held.follow(order, modules, &modules.place(file, false).names);
        let names = std::mem::take(&mut held.names).into_iter();
        held.names = names
            .flat_map(|name| spelled(&name, order, modules))
            .collect();
        let perhaps = std::mem::take(&mut held.perhaps).into_iter();
        let each = |(name, why): (String, String)| {
            let spelled = spelled(&name, order, modules).into_iter();
            spelled.map(move |name| (name, why.clone()))
        };
        may_be(&mut held.perhaps, perhaps.flat_map(each));
        held
    })
}

/// What `ask` holds of the name written `written` under each order of the roots that can decide it in `file`.
fn under_the_orders(
    file: &Path,
    modules: &Modules<'_>,
    written: &str,
    ask: impl FnMut(Order) -> Held,
) -> Candidates {
    let mut candidates = Candidates::default();
    let (all, every) = modules.under_orders(file, false, ask).unwrap_or_default();
    for held in all {
        candidates.readings.push(held.names);
        may_be(&mut candidates.perhaps, held.perhaps);
        candidates.unnamed.extend(held.unnamed);
        candidates.open = candidates.open.or(held.open);
        candidates.cut = candidates.cut.or(held.cut);
        candidates.long.extend(held.long);
        candidates.spread.extend(held.spread);
        for gone in held.gone {
            if !candidates.gone.contains(&gone) {
                candidates.gone.push(gone);
            }
        }
    }
    if !every {
        let why = "too many roots hold modules of one name to try every order of them";
        candidates.cut = Some(format!("{why}, for `{written}`"));
    }
    candidates
}

/// Adds names that a read may have, each with why that is not known: of several reasons for one, the first by its words.
fn may_be(
    perhaps: &mut BTreeMap<String, String>,
    names: impl IntoIterator<Item = (String, String)>,
) {
    for (name, why) in names {
        let known = perhaps.entry(name).or_insert_with(|| why.clone());
        if why < *known {
            *known = why;
        }
    }
}

/// `name`, and what is taken of it.
fn longer(name: &str, rest: &[String]) -> String {
    let taken = rest.iter().map(String::as_str);
    let parts: Vec<&str> = std::iter::once(name).chain(taken).collect();
    parts.join(".")
}

/// Some names as a reason lists them.
fn listed(names: &BTreeSet<&String>) -> String {
    let each: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    match each.as_slice() {
        [first @ .., _, _] if first.len() > 1 => {
            format!("{} and {} others", each[..2].join(", "), each.len() - 2)
        }
        all => all.join(" and "),
    }
}

/// What a read may name under one order of the roots.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Held {
    names: BTreeSet<String>,
    open: Option<String>,
    /// Why more was not tried, where it was not: what is named may then be any name.
    cut: Option<String>,
    /// The parts that are taken of it by way of itself, where that goes further than it is followed.
    long: BTreeSet<String>,
    /// The parts that may be taken of it on ways that were not followed, where not all were.
    spread: BTreeSet<String>,
    perhaps: BTreeMap<String, String>,
    unnamed: BTreeSet<Vec<String>>,
    gone: Vec<Gone>,
}

impl Held {
    /// What `rest` is of it.
    fn of(mut self, rest: &[String]) -> Held {
        if rest.is_empty() {
            return self;
        }
        let tail = rest.join(".");
        for parts in [&mut self.long, &mut self.spread] {
            if !parts.is_empty() {
                parts.extend(rest.iter().cloned());
            }
        }
        let longer = |name: String| format!("{name}.{tail}");
        self.names = self.names.into_iter().map(longer).collect();
        let perhaps = self.perhaps.into_iter();
        self.perhaps = perhaps.map(|(name, why)| (longer(name), why)).collect();
        let unnamed = self.unnamed.into_iter();
        self.unnamed = unnamed
            .map(|parts| [parts.as_slice(), rest].concat())
            .collect();
        for gone in &mut self.gone {
            gone.parts.extend(rest.iter().cloned());
        }
        self
    }

    /// Takes what `other` holds as what may be, for the reason `why`.
    fn doubt(&mut self, mut other: Held, why: &str) {
        let names = std::mem::take(&mut other.names).into_iter();
        may_be(&mut self.perhaps, names.map(|name| (name, why.to_owned())));
        self.and(other);
    }

    /// Takes what `other` holds beside what it holds.
    fn and(&mut self, other: Held) {
        self.names.extend(other.names);
        may_be(&mut self.perhaps, other.perhaps);
        self.unnamed.extend(other.unnamed);
        self.gone.extend(other.gone);
        self.open = self.open.take().or(other.open);
        self.cut = self.cut.take().or(other.cut);
        self.long.extend(other.long);
        self.spread.extend(other.spread);
    }

    /// Adds the names that the modules of the project it is taken from give each, where they take it from elsewhere. What
    /// the reading module itself gives a name, by one of its names `own`, is followed already. Whether every name was
    /// followed: what is left of one that a module gives whole may be any name, and of one that something is taken of, is by
    /// what is taken.
    fn follow(&mut self, order: Order, modules: &Modules<'_>, own: &BTreeSet<String>) -> bool {
        // What is certain first, for each name is followed once.
        let (mut met, mut count) = (BTreeSet::new(), 0);
        let mut certain: Vec<String> = self.names.iter().cloned().collect();
        // And of what may be, the first by the words of its reason, which the names it leads to are given.
        let each = self.perhaps.iter();
        let mut perhaps: BTreeSet<(String, String)> = each
            .map(|(name, why)| (why.clone(), name.clone()))
            .collect();
        loop {
            let (name, doubt) = match certain.pop() {
                Some(name) => (name, None),
                None => match perhaps.pop_first() {
                    Some((why, name)) => (name, Some(why)),
                    None => return true,
                },
            };
            let is_own = prefixes(&name).skip(1).any(|module| own.contains(module));
            if is_own || !met.insert(name.clone()) {
                continue;
            }
            let (mut given, followed) = taken_from(&name, order, modules);
            // A name that no module takes from elsewhere is not followed, and not counted: `node.next.next`.
            if given == Held::default() {
                continue;
            }
            count += 1;
            if count > MOST {
                let left = certain
                    .into_iter()
                    .chain(perhaps.into_iter().map(|(_, name)| name));
                for name in left.chain([name]) {
                    let is_module = |module: &&str| {
                        matches!(modules.resolver.find_in(module, order), Found::File { .. })
                    };
                    let module = prefixes(&name).skip(1).find(is_module);
                    // What is taken of the module, each part of which `notRead` may ask for.
                    let taken = module.map_or(name.as_str(), |module| &name[module.len() + 1..]);
                    if module.is_some() && !taken.contains('.') {
                        let why = "it may be more names than are followed";
                        self.cut.get_or_insert_with(|| why.to_owned());
                    }
                    self.spread.extend(taken.split('.').map(str::to_owned));
                }
                return false;
            }
            for name in std::mem::take(&mut given.names) {
                match &doubt {
                    None => drop(self.names.insert(name.clone())),
                    Some(why) => may_be(&mut self.perhaps, [(name.clone(), why.clone())]),
                }
                match &doubt {
                    _ if followed.contains(&name) => {}
                    None => certain.push(name),
                    Some(why) => drop(perhaps.insert((why.clone(), name))),
                }
            }
            let more = given.perhaps.iter();
            let more = more.filter(|(name, _)| !followed.contains(*name));
            perhaps.extend(more.map(|(name, why)| (why.clone(), name.clone())));
            self.and(given);
        }
    }
}

/// Each name of the project's that the dotted name `name`, which a rule writes, is taken from for certain, module by
/// module: `app.old`, which `app/__init__.py` takes from `app.legacy`, is `app.legacy.old`.
///
/// And each that it may be, where one of them takes it from one of several; and whether each was followed.
pub(crate) fn taken_in_the_project(name: &str, order: Order, modules: &Modules<'_>) -> TakenIn {
    let mut held = Held::one(name.to_owned());
    let every = held.follow(order, modules, &BTreeSet::new());
    let ours = |name: &String| {
        let mut over = prefixes(name).skip(1);
        let found = over.find_map(|module| match modules.resolver.find_in(module, order) {
            Found::File { path, .. } => Some(path),
            _ => None,
        });
        found.is_some_and(|path| modules.place(&path, false).owner == Some(ModuleOrigin::Project))
    };
    let certain = held.names.into_iter();
    let perhaps = held.perhaps.into_iter();
    TakenIn {
        certain: certain
            .filter(|taken| taken != name && ours(taken))
            .collect(),
        perhaps: perhaps.filter(|(taken, _)| ours(taken)).collect(),
        every,
    }
}

/// What the project's modules take a name from ([`taken_in_the_project`]).
pub(crate) struct TakenIn {
    certain: Vec<String>,
    perhaps: BTreeMap<String, String>,
    pub every: bool,
}

/// What is known of `first` in the module of the project at `path` that nothing in it gives the name: that it may be bound all
/// the same, where what binds it there is not read.
fn not_said(module: &str, path: &Path, first: &str, order: Order, modules: &Modules<'_>) -> Held {
    // Asked once the module has run, as another's import of it is.
    let mut asking = import_of(module, 0);
    asking.context.function = true;
    let written = Written {
        file: path,
        import: &asking,
        order,
    };
    let mut held = Held::default();
    // What its `__getattr__` serves is from anywhere, whether its `__all__` lists it or not.
    let binds = modules.binds(written, module, path, first);
    if matches!(binds, Binds::Unknown | Binds::Served { .. }) {
        held.gone.push(Gone {
            module: format!("{module}.{first}"),
            missing: false,
            why: not_read(module, first),
            parts: vec![first.to_owned()],
        });
    }
    held
}

/// What the module of the project that the dotted name `name` is of gives it, where it takes it from elsewhere: by an
/// import, an assignment or a `*` import in it. And which of those names are the module's own that an assignment gives, for
/// what is assigned to them is among them.
fn taken_from(name: &str, order: Order, modules: &Modules<'_>) -> (Held, BTreeSet<String>) {
    let mut followed = BTreeSet::new();
    let held = prefixes(name).skip(1).find_map(|module| {
        let found = modules.resolver.find_in(module, order);
        match found {
            Found::File { path, package, .. } => Some((module, path, package)),
            _ => None,
        }
    });
    let Some((module, path, package)) = held else {
        return (Held::default(), followed);
    };
    let Some(facts) = modules.facts_at(&path) else {
        return (Held::default(), followed);
    };
    let parts: Vec<String> = name[module.len() + 1..]
        .split('.')
        .map(str::to_owned)
        .collect();
    let Some((first, rest)) = parts.split_first() else {
        return (Held::default(), followed);
    };
    let reading = Reading {
        facts: &facts,
        file: &path,
        modules,
    };
    let imported = |import: &Import| {
        let resolution = modules.resolve_in_it((module, package), import, order);
        match resolution.module {
            Some(module) => Held::one(named_by(import, module)),
            None => Held {
                unnamed: import.name.iter().map(|name| vec![name.clone()]).collect(),
                open: Some(format!(
                    "`{module}` imports `{first}` past the top-level package"
                )),
                ..Held::default()
            },
        }
    };
    let of_the_name = facts.imported.iter().filter(|given| given.name == *first);
    let mut given: Vec<Held> = of_the_name
        .filter_map(|given| facts.imports.get(given.import))
        .map(imported)
        .collect();
    for alias in facts.aliases.iter().filter(|alias| alias.name == *first) {
        let Some(read) = facts.references.get(alias.reference) else {
            continue;
        };
        let held = |followed: &mut Followed| {
            reading.held(read.into(), order, OfItsOwn::ByItsModule, followed)
        };
        let held = Followed::default().to(alias.reference, &[], held);
        let own = &modules.place(&path, false).names;
        let is_own = |name: &&String| {
            let mut above = prefixes(name).skip(1);
            above.any(|module| own.contains(module))
        };
        let all = held.names.iter().chain(held.perhaps.keys());
        followed.extend(all.filter(is_own).map(|name| longer(name, rest)));
        given.push(held);
    }
    for star in stars_of(&facts) {
        let resolution = modules.resolve_in_it((module, package), star, order);
        if let (Some(from), Found::File { path: at, .. }) = (resolution.module, resolution.found) {
            let written = Written {
                file: &path,
                import: star,
                order,
            };
            if modules.star_binds(written, &from, &at, first, &mut Vec::new()) == Binds::Yes {
                given.push(Held::one(format!("{from}.{first}")));
            }
        }
    }
    given.dedup();
    let held = match given.as_slice() {
        [] => not_said(module, &path, first, order, modules),
        [one] => one.clone(),
        _ => {
            let each: BTreeSet<&String> = given.iter().flat_map(|held| &held.names).collect();
            let why = format!("`{module}` takes `{first}` from {}", listed(&each));
            let mut all = Held::default();
            for held in given {
                all.doubt(held, &why);
            }
            all
        }
    };
    (held.of(rest), followed)
}

impl Held {
    /// Whether it holds no name, nor why one is not known.
    fn is_nothing(&self) -> bool {
        *self
            == Held {
                long: self.long.clone(),
                spread: self.spread.clone(),
                ..Held::default()
            }
    }

    fn one(name: String) -> Held {
        Held {
            names: BTreeSet::from([name]),
            ..Held::default()
        }
    }
}

/// The `*` imports that bind names of a module.
fn stars_of(facts: &Facts) -> impl Iterator<Item = &Import> {
    facts
        .imports
        .iter()
        .filter(|import| import.name.as_deref() == Some("*"))
}

/// One module, as its names are read.
#[derive(Clone, Copy)]
struct Reading<'f, 'm, 'p> {
    facts: &'f Facts,
    file: &'f Path,
    modules: &'m Modules<'p>,
}

impl Reading<'_, '_, '_> {
    /// What `read` may name, each module among it by the name its import gives it; and, of a builtin's name that the module
    /// binds only under a condition, the builtin.
    fn held(&self, read: Read<'_>, order: Order, own: OfItsOwn, followed: &mut Followed) -> Held {
        let mut held = self.given(read, order, own, followed);
        if let Some(first) = read.parts.first().filter(|_| self.may_be_a_builtin(read)) {
            let why = format!(
                "`{first}` is bound only where a condition holds, and is the builtin where it does not"
            );
            may_be(&mut held.perhaps, [(read.parts.join("."), why)]);
        }
        held
    }

    /// Whether a name of the module's is a builtin's, and every statement that binds it may not run.
    fn may_be_a_builtin(&self, read: Read<'_>) -> bool {
        let builtins = &self.modules.resolver.environment().builtin_names;
        let first = read.parts.first();
        let bound = matches!(read.resolved.bound, Some("local" | "import"));
        bound
            && !self.is_a_functions(read)
            && first.is_some_and(|first| {
                builtins.contains(first)
                    && (is_symbol(self.facts, first) || is_set_elsewhere(self.facts, first))
                    && !self.modules.always_binds(self.file, first)
            })
    }

    fn given(&self, read: Read<'_>, order: Order, own: OfItsOwn, followed: &mut Followed) -> Held {
        let Some((first, rest)) = read.parts.split_first() else {
            return Held::default();
        };
        let mut aliases = || {
            let mut to = Vec::new();
            let some = !self.names_nothing(&read.resolved.aliases);
            // Those that do not come back to themselves first: what the name is before anything is taken of it.
            let (comes_back, plain): (Vec<usize>, Vec<usize>) = read
                .resolved
                .aliases
                .iter()
                .filter(|_| some)
                .partition(|at| self.comes_back(**at));
            for at in plain.iter().chain(&comes_back) {
                if followed.is_enough(*at) {
                    let mut spread = self.parts_taken(&read.resolved.aliases);
                    spread.extend(rest.iter().cloned());
                    to.push(Held {
                        spread,
                        ..Held::default()
                    });
                    continue;
                }
                if let Some(read) = self.facts.references.get(*at) {
                    to.push(followed.to(*at, rest, |followed| {
                        self.held(read.into(), order, OfItsOwn::ByItsModule, followed)
                    }));
                }
            }
            let mut left = Held::default();
            for held in &to {
                left.long.extend(held.long.iter().cloned());
                left.spread.extend(held.spread.iter().cloned());
            }
            let mut given: Vec<Held> = to
                .into_iter()
                // Of a name that names nothing here (`x.annotation`), nothing is said: the name is read as the other it is
                // given, as one that an import and something else bind is read as the import (spike 0693).
                .filter(|held| !held.is_nothing())
                .collect();
            given.dedup();
            (given, left)
        };
        if read.resolved.bound == Some("import") {
            let mut held = self.imported(read, order);
            if !self.is_a_functions(read) && stars_of(self.facts).next().is_some() {
                let why = format!("`{first}` is imported, and a `*` import binds it too");
                let names = self.given_by_stars(read, order).1.into_iter();
                let names = names.filter(|name| !held.names.contains(name));
                let names: Vec<_> = names.map(|name| (name, why.clone())).collect();
                may_be(&mut held.perhaps, names);
            }
            let (given, left) = aliases();
            held.and(left);
            for alias in given {
                let why = format!("`{first}` is imported, and assigned too");
                held.doubt(alias, &why);
            }
            return held;
        }
        let mut held = if read.resolved.declined == Some("star-import") {
            self.starred(read, order)
        } else {
            let mut held = self.its_own(read, own);
            // And what a `*` import gives it for certain: which of the two it is turns on their order, which is not read.
            if read.resolved.bound == Some("local")
                && !self.is_a_functions(read)
                && stars_of(self.facts).next().is_some()
            {
                let why = format!("`{first}` is bound here, and a `*` import binds it too");
                let names = self.given_by_stars(read, order).1.into_iter();
                may_be(&mut held.perhaps, names.map(|name| (name, why.clone())));
            }
            held
        };
        let (given, left) = aliases();
        held.and(left);
        match given.as_slice() {
            [] => {}
            [one] => held.and(one.clone()),
            several => {
                let names: BTreeSet<&String> =
                    several.iter().flat_map(|held| &held.names).collect();
                let why = format!("`{first}` is assigned {}", listed(&names));
                for alias in several {
                    held.doubt(alias.clone(), &why);
                }
            }
        }
        held
    }

    /// Whether the read `at` is given, by way of others, what is itself given by it.
    fn comes_back(&self, at: usize) -> bool {
        let given = |at: usize| {
            let read = self.facts.references.get(at);
            read.map_or(&[][..], |read| read.resolved.aliases.as_slice())
        };
        let (mut met, mut queue) = (BTreeSet::new(), given(at).to_vec());
        while let Some(next) = queue.pop() {
            if next == at {
                return true;
            }
            if met.insert(next) {
                queue.extend(given(next));
            }
        }
        false
    }

    /// What is taken of a name by any of the reads `aliases`, and by those they are given.
    fn parts_taken(&self, aliases: &[usize]) -> BTreeSet<String> {
        let (mut met, mut queue) = (BTreeSet::new(), aliases.to_vec());
        let mut parts = BTreeSet::new();
        while let Some(at) = queue.pop() {
            if let Some(read) = self.facts.references.get(at).filter(|_| met.insert(at)) {
                parts.extend(read.parts.iter().skip(1).cloned());
                queue.extend(&read.resolved.aliases);
            }
        }
        parts
    }

    /// Whether none of the reads `aliases`, nor any that they are given, names anything: a parameter that a loop takes apart
    /// (`func = func.__func__`), which comes back to itself in more ways than are worth walking.
    fn names_nothing(&self, aliases: &[usize]) -> bool {
        let (mut met, mut queue) = (BTreeSet::new(), aliases.to_vec());
        while let Some(at) = queue.pop() {
            let Some(read) = self.facts.references.get(at).filter(|_| met.insert(at)) else {
                continue;
            };
            let resolved = &read.resolved;
            let nothing = resolved.bound == Some("local")
                && self.is_a_functions(read.into())
                && resolved.qualified.is_none()
                && resolved.declined.is_none()
                && !resolved.opaque;
            if !nothing {
                return false;
            }
            queue.extend(&resolved.aliases);
        }
        true
    }

    /// Whether a name is a function's own, and none of the module's, whatever the module calls by it.
    fn is_a_functions(&self, read: Read<'_>) -> bool {
        matches!(
            read.resolved.lookup,
            Some("fast" | "cell" | "free" | "class_or_free")
        )
    }

    /// A name that no import gives: a builtin's, or one the module binds.
    fn its_own(&self, read: Read<'_>, own: OfItsOwn) -> Held {
        let written = read.parts.join(".");
        let mut held = Held::default();
        if read.resolved.bound == Some("local") && !self.is_a_functions(read) {
            let names = &self.modules.place(self.file, false).names;
            let own = names.iter().map(|module| format!("{module}.{written}"));
            held.names.extend(own);
        }
        // What an assignment gives it that no name says is read as it is written, as eess-ts reads one it cannot follow.
        let as_written =
            read.resolved.qualified.is_some() || own == OfItsOwn::AsWritten || read.resolved.opaque;
        held.names.extend(as_written.then_some(written));
        held
    }

    /// A name that no scope binds, in a module with a `*` import: what the modules it takes all of give, or the name
    /// itself where none binds it.
    fn starred(&self, read: Read<'_>, order: Order) -> Held {
        let written = read.parts.join(".");
        let why = may_be_starred(&written);
        let (mut held, mut sure, open) = self.given_by_stars(read, order);
        match sure.as_slice() {
            [] if !open => {
                held.names.insert(written);
            }
            [one] if !open => {
                held.names.insert(one.clone());
            }
            _ => {
                sure.push(written);
                let each = sure.into_iter().map(|name| (name, why.clone()));
                may_be(&mut held.perhaps, each);
            }
        }
        held.open = (!held.unnamed.is_empty()).then_some(why);
        held
    }

    /// What the module's `*` imports may give a name, the names they give it for certain, and whether one of them is not
    /// read.
    fn given_by_stars(&self, read: Read<'_>, order: Order) -> (Held, Vec<String>, bool) {
        let written = read.parts.join(".");
        let (mut held, mut sure, mut open) = (Held::default(), Vec::new(), false);
        let Some(first) = read.parts.first() else {
            return (held, sure, open);
        };
        let why = may_be_starred(&written);
        // The module that gives a builtin's name for certain only where a condition holds, unless another always does.
        let builtins = &self.modules.resolver.environment().builtin_names;
        let (mut may_fail, mut always) = (None, !builtins.contains(first));
        for star in stars_of(self.facts) {
            let located = self.modules.located(self.file, star);
            let resolution = self.modules.resolve(self.file, &located, order);
            let Some(module) = resolution.module else {
                held.unnamed.insert(read.parts.to_vec());
                open = true;
                continue;
            };
            let resolver = &self.modules.resolver;
            let of_python = resolver.origin_of(&resolution.found) == Some(ModuleOrigin::Stdlib);
            if of_python && module == "builtins" && builtins.contains(first) {
                always = true;
                sure.push(format!("{module}.{written}"));
                continue;
            }
            if of_python && OF_BUILTINS_ALONE.contains(&first.as_str()) {
                continue;
            }
            let named = self.modules.named(self.file, &located, order);
            held.gone.extend(gone(&named, read.parts));
            let binds = self.star_binds(&located, &module, &resolution.found, order, first);
            let name = format!("{module}.{written}");
            match binds {
                Binds::No => {}
                Binds::Unknown => {
                    open = true;
                    may_be(&mut held.perhaps, [(name, why.clone())]);
                }
                _ => {
                    if let Found::File { path, .. } = &resolution.found {
                        always |= self.modules.always_binds(path, first);
                    }
                    may_fail.get_or_insert(module);
                    sure.push(name);
                }
            }
        }
        if let Some(module) = may_fail.filter(|_| !always) {
            let why = format!(
                "`{module}` binds `{first}` only where a condition holds, and it is the builtin where it does not"
            );
            may_be(&mut held.perhaps, [(written, why)]);
        }
        // One module taken whole twice gives one name.
        sure.sort_unstable();
        sure.dedup();
        (held, sure, open)
    }

    /// Whether the `*` import `star`, of the module `module` that is found as `found`, binds `name`.
    fn star_binds(
        &self,
        star: &Import,
        module: &str,
        found: &Found,
        order: Order,
        name: &str,
    ) -> Binds {
        match found {
            Found::File { path, .. } => {
                let written = Written {
                    file: self.file,
                    import: star,
                    order,
                };
                self.modules
                    .star_binds(written, module, path, name, &mut Vec::new())
            }
            // A folder binds nothing, but the modules of it that are loaded.
            Found::Namespace { .. } => Binds::No,
            _ => Binds::Unknown,
        }
    }

    /// What the imports that bind a name give it: the one, or each of several.
    fn imported(&self, read: Read<'_>, order: Order) -> Held {
        let written = read.parts.join(".");
        let resolution = read.resolved;
        let mut held = Held::default();
        let Some((_, rest)) = read.parts.split_first() else {
            return held;
        };
        let imports = resolution.imports.iter();
        let imports = imports.filter_map(|at| self.facts.imports.get(*at));
        let imports = imports.map(|import| self.modules.located(self.file, import));
        for import in imports {
            let module = self.modules.resolve(self.file, &import, order).module;
            let of_it: Vec<String> = match (&import.kind, &import.name) {
                (ImportKind::From, Some(name)) => std::iter::once(name.clone())
                    .chain(rest.iter().cloned())
                    .collect(),
                _ => rest.to_vec(),
            };
            let Some(module) = module else {
                held.unnamed.insert(of_it);
                continue;
            };
            let named = self.modules.named(self.file, &import, order);
            held.gone.extend(gone(&named, &of_it));
            let name = std::iter::once(named_by(&import, module)).chain(rest.iter().cloned());
            held.names.insert(name.collect::<Vec<_>>().join("."));
        }
        if held.names.is_empty() && held.unnamed.is_empty() {
            held.names.extend(resolution.qualified.clone());
        }
        held.open = match resolution.declined {
            None => None,
            Some(_) if !held.unnamed.is_empty() => Some(format!(
                "`{written}` is imported past the top-level package"
            )),
            Some(_) => (held.names.len() > 1).then(|| {
                let from = held.names.iter().map(|name| format!("`{name}`"));
                let from: Vec<String> = from.collect();
                format!("`{written}` is imported as {}", from.join(" and "))
            }),
        };
        held
    }
}

/// Why a name that a `*` import may bind is not known, and what would say it.
fn may_be_starred(written: &str) -> String {
    format!("a `*` import may bind `{written}`; import each name that the module takes")
}

/// What an import of `module` names by the name it binds: `import a.b` binds `a`, and `import a.b as c` the module.
fn named_by(import: &Import, module: String) -> String {
    match (import.kind, &import.name, &import.asname) {
        (ImportKind::From, Some(name), _) => format!("{module}.{name}"),
        (ImportKind::Import, _, None) => first_name(&module),
        _ => module,
    }
}

/// What an import names that nothing holds, or that may be another than the one found: the module it is written
/// from, or what it takes of it.
fn gone(named: &Named, parts: &[String]) -> Vec<Gone> {
    let gone = |module: &str, missing: bool, why: String| Gone {
        module: module.to_owned(),
        missing,
        why,
        parts: parts.to_vec(),
    };
    let another = |module: &str| {
        format!("`{module}`, which it comes from, may be another module than the one found")
    };
    named
        .things()
        .filter_map(|thing| match thing {
            Thing::Unplaced { names, missing, .. } => {
                let module = names.first()?;
                let why = format!("`{module}`, which it comes from, is no module eess-py finds");
                Some(gone(module, *missing, why))
            }
            Thing::Module(module) if !module.is_the_one() => {
                Some(gone(&module.name, false, another(&module.name)))
            }
            Thing::Perhaps {
                name,
                owner: Some(ModuleOrigin::Project),
                why,
                ..
            } => Some(gone(name, false, why.clone())),
            _ => None,
        })
        .collect()
}
