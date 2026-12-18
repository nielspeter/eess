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
use std::rc::Rc;

use crate::facts::{Def, DefKind, Facts, NameAt, Variable};
use crate::hints::{is_any, reference_at};
use crate::modules::Modules;
use crate::names::{Asked, Asks, Meant, Names, OfItsOwn};
use crate::plan::PyStep;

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

    /// Why some reads were not asked all of the enumerations' and the declarations' names (ADR-016).
    pub(crate) fn ran_out(&self) -> impl Iterator<Item = String> {
        let enumerations = self.enumerations.ran_out();
        enumerations.into_iter().chain(self.declares.ran_out())
    }

    /// Whether the name at `at`, in the file at `file`, is one of `asked`: where it may be another, it is not, so that its
    /// variables are asked for their hints.
    fn is(&self, asked: &Asked, at: &NameAt, facts: &Facts, file: &Path) -> bool {
        let meant = self.meant(at, facts, file);
        meant.is_some_and(|meant| matches!(meant.is_one_of(asked), Names::Yes(_)))
    }

    fn meant(&self, at: &NameAt, facts: &Facts, file: &Path) -> Option<Meant<'r, 'p>> {
        let read = reference_at(facts, at)?;
        Meant::of(read.into(), file, OfItsOwn::ByItsModule, self.modules)
    }

    /// Whether `class`, in the file at `file`, is an enumeration: one of its bases is `enum`'s, or a class of the project
    /// that is one. The classes above it wait on the heap, for a source can write a chain of any length.
    fn is_enumeration(&self, class: &Def, facts: &Facts, file: &Path) -> bool {
        let mut met = BTreeSet::new();
        let mut waiting: Vec<(PathBuf, Rc<Facts>, usize)> = Vec::new();
        if self.bases_say(class, facts, file, &mut met, &mut waiting) {
            return true;
        }
        while let Some((path, facts, at)) = waiting.pop() {
            let class = facts.defs.get(at);
            if class
                .is_some_and(|class| self.bases_say(class, &facts, &path, &mut met, &mut waiting))
            {
                return true;
            }
        }
        false
    }

    /// Whether a base of `class` is one of `enum`'s; the classes of the project that its other bases may be wait.
    fn bases_say(
        &self,
        class: &Def,
        facts: &Facts,
        file: &Path,
        met: &mut BTreeSet<(PathBuf, usize)>,
        waiting: &mut Vec<(PathBuf, Rc<Facts>, usize)>,
    ) -> bool {
        let DefKind::Class { base_names, .. } = &class.kind else {
            return false;
        };
        if !met.insert((file.to_path_buf(), class.line)) {
            return false;
        }
        for base in base_names.iter().flatten() {
            if self.is(&self.enumerations, base, facts, file) {
                return true;
            }
            let meant = self.meant(base, facts, file);
            for (path, name) in meant.iter().flat_map(|meant| meant.definitions()) {
                let Some(facts) = self.modules.facts_at(path) else {
                    continue;
                };
                let defs = facts.defs.iter().enumerate();
                let at = defs.filter(|(_, def)| {
                    def.qualname == **name && matches!(def.kind, DefKind::Class { .. })
                });
                let at: Vec<usize> = at.map(|(at, _)| at).collect();
                waiting.extend(at.into_iter().map(|at| (path.clone(), facts.clone(), at)));
            }
        }
        false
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
            || class.is_some_and(|class| self.is_enumeration(class, facts, file))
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

/// `notHaveTypeHints()`: that `variable` has one, or `None` where it has none.
pub(crate) fn hinted(variable: &Variable) -> Option<String> {
    let annotated = variable.annotation.is_some();
    annotated.then(|| format!("`{}` has a type hint", variable.qualname))
}
