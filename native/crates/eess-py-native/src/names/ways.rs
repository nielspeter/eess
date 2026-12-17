//! What gives a name what it is, in the module that binds it (plan 0686, tasks 39 and 93; spike 0759): its imports, the `*`
//! imports, the assignments of another name, and the builtin of that name. One binding is read here and no more: what each way
//! leads to is followed by [`super::walk`].
use std::collections::BTreeSet;
use std::path::Path;
use std::rc::Rc;

use super::{OfItsOwn, listed};
use crate::bindings::{Binds, is_set_elsewhere, is_symbol};
use crate::facts::{Facts, Import, ImportKind, Resolution};
use crate::imports::import_of;
use crate::modules::{Modules, Named, Thing, Written, not_read};
use crate::resolve::{Found, ModuleOrigin, Order, first_name};

/// A word of the source, or of a reason.
pub(super) type Word = Rc<str>;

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
    /// What another read of the module is, by its index in the references.
    Read(usize),
}

impl To {
    fn itself(name: &str) -> To {
        To::Itself(vec![name.to_owned()])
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
    pub kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Kind {
    Any,
    /// Only the module's own `__getattr__` may give the part: where there is a module of the name, that is what one gives.
    Served,
    /// The part is a module that is found, which its package may bind to another: what is taken of it is the module's.
    OfAModule,
}

/// What gives one name what it is.
#[derive(Clone, Debug, Default)]
pub(super) struct Ways {
    pub ways: Vec<Way>,
    pub gaps: Vec<Gap>,
    /// Whether it may be something that none of them says: a definition, a value, what is imported past the top.
    pub rest: bool,
    /// Why it is not known which of several it is.
    pub parted: Option<Word>,
    /// Whether it may be a value that no one name says.
    pub value: bool,
    /// Whether its module defines a class or a function of the name.
    pub defined: bool,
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
            kind: Kind::Any,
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
    bound: Option<&'static str>,
    declined: Option<&'static str>,
    is_a_functions: bool,
    unbound: bool,
    opaque: bool,
    value: bool,
    own: OfItsOwn,
}

impl Told {
    /// How the name itself stands: what an assignment gives it that no name says is nothing against the names that others do.
    fn beside_others(&self) -> Stand {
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
            bound: resolved.bound,
            declined: resolved.declined,
            // A function's own, and none of the module's, whatever the module calls by it.
            is_a_functions: matches!(
                resolved.lookup,
                Some("fast" | "cell" | "free" | "class_or_free")
            ),
            unbound: resolved.bound == Some("none"),
            opaque: resolved.opaque,
            value: resolved.value,
            own,
        }
    }
}

/// One module, as its names are read under one order of the roots.
#[derive(Clone, Copy)]
pub(super) struct Reading<'f, 'm, 'p> {
    pub facts: &'f Facts,
    pub file: &'f Path,
    pub modules: &'m Modules<'p>,
    pub order: Order,
}

/// What the `*` imports of a module may give a name.
#[derive(Default)]
struct Starred {
    /// The names they give it for certain, each once.
    sure: BTreeSet<String>,
    /// Those that a module which is not read may give.
    perhaps: Vec<String>,
    gaps: Vec<Gap>,
    /// Whether one goes past the top-level package.
    past: bool,
    /// The module that gives a builtin's name only where a condition holds, where no other always gives it.
    may_fail: Option<String>,
}

impl Reading<'_, '_, '_> {
    /// What gives `first` what it is, as the module itself reads it.
    pub(super) fn of_a_read(&self, first: &str, told: &Told) -> Ways {
        let mut ways = Ways {
            value: told.value,
            defined: !told.is_a_functions && defines(self.facts, first),
            ..Ways::default()
        };
        if self.may_be_the_builtin(first, told) {
            let why = format!(
                "`{first}` is bound only where a condition holds, and is the builtin where it does not"
            );
            ways.add(To::itself(first), Stand::ASIDE, Some(&why.into()));
        }
        let has_stars = !told.is_a_functions && stars_of(self.facts).next().is_some();
        // An import is what the name is, whatever else binds it (spike 0693).
        let mut assigned = (Stand::SURE, None);
        if told.bound == Some("import") {
            self.add_imports(&mut ways, first, told);
            if has_stars {
                let why = format!("`{first}` is imported, and a `*` import binds it too").into();
                for name in self.starred(first).sure {
                    ways.add(To::Dotted(name), Stand::ASIDE, Some(&why));
                }
            }
            let why = format!("`{first}` is imported, and assigned too").into();
            assigned = (Stand::ASIDE, Some(why));
        } else if told.declined == Some("star-import") {
            self.add_stars(&mut ways, first, told);
        } else {
            self.add_its_own(&mut ways, first, told);
            if told.bound == Some("local") && has_stars {
                // Which of the two it is turns on their order, which is not read.
                let why = format!("`{first}` is bound here, and a `*` import binds it too").into();
                for name in self.starred(first).sure {
                    ways.add(To::Dotted(name), Stand::DOUBTED, Some(&why));
                }
            }
        }
        for at in &told.aliases {
            ways.add(To::Read(*at), assigned.0, assigned.1.as_ref());
        }
        if ways.parted.is_none() && ways.certain() > 1 {
            let given = told.aliases.iter();
            let given = given.filter_map(|at| self.facts.references.get(*at));
            let given: BTreeSet<&String> = given.map(|read| &read.name).collect();
            let given = listed(&given);
            ways.parted = Some(if told.declined.is_some() {
                format!("`{first}` is given by a `*` import, and assigned {given}").into()
            } else {
                format!("`{first}` is assigned {given}").into()
            });
        }
        ways
    }

    /// Whether `first` is a builtin's name that the module binds, and every statement that binds it may not run.
    fn may_be_the_builtin(&self, first: &str, told: &Told) -> bool {
        let builtins = &self.modules.resolver.environment().builtin_names;
        matches!(told.bound, Some("local" | "import"))
            && !told.is_a_functions
            && builtins.contains(first)
            && (is_symbol(self.facts, first) || is_set_elsewhere(self.facts, first))
            && !self.modules.always_binds(self.file, first)
    }

    /// The name itself, where the module binds it by no import: its own by the module's names, and as it is written where
    /// nothing says what it is, as eess-ts reads one that it cannot follow.
    fn add_its_own(&self, ways: &mut Ways, first: &str, told: &Told) {
        let mut names = Vec::new();
        let is_the_modules = told.bound == Some("local") && !told.is_a_functions;
        if is_the_modules {
            let modules = self.modules.place(self.file, false);
            let own = modules.names.iter();
            names.extend(own.map(|module| format!("{module}.{first}")));
        }
        if told.unbound || told.opaque || told.own == OfItsOwn::AsWritten {
            names.push(first.to_owned());
        }
        if is_the_modules || !names.is_empty() {
            ways.add(To::Itself(names), told.beside_others(), None);
        }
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
        if known && starred.sure.is_empty() {
            ways.add(To::itself(first), told.beside_others(), None);
        } else if !known {
            ways.add(To::itself(first), stand, why);
        }
        for name in starred.sure.into_iter().chain(starred.perhaps) {
            ways.add(To::Dotted(name), stand, why);
        }
    }

    /// What the module's `*` imports may give `first`.
    fn starred(&self, first: &str) -> Starred {
        let resolver = &self.modules.resolver;
        let is_a_builtin = resolver.environment().builtin_names.contains(first);
        let (mut starred, mut always) = (Starred::default(), !is_a_builtin);
        for star in stars_of(self.facts) {
            let star = self.modules.located(self.file, star);
            let resolution = self.modules.resolve(self.file, &star, self.order);
            let Some(module) = resolution.module else {
                starred.past = true;
                continue;
            };
            let of_python = resolver.origin_of(&resolution.found) == Some(ModuleOrigin::Stdlib);
            if of_python && module == "builtins" && is_a_builtin {
                always = true;
                starred.sure.insert(format!("{module}.{first}"));
                continue;
            }
            if of_python && OF_BUILTINS_ALONE.contains(&first) {
                continue;
            }
            starred.gaps.extend(self.gaps_of(&star, Some(first)));
            let binds = match &resolution.found {
                Found::File { path, .. } => {
                    let written = Written {
                        file: self.file,
                        import: &star,
                        order: self.order,
                    };
                    let binds =
                        self.modules
                            .star_binds(written, &module, path, first, &mut Vec::new());
                    always |= !matches!(binds, Binds::No | Binds::Unknown)
                        && self.modules.always_binds(path, first);
                    binds
                }
                // A folder binds nothing, but the modules of it that are loaded.
                Found::Namespace { .. } => Binds::No,
                _ => Binds::Unknown,
            };
            let name = format!("{module}.{first}");
            match binds {
                Binds::No => {}
                Binds::Unknown => starred.perhaps.push(name),
                _ => {
                    starred.may_fail.get_or_insert(module);
                    starred.sure.insert(name);
                }
            }
        }
        starred.may_fail = starred.may_fail.filter(|_| !always);
        starred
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
            defined: defines(self.facts, first),
            ..Ways::default()
        };
        let (mut names, mut past) = (BTreeSet::new(), Vec::new());
        for given in self
            .facts
            .imported
            .iter()
            .filter(|given| given.name == first)
        {
            let Some(import) = self.facts.imports.get(given.import) else {
                continue;
            };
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
        for star in stars_of(self.facts) {
            let resolution = self.modules.resolve_in_it(module, star, self.order);
            if let (Some(from), Found::File { path, .. }) = (resolution.module, &resolution.found) {
                let written = Written {
                    file: self.file,
                    import: star,
                    order: self.order,
                };
                if self
                    .modules
                    .star_binds(written, &from, path, first, &mut Vec::new())
                    == Binds::Yes
                {
                    names.insert(format!("{from}.{first}"));
                }
            }
        }
        for name in &names {
            ways.add(To::Dotted(name.clone()), Stand::SURE, None);
        }
        for alias in self
            .facts
            .aliases
            .iter()
            .filter(|alias| alias.name == first)
        {
            let Some(read) = self.facts.references.get(alias.reference) else {
                continue;
            };
            ways.add(To::Read(alias.reference), Stand::SURE, None);
            names.insert(read.name.clone());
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
        }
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
        let kind = match self.modules.binds(written, module, self.file, first) {
            Binds::Served { .. } => Kind::Served,
            Binds::Unknown => Kind::Any,
            _ => return None,
        };
        Some(Gap {
            module: format!("{module}.{first}").into(),
            missing: false,
            why: not_read(module, first).into(),
            part: Some(first.into()),
            last: true,
            kind,
        })
    }

    /// What `import` names that nothing holds, or that may be another than the one found: the module it is written from, or
    /// what it takes of it, `part`.
    fn gaps_of(&self, import: &Import, part: Option<&str>) -> Vec<Gap> {
        let named: Named = self.modules.named(self.file, import, self.order);
        let gap = |module: &str, missing: bool, why: String| Gap {
            module: module.into(),
            missing,
            why: why.into(),
            part: part.map(Into::into),
            last: true,
            kind: Kind::Any,
        };
        let gaps = named.things().filter_map(|thing| match thing {
            Thing::Unplaced { names, missing, .. } => {
                let module = names.first()?;
                let why = format!("`{module}`, which it comes from, is no module eess-py finds");
                Some(gap(module, *missing, why))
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
