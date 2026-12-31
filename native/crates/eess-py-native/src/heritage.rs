//! Whether a class extends one that a rule names (plan 1235, ADR-017 rule 8): by the bases that the `class` statements write, each
//! by what it resolves to, at any depth. A class does not extend itself, and a metaclass is no base.
//!
//! A base may be more than one thing, where a condition binds its name or an import may fail: the class extends the one named
//! where every one of these does, and not where none does; else it is not known. One base that does is enough, whatever the
//! others are.
//!
//! What a base outside the project means turns on whose class the rule names ([`Rank`]): no builtin extends a class of the
//! project's, so a rule about one of those reads nothing outside. What a class of Python's own compiled modules extends, the
//! interpreter says ([`crate::compiled`]).
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::compiled::{OBJECT, OfPython, of_python, stands_for};
use crate::facts::{Def, DefKind, Facts, NameAt};
use crate::hints::reference_at;
use crate::modules::{Modules, Reads};
use crate::names::{Asked, Asks, ItOrOurs, MOST_TOLD, Meant, OfItsOwn, Other, Word, prefixes};
use crate::resolve::{Found, ModuleOrigin, Order};
use crate::settle::{Questions, settle};
use crate::words::{or_else, parted};

/// Whether a class extends one of the classes asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Extends {
    No,
    /// It may, and what says so is not read, or says two things.
    NotKnown,
    Yes,
}

/// Whose a class is, the lowest first: a class extends one of its own rank or of a lower one, never one of a higher (plan 1235,
/// decision 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Rank {
    Builtin,
    Stdlib,
    /// A package's, installed or not.
    Installed,
    /// The project's own, or nobody known's: it may lead anywhere.
    Project,
}

/// Where a chain of bases breaks, so that it is not known whether the classes below it extend one asked for: one for one break,
/// however many classes wait on it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Break {
    /// The file, the line and the name there: of the statement that it is, where that `is_there`, or of a class that needs it.
    pub(crate) at: (PathBuf, usize, String),
    pub(crate) is_there: bool,
    pub(crate) why: String,
    /// What to name in the rule beside, where that settles it.
    pub(crate) name_it: Option<String>,
}

/// The last class of the project's on the way to a break: what breaks in a package is said there.
#[derive(Clone, Default)]
struct Needs {
    at: (PathBuf, usize, String),
    /// Its base on that way, by the dotted name that a rule can give for it.
    base: Option<String>,
}

/// What is known of a class so far: both only ever turn true.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Climbed {
    /// Whether each thing that some base of it may be is one of the classes asked for, or extends one.
    does: bool,
    /// Whether something that a base of it may be does, or may.
    may: bool,
}

/// What to do where a base is of a package that is not installed.
const INSTALL_IT: &str = "install the package that holds it in this environment";

/// A class where its statement is: its file, and its place among the file's definitions.
type ClassAt = (PathBuf, usize);

/// What each of the names is, or is under for certain: none of it extends one of them, for a class extends none that extends it.
#[derive(Default)]
struct Over {
    classes: HashSet<ClassAt>,
    others: BTreeSet<Other>,
}

impl Over {
    fn of_both(mut self, other: &Over) -> Over {
        self.classes.retain(|class| other.classes.contains(class));
        self.others.retain(|each| other.others.contains(each));
        self
    }
}

/// A class whose chains are still to be read, and what the way to it says for it.
type Waiting = (ClassAt, Needs);

/// The classes of the project, asked whether they extend one of some names.
pub(crate) struct Heritage<'p> {
    asked: Asked,
    /// The classes of the project's that the names may be; and for one that no name is for certain, the first that may be it.
    named: BTreeMap<(PathBuf, Word), Option<String>>,
    /// The same of the classes of Python's compiled modules, each by its own name.
    compiled: BTreeMap<String, Option<String>>,
    /// For each name that is one of several classes of the project's, who is under each of them.
    either: Vec<Vec<Heritage<'p>>>,
    of_no_name: Asked,
    /// The lowest rank of what the names are.
    rank: Rank,
    /// With the sources read of what may extend one of them.
    modules: Modules<'p>,
    over: Over,
    kept: RefCell<HashMap<ClassAt, Climbed>>,
}

impl<'p> Heritage<'p> {
    /// `missing`: the names that the rule declares missing.
    pub(crate) fn new<'m>(
        names: &[String],
        missing: impl Iterator<Item = &'m String>,
        modules: &Modules<'p>,
    ) -> Self {
        // Whose each name is, is decided where it ends: a package may hand on a class of Python's, which its source says. Of one
        // of the project's nothing outside is read, for no package's is under it.
        let (mut rank, mut read) = (Rank::Project, modules.reading(Reads::Project));
        loop {
            let lowest = lowest_of(names, &read);
            if lowest >= rank {
                break;
            }
            rank = lowest;
            read = match rank {
                Rank::Installed => modules.reading(Reads::Installed),
                _ => modules.reading_all(),
            };
        }
        let modules = read;
        let (mut named, mut compiled) = (BTreeMap::new(), BTreeMap::new());
        let (mut either, mut certain) = (Vec::new(), Vec::new());
        let of_no_name = asks_no_name(&modules);
        for name in names {
            let ends = Meant::of_a_name(name, &modules).it_or_ours(&of_no_name);
            let others = ends.others.iter();
            let of_python: BTreeSet<&str> = others.filter_map(|o| class_of(o, &modules)).collect();
            for class in of_python {
                let perhaps = compiled.entry(class.to_owned());
                let perhaps = perhaps.or_insert_with(|| Some(name.clone()));
                if ends.ours.is_empty() && ends.others.len() == 1 {
                    *perhaps = None;
                }
            }
            let is_one = ends.others.is_empty() && ends.ours.len() == 1;
            certain.push(ends.ours.first().filter(|_| is_one).cloned());
            if ends.others.is_empty() && !is_one {
                let each = ends.ours.iter().cloned();
                let under = each.map(|end| Heritage::under(end, rank, &modules));
                either.push(under.collect());
            }
            for class in ends.ours {
                let perhaps = named.entry(class).or_insert_with(|| Some(name.clone()));
                if is_one {
                    *perhaps = None;
                }
            }
        }
        let mut heritage = Heritage {
            named,
            compiled,
            either,
            of_no_name,
            rank,
            asked: Asked::of(names, missing, Asks::ItOrOurs, &modules),
            modules,
            over: Over::default(),
            kept: RefCell::default(),
        };
        let over = certain.into_iter().map(|class| heritage.over(class));
        heritage.over = over
            .reduce(|all, each| all.of_both(&each))
            .unwrap_or_default();
        heritage
    }

    /// What the one class that a name is for certain is, and is under for certain; nothing of a name that may be another.
    fn over(&self, class: Option<(PathBuf, Word)>) -> Over {
        let (mut over, mut waiting) = (Over::default(), Vec::from_iter(class));
        while let Some((path, name)) = waiting.pop() {
            let Some(facts) = self.modules.facts_at(&path) else {
                continue;
            };
            let defs = facts.defs.iter().enumerate();
            let mut of_the_name = defs.filter(|(_, def)| def.qualname == *name);
            let (Some((at, def)), None) = (of_the_name.next(), of_the_name.next()) else {
                continue;
            };
            let class = (path, at);
            let DefKind::Class { base_names, .. } = &def.kind else {
                continue;
            };
            if !over.classes.insert(class.clone()) {
                continue;
            }
            for name in base_names {
                let Some(meant) = self.meant(name.as_ref(), &facts, &class) else {
                    continue;
                };
                let base = meant.it_or_ours(&self.of_no_name);
                if base.ours.len() + base.others.len() == 1 {
                    waiting.extend(base.ours);
                    let others = base.others.into_iter();
                    over.others
                        .extend(others.filter(|other| self.is_one(other)));
                }
            }
        }
        over
    }

    /// Whether `other` is one thing wherever it is met: a name of a module's, or what one assignment gives. Of two that give a
    /// name its value, the second may make a class of one that is under the first.
    fn is_one(&self, other: &Other) -> bool {
        match other {
            Other::Named(_) => true,
            Other::Of { path, of, .. } => self.modules.facts_at(path).is_some_and(|facts| {
                let given = facts.variables.iter();
                given.filter(|given| given.qualname == **of).count() == 1
            }),
            Other::Perhaps(_) | Other::Unread(_) | Other::Local { .. } | Other::TooMany => false,
        }
    }

    /// Who is under one class, of the rank `rank`.
    fn under(class: (PathBuf, Word), rank: Rank, modules: &Modules<'p>) -> Self {
        Heritage {
            named: BTreeMap::from([(class, None)]),
            compiled: BTreeMap::new(),
            either: Vec::new(),
            of_no_name: asks_no_name(modules),
            rank,
            asked: asks_no_name(modules),
            modules: modules.of_the_same(),
            over: Over::default(),
            kept: RefCell::default(),
        }
    }

    /// Whether one of the names is `object`'s, by whatever name, which every class extends.
    pub(crate) fn asks_for_every_class(&self) -> bool {
        self.compiled.contains_key(OBJECT)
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

    /// Whether the class that `name` is, as a rule writes it, is one of the names or extends one, and why that is not known, where a
    /// chain above it breaks.
    pub(crate) fn of_a_name(&self, name: &str) -> (Extends, Option<String>) {
        let meant = Meant::of_a_name(name, &self.modules);
        let base = meant.it_or_ours(&self.asked);
        let said = self.by(&base, None, &mut |class| settle(self, class));
        match (said.does, said.may) {
            (true, _) => return (Extends::Yes, None),
            (false, false) => return (Extends::No, None),
            (false, true) => {}
        }
        // What breaks is said of the name, wherever it is.
        let nowhere = || (PathBuf::new(), 0, String::new());
        let (mut breaks, mut waiting) = (BTreeSet::new(), Vec::new());
        for (path, defined) in &base.ours {
            let places = self.places(path, defined, None).into_iter();
            waiting.extend(places.map(|at| ((path.clone(), at), Needs::default())));
        }
        self.breaks_above(waiting, &mut breaks);
        let others = base.others.iter().filter(|other| self.is_not_read(other));
        breaks.extend(
            others.map(|other| self.broken(other, &meant, &format!("`{name}`"), nowhere())),
        );
        let why = breaks.into_iter().map(|broken| broken.why).next();
        (Extends::NotKnown, why)
    }

    /// The base `name` of the class `below`, as its file reads it, and what it may be; `None` for one that no name says
    /// (`make()`).
    fn base(
        &self,
        name: Option<&NameAt>,
        facts: &Facts,
        (class, def): (&ClassAt, &Def),
    ) -> Option<(Meant<'_, 'p>, ItOrOurs)> {
        let meant = self.meant(name, facts, class)?;
        let own = (class.0.clone(), def.qualname.as_str().into());
        if self.named.contains_key(&own) {
            // `class Order(Order)`, where the rule asks for `Order`: the name is the class's own, and its base the one above it.
            let of_no_name = meant.it_or_ours(&self.of_no_name);
            if of_no_name.ours.contains(&own) {
                return Some((meant, of_no_name));
            }
        }
        let base = meant.it_or_ours(&self.asked);
        Some((meant, base))
    }

    /// What the name of a base in the class `class` means.
    fn meant(
        &self,
        name: Option<&NameAt>,
        facts: &Facts,
        class: &ClassAt,
    ) -> Option<Meant<'_, 'p>> {
        let read = reference_at(facts, name?)?;
        Meant::of(read.into(), &class.0, OfItsOwn::ByItsModule, &self.modules)
    }

    /// Where the chains of bases of the class at `at` in the file at `file` break: what leaves it not known whether the class
    /// extends one asked for. Read once the answers are settled, from the class up.
    pub(crate) fn breaks(&self, file: &Path, at: usize) -> BTreeSet<Break> {
        let mut breaks = BTreeSet::new();
        let start = (file.to_path_buf(), at);
        self.breaks_above(vec![(start, Needs::default())], &mut breaks);
        breaks
    }

    /// Takes in where the chains of bases of the classes `waiting` break, each with what the way to it says for it.
    fn breaks_above(&self, mut waiting: Vec<Waiting>, breaks: &mut BTreeSet<Break>) {
        let mut met = HashSet::new();
        while let Some((class, below)) = waiting.pop() {
            let open = self.of(&class.0, class.1) == Extends::NotKnown;
            if open && met.insert(class.clone()) {
                self.breaks_at(&class, below, breaks, &mut waiting);
            }
        }
    }

    /// Whether the file at `path` is the project's own, so that a finding may stand there.
    fn is_ours(&self, path: &Path) -> bool {
        let place = self.modules.place(path, false);
        place.owner == Some(ModuleOrigin::Project) || !place.paths.is_empty()
    }

    /// The dotted name that a rule can give for the base `name`, which means `meant`: what an import or a builtin says it is, where
    /// that is each thing that the base may be.
    fn in_whole(
        &self,
        name: Option<&NameAt>,
        facts: &Facts,
        meant: &Meant<'_, '_>,
    ) -> Option<String> {
        let read = reference_at(facts, name?)?;
        let whole = read.resolved.qualified.as_ref()?;
        let named = Meant::of_a_name(whole, &self.modules).it_or_ours(&self.of_no_name);
        (named == meant.it_or_ours(&self.of_no_name)).then(|| whole.clone())
    }

    /// Takes in what breaks the chain at `class` itself, and the classes above it where one breaks, which `below` needs.
    fn breaks_at(
        &self,
        class: &ClassAt,
        below: Needs,
        breaks: &mut BTreeSet<Break>,
        waiting: &mut Vec<Waiting>,
    ) {
        let (file, at) = class;
        let Some(facts) = self.modules.facts_at(file) else {
            return;
        };
        let Some(def) = facts.defs.get(*at) else {
            return;
        };
        let DefKind::Class { bases, base_names } = &def.kind else {
            return;
        };
        let is_ours = self.is_ours(file);
        let at_it = if is_ours {
            (file.clone(), def.line, def.qualname.clone())
        } else {
            below.at
        };
        let here = || at_it.clone();
        // Its base `written`, as a reason calls it.
        let base_of = |written: &str| match self.modules.name_of(file) {
            Some(module) if !is_ours => {
                format!("the base `{written}` of `{module}.{}`", def.qualname)
            }
            _ => format!("its base `{written}`"),
        };
        for (nth, name) in base_names.iter().enumerate() {
            let Some((meant, base)) = self.base(name.as_ref(), &facts, (class, def)) else {
                let written = bases.get(nth).map_or("", String::as_str);
                breaks.insert(Break {
                    at: here(),
                    is_there: is_ours,
                    why: format!("{} is no name", base_of(written)),
                    name_it: None,
                });
                continue;
            };
            let said = self.by(&base, Some((class, def)), &mut |above| settle(self, above));
            // None of its bases extends one for certain, or the class would.
            if !said.may {
                continue;
            }
            let by_name = if is_ours {
                self.in_whole(name.as_ref(), &facts, &meant)
            } else {
                below.base.clone()
            };
            let leading = base.others.iter();
            let leading = leading.filter(|other| self.is_not_read(other));
            let leading: Vec<Break> = leading
                .map(|other| self.broken(other, &meant, &base_of(meant.written()), here()))
                .collect();
            let above = base.ours.iter().flat_map(|(path, name)| {
                let places = self.places(path, name, Some((class, def))).into_iter();
                places.map(|at| (path.clone(), at))
            });
            let open = above.filter(|(path, at)| self.of(path, *at) == Extends::NotKnown);
            let open: Vec<ClassAt> = open.collect();
            if leading.is_empty() && open.is_empty() {
                // Each thing that the base may be is known, and one of them does and another does not.
                let it = base_of(meant.written());
                let why = self.why_one_of_two(&base, &meant, (class, def), &it);
                breaks.insert(Break {
                    at: here(),
                    is_there: false,
                    why,
                    name_it: by_name.clone(),
                });
            }
            breaks.extend(leading);
            let needs = Needs {
                at: here(),
                base: by_name,
            };
            waiting.extend(open.into_iter().map(|above| (above, needs.clone())));
        }
    }

    /// Why `it`, a base of the class `def` at `class` of which each thing is known, may be one that is asked for and may be
    /// another.
    fn why_one_of_two(
        &self,
        base: &ItOrOurs,
        meant: &Meant,
        (class, def): (&ClassAt, &Def),
        it: &str,
    ) -> String {
        let is_its_own =
            |(path, name): &(PathBuf, Word)| *path == class.0 && **name == def.qualname;
        let mut others = base.ours.iter().filter(|class| !is_its_own(class));
        let named = others.find_map(|class| Some((class, self.named.get(class)?.clone()?)));
        // Of a class of Python's, what it extends too: no statement above it says that.
        let compiled = base.others.iter().find_map(|other| {
            let Some(OfPython::Class(names)) = python_s(other, &self.modules) else {
                return None;
            };
            let mut each = names.iter().enumerate();
            each.find_map(|(at, class)| {
                let above = (at > 0).then_some(class);
                Some((self.compiled.get(class)?.clone()?, above))
            })
        });
        let perhaps = named.as_ref().and_then(|((path, name), _)| {
            let module = self.modules.name_of(path)?;
            self.asked.why_perhaps(&format!("{module}.{name}"))
        });
        let whys = meant.why_it_parts(&self.asked).into_iter();
        let why = whys.chain(perhaps.map(|why| why.to_string())).min();
        let why = why.or_else(|| {
            let (name, above) = named.map(|(_, name)| (name, None)).or(compiled)?;
            let above = above.map(|above| format!("`{above}`, which {it} extends"));
            let it = above.unwrap_or_else(|| it.to_owned());
            Some(format!(
                "`{name}`, which the rule names, may be {it}, and may be another"
            ))
        });
        why.unwrap_or_else(|| format!("{it} is defined more than once, and not each of them does"))
    }

    /// The break that `other` is, which the base `meant` may be, called `base` in a reason.
    fn broken(
        &self,
        other: &Other,
        meant: &Meant<'_, '_>,
        base: &str,
        needed_by: (PathBuf, usize, String),
    ) -> Break {
        let (path, line, needs_it) = needed_by;
        let needed = |why: String, name_it: Option<String>| Break {
            at: (path.clone(), line, needs_it.clone()),
            is_there: false,
            why,
            name_it,
        };
        // What the base is, as a reason calls it: the name `of` with what is taken of it.
        let in_full = |of: &str, taken: &Word| {
            let dot = if taken.is_empty() { "" } else { "." };
            format!("{of}{dot}{taken}")
        };
        let is_a_value = |of: &str, taken: &Word| {
            let full = in_full(of, taken);
            let class = if full == of {
                "that".to_owned()
            } else {
                format!("`{full}`")
            };
            format!("`{of}` is a value, and which class {class} is, its source does not say")
        };
        match other {
            Other::TooMany => needed(
                format!("{base} may be one of more than {MOST_TOLD} things"),
                None,
            ),
            Other::Named(name) | Other::Perhaps(name) => {
                let why = meant.why_not_found(name).map(|why| {
                    let is_a_packages = rank_of(other, &self.modules) == Rank::Installed;
                    match parted(&why) {
                        (_, None) if is_a_packages => or_else(&why, INSTALL_IT),
                        _ => why,
                    }
                });
                let why = why.or_else(|| self.why_no_source(name));
                let why = why.map_or(String::new(), |why| format!(": {why}"));
                let why = format!("what `{name}` extends is not read{why}");
                needed(why, Some(name.to_string()))
            }
            Other::Unread(module) => {
                let why = match meant.why_not_found(module) {
                    Some(why) => format!("a base is not read: {why}"),
                    None => format!("a base of `{module}` is not read"),
                };
                needed(why, None)
            }
            Other::Local { of, taken } => needed(is_a_value(of, taken), None),
            Other::Of { path, of, taken } => {
                let module = self.modules.name_of(path);
                let of_all = module.as_ref().map(|module| format!("{module}.{of}"));
                let shown = of_all.as_deref().unwrap_or(of);
                let facts = self.modules.facts_at(path);
                let given = facts.as_ref().and_then(|facts| {
                    let mut each = facts.variables.iter();
                    each.find(|given| given.first && given.qualname == **of)
                });
                let full = in_full(shown, taken);
                if let Some(given) = given {
                    let name_it = of_all.is_some().then_some(full);
                    if !self.is_ours(path) {
                        return needed(is_a_value(shown, taken), name_it);
                    }
                    return Break {
                        at: (path.clone(), given.line, given.qualname.clone()),
                        is_there: true,
                        why: is_a_value(shown, taken),
                        name_it,
                    };
                }
                let why = match meant.why_not_found(&full) {
                    Some(why) => format!("what `{full}` extends is not read: {why}"),
                    None => format!("no statement that is read says what `{full}` is"),
                };
                needed(why, None)
            }
        }
    }

    /// Why the module that `name` lies in, which is found, says nothing of it.
    fn why_no_source(&self, name: &str) -> Option<String> {
        if let Some(OfPython::NotImported(module, why)) = of_python(name, &self.modules) {
            return Some(format!("this Python cannot import `{module}` ({why})"));
        }
        let over = name.rsplit_once('.')?.0;
        prefixes(over).find_map(|module| {
            let why = match self.modules.found(module, Order::default()) {
                Found::Builtin | Found::Frozen => "is compiled into Python, and has no source",
                Found::File { path, .. } if path.extension().is_some_and(|end| end == "py") => {
                    "is a source that is not read"
                }
                Found::File { .. } => "is compiled, and has no source",
                Found::Stdlib => "is Python's own, and no folder of its path has the source",
                _ => return None,
            };
            Some(format!("`{module}` {why}"))
        })
    }

    /// What is said of a class with the base `base`, the class `below` where a statement has it, by what is `known` of the classes
    /// that the base may be.
    fn by(
        &self,
        base: &ItOrOurs,
        below: Option<(&ClassAt, &Def)>,
        known: &mut dyn FnMut(&ClassAt) -> Climbed,
    ) -> Climbed {
        let above = base.ours.iter().flat_map(|class| {
            let (path, name) = class;
            let is_its_own =
                below.is_some_and(|(class, def)| *path == class.0 && **name == def.qualname);
            let named = self.named.get(class).filter(|_| !is_its_own);
            let places = self.places(path, name, below).into_iter();
            places.map(move |at| ((path.clone(), at), named))
        });
        let above = above.map(|(class, named)| {
            let above = known(&class);
            // One that is itself asked for, met beside another of its name.
            Climbed {
                does: above.does || named.is_some_and(Option::is_none),
                may: above.may || named.is_some(),
            }
        });
        // A class may be under the builtin that a name is where a condition does not hold, and is no less under the rest.
        let (perhaps, others): (Vec<&Other>, Vec<&Other>) = base
            .others
            .iter()
            .partition(|other| matches!(other, Other::Perhaps(_)));
        let others = others.into_iter().filter_map(|other| self.beside(other));
        let above: Vec<Climbed> = above.chain(others).collect();
        let is_one = base.it || !above.is_empty();
        let mut perhaps = perhaps.into_iter().filter_map(|other| self.beside(other));
        Climbed {
            does: is_one && !base.open && above.iter().all(|above| above.does),
            may: base.it
                || above.iter().any(|above| above.may)
                || perhaps.any(|perhaps| perhaps.may),
        }
    }

    /// What is said of a class with a base that no `class` statement that is read defines; `None` where that is no class, so that
    /// none has it as a base.
    fn beside(&self, other: &Other) -> Option<Climbed> {
        match python_s(other, &self.modules) {
            Some(OfPython::Class(names)) => Some(self.of_a_compiled(names)),
            Some(OfPython::Another) => None,
            Some(OfPython::NotImported(..)) | None => Some(Climbed {
                does: false,
                may: self.is_not_read(other),
            }),
        }
    }

    /// Whether nothing says what `other` extends, and it may be a class that is asked for.
    fn is_not_read(&self, other: &Other) -> bool {
        let said = python_s(other, &self.modules);
        matches!(said, Some(OfPython::NotImported(..)) | None) && self.could_lead(other)
    }

    /// What is said of a class under one of Python's compiled classes: `names`, itself and what it extends.
    fn of_a_compiled(&self, names: &[String]) -> Climbed {
        let asked = names.iter().filter_map(|name| self.compiled.get(name));
        let asked: Vec<&Option<String>> = asked.collect();
        Climbed {
            does: asked.iter().any(|perhaps| perhaps.is_none()),
            may: !asked.is_empty(),
        }
    }

    /// Whether something that no source says more of may extend one that is asked for.
    fn could_lead(&self, other: &Other) -> bool {
        rank_of(other, &self.modules) >= self.rank && !self.over.others.contains(other)
    }

    /// The place of each definition `name` in the file at `path`. Of the class `below` itself, of those above it:
    /// `class Order(Order)` has the earlier one as its base, and never itself.
    fn places(&self, path: &Path, name: &str, below: Option<(&ClassAt, &Def)>) -> Vec<usize> {
        let facts = self.modules.facts_at(path);
        let defs = facts.iter().flat_map(|facts| facts.defs.iter().enumerate());
        let of_the_name = defs.filter(|(_, each)| each.qualname == name);
        let its_own = below.filter(|((file, _), def)| path == file && name == def.qualname);
        let above = of_the_name.filter(|(each, _)| its_own.is_none_or(|((_, at), _)| each < at));
        above.map(|(each, _)| each).collect()
    }
}

/// What the interpreter says of `other`, where it is one of Python's compiled modules.
fn python_s<'e>(other: &Other, modules: &Modules<'e>) -> Option<OfPython<'e>> {
    match other {
        Other::Named(name) | Other::Perhaps(name) => of_python(name, modules),
        _ => None,
    }
}

/// The class of Python's compiled modules that `other` is, by its own name.
fn class_of<'e>(other: &Other, modules: &Modules<'e>) -> Option<&'e str> {
    match python_s(other, modules)? {
        OfPython::Class([class, ..]) => Some(class),
        _ => None,
    }
}

fn asks_no_name(modules: &Modules<'_>) -> Asked {
    Asked::of(&[], std::iter::empty(), Asks::ItOrOurs, modules)
}

/// The lowest rank of what `names` are, by the sources that `modules` reads.
fn lowest_of(names: &[String], modules: &Modules<'_>) -> Rank {
    let of_no_name = asks_no_name(modules);
    let each = names.iter().flat_map(|name| {
        let ends = Meant::of_a_name(name, modules).it_or_ours(&of_no_name);
        ends.others
            .into_iter()
            .map(|other| rank_of(&other, modules))
    });
    each.min().unwrap_or(Rank::Project)
}

/// Whose what a base may be is.
fn rank_of(other: &Other, modules: &Modules<'_>) -> Rank {
    let (Other::Named(name) | Other::Perhaps(name)) = other else {
        return Rank::Project;
    };
    let builtins = &modules.resolver.environment().builtin_names;
    let of_builtins = name.strip_prefix("builtins.");
    if of_builtins.is_some() || !name.contains('.') && builtins.contains(&**name) {
        return Rank::Builtin;
    }
    // A class is no module, so the longest name that may be one is the name over it: a package that extends its own `__path__`
    // leaves it open only whose a module of it is that nothing holds.
    let over = name.rsplit_once('.').map_or(&**name, |(over, _)| over);
    for module in prefixes(over) {
        return match modules.find_named(module) {
            Found::NotFound => continue,
            // What a finder may serve may be anybody's.
            Found::Declined { .. } => Rank::Project,
            found => match modules.resolver.origin_of(&found) {
                Some(ModuleOrigin::Stdlib) => Rank::Stdlib,
                Some(ModuleOrigin::ThirdParty) => Rank::Installed,
                Some(ModuleOrigin::Project) | None => Rank::Project,
            },
        };
    }
    // One that nothing holds is a package's that is not installed, but where something of the project's bears its name.
    match modules.bears(name) {
        Some(_) => Rank::Project,
        None => Rank::Installed,
    }
}

impl Questions for Heritage<'_> {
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
        // A function is no class, and extends none; but `typing.NamedTuple`, as a base, is `tuple`.
        let DefKind::Class { base_names, .. } = &def.kind else {
            let module = self.modules.name_of(file);
            let class = module.and_then(|module| stands_for(&module, &def.qualname));
            let class = class.and_then(|class| match of_python(class, &self.modules) {
                Some(OfPython::Class(names)) => Some(names),
                _ => None,
            });
            return class.map_or(climbed, |names| self.of_a_compiled(names));
        };
        for name in base_names {
            let base = self.base(name.as_ref(), &facts, (class, def));
            let said = base.map(|(_, base)| self.by(&base, Some((class, def)), known));
            // A base that no name says may be anything.
            climbed.does |= said.is_some_and(|said| said.does);
            climbed.may |= said.is_none_or(|said| said.may);
        }
        // A name that is one of several classes: whoever is under each of them is under it, whichever it is.
        let under = |end: &Heritage<'_>| end.of(file, *at) == Extends::Yes;
        let mut either = self.either.iter();
        climbed.does |= either.any(|ends| ends.iter().all(under));
        climbed.may &= climbed.does || !self.over.classes.contains(class);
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
            let heritage = Heritage::new(&names, std::iter::empty(), modules);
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
        // What two names give each other and nothing else gives them.
        let round = "class Root: pass\nOne = Other\nOther = One\nclass Of(One): pass\n";
        let expected = [("Root", Extends::No), ("Of", NotKnown)];
        holds(&[("m.py", round)], &["m.Root"], &expected);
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

    /// A class that the rule names is met beside another of its name, or is one of two that the name may be: whoever extends it is no
    /// plain no. The class itself extends nothing by that, and the earlier one of its name is not the one named.
    #[test]
    fn a_class_that_is_itself_asked_for_is_one_beside_another_of_its_name() {
        use Extends::{No, NotKnown, Yes};
        let beside = "class Base: pass\n\
            class Other: pass\n\
            class Holds:\n    if Base:\n        class Base: pass\n    class Of(Base): pass\n\
            class Order(Order): pass\n";
        holds(
            &[("m.py", beside)],
            &["m.Base"],
            &[
                ("Base", No),
                ("Other", No),
                ("Holds", No),
                ("Holds.Base", No),
                ("Holds.Of", NotKnown),
                ("Order", No),
            ],
        );
        let either = [
            (
                "m.py",
                "class One: pass\nclass Two: pass\nclass Both: pass\nclass OfOne(One): pass\nclass Below(OfOne): pass\nclass OfTwo(Two, Both): pass\nclass OfNone(Both): pass\nclass OfEach(Below, OfTwo): pass\nclass Last(OfEach): pass\n",
            ),
            (
                "n.py",
                "import sys\nif sys.path:\n    from m import One as Either\nelse:\n    from m import Two as Either\n",
            ),
        ];
        holds(
            &either,
            &["n.Either"],
            &[
                ("One", No),
                ("Two", No),
                ("Both", No),
                ("OfOne", NotKnown),
                ("Below", NotKnown),
                ("OfTwo", NotKnown),
                ("OfNone", No),
                ("OfEach", Yes),
                ("Last", Yes),
            ],
        );
        // Both are asked for by their own names too: then each is one for certain.
        holds(
            &either,
            &["n.Either", "m.One", "m.Two"],
            &[
                ("One", No),
                ("Two", No),
                ("Both", No),
                ("OfOne", Yes),
                ("Below", Yes),
                ("OfTwo", Yes),
                ("OfNone", No),
                ("OfEach", Yes),
                ("Last", Yes),
            ],
        );
        let twice = "class Order: pass\nclass Order(Order): pass\nclass Late(Order): pass\n";
        holds(
            &[("m.py", twice)],
            &["m.Order"],
            &[("Order", No), ("Order", No), ("Late", Yes)],
        );
    }

    /// Where the chains above the last class of `m.py` break, each by its line, whether a statement is there, the name there, why,
    /// and what to name beside.
    fn broken(files: &[(&str, &str)], names: &[&str]) -> Vec<String> {
        let names: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
        let folder = format!("broken-{}-{}", files.len(), files[0].1.len());
        over(&folder, files, |facts, file, modules| {
            let heritage = Heritage::new(&names, std::iter::empty(), modules);
            let breaks = heritage.breaks(file, facts.defs.len() - 1);
            let each = breaks.iter().map(|each| {
                let (path, line, name) = &each.at;
                let path = path.file_name().map(|name| name.to_string_lossy());
                let there = if each.is_there { "there" } else { "needed by" };
                let name_it = each.name_it.as_deref().unwrap_or("-");
                format!(
                    "{}:{line} {there} {name}: {} | {name_it}",
                    path.unwrap_or_default(),
                    each.why
                )
            });
            each.collect()
        })
    }

    #[test]
    fn a_chain_breaks_where_a_value_is_bound_or_at_the_class_that_needs_it() {
        let of = |source: &str| broken(&[("m.py", source)], &["m.Root"]);
        const NOTHING: [&str; 0] = [];
        // A base outside the project extends no class of the project's.
        assert_eq!(
            of("from os import Path\nclass Root: pass\nclass Of(Path, open): pass\n"),
            NOTHING
        );
        assert_eq!(
            of("class Root: pass\nBase = make()\nclass Mid(Base): pass\nclass Of(Mid): pass\n"),
            [
                "m.py:2 there Base: `m.Base` is a value, and which class that is, its source does not say | m.Base"
            ]
        );
        assert_eq!(
            of("class Root: pass\nclass Of(make()): pass\n"),
            ["m.py:2 there Of: its base `make()` is no name | -"]
        );
        // A function's own name is the function's, whatever the file has of that name.
        assert_eq!(
            of(
                "class Root: pass\nBase = make()\ndef run():\n    Base = make()\n    class Of(Base): pass\n"
            ),
            [
                "m.py:5 needed by run.<locals>.Of: `Base` is a value, and which class that is, its source does not say | -"
            ]
        );
        // One break is one, by whichever way it is met; and what is a yes breaks nothing.
        assert_eq!(
            of("class Root: pass\nBase = make()\nclass A(Base): pass\nclass B(Base): pass\nclass Of(A, B): pass\n").len(),
            1
        );
        assert_eq!(
            of("class Root: pass\nBase = make()\nclass Of(Base, Root): pass\n"),
            NOTHING
        );
        assert_eq!(
            of(
                "class Root: pass\nif Root:\n    class Mid(Root): pass\nelse:\n    class Mid: pass\nclass Of(Mid): pass\n"
            ),
            [
                "m.py:6 needed by Of: its base `Mid` is defined more than once, and not each of them does | -"
            ]
        );
    }

    /// The builtin that a name is where a condition does not hold is what a class may be under, and is nothing against what the
    /// name is given.
    #[test]
    fn the_builtin_that_a_name_may_be_adds_what_may_be_and_takes_nothing() {
        use Extends::{NotKnown, Yes};
        let own = "import n\nif n:\n    class int: pass\nclass Of(int): pass\n";
        let given = "import n\nif n:\n    int = n.Mid\nclass Of(int): pass\n";
        let starred = "from o import *\nclass Of(int): pass\n";
        let others = [
            ("n.py", "class Root: pass\nclass Mid(Root): pass\n"),
            ("o.py", "import n\nif n:\n    int = n.Mid\n"),
        ];
        let of = |source, name: &str| {
            let files = [&[("m.py", source)], &others[..]].concat();
            let said = answers(&files, &[name], false);
            (said.last().unwrap().1, broken(&files, &[name]))
        };
        // Nothing here says what `int` extends, so it may be `open`.
        for (source, line) in [(own, 4), (given, 4), (starred, 2)] {
            let why = format!("m.py:{line} needed by Of: what `int` extends is not read | int");
            assert_eq!(of(source, "open"), (NotKnown, vec![why]), "{source}");
        }
        for source in [given, starred] {
            assert_eq!(of(source, "n.Root"), (Yes, Vec::new()), "{source}");
        }
        let taken = own.replace("(int)", "(int.Part)");
        let why = "m.py:4 needed by Of: what `int.Part` extends is not read | int.Part";
        let found = of(&taken, "open").1;
        assert!(found.iter().any(|said| said == why), "{found:?}");
        // Where it is asked for itself, that is the reason.
        let why = "m.py:4 needed by Of: `int` is bound only where a condition holds, and is the builtin where it does not | -";
        assert_eq!(of(own, "int"), (NotKnown, vec![why.to_owned()]));
    }

    /// Neither of the two is asked for itself: the reason is what makes the base one or the other.
    #[test]
    fn what_makes_a_base_one_of_two_classes_is_the_reason() {
        let two = "class Root: pass\nclass Mid(Root): pass\nclass Plain: pass\n";
        let tried = "try:\n    from n import Mid as Base\nexcept ImportError:\n    from n import Plain as Base\nclass Of(Base): pass\n";
        let of = |source, others: &[(&str, &str)]| {
            broken(&[&[("m.py", source)], others].concat(), &["n.Root"])
        };
        let is_two = "m.py:5 needed by Of: `Base` is imported as `n.Mid` and `n.Plain` | -";
        assert_eq!(of(tried, &[("n.py", two)]), [is_two]);
        let part = "try:\n    import one as kit\nexcept ImportError:\n    import two as kit\nclass Of(kit.Base): pass\n";
        let kits = [
            ("n.py", two),
            ("one.py", "from n import Mid as Base\n"),
            ("two.py", "from n import Plain as Base\n"),
        ];
        let twice = "m.py:5 needed by Of: its base `kit.Base` is defined more than once, and not each of them does | -";
        assert_eq!(of(part, &kits), [twice]);
        // Beside a `*` import, where neither class is one that is asked for.
        let taken = "import n\nfrom other import *\nBase = n.Mid\nclass Of(Base): pass\n";
        let other = [("n.py", two), ("other.py", "class Base: pass\n")];
        let is_taken =
            "m.py:4 needed by Of: `Base` is bound here, and a `*` import binds it too | -";
        assert_eq!(of(taken, &other), [is_taken]);
        // Of a class in a class that is one of two, what makes that one of the two.
        let held = "try:\n    from one import Kit\nexcept ImportError:\n    from two import Kit\nclass Of(Kit.Base): pass\n";
        let kits = [
            ("n.py", two),
            (
                "one.py",
                "import n\nclass Kit:\n    class Base(n.Root): pass\n",
            ),
            ("two.py", "class Kit:\n    class Base: pass\n"),
        ];
        let is_held = "m.py:5 needed by Of: `Kit` is imported as `one.Kit` and `two.Kit` | -";
        assert_eq!(of(held, &kits), [is_held]);
        // A `*` import of a module that is found and not read gives a name of that module, and it is not said to be missing.
        let unread = [
            ("n.py", two),
            ("late.py", "from half import *\n"),
            ("half.py", "class Base(:\n"),
        ];
        let of_late = "import late\nclass Of(late.Base): pass\n";
        let not_read = "m.py:2 needed by Of: what `late.Base` extends is not read: no folder holds `late.Base`, and whether `late` binds `Base` is not read; import it from the module that defines it | -";
        assert_eq!(of(of_late, &unread), [not_read]);
    }

    #[test]
    fn a_base_outside_the_project_counts_by_whose_it_is() {
        use Extends::{No, NotKnown, Yes};
        let files = [(
            "m.py",
            "import builtins, gone.deep\nfrom absent import Other\nfrom os import Kind\nclass Own: pass\n\
             class OfGone(gone.deep.Base): pass\nclass OfOther(Other): pass\nclass OfKind(Kind): pass\nclass OfOpen(open): pass\n\
             class OfBuiltin(builtins.open): pass\nclass OfOwn(Own): pass\n",
        )];
        // A class of the project's: nothing outside extends it.
        let own = [
            ("Own", No),
            ("OfGone", No),
            ("OfOther", No),
            ("OfKind", No),
            ("OfOpen", No),
            ("OfBuiltin", No),
            ("OfOwn", Yes),
        ];
        holds(&files, &["m.Own"], &own);
        // A package's: another package's may extend it, and the standard library's none.
        let gone = [
            ("Own", No),
            ("OfGone", Yes),
            ("OfOther", NotKnown),
            ("OfKind", No),
            ("OfOpen", No),
            ("OfBuiltin", No),
            ("OfOwn", No),
        ];
        holds(&files, &["gone.deep.Base"], &gone);
        // The standard library's: a builtin extends none of it.
        let library = [
            ("Own", No),
            ("OfGone", NotKnown),
            ("OfOther", NotKnown),
            ("OfKind", NotKnown),
            ("OfOpen", No),
            ("OfBuiltin", No),
            ("OfOwn", No),
        ];
        holds(&files, &["os.Root"], &library);
        // The lowest of the names counts.
        let both = [
            ("Own", No),
            ("OfGone", NotKnown),
            ("OfOther", NotKnown),
            ("OfKind", NotKnown),
            ("OfOpen", No),
            ("OfBuiltin", No),
            ("OfOwn", Yes),
        ];
        holds(&files, &["m.Own", "os.Root"], &both);
        assert_eq!(
            broken(
                &[("m.py", "import gone.deep\nclass Of(gone.deep.Base): pass\n")],
                &["other.Thing"]
            )
            .iter()
            .map(|each| each.rsplit(" | ").next().unwrap_or_default().to_owned())
            .collect::<Vec<_>>(),
            ["gone.deep.Base"]
        );
    }

    #[test]
    fn what_a_class_asked_for_is_under_does_not_extend_it() {
        use Extends::{No, NotKnown, Yes};
        let of = |source: &str, names: &[&str], expected: &[(&str, Extends)]| {
            holds(&[("m.py", source)], names, expected);
        };
        let value = "Base = make()\nclass Mid(Base): pass\nclass Root(Mid): pass\nclass Of(Root): pass\nclass Beside(Mid): pass\nclass Late(Base): pass\n";
        let said = |late| {
            [
                ("Mid", No),
                ("Root", No),
                ("Of", Yes),
                ("Beside", No),
                ("Late", late),
            ]
        };
        of(value, &["m.Root"], &said(No));
        // The value is over each of two; over one of them alone, it may extend the other.
        of(
            value,
            &["m.Root", "m.Late"],
            &[
                ("Mid", No),
                ("Root", No),
                ("Of", Yes),
                ("Beside", No),
                ("Late", No),
            ],
        );
        let apart =
            "class Own: pass\nBase = make()\nclass Root(Base): pass\nclass Of(Base): pass\n";
        let open = [("Own", No), ("Root", NotKnown), ("Of", NotKnown)];
        of(apart, &["m.Root", "m.Own"], &open);
        // Of two calls that give one name, the second may give a class under one that is under the first.
        of(
            "Base = make()\nclass Root(Base): pass\nBase = make(Root)\nclass Of(Base): pass\n",
            &["m.Root"],
            &[("Root", No), ("Of", NotKnown)],
        );
        // What a base may be, and may not, may be under the class.
        of(
            "Late = make()\nclass Two: pass\nif x:\n    Kind = Late\nelse:\n    Kind = Two\nclass Of(Late): pass\nclass Deep(Kind): pass\n",
            &["m.Deep"],
            &[("Two", No), ("Of", NotKnown), ("Deep", No)],
        );
        // One of two definitions of a name is not the class for certain, and nor is one of two that a name may be.
        of(
            "Base = make()\nif x:\n    class Root(Base): pass\nelse:\n    class Root: pass\nclass Of(Base): pass\n",
            &["m.Root"],
            &[("Root", NotKnown), ("Root", No), ("Of", NotKnown)],
        );
        let either = "Base = make()\nclass One(Base): pass\nclass Two: pass\nif x:\n    Root = One\nelse:\n    Root = Two\nclass Of(Base): pass\n";
        let open = [("One", NotKnown), ("Two", No), ("Of", NotKnown)];
        of(either, &["m.Root"], &open);
        // A module that is not read has more than one name.
        let half = [
            (
                "m.py",
                "from half import Base, Other\nclass Root(Base): pass\nclass Of(Other): pass\n",
            ),
            ("half.py", "class Base(:\n"),
        ];
        holds(&half, &["m.Root"], &[("Root", No), ("Of", NotKnown)]);
    }

    #[test]
    fn a_name_that_a_package_gives_a_class_of_pythons_is_that_classs() {
        use Extends::{No, NotKnown, Yes};
        let hands = "import enum\nfrom abc import ABC\nKind = enum.Enum\nif x:\n    Port = ABC\nelse:\n    class Port: pass\n";
        let source = "from abc import ABC\nfrom enum import IntEnum\nfrom hands import Kind\n\
            class Status(IntEnum): pass\nclass Of(Kind): pass\nclass Closed(ABC): pass\n";
        let files = [
            &[("m.py", source), ("lib/hands/__init__.py", hands)],
            &LIBRARY[..],
        ]
        .concat();
        let said = |name: &str, each: [Extends; 3]| {
            let classes = ["Status", "Of", "Closed"].into_iter().zip(each);
            holds(&files, &[name], &classes.collect::<Vec<_>>());
        };
        said("hands.Kind", [Yes, Yes, No]);
        said("m.Kind", [Yes, Yes, No]);
        said("hands.Port", [No, No, NotKnown]);
        let of = |last: &str| {
            let source = format!("{source}{last}");
            let files = [&[("m.py", source.as_str())], &files[1..]].concat();
            broken(&files, &["hands.Port"])
        };
        // It is settled by the name that says each thing the base is, and by none where that may be something of another name.
        assert_eq!(
            of("class Last(ABC): pass\n"),
            [
                "m.py:7 needed by Last: `hands.Port`, which the rule names, may be its base `ABC`, and may be another | abc.ABC"
            ]
        );
        let either = "try:\n    from abc import ABC as Either\nexcept ImportError:\n    class Either: pass\n";
        assert_eq!(
            of(&format!("{either}class Last(Either): pass\n")),
            [
                "m.py:11 needed by Last: `Either` is imported where the import may fail, and bound otherwise too | -"
            ]
        );
    }

    /// A loop may take of a name without end, or two ways each time: what the base may be is told where it is few things, and
    /// else that it is many.
    #[test]
    fn a_base_that_may_be_many_things_is_one_break() {
        let of = |source: &str| broken(&[("m.py", source)], &["m.Root"]);
        let root = "class Root: pass\n";
        let many = |line: usize| {
            format!("m.py:{line} needed by Of: its base `at` may be one of more than 16 things | -")
        };
        for (taken, line) in [
            ("    at = at.next\n", 5),
            ("    at = at.left\n    at = at.right\n", 6),
        ] {
            let source = format!("{root}at = Root\nwhile at.next:\n{taken}class Of(at): pass\n");
            assert_eq!(of(&source), [many(line)], "{source}");
        }
        let either = |n: usize| {
            let imports = (0..n).map(|at| format!("if c({at}):\n    from p{at} import B as at\n"));
            format!("{root}{}class Of(at): pass\n", imports.collect::<String>())
        };
        // Each of sixteen is told, but none of a package may extend a class of the project's.
        assert_eq!(of(&either(16)), Vec::<String>::new());
        assert_eq!(of(&either(17)), [many(36)]);
    }

    /// A name is told whole, however many parts it has, and can be named.
    #[test]
    fn a_base_of_many_parts_is_told_whole() {
        let source = "import gone\nclass Of(gone.a.b.c.d.e.f.g.h.i.Base): pass\n";
        assert_eq!(
            broken(&[("m.py", source)], &["other.Thing"]),
            [
                "m.py:2 needed by Of: what `gone.a.b.c.d.e.f.g.h.i.Base` extends is not read: `gone`, which it comes from, is no module eess-py finds; install the package that holds it in this environment | gone.a.b.c.d.e.f.g.h.i.Base"
            ]
        );
    }

    /// A package that extends its own `__path__` may have a module in a folder that nobody reads, and whose that is nobody says: it may
    /// extend a class of the project's.
    #[test]
    fn a_base_that_may_lie_anywhere_may_be_the_projects() {
        let files = [
            (
                "m.py",
                "import part.gone\nclass Own: pass\nclass OfPart(part.gone.Base): pass\n",
            ),
            (
                "part/__init__.py",
                "__path__ = __import__('pkgutil').extend_path(__path__, __name__)\n",
            ),
        ];
        let own = [("Own", Extends::No), ("OfPart", Extends::NotKnown)];
        holds(&files, &["m.Own"], &own);
        // Nor who has the module that a file of the project's bears the name of, in a folder that is no root.
        let files = [
            (
                "m.py",
                "import part.deep\nclass Own: pass\nclass OfPart(part.deep.Base): pass\n",
            ),
            ("inner/part/deep.py", "class Base: pass\n"),
        ];
        holds(&files, &["m.Own"], &own);
    }

    /// The lowest rank counts of what one name may be too: the standard library's extends no package's, and may extend its own.
    #[test]
    fn a_name_that_may_be_a_librarys_or_a_packages_is_asked_of_both() {
        let files = [
            ("m.py", "import os\nclass Of(os.Root): pass\n"),
            (
                "n.py",
                "try:\n    from gone import Kind\nexcept ImportError:\n    from os import Kind\n",
            ),
        ];
        holds(&files, &["n.Kind"], &[("Of", Extends::NotKnown)]);
        holds(&files, &["gone.Kind"], &[("Of", Extends::No)]);
    }

    /// A name that no statement gives is of what the module takes all of: that is whose the base is, and one break, not two.
    #[test]
    fn a_name_that_only_a_star_gives_is_of_the_module_it_takes_all_of() {
        let of = |source: &str, others: &[(&str, &str)]| {
            let source = format!("{source}\nclass Own: pass\nclass Of(Base): pass\n");
            broken(&[&[("m.py", source.as_str())], others].concat(), &["m.Own"])
        };
        const NOTHING: [&str; 0] = [];
        let package = ("p/__init__.py", "");
        // A package that is not installed extends no class of the project's, whichever file takes all of it.
        assert_eq!(of("from gone import *", &[]), NOTHING);
        assert_eq!(
            of("from n import Base", &[("n.py", "from gone import *\n")]),
            NOTHING
        );
        assert_eq!(
            of("from p.gone import *", &[package]),
            [
                "m.py:3 needed by Of: what `p.gone.Base` extends is not read: it may come from `p.gone`, and `p.gone` is neither a module of the project nor installed in this environment; generate or install the module, or correct the name | -"
            ]
        );
        for (source, others) in [
            ("", &[][..]),
            ("from n import *", &[("n.py", "x = 1\n")][..]),
        ] {
            assert_eq!(
                of(source, others),
                ["m.py:3 needed by Of: no statement that is read says what `m.Base` is | -"]
            );
        }
        // A class of a module that takes all of another is the module's own.
        holds(
            &[
                (
                    "m.py",
                    "from gone import *\nfrom n import There\nclass Own: pass\nclass Of(Own): pass\nclass OfThere(There): pass\n",
                ),
                (
                    "n.py",
                    "from gone import *\nfrom m import Own\nclass There(Own): pass\n",
                ),
            ],
            &["m.Own"],
            &[
                ("Own", Extends::No),
                ("Of", Extends::Yes),
                ("OfThere", Extends::Yes),
            ],
        );
        // Two that are both taken all of may each give it: a class under both extends what they do.
        let of_it = "from k import Own\nclass Base(Own): pass\n";
        for (second, said) in [
            (of_it, Extends::Yes),
            ("class Base: pass\n", Extends::NotKnown),
        ] {
            let source = "from n import *\nfrom o import *\nclass Of(Base): pass\n";
            let own = ("k.py", "class Own: pass\n");
            holds(
                &[("m.py", source), own, ("n.py", of_it), ("o.py", second)],
                &["k.Own"],
                &[("Of", said)],
            );
        }
        // What else may give a name to a module that takes all of one not found may give one of the project's.
        for (served, others) in [
            ("def __getattr__(name): return find(name)", &[][..]),
            ("from ..o import *", &[][..]),
            ("Base = make()", &[][..]),
            ("def start():\n    global Base\n    Base = make()", &[][..]),
            (
                "from o import *",
                &[(
                    "o.py",
                    "from m import Own\n__all__ = list(names)\nclass Base(Own): pass\n",
                )][..],
            ),
        ] {
            let n = format!("from gone import *\n{served}\n");
            let others = [&[("n.py", n.as_str())], others].concat();
            assert_eq!(of("from n import Base", &others).len(), 1, "{served}");
            // What a module's own code reads is not asked of its `__getattr__`.
            let own = usize::from(!served.contains("__getattr__"));
            assert_eq!(of(&n, &others).len(), own, "{served}");
        }
        // What nothing can run says why.
        assert_eq!(
            of("from .agent import Base", &[]),
            [
                "m.py:3 needed by Of: what `m.Base` extends is not read: `Base` is imported past the top-level package | -"
            ]
        );
    }

    /// A library beside the project, and what of Python's own it is written with.
    const LIBRARY: [(&str, &str); 6] = [
        (
            "lib/kit/__init__.py",
            "from .models import Model, Field\nfrom .late import *\n",
        ),
        (
            "lib/kit/models.py",
            "import enum\nfrom abc import ABC\nfrom other import Outer\nfrom .late import made\n\
             class Base: pass\nclass Model(Base): pass\nclass Field(ABC): pass\nclass Kind(enum.Enum): pass\n\
             class OfOuter(Outer): pass\nclass Called(made()): pass\n",
        ),
        (
            "lib/kit/late.py",
            "from .models import Model\nMade = make()\nclass OfMade(Made): pass\nclass Late(Model): pass\n",
        ),
        (
            "lib/enum.py",
            "class Enum: pass\nclass IntEnum(int, Enum): pass\n",
        ),
        ("lib/abc.py", "class ABC: pass\n"),
        (
            "lib/io.py",
            "import abc\nimport _io\nclass IOBase(_io._IOBase, abc.ABC): pass\nclass Raw(_io._RawIOBase, IOBase): pass\nclass Text(_io.Text): pass\n",
        ),
    ];

    #[test]
    fn a_base_of_a_package_is_followed_through_its_source() {
        use Extends::{No, NotKnown, Yes};
        let source = "import os\nimport kit\nfrom kit import Late, Model as M\nfrom kit.models import Kind, OfOuter, Called\nfrom kit.late import OfMade\n\
            class Own: pass\nclass OfModel(M): pass\nclass OfLate(kit.Late): pass\nclass Deep(OfLate, Own): pass\nclass OfField(kit.Field): pass\n\
            class OfKind(Kind): pass\nclass Outer(OfOuter): pass\nclass Made(OfMade): pass\nclass Call(Called): pass\nclass Path(os.PathLike): pass\n";
        let files = [&[("m.py", source)], &LIBRARY[..]].concat();
        let said = |name: &str, does: &str, open: &str| {
            let classes = "Own OfModel OfLate Deep OfField OfKind Outer Made Call Path";
            let is_in = |names: &str, class| names.split(' ').any(|name| name == class);
            let expected = classes.split(' ').map(|class| match class {
                _ if is_in(does, class) => (class, Yes),
                _ if is_in(open, class) => (class, NotKnown),
                _ => (class, No),
            });
            holds(&files, &[name], &expected.collect::<Vec<_>>());
        };
        // By any name it is handed on by, at any depth; a package that is not installed may extend it, and so may what a call gives.
        said("kit.models.Base", "OfModel OfLate Deep", "Outer Made Call");
        said("kit.Model", "OfModel OfLate Deep", "Outer Made Call");
        // Of the standard library's, by the source of a package and by the library's own, one that Python holds frozen too.
        said("enum.Enum", "OfKind", "Outer Made Call Path");
        said("abc.ABC", "OfField", "Outer Made Call Path");
        // A class of the project's own is under none of theirs, whatever they are.
        said("m.Own", "Deep", "");
    }

    #[test]
    fn what_a_class_of_python_s_own_extends_is_its_source_s_to_say() {
        use Extends::{No, NotKnown, Yes};
        let source = "import io, enum, abc\nclass Kind(enum.IntEnum): pass\nclass Raw(io.Raw): pass\nclass Text(io.Text): pass\nclass Plain(abc.ABC): pass\n";
        let files = [&[("m.py", source)], &LIBRARY[..]].concat();
        holds(
            &files,
            &["enum.Enum"],
            // A compiled class has no source: what it extends is not known.
            &[
                ("Kind", Yes),
                ("Raw", NotKnown),
                ("Text", NotKnown),
                ("Plain", No),
            ],
        );
        holds(
            &files,
            &["abc.ABC"],
            &[
                ("Kind", No),
                ("Raw", Yes),
                ("Text", NotKnown),
                ("Plain", Yes),
            ],
        );
    }

    /// `abc` is frozen, and its file says what a `*` of it gives: no `int`, so that is the builtin.
    #[test]
    fn a_star_of_a_frozen_module_gives_what_its_source_binds() {
        let source = "from abc import *\nclass Plain(ABC): pass\nclass Number(int): pass\n";
        let files = [&[("m.py", source)], &LIBRARY[..]].concat();
        let expected = [("Plain", Extends::Yes), ("Number", Extends::No)];
        holds(&files, &["abc.ABC"], &expected);
    }

    #[test]
    fn what_breaks_in_a_package_is_said_where_the_project_needs_it() {
        let of = |source: &str, name: &str| {
            broken(&[&[("m.py", source)], &LIBRARY[..]].concat(), &[name])
        };
        assert_eq!(
            of(
                "from kit.late import OfMade\nclass Mid(OfMade): pass\nclass Of(Mid): pass\n",
                "kit.Model"
            ),
            [
                "m.py:2 needed by Mid: `kit.late.Made` is a value, and which class that is, its source does not say | kit.late.Made"
            ]
        );
        assert_eq!(
            of(
                "from kit.models import Called\nclass Of(Called): pass\n",
                "kit.Model"
            ),
            ["m.py:2 needed by Of: the base `made()` of `kit.models.Called` is no name | -"]
        );
        assert_eq!(
            of(
                "from kit.models import OfOuter\nclass Of(OfOuter): pass\n",
                "kit.Model"
            ),
            [
                "m.py:2 needed by Of: what `other.Outer` extends is not read: `other`, which it comes from, is no module eess-py finds; install the package that holds it in this environment | other.Outer"
            ]
        );
        assert_eq!(
            of("import io\nclass Of(io.Text): pass\n", "abc.ABC"),
            [
                "m.py:2 needed by Of: what `_io.Text` extends is not read: `_io` is compiled into Python, and has no source | _io.Text"
            ]
        );
    }

    /// What is not found is of a package that is not installed, but where Python's own or the project's would hold it.
    #[test]
    fn what_no_package_holds_is_not_to_be_installed() {
        let of = |module: &str| {
            let source = format!("import {module}\nclass Of({module}.Base): pass\n");
            let files = [("m.py", source.as_str()), ("app/__init__.py", "")];
            broken(&[&files, &LIBRARY[..]].concat(), &["abc.ABC"])
        };
        let is_to_be_installed = |module: &str| of(module)[0].contains(INSTALL_IT);
        for (module, is_a_packages) in [("gone", true), ("enum.gone", false), ("app.gone", false)] {
            assert_eq!(
                is_to_be_installed(module),
                is_a_packages,
                "{:?}",
                of(module)
            );
        }
    }

    /// What is found and says nothing says why, by what it is; nothing is to be installed there.
    #[test]
    fn a_base_whose_module_has_no_source_says_why() {
        let unread = [
            ("lib/kit/spoilt.py", "class Base(:\n"),
            ("lib/kit/quick.so", ""),
        ];
        for (module, why) in [
            ("_io", "is compiled into Python, and has no source"),
            (
                "nt",
                "is Python's own, and no folder of its path has the source",
            ),
            ("kit.spoilt", "is a source that is not read"),
            ("kit.quick", "is compiled, and has no source"),
        ] {
            let source = format!("import {module}\nclass Of({module}.Base): pass\n");
            let files = [&[("m.py", source.as_str())], &LIBRARY[..], &unread[..]].concat();
            assert_eq!(
                broken(&files, &["abc.ABC"]),
                [format!(
                    "m.py:2 needed by Of: what `{module}.Base` extends is not read: `{module}` {why} | {module}.Base"
                )]
            );
        }
        // A class of the project's under one of Python's own is asked nothing of it.
        let source = "import nt\nclass Of(nt.Base): pass\n";
        let files = [&[("m.py", source)], &LIBRARY[..]].concat();
        assert_eq!(broken(&files, &["kit.Model"]), [""; 0]);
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
