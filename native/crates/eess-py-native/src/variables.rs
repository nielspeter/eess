//! `variables()`'s type hints (plan 0686, task 41): which names are asked for one, and which have one.
//!
//! A variable is a name that an assignment binds at a module's top or in a class: one that a `for`, a `with`, a `:=` or an
//! import binds is none, for nothing can be annotated there. A name is annotated once for its scope, by any statement of
//! it, so it is found once, where it is bound first. Three kinds of names are asked for none: `_` and the names with two
//! underscores on each side, whose meaning is Python's or a library's and where a dataclass would make a field of an annotated one;
//! the members of an enumeration, and a name that a call declares a type by (`T = TypeVar("T")`), which type checkers refuse an
//! annotation of.
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::facts::{Def, DefKind, Facts, NameAt, Variable};
use crate::hints::{is_any, reference_at};
use crate::modules::Modules;
use crate::names::{self, Asked, Asks, Names, OfItsOwn};
use crate::plan::PyStep;
use crate::resolve::{Found, Order};

/// The classes of the standard library whose subclasses are enumerations.
const ENUMERATIONS: [&str; 6] = [
    "enum.Enum",
    "enum.IntEnum",
    "enum.StrEnum",
    "enum.Flag",
    "enum.IntFlag",
    "enum.ReprEnum",
];

/// What else declares a type by a call, beside an enumeration's class: mypy says of each "Cannot declare the type of …".
const DECLARES: [&str; 8] = [
    "collections.namedtuple",
    "typing.NamedTuple",
    "typing.NewType",
    "typing.ParamSpec",
    "typing.TypeAliasType",
    "typing.TypeVar",
    "typing.TypeVarTuple",
    "typing.TypedDict",
];

/// Which variables a type hint is asked for, of one project.
pub(crate) struct Hinted<'r, 'p> {
    enumerations: Asked,
    declares: Asked,
    modules: &'r Modules<'p>,
}

impl<'r, 'p> Hinted<'r, 'p> {
    pub(crate) fn new(modules: &'r Modules<'p>) -> Self {
        let asked = |names: Vec<String>| Asked::of(&names, std::iter::empty(), Asks::It, modules);
        let of = |names: &[&str]| {
            names
                .iter()
                .map(|name| (*name).to_owned())
                .collect::<Vec<_>>()
        };
        let backported = DECLARES
            .iter()
            .filter_map(|name| name.strip_prefix("typing."));
        let backported = backported.map(|name| format!("typing_extensions.{name}"));
        let declares = [of(&DECLARES), of(&ENUMERATIONS), backported.collect()].concat();
        Hinted {
            enumerations: asked(of(&ENUMERATIONS)),
            declares: asked(declares),
            modules,
        }
    }

    /// Whether the name at `at`, in the file at `file`, is one of `asked`: where it may be another, it is not, so that its
    /// variables are asked for their hints.
    fn is(&self, asked: &Asked, at: &NameAt, facts: &Facts, file: &Path) -> bool {
        reference_at(facts, at).is_some_and(|read| {
            let own = OfItsOwn::ByItsModule;
            let candidates = self.modules.candidates(read.into(), facts, file, own);
            let old = || {
                matches!(
                    names::names_one_of(asked, &candidates, self.modules),
                    Names::Yes(_)
                ) || candidates.is_always_one_of(asked, self.modules)
            };
            let Some(origin) = &candidates.origin else {
                return old();
            };
            let walk = || {
                let meant = origin.meant(self.modules);
                meant.is_some_and(|meant| matches!(meant.is_one_of(asked), Names::Yes(_)))
            };
            names::compare::both("an enumeration's or a declaration's", origin, old, walk)
        })
    }

    /// Whether `class`, in the file at `file`, is an enumeration: one of its bases is `enum`'s, or a class of the project
    /// that is one.
    fn is_enumeration(
        &self,
        class: &Def,
        facts: &Facts,
        file: &Path,
        met: &mut BTreeSet<(PathBuf, usize)>,
    ) -> bool {
        let DefKind::Class { base_names, .. } = &class.kind else {
            return false;
        };
        met.insert((file.to_path_buf(), class.line))
            && base_names.iter().flatten().any(|base| {
                self.is(&self.enumerations, base, facts, file)
                    || self.is_of_an_enumeration(base, facts, file, met)
            })
    }

    /// Whether the class that the name at `at` names is one of the project's, and an enumeration.
    fn is_of_an_enumeration(
        &self,
        at: &NameAt,
        facts: &Facts,
        file: &Path,
        met: &mut BTreeSet<(PathBuf, usize)>,
    ) -> bool {
        let Some(read) = reference_at(facts, at) else {
            return false;
        };
        let own = OfItsOwn::ByItsModule;
        let candidates = self.modules.candidates(read.into(), facts, file, own);
        let Some(origin) = &candidates.origin else {
            return false;
        };
        let mut met_too = met.clone();
        let old = || self.older_is_of_an_enumeration(at, facts, file, met);
        let walk = || {
            origin.meant(self.modules).is_some_and(|meant| {
                meant.definitions().iter().any(|(path, name)| {
                    self.modules.facts_at(path).is_some_and(|facts| {
                        classes(&facts, name)
                            .any(|class| self.is_enumeration(class, &facts, path, &mut met_too))
                    })
                })
            })
        };
        names::compare::both("of an enumeration", origin, old, walk)
    }

    /// Whether the class that the name at `at` names is one of the project's, and an enumeration.
    fn older_is_of_an_enumeration(
        &self,
        at: &NameAt,
        facts: &Facts,
        file: &Path,
        met: &mut BTreeSet<(PathBuf, usize)>,
    ) -> bool {
        let Some(read) = reference_at(facts, at) else {
            return false;
        };
        if read.resolved.bound == Some("local") {
            let name = at.parts.join(".");
            return classes(facts, &name).any(|class| self.is_enumeration(class, facts, file, met));
        }
        let own = OfItsOwn::ByItsModule;
        let candidates = self.modules.candidates(read.into(), facts, file, own);
        candidates.every().into_iter().any(|name| {
            let of_a_module = names::prefixes(name).skip(1).find_map(|module| {
                match self.modules.resolver.find_in(module, Order::default()) {
                    Found::File { path, .. } => Some((path, &name[module.len() + 1..])),
                    _ => None,
                }
            });
            of_a_module.is_some_and(|(path, name)| {
                self.modules.facts_at(&path).is_some_and(|facts| {
                    classes(&facts, name)
                        .any(|class| self.is_enumeration(class, &facts, &path, met))
                })
            })
        })
    }

    /// `haveTypeHints()`: what `variable` lacks to be hinted, as the step's options read that; `None` where it is, or where
    /// none is asked for.
    pub(crate) fn lacks(
        &self,
        step: &PyStep,
        variable: &Variable,
        facts: &Facts,
        file: &Path,
    ) -> Option<String> {
        let name = &variable.qualname;
        if is_left_alone(&variable.name) {
            return None;
        }
        if let Some(annotation) = &variable.annotation {
            let vague = step.flag("refuseAny") && is_any(annotation, facts);
            return vague.then(|| format!("`{name}` has only `Any` for its type hint"));
        }
        if variable.annotated || !variable.first {
            return None;
        }
        let class = variable.class.and_then(|at| facts.defs.get(at));
        let declares = variable.made_by.as_ref();
        if declares.is_some_and(|at| self.is(&self.declares, at, facts, file))
            || class
                .is_some_and(|class| self.is_enumeration(class, facts, file, &mut BTreeSet::new()))
        {
            return None;
        }
        Some(format!("`{name}` has no type hint"))
    }
}

/// `_`, and the names with two underscores on each side.
fn is_left_alone(name: &str) -> bool {
    name == "_" || (name.len() > 4 && name.starts_with("__") && name.ends_with("__"))
}

/// The classes of a module by the qualname `name`.
fn classes<'f>(facts: &'f Facts, name: &str) -> impl Iterator<Item = &'f Def> {
    let is = move |def: &&Def| def.qualname == name && matches!(def.kind, DefKind::Class { .. });
    facts.defs.iter().filter(is)
}

/// `notHaveTypeHints()`: that `variable` has one, or `None` where it has none.
pub(crate) fn hinted(variable: &Variable) -> Option<String> {
    let annotated = variable.annotation.is_some();
    annotated.then(|| format!("`{}` has a type hint", variable.qualname))
}
