//! Whether a class extends one that a rule names (plan 1235, ADR-017 rule 8): by the bases that the `class` statements write, each
//! by what it resolves to, at any depth. A class does not extend itself, and a metaclass is no base.
//!
//! A base may be more than one thing, where a condition binds its name or an import may fail: the class extends the one named
//! where every one of these does, and not where none does; else it is not known. One base that does is enough, whatever the
//! others are.
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::facts::{Def, DefKind, Facts, NameAt};
use crate::hints::reference_at;
use crate::modules::Modules;
use crate::names::{Asked, Asks, ItOrOurs, Meant, OfItsOwn};
use crate::settle::{Questions, settle};

/// Whether a class extends one of the classes asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Extends {
    No,
    /// It may, and what says so is not read, or says two things.
    NotKnown,
    Yes,
}

/// What is known of a class so far: both only ever turn true.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Climbed {
    /// Whether each thing that some base of it may be is one of the classes asked for, or extends one.
    does: bool,
    /// Whether something that a base of it may be does, or may.
    may: bool,
}

/// A class where its statement is: its file, and its place among the file's definitions.
type ClassAt = (PathBuf, usize);

/// The classes of the project, asked whether they extend one of some names.
pub(crate) struct Heritage<'r, 'p> {
    asked: Asked,
    modules: &'r Modules<'p>,
    kept: RefCell<HashMap<ClassAt, Climbed>>,
}

impl<'r, 'p> Heritage<'r, 'p> {
    pub(crate) fn new(names: &[String], modules: &'r Modules<'p>) -> Self {
        Heritage {
            asked: Asked::of(names, std::iter::empty(), Asks::ItOrOurs, modules),
            modules,
            kept: RefCell::default(),
        }
    }

    /// Why some bases were not asked all of the names (ADR-016).
    pub(crate) fn ran_out(&self) -> Option<String> {
        self.asked.ran_out()
    }

    /// Whether the class at `at` among the definitions of the file at `file` extends one of the names.
    pub(crate) fn of(&self, file: &Path, at: usize) -> Extends {
        let climbed = settle(self, &(file.to_path_buf(), at));
        match (climbed.does, climbed.may) {
            (true, _) => Extends::Yes,
            (false, true) => Extends::NotKnown,
            (false, false) => Extends::No,
        }
    }

    /// What the base `name` may be; `None` for one that no name says (`make()`).
    fn base(&self, name: Option<&NameAt>, facts: &Facts, file: &Path) -> Option<ItOrOurs> {
        let read = reference_at(facts, name?)?;
        let meant = Meant::of(read.into(), file, OfItsOwn::ByItsModule, self.modules)?;
        Some(meant.it_or_ours(&self.asked))
    }

    /// What is said of a class with the base `base`, the class `below`, by what is `known` of the classes that the base may be.
    fn by(
        &self,
        base: &ItOrOurs,
        below: (&ClassAt, &Def),
        known: &mut dyn FnMut(&ClassAt) -> Climbed,
    ) -> Climbed {
        let above = base.ours.iter().flat_map(|(path, name)| {
            let places = self.places(path, name, below).into_iter();
            places.map(|at| (path.clone(), at))
        });
        let above: Vec<Climbed> = above.map(|class| known(&class)).collect();
        let is_one = base.it || !above.is_empty();
        Climbed {
            does: is_one && !base.other && above.iter().all(|above| above.does),
            may: base.it || base.other || above.iter().any(|above| above.may),
        }
    }

    /// The place of each definition `name` in the file at `path`. Of the class `below` itself, of those above it:
    /// `class Order(Order)` has the earlier one as its base, and never itself.
    fn places(&self, path: &Path, name: &str, ((file, at), def): (&ClassAt, &Def)) -> Vec<usize> {
        let facts = self.modules.facts_at(path);
        let defs = facts.iter().flat_map(|facts| facts.defs.iter().enumerate());
        let of_the_name = defs.filter(|(_, each)| each.qualname == name);
        let is_its_own = path == file && name == def.qualname;
        let above = of_the_name.filter(|(each, _)| !is_its_own || each < at);
        above.map(|(each, _)| each).collect()
    }
}

impl Questions for Heritage<'_, '_> {
    type Question = ClassAt;
    type Answer = Climbed;

    fn kept(&self, class: &ClassAt) -> Option<Climbed> {
        self.kept.borrow().get(class).copied()
    }

    fn answer(&self, class: &ClassAt, known: &mut dyn FnMut(&ClassAt) -> Climbed) -> Climbed {
        let (file, at) = class;
        let mut climbed = Climbed::default();
        let Some(facts) = self.modules.facts_at(file) else {
            return climbed;
        };
        let Some(def) = facts.defs.get(*at) else {
            return climbed;
        };
        // A function is no class, and extends none.
        let DefKind::Class { base_names, .. } = &def.kind else {
            return climbed;
        };
        for name in base_names {
            let base = self.base(name.as_ref(), &facts, file);
            let said = base.map(|base| self.by(&base, (class, def), known));
            // A base that no name says may be anything.
            climbed.does |= said.is_some_and(|said| said.does);
            climbed.may |= said.is_none_or(|said| said.may);
        }
        climbed
    }

    fn keep(&self, class: ClassAt, climbed: Climbed) {
        self.kept.borrow_mut().insert(class, climbed);
    }

    #[cfg(debug_assertions)]
    fn grows(old: &Climbed, new: &Climbed) -> bool {
        (!old.does || new.does) && (!old.may || new.may)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::names::tests::over;

    /// Whether each class of `m.py` extends one of `names`, by its place in the file, asked in the order that `order` gives.
    fn answers(files: &[(&str, &str)], names: &[&str], backwards: bool) -> Vec<(String, Extends)> {
        let names: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
        let folder = format!("heritage-{}-{}-{backwards}", files.len(), files[0].1.len());
        over(&folder, files, |facts, file, modules| {
            let heritage = Heritage::new(&names, modules);
            let mut classes: Vec<usize> = (0..facts.defs.len())
                .filter(|at| matches!(facts.defs[*at].kind, DefKind::Class { .. }))
                .collect();
            if backwards {
                classes.reverse();
            }
            let mut each: Vec<(usize, Extends)> = classes
                .iter()
                .map(|at| (*at, heritage.of(file, *at)))
                .collect();
            each.sort_by_key(|(at, _)| *at);
            let named = each.iter();
            named
                .map(|(at, said)| (facts.defs[*at].qualname.clone(), *said))
                .collect()
        })
    }

    /// Asked first to last and last to first: what is kept of one class says the same of the next.
    fn holds(files: &[(&str, &str)], names: &[&str], expected: &[(&str, Extends)]) {
        let expected: Vec<(String, Extends)> = expected
            .iter()
            .map(|(name, said)| ((*name).to_owned(), *said))
            .collect();
        assert_eq!(answers(files, names, false), expected);
        assert_eq!(answers(files, names, true), expected);
    }

    #[test]
    fn a_class_extends_what_each_thing_that_a_base_may_be_does() {
        use Extends::{No, NotKnown, Yes};
        let source = "from os import Root\n\
            class Plain: pass\n\
            class Child(Root): pass\n\
            class Deep(Plain, Child): pass\n\
            class Order(Child): pass\n\
            class Order(Order): pass\n\
            if Plain:\n    class Either(Root): pass\n\
            else:\n    class Either: pass\n\
            class Open(Either): pass\n\
            class Below(Open): pass\n\
            class Certain(Open, Root): pass\n\
            if Plain:\n    class Both(Root): pass\n\
            else:\n    class Both(Child): pass\n\
            class OfBoth(Both): pass\n\
            def make(): pass\n\
            class Called(make()): pass\n\
            class OfAFunction(make): pass\n\
            class Made(metaclass=Root): pass\n\
            class Itself(Itself): pass\n\
            class Generic(Child[int]): pass\n\
            class First(Child, Plain): pass\n\
            if Plain:\n    from os import Root as Mixed\n\
            else:\n    class Mixed: pass\n\
            class OfMixed(Mixed): pass\n\
            if Plain:\n    Known = Root\n\
            else:\n    class Known: pass\n\
            class OfKnown(Known): pass\n\
            try:\n    from os import Root as Tried\n\
            except ImportError:\n    class Tried: pass\n\
            class OfTried(Tried): pass\n\
            from os import Root as Over\n\
            Over = Plain\n\
            class OfOver(Over): pass\n\
            if Plain:\n    from os import Root as Kind\n\
            else:\n    import m as Kind\n\
            class OfKind(Kind): pass\n\
            class Given(Root): pass\n\
            Given = make()\n\
            class OfGiven(Given): pass\n\
";
        holds(
            &[("m.py", source)],
            &["os.Root"],
            &[
                ("Plain", No),
                ("Child", Yes),
                ("Deep", Yes),
                ("Order", Yes),
                ("Order", Yes),
                ("Either", Yes),
                ("Either", No),
                ("Open", NotKnown),
                ("Below", NotKnown),
                ("Certain", Yes),
                ("Both", Yes),
                ("Both", Yes),
                ("OfBoth", Yes),
                ("Called", NotKnown),
                ("OfAFunction", No),
                ("Made", No),
                ("Itself", No),
                ("Generic", Yes),
                ("First", Yes),
                ("Mixed", No),
                // An import, or an alias, is what a name is whatever defines it too, but where the import may fail.
                ("OfMixed", Yes),
                ("Known", No),
                ("OfKnown", Yes),
                ("Tried", No),
                ("OfTried", NotKnown),
                // What an assignment gives the name of an import is nothing beside it.
                ("OfOver", Yes),
                // A module of the project is another thing.
                ("OfKind", NotKnown),
                ("Given", Yes),
                ("OfGiven", NotKnown),
            ],
        );
    }

    #[test]
    fn a_class_of_its_own_name_extends_the_import_and_what_a_loop_of_modules_leaves_out_is_none() {
        use Extends::{No, NotKnown, Yes};
        let files = [
            (
                "m.py",
                "from n import Base, Round\nclass Base(Base): pass\nclass There(Round): pass\nclass Under:\n    class Kind(Base): pass\nclass Kept(Under.Kind): pass\nclass Holds(Under): pass\ntry:\n    from n import Held\nexcept ImportError:\n    class Held: pass\nclass OfHeld(Held.Kind): pass\n",
            ),
            (
                "n.py",
                "import m\nfrom os import Root\nclass Base(Root): pass\nclass Round(m.There): pass\nclass Held:\n    class Kind(Root): pass\n",
            ),
        ];
        holds(
            &files,
            &["os.Root"],
            &[
                ("Base", Yes),
                ("There", No),
                ("Under", No),
                ("Under.Kind", Yes),
                ("Kept", Yes),
                ("Holds", No),
                ("Held", No),
                ("OfHeld", NotKnown),
            ],
        );
    }

    #[test]
    fn a_class_of_what_is_not_read_is_not_known() {
        use Extends::{NotKnown, Yes};
        let source = "import os\nfrom gone import Base\ntry:\n    from os import Root\nexcept ImportError:\n    class Root(os.Root): pass\n\
            held = os.make()\nclass Gone(Base): pass\nclass Taken(held.Root): pass\nclass Tried(Root): pass\n";
        holds(
            &[("m.py", source)],
            &["os.Root"],
            &[
                ("Root", Yes),
                ("Gone", NotKnown),
                ("Taken", NotKnown),
                ("Tried", Yes),
            ],
        );
    }

    /// The rule asks for a name that may be what a call gives or another thing: whoever extends what the call gives may extend it.
    #[test]
    fn a_class_of_one_of_the_things_asked_for_is_not_known() {
        use Extends::{No, NotKnown};
        let files = [
            (
                "m.py",
                "One = make()\nclass OfOne(One): pass\nclass Plain: pass\nclass OfNone(Plain): pass\n",
            ),
            (
                "n.py",
                "import sys\nif sys.path:\n    from m import One as Either\nelse:\n    from os import Other as Either\n",
            ),
        ];
        holds(
            &files,
            &["n.Either"],
            &[("OfOne", NotKnown), ("Plain", No), ("OfNone", No)],
        );
    }

    /// A source may write a chain of classes of any length: what waits is on the heap.
    #[test]
    fn a_chain_of_ten_thousand_classes_is_climbed_on_a_512_kib_thread() {
        let mut source = "from os import Root as C0\n".to_owned();
        for at in 1..=10_000 {
            source.push_str(&format!("class C{at}(C{}): pass\n", at - 1));
        }
        let ask = move || answers(&[("m.py", &source)], &["os.Root"], true);
        let thread = std::thread::Builder::new().stack_size(512 * 1024);
        let answered = thread.spawn(ask).unwrap().join().unwrap();
        assert_eq!(answered.len(), 10_000);
        assert!(answered.iter().all(|(_, said)| *said == Extends::Yes));
    }
}
