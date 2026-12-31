//! What gives a name what it is, in the module that binds it (plan 0686, tasks 39 and 93; spike 0759): its imports, the `*`
//! imports, the assignments of another name, and the builtin of that name. One binding is read here and no more: what each way
//! leads to is followed by [`super::walk`].
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use super::nodes::FileId;
use super::{OfItsOwn, listed, walk};
use crate::bindings::{Binds, is_set_elsewhere, is_symbol};
use crate::compiled::a_star_gives;
use crate::facts::{Binder, Facts, Import, ImportKind, Resolution};
use crate::imports::{Held, Lacked, held_import, import_of};
use crate::modules::{Modules, Named, Thing, Written, not_read};
use crate::resolve::{Found, ModuleOrigin, Order, first_name};

/// A word of the source, or of a reason.
pub(crate) type Word = Arc<str>;

/// The builtins that no module of the standard library but `builtins` gives to a `*` import, on any Python that eess-py reads:
/// each module of each is asked by the wide run (`conformance/record/py/wide_names.py`).
const OF_BUILTINS_ALONE: [&str; 2] = ["Exception", "BaseException"];

/// How far a way says what a name is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Stand {
    /// Whether the name may be something else instead.
    pub doubted: bool,
    /// Whether the name is another than the one asked for where this way leads to another. One that an import overrules, or
    /// that only says the name itself, does not count.
    pub counts: bool,
}

impl Stand {
    pub(super) const SURE: Stand = Stand {
        doubted: false,
        counts: true,
    };
    const DOUBTED: Stand = Stand {
        doubted: true,
        counts: true,
    };
    /// What may be, and is nothing against what else the name is.
    pub(super) const ASIDE: Stand = Stand {
        doubted: true,
        counts: false,
    };
    const ITSELF: Stand = Stand {
        doubted: false,
        counts: false,
    };

    /// Whether `new` is this or what one more way beside it makes (the solver's claim).
    #[cfg(debug_assertions)]
    pub(super) fn grows_into(self, new: Stand) -> bool {
        (self.doubted || !new.doubted) && (!self.counts || new.counts)
    }

    /// Of one way after the other.
    pub(super) fn then(self, next: Stand) -> Stand {
        Stand {
            doubted: self.doubted || next.doubted,
            counts: self.counts && next.counts,
        }
    }

    /// Of one way beside the other, to one thing.
    pub(super) fn or(self, other: Stand) -> Stand {
        Stand {
            doubted: self.doubted && other.doubted,
            counts: self.counts || other.counts,
        }
    }
}

/// What a way leads to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum To {
    /// What a dotted name is, which an import gives.
    Dotted(String),
    /// The name itself and no other, by each name that it has: a builtin's, one that nothing says, or the module's own.
    Itself(Vec<String>),
    /// The same, where the class's body or the function that reads it defines it: what `Outer`'s body reads as `Inner` is
    /// `app.Outer.Inner`, and nobody there names `app.Outer`.
    OfItsBody(Vec<String>),
    /// What another read of the module is, by its index in the references.
    Read(usize),
}

impl To {
    fn itself(name: &str) -> To {
        To::Itself(vec![name.to_owned()])
    }

    /// Whether it is a name of its own, and leads to no other.
    pub(super) fn is_its_own(&self) -> bool {
        match self {
            To::Itself(_) | To::OfItsBody(_) => true,
            To::Dotted(_) | To::Read(_) => false,
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Way {
    pub to: To,
    pub stand: Stand,
    /// Why it is doubted.
    pub why: Option<Word>,
}

impl Way {
    /// Whether it is the builtin that the name is where a condition does not hold.
    pub(super) fn may_be_the_builtin(&self) -> bool {
        self.to.is_its_own() && self.stand == Stand::ASIDE
    }

    /// Whether it says for certain what the name is.
    pub(super) fn is_certain(&self) -> bool {
        self.stand == Stand::SURE
    }
}

/// A module that a name is imported from, and that is not known.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Gap {
    pub module: Word,
    /// Whether the module's name may settle what it is not ([`Modules::settles`]).
    pub missing: bool,
    pub why: Word,
    /// What is taken of it: whatever the module is, this it defines.
    pub part: Option<Word>,
    /// Whether nothing is taken of that.
    pub last: bool,
    /// Whether the part is a module that is found, which its package may bind to another: what is taken of it is the module's.
    pub of_a_module: bool,
    /// Where nothing holds the module.
    pub lacked: Option<Lacked>,
    /// Whether it may give any name, whatever is asked for: the module is one of the project's that is found and not read, or
    /// what a call imports whose module the source does not say, of which `part` is taken.
    pub unread: bool,
}

/// What gives one name what it is.
#[derive(Clone, Debug, Default)]
pub(super) struct Ways {
    pub ways: Vec<Way>,
    pub gaps: Vec<Gap>,
    /// Whether it may be something that none of them says: a definition, a value, what is imported past the top.
    pub rest: bool,
    /// What it is where it is that rest and nothing but a `*` import of a module that is not found may give it: its name in each
    /// such module.
    pub starred: Vec<Word>,
    /// Why it is not known which of several it is.
    pub parted: Option<Word>,
    /// Whether it may be a value that no one name says.
    pub value: bool,
    /// The classes and the functions of its module that it may be, each by its qualname.
    pub defined: Vec<Word>,
}

impl Ways {
    fn add(&mut self, to: To, stand: Stand, why: Option<&Word>) {
        let why = why.cloned();
        self.ways.push(Way { to, stand, why });
    }

    /// What is imported past the top-level package: nobody knows what, but that it is what it takes of it, each of `parts`.
    fn add_past<'n>(&mut self, why: Word, parts: impl IntoIterator<Item = Option<&'n str>>) {
        self.gaps.extend(parts.into_iter().map(|part| Gap {
            module: "".into(),
            missing: false,
            why: why.clone(),
            part: part.map(Into::into),
            last: true,
            of_a_module: false,
            lacked: None,
            unread: false,
        }));
        (self.rest, self.parted) = (true, Some(why));
    }

    /// How many of them say for certain what it is.
    pub(super) fn certain(&self) -> usize {
        self.ways.iter().filter(|way| way.is_certain()).count()
    }
}

/// What tells a name in one file from the others: how it is looked up there, and what binds it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Told {
    imports: Vec<usize>,
    aliases: Vec<usize>,
    /// The calls of a dotted name whose value it is given, and whether nothing else gives it what no name says
    /// ([`Resolution::held`]).
    held: Vec<usize>,
    held_alone: bool,
    /// Whether one of those calls is known to import a module by a name written out: the name is that module, whatever else
    /// it is given, as a name that an import binds is.
    followed: bool,
    binding: Binding,
    /// Whether the scopes declined to resolve it.
    declined: bool,
    /// Whether it is a function's own, or its class's for certain: none of the module's, whatever the module calls by it.
    pub(super) is_inner: bool,
    /// The definitions of that function or class that it may be, by their index in the module's.
    defs: Vec<usize>,
    opaque: bool,
    value: bool,
    own: OfItsOwn,
}

impl Told {
    /// Whether nothing but a `*` import of the file may bind it.
    pub(super) fn of_a_star(&self) -> bool {
        matches!(self.binding, Binding::Star)
    }

    /// How the name itself stands: what an assignment gives it that no name says is nothing against the names that others do.
    fn beside_others(&self) -> Stand {
        // One that is the module each call it is given imports has those beside it, as the names it is assigned are.
        if self.followed {
            return Stand::ITSELF;
        }
        if self.aliases.is_empty() {
            Stand::SURE
        } else {
            Stand::ITSELF
        }
    }

    pub(super) fn of(resolved: &Resolution, own: OfItsOwn) -> Told {
        Told {
            imports: resolved.imports.clone(),
            aliases: resolved.aliases.clone(),
            held: resolved.held.clone(),
            held_alone: resolved.held_alone,
            followed: false,
            binding: Binding::of(resolved),
            declined: resolved.declined.is_some(),
            is_inner: resolved.in_a_function || resolved.in_its_class(),
            defs: resolved
                .own
                .as_ref()
                .map_or_else(Vec::new, |own| own.defs.clone()),
            opaque: resolved.opaque,
            value: resolved.value,
            own,
        }
    }
}

/// What binds a name where it is read, as the scopes say it (`Binder` in `scopes/names.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Binding {
    /// An import, one that the scopes resolve or one written relative or twice.
    Import,
    /// An assignment, a parameter, a definition.
    Local,
    /// No scope: a builtin, or a name that nothing defines.
    Unbound,
    /// No scope, and the module has a `*` import that may.
    Star,
    /// What no kind says, so that what the name is is not known: never a pass.
    Unknown,
}

impl Binding {
    /// What the scopes say binds it, matched with every kind they have: a new one stops the build here.
    pub(super) fn of(resolved: &Resolution) -> Binding {
        match resolved.binder {
            Binder::Import => Binding::Import,
            Binder::Local => Binding::Local,
            Binder::Unbound => Binding::Unbound,
            Binder::StarImport => Binding::Star,
            // A read of no dotted name, which no node is made of (`Kept::read`): never a pass all the same.
            Binder::NoName => Binding::Unknown,
        }
    }
}

/// One module, as its names are read under one order of the roots.
#[derive(Clone, Copy)]
pub(super) struct Reading<'f, 'm, 'p> {
    pub facts: &'f Facts,
    pub at: FileId,
    pub file: &'f Path,
    pub modules: &'m Modules<'p>,
    pub order: Order,
}

/// What the `*` imports of a module give a name that others take of it ([`Reading::given_by_stars`]).
type GivenByStars = (BTreeSet<String>, Vec<(String, bool)>, bool);

/// What the `*` imports of a module may give a name.
#[derive(Default)]
struct Starred {
    /// The names they give it for certain, each once.
    sure: BTreeSet<String>,
    /// Those that a module which is not read may give.
    perhaps: Vec<String>,
    /// The modules of the project's own that are found and not read, each with the name it may give, which is among `perhaps`
    /// too: it may give it whatever the name is.
    unread: Vec<(String, String)>,
    gaps: Vec<Gap>,
    /// Whether one goes past the top-level package.
    past: bool,
    /// The module that gives a builtin's name only where a condition holds, where no other always gives it.
    may_fail: Option<String>,
}

impl Starred {
    /// Every name they may give it, for certain or not: but not what a module that is not read may, which
    /// [`Starred::of_the_unread`] says.
    fn given(self) -> impl Iterator<Item = String> {
        let unread = self.unread;
        let read = move |name: &String| !unread.iter().any(|(_, given)| given == name);
        self.sure.into_iter().chain(self.perhaps).filter(read)
    }

    /// Why `first`, which the module binds itself (`how`), is not known where a `*` import takes of a module of the project
    /// that is not read: which of the two it is turns on their order, which is not read, as for a module that is read and
    /// binds the name.
    fn of_the_unread(&self, first: &str, how: &str) -> Vec<Gap> {
        let gap = |(module, _): &(String, String)| {
            Gap {
            module: module.as_str().into(),
            missing: false,
            why: format!(
                "`{first}` {how}, and a `*` import of `{module}`, a module of the project that is not read, may bind it too; correct the file, or run the rules on the Python that it is written for"
            )
            .into(),
            part: Some(first.into()),
            last: true,
            of_a_module: false,
            lacked: None,
            unread: true,
        }
        };
        self.unread.iter().map(gap).collect()
    }
}

impl Reading<'_, '_, '_> {
    /// What gives `first` what it is, as the module itself reads it.
    pub(super) fn of_a_read(&self, first: &str, told: &Told) -> Ways {
        // A name given what a call that imports a module by name returns is the module, as `import m as k` binds it, where
        // the call is such a function for certain and writes the name out (bug 1009); what any other call gives it is what
        // no name says, beside that, as for a name that an import binds and a call gives a value too.
        let (held, doubts) = self.held(first, &told.held);
        let alone = told.held_alone && held.len() == told.held.len();
        let followed = Told {
            opaque: told.opaque && !alone,
            value: told.value && !alone,
            followed: true,
            ..told.clone()
        };
        let told = if held.is_empty() { told } else { &followed };
        let is_defined = !told.is_inner && defines(self.facts, first);
        let own = self.own_definitions(told).map(Word::from);
        let mut ways = Ways {
            value: told.value,
            defined: own.chain(is_defined.then(|| first.into())).collect(),
            ..Ways::default()
        };
        if self.may_be_the_builtin(first, told) {
            let why = format!(
                "`{first}` is bound only where a condition holds, and is the builtin where it does not"
            );
            // Where an import may fail, the builtin is what the name is then: it counts against the import.
            let stand = if told.binding == Binding::Import && self.import_may_fail(told) {
                Stand::DOUBTED
            } else {
                Stand::ASIDE
            };
            ways.add(To::itself(first), stand, Some(&why.into()));
        }
        let has_stars = !told.is_inner && stars_of(self.facts).next().is_some();
        // An import is what the name is, whatever else binds it (spike 0693), but where the import may fail.
        let mut assigned = (Stand::SURE, None);
        if told.binding == Binding::Unknown {
            let why = format!("what binds `{first}` is not read: the scopes say nothing of it");
            ways.add_past(why.into(), [Some(first)]);
            return ways;
        }
        if told.binding == Binding::Import {
            self.add_imports(&mut ways, first, told);
            if has_stars {
                let why = format!("`{first}` is imported, and a `*` import binds it too").into();
                let starred = self.starred(first);
                ways.gaps
                    .extend(starred.of_the_unread(first, "is imported"));
                for name in starred.given() {
                    ways.add(To::Dotted(name), Stand::ASIDE, Some(&why));
                }
            }
            if self.import_may_fail(told) {
                // `def loads`, then `try: from _speedups import loads`: where the import fails, the other is the name.
                if is_defined {
                    let names = self.by_its_module(first);
                    ways.add(To::Itself(names), Stand::SURE, None);
                }
                if is_defined || !told.aliases.is_empty() {
                    let why = format!(
                        "`{first}` is imported where the import may fail, and bound otherwise too"
                    );
                    ways.parted = Some(why.into());
                }
            } else {
                let why = format!("`{first}` is imported, and assigned too").into();
                assigned = (Stand::ASIDE, Some(why));
            }
        } else if told.binding == Binding::Star {
            self.add_stars(&mut ways, first, told);
        } else if let Some(module) = self.own_module(first, told) {
            ways.add(To::Dotted(module), Stand::SURE, None);
        } else {
            self.add_its_own(&mut ways, first, told);
            if told.binding == Binding::Local && has_stars {
                // Which of the two it is turns on their order, which is not read.
                let why = format!("`{first}` is bound here, and a `*` import binds it too").into();
                let starred = self.starred(first);
                ways.gaps
                    .extend(starred.of_the_unread(first, "is bound here"));
                for name in starred.given() {
                    ways.add(To::Dotted(name), Stand::DOUBTED, Some(&why));
                }
            }
        }
        for at in &told.aliases {
            ways.add(To::Read(*at), assigned.0, assigned.1.as_ref());
        }
        let modules = self.add_held(&mut ways, &held, &assigned);
        if ways.parted.is_none() && ways.certain() > 1 {
            let given = told.aliases.iter();
            let given = given.filter_map(|at| self.facts.references.get(*at));
            let given = given.map(|read| &read.name).chain(&modules);
            let given: BTreeSet<&String> = given.collect();
            let given = listed(&given);
            ways.parted = Some(if told.declined {
                format!("`{first}` is given by a `*` import, and assigned {given}").into()
            } else {
                format!("`{first}` is assigned {given}").into()
            });
        }
        self.add_doubts(&mut ways, first, &doubts, None);
        ways
    }

    /// Adds the module that each import of `held` binds the name to, as `stand` has what the name is assigned; and says the
    /// modules that they name.
    fn add_held(
        &self,
        ways: &mut Ways,
        held: &[Import],
        stand: &(Stand, Option<Word>),
    ) -> Vec<String> {
        for import in held {
            let import = self.modules.located(self.file, import);
            let module = self.modules.resolve(self.file, &import, self.order).module;
            let Some(module) = module else { continue };
            ways.gaps.extend(self.gaps_of(&import, None));
            let name = named_by(&import, module);
            ways.add(To::Dotted(name), stand.0, stand.1.as_ref());
        }
        let modules = held.iter();
        modules.filter_map(|import| import.module.clone()).collect()
    }

    /// Adds what calls that import a module by name give `first`, a name of the module's own, as others take it: the module
    /// (bug 1009); and says each by its name.
    fn held_of_the_module(
        &self,
        ways: &mut Ways,
        module: (&str, bool),
        first: &str,
    ) -> (Vec<String>, Vec<Held>) {
        let held = self.facts.held.iter();
        let held = held.filter(|held| held.name == first);
        let held: Vec<usize> = held.map(|held| held.call).collect();
        let (held, doubts) = self.held(first, &held);
        let mut names = Vec::new();
        for import in &held {
            let resolution = self.modules.resolve_in_it(module, import, self.order);
            let Some(from) = resolution.module else {
                continue;
            };
            let located = self.modules.located(self.file, import);
            ways.gaps.extend(self.gaps_of(&located, None));
            let name = named_by(import, from);
            ways.add(To::Dotted(name.clone()), Stand::SURE, None);
            names.push(name);
        }
        (names, doubts)
    }

    /// The import that each call makes whose value `first` is given and that imports a module by a name written out, for
    /// certain; and what the others say that may ([`imports::held_import`]).
    fn held(&self, first: &str, calls: &[usize]) -> (Vec<Import>, Vec<Held>) {
        let held = |at: &usize| held_import(*at, first, self.facts, self.file, self.modules);
        let (mut imports, mut doubts) = (Vec::new(), Vec::new());
        for held in calls.iter().flat_map(held) {
            match held {
                Held::Import(import) => imports.push(import),
                doubt => doubts.push(doubt),
            }
        }
        (imports, doubts)
    }

    /// Adds what a call gives `first` that may import a module by name and is not known to: the module, in doubt, where which
    /// function the call is of is not known (a `*` import may bind `__import__`), said as for a call of that function itself;
    /// and that what is taken of the name may be anything, where the call does not write all that Python reads the module
    /// from, as the import is not known to the rules of imports. `module`: the module whose name it is, where others take it of that.
    fn add_doubts(
        &self,
        ways: &mut Ways,
        first: &str,
        doubts: &[Held],
        module: Option<(&str, bool)>,
    ) {
        for doubt in doubts {
            match doubt {
                Held::Import(_) => {}
                Held::Perhaps(import, why) => {
                    let located = self.modules.located(self.file, import);
                    let resolution = match module {
                        Some(module) => self.modules.resolve_in_it(module, import, self.order),
                        None => self.modules.resolve(self.file, &located, self.order),
                    };
                    let Some(found) = resolution.module else {
                        continue;
                    };
                    ways.gaps.extend(self.gaps_of(&located, None));
                    let to = To::Dotted(named_by(import, found));
                    if !ways.ways.iter().any(|way| way.to == to) {
                        ways.add(to, Stand::DOUBTED, Some(&why.as_str().into()));
                    }
                }
                Held::NotKnown(why) => ways.gaps.push(Gap {
                    module: first.into(),
                    missing: false,
                    why: why.as_str().into(),
                    // It is a module, whichever: what is not known is what is taken of it.
                    part: None,
                    last: true,
                    of_a_module: false,
                    lacked: None,
                    unread: true,
                }),
            }
        }
    }

    /// Whether every import that binds the name is in a `try` that catches `ImportError`, and so may not bind it.
    fn import_may_fail(&self, told: &Told) -> bool {
        let imports = told
            .imports
            .iter()
            .filter_map(|at| self.facts.imports.get(*at));
        imports.map(|import| import.context.try_import_error).min() == Some(true)
    }

    /// The module of a package's own that a name of its `__init__` that nothing binds is: importing a submodule binds its name in
    /// the package (`from .legacy import x`, then `legacy.old()`).
    fn own_module(&self, first: &str, told: &Told) -> Option<String> {
        let is_init = self.file.file_stem().is_some_and(|stem| stem == "__init__");
        let builtins = &self.modules.resolver.environment().builtin_names;
        // A name that nothing binds, or that a `*` import may: where none gives it, its submodule is it (`from .a import *`, then
        // `a.x`).
        if !matches!(told.binding, Binding::Unbound | Binding::Star)
            || !is_init
            || builtins.contains(first)
        {
            return None;
        }
        let place = self.modules.place(self.file, false);
        let names = place
            .names
            .iter()
            .map(|package| format!("{package}.{first}"));
        let found = |name: &String| {
            let found = self.modules.resolver.find_in(name, self.order);
            matches!(found, Found::File { .. } | Found::Namespace { .. })
        };
        names.into_iter().find(found)
    }

    /// Whether `first` is a builtin's name that the module binds, and every statement that binds it may not run.
    fn may_be_the_builtin(&self, first: &str, told: &Told) -> bool {
        let builtins = &self.modules.resolver.environment().builtin_names;
        matches!(told.binding, Binding::Local | Binding::Import)
            && !told.is_inner
            && builtins.contains(first)
            && (is_symbol(self.facts, first) || is_set_elsewhere(self.facts, first))
            && !self.modules.always_binds(self.file, first)
    }

    /// The name itself, where the module binds it by no import: its own by the module's names, and as it is written where
    /// nothing says what it is, as eess-ts reads one that it cannot follow.
    fn add_its_own(&self, ways: &mut Ways, first: &str, told: &Told) {
        let mut names = Vec::new();
        let is_the_modules = told.binding == Binding::Local && !told.is_inner;
        if is_the_modules {
            names = self.by_its_module(first);
        }
        // What a class's body defines is `module.Outer.Inner`; what a function does has a name that no rule can write.
        let own: BTreeSet<&str> = self.own_definitions(told).collect();
        let own = own.into_iter().flat_map(|name| self.by_its_module(name));
        let own: Vec<String> = own.collect();
        let mut to: fn(Vec<String>) -> To = To::Itself;
        if is_the_modules && !own.is_empty() {
            let why = format!(
                "`{first}` is the class's own where a condition holds, and the module's where it does not"
            );
            ways.parted = Some(why.into());
            ways.add(To::OfItsBody(own), told.beside_others(), None);
        } else if !own.is_empty() {
            (names, to) = (own, To::OfItsBody);
        }
        if told.binding == Binding::Unbound || told.opaque || told.own == OfItsOwn::AsWritten {
            names.push(first.to_owned());
        }
        if is_the_modules || !names.is_empty() {
            ways.add(to(names), told.beside_others(), None);
        }
    }

    /// What the module defines as `name`, by each name of the module.
    fn by_its_module(&self, name: &str) -> Vec<String> {
        let place = self.modules.place(self.file, false);
        let modules = place.names.iter();
        modules.map(|module| format!("{module}.{name}")).collect()
    }

    /// The classes and the functions that a class's body or a function gives the name, each by its qualname.
    fn own_definitions<'f>(&'f self, told: &'f Told) -> impl Iterator<Item = &'f str> {
        let defs = told.defs.iter().filter_map(|at| self.facts.defs.get(*at));
        defs.map(|def| def.qualname.as_str())
    }

    /// What the imports that bind `first` give it: the one, or each of several.
    fn add_imports(&self, ways: &mut Ways, first: &str, told: &Told) {
        let (mut names, mut past) = (BTreeSet::new(), Vec::new());
        for import in told
            .imports
            .iter()
            .filter_map(|at| self.facts.imports.get(*at))
        {
            let import = self.modules.located(self.file, import);
            let module = self.modules.resolve(self.file, &import, self.order).module;
            let Some(module) = module else {
                past.push(import.name.clone());
                continue;
            };
            ways.gaps
                .extend(self.gaps_of(&import, import.name.as_deref()));
            names.insert(named_by(&import, module));
        }
        if !past.is_empty() {
            let why = format!("`{first}` is imported past the top-level package");
            ways.add_past(why.into(), past.iter().map(Option::as_deref));
        } else if names.len() > 1 {
            let each: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
            ways.parted = Some(format!("`{first}` is imported as {}", each.join(" and ")).into());
        }
        for name in names {
            ways.add(To::Dotted(name), Stand::SURE, None);
        }
    }

    /// What `*` imports give a name that nothing else in the module binds: what the one gives, or the name itself where none
    /// does.
    fn add_stars(&self, ways: &mut Ways, first: &str, told: &Told) {
        let starred = self.starred(first);
        let why: Word = may_be_starred(first).into();
        let known = starred.perhaps.is_empty() && !starred.past && starred.sure.len() < 2;
        if starred.past {
            ways.add_past(why.clone(), [Some(first)]);
        }
        ways.gaps.extend(starred.gaps);
        if let Some(module) = starred.may_fail {
            let why = format!(
                "`{module}` binds `{first}` only where a condition holds, and it is the builtin where it does not"
            );
            ways.add(To::itself(first), Stand::ASIDE, Some(&why.into()));
        }
        let (stand, why) = if known {
            (Stand::SURE, None)
        } else {
            (Stand::DOUBTED, Some(&why))
        };
        if let (true, true, Some(module)) =
            (known, starred.sure.is_empty(), self.own_module(first, told))
        {
            ways.add(To::Dotted(module), Stand::SURE, None);
        } else if known && starred.sure.is_empty() {
            ways.add(To::itself(first), told.beside_others(), None);
        } else if !known {
            ways.add(To::itself(first), stand, why);
        }
        for name in starred.sure.into_iter().chain(starred.perhaps) {
            ways.add(To::Dotted(name), stand, why);
        }
    }

    /// What a `*` import of `module` is told to give, or, where no source says, what the interpreter does.
    fn or_as_python_says(&self, binds: Binds, module: &str, first: &str) -> Binds {
        match binds {
            Binds::Unknown => match a_star_gives(module, first, self.modules) {
                Some(true) => Binds::Yes,
                Some(false) => Binds::No,
                None => Binds::Unknown,
            },
            told => told,
        }
    }

    /// What the module's `*` imports may give `first`.
    fn starred(&self, first: &str) -> Starred {
        let resolver = &self.modules.resolver;
        let is_a_builtin = resolver.environment().builtin_names.contains(first);
        let (mut starred, mut always) = (Starred::default(), !is_a_builtin);
        let not_known = self.gaps_of_stars();
        for (star, gaps) in stars_of(self.facts).zip(&*not_known) {
            let star = self.modules.located(self.file, star);
            let resolution = self.modules.resolve(self.file, &star, self.order);
            let Some(module) = resolution.module else {
                starred.past = true;
                continue;
            };
            // A source of the project that nobody could read may give any name, as a module that is read and binds it does.
            let unread = matches!(&resolution.found, Found::File { path, .. } if self.modules.is_unread_source(path));
            let of_python = resolver.origin_of(&resolution.found) == Some(ModuleOrigin::Stdlib);
            if of_python && module == "builtins" && is_a_builtin {
                always = true;
                starred.sure.insert(format!("{module}.{first}"));
                continue;
            }
            if of_python && OF_BUILTINS_ALONE.contains(&first) {
                continue;
            }
            starred.gaps.extend(taken_of(gaps, first));
            let binds = match &resolution.found {
                Found::File { path, .. } => {
                    let written = Written {
                        file: self.file,
                        import: &star,
                        order: self.order,
                    };
                    let binds = self.modules.star_binds(written, (&module, path, first));
                    always |= !matches!(binds, Binds::No | Binds::Unknown)
                        && self.modules.always_binds(path, first);
                    binds
                }
                // A folder binds nothing, but the modules of it that are loaded.
                Found::Namespace { .. } => Binds::No,
                _ => Binds::Unknown,
            };
            let said = self.or_as_python_says(binds, &module, first);
            always |= said == Binds::Yes && binds == Binds::Unknown;
            let binds = said;
            let name = format!("{module}.{first}");
            if unread && matches!(binds, Binds::Unknown) {
                starred.unread.push((module.clone(), name.clone()));
            }
            match binds {
                // What a `*` import is told: whether the module gives the name, or that it is not known.
                Binds::No | Binds::Itself | Binds::Served { .. } => {}
                Binds::Unknown => starred.perhaps.push(name),
                Binds::Yes => {
                    starred.may_fail.get_or_insert(module);
                    starred.sure.insert(name);
                }
            }
        }
        starred.may_fail = starred.may_fail.filter(|_| !always);
        starred
    }

    /// The names that the module's `*` imports give `first`, as others take it of the module; those that one which is not read may
    /// give, each with whether its file is found; and whether one goes past the top-level package.
    fn given_by_stars(&self, module: (&str, bool), first: &str) -> GivenByStars {
        let (mut gives, mut unread, mut is_from_anywhere) = (BTreeSet::new(), Vec::new(), false);
        for star in stars_of(self.facts) {
            let resolution = self.modules.resolve_in_it(module, star, self.order);
            let Some(from) = resolution.module else {
                is_from_anywhere = true;
                continue;
            };
            let binds = match &resolution.found {
                Found::File { path, .. } => {
                    let written = Written {
                        file: self.file,
                        import: star,
                        order: self.order,
                    };
                    self.modules.star_binds(written, (&from, path, first))
                }
                Found::Namespace { .. } => Binds::No,
                _ => Binds::Unknown,
            };
            match self.or_as_python_says(binds, &from, first) {
                Binds::Yes => drop(gives.insert(format!("{from}.{first}"))),
                Binds::Unknown => {
                    let followed = matches!(resolution.found, Found::File { .. });
                    unread.push((format!("{from}.{first}"), followed));
                }
                Binds::No | Binds::Itself | Binds::Served { .. } => {}
            }
        }
        (gives, unread, is_from_anywhere)
    }

    /// What gives `first` what it is, as others take it of the module, which is found as `module` (its name, and whether it is
    /// a package): where several statements do, each of them may.
    pub(super) fn of_the_module(&self, module: (&str, bool), first: &str) -> Ways {
        let mut ways = Ways {
            value: self
                .facts
                .values
                .binary_search_by(|value| value.as_str().cmp(first))
                .is_ok(),
            defined: defines(self.facts, first)
                .then(|| first.into())
                .into_iter()
                .collect(),
            ..Ways::default()
        };
        let (mut names, mut past) = (BTreeSet::new(), Vec::new());
        let imported = self.facts.imported.iter();
        let imported = imported.filter(|given| given.name == first);
        for import in imported.filter_map(|given| self.facts.imports.get(given.import)) {
            match self
                .modules
                .resolve_in_it(module, import, self.order)
                .module
            {
                Some(from) => {
                    let located = self.modules.located(self.file, import);
                    ways.gaps
                        .extend(self.gaps_of(&located, import.name.as_deref()));
                    names.insert(named_by(import, from));
                }
                None => past.push(import.name.as_deref()),
            }
        }
        // What the module binds itself is no star's, what a `__getattr__` serves is from anywhere, and nobody knows what is past
        // the top-level package.
        let binds = |name| is_symbol(self.facts, name) || is_set_elsewhere(self.facts, name);
        let (given, unread, is_past) = self.given_by_stars(module, first);
        let is_from_anywhere = binds(first) || binds("__getattr__") || is_past;
        names.extend(given);
        for name in &names {
            ways.add(To::Dotted(name.clone()), Stand::SURE, None);
        }
        let aliases = self.facts.aliases.iter();
        for alias in aliases.filter(|alias| alias.name == first) {
            ways.add(To::Read(alias.reference), Stand::SURE, None);
            let read = self.facts.references.get(alias.reference);
            names.extend(read.map(|read| read.name.clone()));
        }
        // What calls that import a module by name give it is the module, as the module's own code reads it (bug 1009).
        let (held, doubts) = self.held_of_the_module(&mut ways, module, first);
        names.extend(held);
        // A class or a function of the module's own beside what else binds the name is one of them too.
        if !ways.defined.is_empty() && !ways.ways.is_empty() {
            let own = format!("{}.{first}", module.0);
            ways.add(To::Itself(vec![own.clone()]), Stand::SURE, None);
            names.insert(own);
        }
        if !past.is_empty() {
            let why = format!(
                "`{}` imports `{first}` past the top-level package",
                module.0
            );
            ways.add_past(why.into(), past);
        } else if ways.ways.len() > 1 {
            let names = listed(&names.iter().collect());
            ways.parted = Some(format!("`{}` takes `{first}` from {names}", module.0).into());
        } else if ways.ways.is_empty() {
            ways.rest = true;
            ways.gaps.extend(self.not_said(module.0, first));
            let gaps = self.gaps_of_stars();
            let gaps = gaps.iter().flat_map(|gaps| taken_of(gaps, first));
            ways.gaps.extend(gaps.filter(|gap| gap.lacked.is_some()));
            if !is_from_anywhere && unread.iter().all(|(_, followed)| !followed) {
                let each = unread.iter().map(|(name, _)| name.as_str().into());
                ways.starred.extend(each);
            }
        }
        // Where nothing else gives the name, what nothing holds is a gap already.
        let otherwise = !ways.ways.is_empty() || !ways.defined.is_empty() || ways.value;
        let why: Word = may_be_starred(first).into();
        for (name, followed) in unread {
            if otherwise || followed {
                ways.add(To::Dotted(name), Stand::ASIDE, Some(&why));
            }
        }
        self.add_doubts(&mut ways, first, &doubts, Some(module));
        ways
    }

    /// What is known of `first` in a module that nothing in it gives the name: that it may be bound all the same, where what
    /// binds it there is not read.
    fn not_said(&self, module: &str, first: &str) -> Option<Gap> {
        // Asked once the module has run, as another's import of it is.
        let mut asking = import_of(module, 0);
        asking.context.function = true;
        let written = Written {
            file: self.file,
            import: &asking,
            order: self.order,
        };
        // What its `__getattr__` serves is from anywhere, whether its `__all__` lists it or not.
        let binds = self.modules.binds(written, module, self.file, first);
        matches!(binds, Binds::Unknown | Binds::Served { .. }).then(|| Gap {
            module: format!("{module}.{first}").into(),
            missing: false,
            why: not_read(module, first).into(),
            part: Some(first.into()),
            last: true,
            of_a_module: false,
            lacked: None,
            unread: false,
        })
    }

    /// [`Reading::gaps_of`] each `*` import of the file, whatever name is taken of it: asked once, for each name that the file does not
    /// bind asks each of them.
    fn gaps_of_stars(&self) -> Arc<Vec<Vec<Gap>>> {
        let known = &self.modules.names.stars;
        walk::once((self.modules, self.order), known, self.at, || {
            let stars = stars_of(self.facts).map(|star| self.modules.located(self.file, star));
            stars.map(|star| self.gaps_of(&star, None)).collect()
        })
    }

    /// What `import` names that nothing holds, or that may be another than the one found: the module it is written from, or
    /// what it takes of it, `part`.
    fn gaps_of(&self, import: &Import, part: Option<&str>) -> Vec<Gap> {
        let named: Named = self.modules.names_alone(Written {
            file: self.file,
            import,
            order: self.order,
        });
        let gap = |module: &str, missing: bool, why: String| Gap {
            module: module.into(),
            missing,
            why: why.into(),
            part: part.map(Into::into),
            last: true,
            of_a_module: false,
            lacked: None,
            unread: false,
        };
        let comes = match import.name.as_deref() {
            Some("*") => "may come",
            _ => "comes",
        };
        let gaps = named.things().filter_map(|thing| match thing {
            Thing::Unplaced {
                names,
                missing,
                why: as_an_import,
                where_borne,
            } => {
                let module = names.first()?;
                let why = format!("`{module}`, which it comes from, is no module eess-py finds");
                let lacked = Lacked {
                    why: format!("it {comes} from `{module}`, and {as_an_import}").into(),
                    where_borne: *where_borne,
                };
                Some(Gap {
                    lacked: Some(lacked),
                    ..gap(module, *missing, why)
                })
            }
            Thing::Module(module) if !module.is_the_one() => {
                let module = &module.name;
                let why = format!(
                    "`{module}`, which it comes from, may be another module than the one found"
                );
                Some(gap(module, false, why))
            }
            Thing::Perhaps {
                name,
                owner: Some(ModuleOrigin::Project),
                why,
                ..
            } => Some(gap(name, false, why.clone())),
            _ => None,
        });
        gaps.collect()
    }
}

/// What is not known of a `*` import, of `name`, which may be taken of it.
fn taken_of<'g>(gaps: &'g [Gap], name: &str) -> impl Iterator<Item = Gap> + use<'g> {
    let part: Word = name.into();
    gaps.iter().map(move |gap| Gap {
        part: Some(part.clone()),
        ..gap.clone()
    })
}

/// Why a name that a `*` import may bind is not known, and what would say it.
fn may_be_starred(name: &str) -> String {
    format!("a `*` import may bind `{name}`; import each name that the module takes")
}

/// What an import of `module` names by the name it binds: `import a.b` binds `a`, and `import a.b as c` the module.
fn named_by(import: &Import, module: String) -> String {
    match (import.kind, &import.name, &import.asname) {
        (ImportKind::From, Some(name), _) => format!("{module}.{name}"),
        (ImportKind::Import, _, None) => first_name(&module),
        _ => module,
    }
}

/// The `*` imports that bind names of a module.
fn stars_of(facts: &Facts) -> impl Iterator<Item = &Import> {
    let imports = facts.imports.iter();
    imports.filter(|import| import.name.as_deref() == Some("*"))
}

/// Whether the module of `facts` defines `name`, a class or a function at its top, or one in a class.
pub(super) fn defines(facts: &Facts, name: &str) -> bool {
    facts.defs.iter().any(|def| def.qualname == name)
}
