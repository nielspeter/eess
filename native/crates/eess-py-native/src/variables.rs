//! `variables()`'s type hints (plan 0686, task 41): which names are asked for one, and which have one.
//!
//! A variable is a name that an assignment binds at a module's top or in a class: one that a `for`, a `with`, a `:=` or an
//! import binds is none, for nothing can be annotated there. A name is annotated once for its scope, by any statement of
//! it, so it is found once, where it is bound first. Three kinds of names are asked for none: `_` and the names with two
//! underscores on each side, whose meaning is Python's or a library's and where a dataclass would make a field of an annotated one;
//! the members of an enumeration, and a name that a call declares a type by (`T = TypeVar("T")`), which type checkers refuse an
//! annotation of. A rule may name an enumeration of a package that is not installed, and is taken at its word for what is bound to
//! no call but `auto()` and `member()`: 7,251 of the 8,099 unhinted fields of Django models in the corpus are, and 5 of the 13,809
//! names that its enumerations bind (bug 1214).
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::defined::is_taken_at_its_word;
use crate::facts::{Facts, NameAt, Reference, Variable};
use crate::heritage::{Extends, Heritage};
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

/// The packages that give `enum.StrEnum` to a Python before 3.11, by the version idiom that no newer Python runs: known as
/// `typing_extensions` is, for no newer environment holds them (bug 1214).
const BACKPORTS: [&str; 2] = ["backports.strenum.StrEnum", "strenum.StrEnum"];

/// The calls that give a member of an enumeration, whatever class it is.
const MEMBERS: [&str; 2] = ["enum.auto", "enum.member"];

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

/// Where a variable is: its file, line and column.
pub(crate) type At = (PathBuf, usize, usize);

/// Every enumeration that is known without a rule's word.
fn known() -> Vec<String> {
    let known = ENUMERATIONS.iter().chain(&BACKPORTS);
    known.map(|name| (*name).to_owned()).collect()
}

/// Whether the class that `name` is, as a rule writes it, is an enumeration by what is read here, and why that is not known, where
/// a chain above it breaks.
pub(crate) fn is_an_enumeration(name: &str, modules: &Modules<'_>) -> (Extends, Option<String>) {
    Heritage::new(&known(), std::iter::empty(), modules).of_a_name(name)
}

/// Which variables a type hint is asked for, of one project.
pub(crate) struct Hinted<'r, 'p> {
    enumerations: Heritage<'p>,
    /// With the classes that the rule names enumerations and nothing here holds, where there are any.
    on_its_word: Option<OnItsWord<'r, 'p>>,
    declares: Asked,
    modules: &'r Modules<'p>,
    /// Each variable asked for no hint, by where it is (`judge/rests.rs`).
    none_asked: RefCell<NoneAsked>,
}

/// The classes that a rule names enumerations and nothing here holds: it is taken at its word.
struct OnItsWord<'r, 'p> {
    /// The enumerations that are known: a base may be one of these or one of the rule's (the version idiom).
    known: Vec<String>,
    names: Vec<String>,
    /// The calls that give a member of one: what any other gives may be anything, and is asked for its hint.
    members: Asked,
    modules: &'r Modules<'p>,
    /// Who is under one of the known or of these.
    under: RefCell<BTreeMap<Vec<String>, Rc<Heritage<'p>>>>,
}

impl<'p> OnItsWord<'_, 'p> {
    fn under(&self, names: &[String]) -> Rc<Heritage<'p>> {
        let mut under = self.under.borrow_mut();
        let under = under.entry(names.to_vec()).or_insert_with(|| {
            let names = [&self.known, names].concat();
            Rc::new(Heritage::new(&names, std::iter::empty(), self.modules))
        });
        Rc::clone(under)
    }

    /// The names that the class at `at` in the file at `file`, none by what is known, needs to be an enumeration; none where it is
    /// no enumeration by all of them.
    fn names(&self, file: &Path, at: usize) -> Vec<String> {
        let is_one_by = |names: &[String]| self.under(names).of(file, at) == Extends::Yes;
        if !is_one_by(&self.names) {
            return Vec::new();
        }
        self.names.iter().fold(self.names.clone(), |needed, name| {
            let without: Vec<String> = needed.iter().filter(|n| *n != name).cloned().collect();
            if !without.is_empty() && is_one_by(&without) {
                without
            } else {
                needed
            }
        })
    }
}

/// Each variable that no hint is asked for, with the names that the rule is taken at its word for, where those are why.
pub(crate) type NoneAsked = BTreeMap<At, Vec<String>>;

impl<'r, 'p> Hinted<'r, 'p> {
    /// `named`: the classes that the rule names enumerations beside those of `enum`.
    pub(crate) fn new(modules: &'r Modules<'p>, named: Vec<String>) -> Self {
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
        // One that something here holds is an enumeration by what it extends, or a finding of the rule's.
        let named = named.into_iter();
        let names: Vec<String> = named
            .filter(|name| is_taken_at_its_word(name, modules))
            .collect();
        Hinted {
            enumerations: Heritage::new(&known(), std::iter::empty(), modules),
            on_its_word: (!names.is_empty()).then(|| OnItsWord {
                known: known(),
                names,
                members: asked(of(&MEMBERS)),
                modules,
                under: RefCell::default(),
            }),
            declares: asked(declares),
            modules,
            none_asked: RefCell::default(),
        }
    }

    /// Why some reads were not asked all of the enumerations' and the declarations' names (ADR-016).
    pub(crate) fn ran_out(&self) -> impl Iterator<Item = String> {
        let on_its_word = self.on_its_word.iter().flat_map(|names| {
            let under = names.under.borrow();
            under
                .values()
                .filter_map(|under| under.ran_out())
                .collect::<BTreeSet<_>>()
        });
        let enumerations = self.enumerations.ran_out().into_iter();
        enumerations
            .chain(on_its_word)
            .chain(self.declares.ran_out())
    }

    /// Whether the name at `at`, in the file at `file`, is one of `asked`: where it may be another, it is not, so that its
    /// variables are asked for their hints.
    fn is(&self, asked: &Asked, at: &NameAt, facts: &Facts, file: &Path) -> bool {
        let read = reference_at(facts, at);
        let of =
            |read: &Reference| Meant::of(read.into(), file, OfItsOwn::ByItsModule, self.modules);
        let meant = read.and_then(of);
        meant.is_some_and(|meant| matches!(meant.is_one_of(asked), Names::Yes(_)))
    }

    /// Each variable [`Hinted::lacks`] asked for no hint.
    pub(crate) fn none_asked(self) -> NoneAsked {
        self.none_asked.into_inner()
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
        let none_asked = |on_the_word_for: Vec<String>| {
            let at = (file.to_owned(), variable.line, variable.col);
            let mut none_asked = self.none_asked.borrow_mut();
            none_asked.insert(at, on_the_word_for);
            None
        };
        if is_left_alone(&variable.name) {
            return none_asked(Vec::new());
        }
        if let Some(annotation) = &variable.annotation {
            let vague = step.flag("refuseAny") && is_any(annotation, facts);
            return vague.then(|| format!("`{name}` has only `Any` for its type hint"));
        }
        if variable.annotated || !variable.first {
            return None;
        }
        let declares = variable.made_by.as_ref();
        let is_known = |at| self.enumerations.of(file, at) == Extends::Yes;
        if declares.is_some_and(|at| self.is(&self.declares, at, facts, file))
            || variable.class.is_some_and(is_known)
        {
            return none_asked(Vec::new());
        }
        // At the rule's word, what can be nothing but a member of an enumeration.
        let may_be_a_member = |names: &&OnItsWord<'_, '_>| {
            declares.is_none_or(|at| self.is(&names.members, at, facts, file))
        };
        let on_its_word = self.on_its_word.as_ref().filter(may_be_a_member);
        let on_its_word = on_its_word.zip(variable.class);
        let on_its_word = on_its_word.map(|(names, at)| names.names(file, at));
        if let Some(names) = on_its_word.filter(|names| !names.is_empty()) {
            return none_asked(names);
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
