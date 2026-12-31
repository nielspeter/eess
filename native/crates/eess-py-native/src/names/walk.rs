//! What the names of a project are, followed from module to module, and whether one is what a rule asks for (plan 0686,
//! task 93; spike 0759).
//!
//! A name is a node, told by what it is read from, and what gives it what it is ([`super::ways`]) leads to others. Two
//! questions are asked of one, each over nodes that the source has, so a loop (`node = node.next`) has an end and nothing
//! says how far to look. What it is whatever a rule asks for ([`Ground`]): the modules it may be, for what is taken of a module
//! is looked up there. And whether it is one of the names asked for ([`Said`]), their parts matched from the last: what is left
//! of them is asked of the node before. The names asked for are nodes too ([`Goal`]), for the project may take one from
//! elsewhere, as `app.old` from `app.legacy`.
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::nodes::{FileId, Id, Kept, Node};
use super::sought::{Goal, Goals, NONE, Sought};
use super::ways::{Gap, Reading, Stand, To, Way, Ways, Word, defines};
use super::{Asks, OfItsOwn, Valued, last_part, plain, prefixes, spelled};
use crate::bindings::is_set_elsewhere;
use crate::modules::Modules;
use crate::resolve::{Found, Order};
use crate::settle::{Questions, settle};

pub(super) type GoalId = usize;

/// What a node leads to.
#[derive(Debug, Default)]
pub(super) struct Leads {
    pub ways: Vec<(Id, Way)>,
    pub gaps: Vec<Gap>,
    pub rest: bool,
    pub starred: Vec<Word>,
    pub parted: Option<Word>,
    pub value: bool,
    pub defined: Vec<Word>,
}

/// Where a dotted name lies.
#[derive(Clone, Debug)]
pub(super) enum Lies {
    /// It is a module that is found.
    Module(Option<Bound>),
    /// It is what another node is: a name of a module of the project, or what is taken of one.
    In(Id),
    /// In no module of the project, where nothing is read.
    Elsewhere,
    /// In a module of the project that is found and not read (it does not parse, or is not UTF-8), named here: it may be
    /// anything (bugs 1000 and 1006).
    Unread(Word),
}

/// What a package binds by the name of a module of its own, which is found.
#[derive(Clone, Copy, Debug)]
pub(super) struct Bound {
    pub name: Id,
    /// Whether that is something else than the module: the package's binding is what the name is then.
    pub besides: bool,
    /// Whether the package binds it to the module too (`from . import x`), so that it is either.
    pub itself: bool,
}

/// A dotted name: each name it has, and where it lies.
#[derive(Debug)]
pub(super) struct Placed {
    pub spelled: BTreeSet<String>,
    pub lies: Lies,
    /// Whether it is a module that is found, and its package gives the name a value or a definition of its own too.
    pub hidden: bool,
}

/// What is kept of an answer beside it: the questions on the order of the roots that it turned on.
type Tops = BTreeSet<String>;
pub(super) type ByOrder<T> = RefCell<HashMap<(Id, Order), (Arc<T>, Tops)>>;

/// How many words of a name are worth keeping. No answer turns on it.
const MANY: usize = 64;

/// Some words, or that there are more than are worth keeping: they only spare a question whose answer is no, so where there are
/// many it is asked.
type Words = Few<Word, MANY>;

/// Some things, or that there are more than `MOST` of them, and then none is kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Few<T: Ord, const MOST: usize> {
    pub each: BTreeSet<T>,
    pub many: bool,
}

impl<T: Ord, const MOST: usize> Default for Few<T, MOST> {
    fn default() -> Self {
        Few {
            each: BTreeSet::new(),
            many: false,
        }
    }
}

impl<T: Clone + Ord, const MOST: usize> Few<T, MOST> {
    #[cfg(debug_assertions)]
    fn grows_into(&self, new: &Self) -> bool {
        new.many || !self.many && self.each.is_subset(&new.each)
    }

    fn add(&mut self, more: impl IntoIterator<Item = T>) {
        if !self.many {
            self.each.extend(more);
            self.many = self.each.len() > MOST;
        }
        if self.many {
            self.each.clear();
        }
    }

    fn join(&mut self, other: &Self) {
        self.many |= other.many;
        self.add(other.each.iter().cloned());
    }

    pub fn is_empty(&self) -> bool {
        !self.many && self.each.is_empty()
    }
}

impl Words {
    fn may_hold(&self, some: &HashSet<Word>) -> bool {
        self.many || self.each.iter().any(|word| some.contains(word))
    }
}

/// What a name is, whatever a rule asks for, under one order of the roots.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Ground {
    /// The modules it may be.
    pub modules: BTreeMap<Word, Stand>,
    /// Whether it may be anything but a module that is found.
    pub other: bool,
    /// Whether it may be anything else than `modules` say, or is one of them only by a way that is doubted: what an import of the name
    /// overrules counts here, which `other` leaves out.
    pub besides: bool,
    /// Shared between the names that have the same, for one may reach thousands of names (`a1 = a0`, `a2 = a1`, …).
    pub gaps: Arc<BTreeSet<Gap>>,
    pub value: Valued,
    /// The classes and the functions of the project that it may be, each by its file and its qualname.
    pub defined: BTreeSet<(FileId, Word)>,
    /// The last part of each name it may have, and every part of each.
    pub ends: Words,
    pub parts: Words,
    pub tops: Tops,
}

impl Ground {
    /// Whether `new` holds all that this does (the solver's claim).
    #[cfg(debug_assertions)]
    fn grows_into(&self, new: &Ground) -> bool {
        let modules = self.modules.iter().all(|(module, stand)| {
            new.modules
                .get(module)
                .is_some_and(|grown| stand.grows_into(*grown))
        });
        modules
            && (!self.other || new.other)
            && (!self.besides || new.besides)
            && self.gaps.is_subset(&new.gaps)
            && self.value <= new.value
            && self.defined.is_subset(&new.defined)
            && self.ends.grows_into(&new.ends)
            && self.parts.grows_into(&new.parts)
            && self.tops.is_subset(&new.tops)
    }

    /// Takes in what another is, which it may be.
    fn take(&mut self, other: &Ground, stand: Stand) {
        for (module, held) in &other.modules {
            let held = stand.then(*held);
            let known = self.modules.entry(module.clone()).or_insert(held);
            *known = known.or(held);
        }
        self.other |= other.other && stand.counts;
        self.besides |= stand.doubted || other.besides && stand.counts;
        self.take_gaps(&other.gaps);
        self.value = self.value.max(other.value);
        self.defined.extend(other.defined.iter().cloned());
        self.ends.join(&other.ends);
        self.parts.join(&other.parts);
        self.tops.extend(other.tops.iter().cloned());
    }

    /// It lies in `module`, one of the project's that is found and not read: it may be anything, whatever is asked for
    /// (bugs 1000 and 1006).
    fn is_unread(&mut self, module: &Word, name: &str) {
        (self.other, self.besides) = (true, true);
        Arc::make_mut(&mut self.gaps).insert(Gap {
            module: module.clone(),
            missing: false,
            why: not_read(module).into(),
            part: Some(last_part(name).into()),
            last: true,
            of_a_module: false,
            lacked: None,
            unread: true,
        });
    }

    /// Takes in the gaps of another: the same set, where this one has none.
    fn take_gaps(&mut self, other: &Arc<BTreeSet<Gap>>) {
        if self.gaps.is_empty() {
            self.gaps = other.clone();
        } else if !Arc::ptr_eq(&self.gaps, other) && !other.is_subset(&self.gaps) {
            Arc::make_mut(&mut self.gaps).extend(other.iter().cloned());
        }
    }

    fn is_called(&mut self, name: &str) {
        self.ends.add([last_part(name).into()]);
        self.parts.add(name.split('.').map(Word::from));
    }
}

/// What a name may be that is none asked for and no definition of the project's own.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Else {
    /// A name that lies in no module of the project that is read.
    Named(Word),
    /// The builtin that it is where a condition does not hold, which is nothing against what else it is.
    Perhaps(Word),
    /// What this module gives, one of the project's that is found and not read.
    Unread(Word),
    /// What a file has by the name `of`, and no statement that defines it says, with what is taken of it.
    Of { file: FileId, of: Word, taken: Word },
    /// The same of a name of a function's or a class's own.
    Local { of: Word, taken: Word },
}

/// How many things that a name may be are told: a loop may take of a name without end (`node = node.next`).
pub(crate) const MOST_TOLD: usize = 16;

/// The name `of` with `part` taken of it.
fn with(of: &Word, part: &Word) -> Word {
    if of.is_empty() {
        return part.clone();
    }
    format!("{of}.{part}").into()
}

impl Else {
    /// What is taken of it by `part`.
    fn taken(&self, part: &Word) -> Else {
        match self {
            Else::Named(name) => Else::Named(with(name, part)),
            Else::Perhaps(name) => Else::Perhaps(with(name, part)),
            Else::Unread(module) => Else::Unread(module.clone()),
            Else::Of { file, of, taken } => Else::Of {
                file: *file,
                of: of.clone(),
                taken: with(taken, part),
            },
            Else::Local { of, taken } => Else::Local {
                of: of.clone(),
                taken: with(taken, part),
            },
        }
    }
}

/// Whether a name is one of those asked for, under one order of the roots.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Said {
    /// The first of them that it is for certain, as far as is asked of it alone.
    pub asked: Option<usize>,
    /// Whether it may be one.
    pub doubted: bool,
    /// Whether it may be another thing: a module that is found, or something else.
    pub module: bool,
    pub other: bool,
    /// The classes and the functions of the project's own that it may be, each by its file and its qualname, where they are
    /// asked for too ([`Asks::ItOrOurs`]): none of them is `other` then.
    pub ours: BTreeSet<(FileId, Word)>,
    /// What makes it `other`, where that is asked for too.
    pub others: Few<Else, MOST_TOLD>,
    tops: Tops,
}

impl Said {
    /// Whether `new` holds all that this does (the solver's claim): the first name asked for only comes earlier.
    #[cfg(debug_assertions)]
    fn grows_into(&self, new: &Said) -> bool {
        let asked = self
            .asked
            .is_none_or(|asked| new.asked.is_some_and(|grown| grown <= asked));
        asked
            && (!self.doubted || new.doubted)
            && (!self.module || new.module)
            && (!self.other || new.other)
            && self.ours.is_subset(&new.ours)
            && self.others.grows_into(&new.others)
            && self.tops.is_subset(&new.tops)
    }

    /// Takes in what is said of another, which it may be.
    fn take(&mut self, other: &Said, stand: Stand) {
        if stand.doubted {
            self.doubted |= other.asked.is_some();
        } else {
            self.asked = self.asked.into_iter().chain(other.asked).min();
        }
        self.doubted |= other.doubted;
        if stand.counts {
            self.ours.extend(other.ours.iter().cloned());
            self.others.join(&other.others);
        }
        self.module |= other.module && stand.counts;
        self.other |= other.other && stand.counts;
        self.tops.extend(other.tops.iter().cloned());
    }

    pub(super) fn may_be(&self) -> bool {
        self.asked.is_some() || self.doubted
    }

    /// Takes in which of the names asked for one of its names is, and why that may be another.
    fn is_named(&mut self, named: Option<&(usize, Option<Word>)>) {
        match named {
            Some((of, None)) => self.asked = Some(self.asked.map_or(*of, |known| known.min(*of))),
            Some((_, Some(_))) => self.doubted = true,
            None => {}
        }
    }

    /// Whether it is one of them, whichever of the things it may be it is.
    pub(super) fn is_certain(&self) -> bool {
        self.asked.is_some() && !self.module && !self.other
    }
}

/// What a name is under each order of the roots that can decide it.
pub(super) struct Everywhere {
    pub gaps: Vec<Arc<BTreeSet<Gap>>>,
    pub value: Valued,
    pub defined: BTreeSet<(PathBuf, Word)>,
    /// The last parts and the parts of its names, where every order was tried.
    ends: Option<(Words, Words)>,
}

/// The whole of what is asked for.
pub(super) const ALL: GoalId = 0;

/// The walk of one project's names, under one order of the roots.
#[derive(Clone, Copy)]
pub(super) struct Walk<'m, 'p> {
    pub modules: &'m Modules<'p>,
    pub order: Order,
}

/// What the node `id`, read in the file at `file`, is under each order of the roots, asked once.
pub(super) fn everywhere(id: Id, file: &Path, modules: &Modules<'_>) -> Arc<Everywhere> {
    if let Some(known) = modules.names.everywhere.borrow().get(&id) {
        return known.clone();
    }
    let ground = |order| Walk { modules, order }.ground(id);
    let (all, every) = modules
        .under_orders(file, false, ground)
        .unwrap_or_default();
    let mut ends = (Words::default(), Words::default());
    let mut defined = BTreeSet::new();
    for ground in &all {
        ends.0.join(&ground.ends);
        ends.1.join(&ground.parts);
        let each = ground.defined.iter().filter_map(|(file, name)| {
            let file = modules.names.file(*file)?;
            Some((file.path.clone(), name.clone()))
        });
        defined.extend(each);
    }
    let found = Arc::new(Everywhere {
        gaps: all.iter().map(|ground| ground.gaps.clone()).collect(),
        value: all
            .iter()
            .map(|ground| ground.value)
            .max()
            .unwrap_or_default(),
        defined,
        ends: every.then_some(ends),
    });
    let mut known = modules.names.everywhere.borrow_mut();
    known.insert(id, found.clone());
    found
}

/// What `ask` says of `id`, a node or a file, under one order of the roots: [`Walk::once`].
pub(super) fn once<T>(
    (modules, order): (&Modules<'_>, Order),
    known: &ByOrder<T>,
    id: Id,
    ask: impl FnOnce() -> T,
) -> Arc<T> {
    let resolver = modules.resolver;
    let kept = known.borrow().get(&(id, order)).cloned();
    let (found, tops) = kept.unwrap_or_else(|| {
        let (found, tops) = resolver.turning_on(ask);
        let found = (Arc::new(found), tops);
        known.borrow_mut().insert((id, order), found.clone());
        found
    });
    resolver.turn_on(tops);
    found
}

impl<'m, 'p> Walk<'m, 'p> {
    fn kept(&self) -> &'m Kept {
        &self.modules.names
    }

    /// What `ask` says of a node under this order, asked once; whoever is told it again turns on the roots that it did.
    fn once<T>(&self, known: &ByOrder<T>, id: Id, ask: impl FnOnce() -> T) -> Arc<T> {
        once((self.modules, self.order), known, id, ask)
    }

    /// What the name `id`, of a file or of a module, leads to; one that is not read may be anything.
    pub(super) fn leads(&self, id: Id, node: &Node) -> Arc<Leads> {
        self.once(&self.kept().leads, id, || {
            let read = match node {
                Node::OfAModule {
                    file,
                    module,
                    package,
                    first,
                } => self.read(*file, |it| it.of_the_module((module, *package), first)),
                Node::Read { file, first, told } => {
                    self.read(*file, |it| it.of_a_read(first, told))
                }
                Node::Dotted(_) | Node::Itself(_) | Node::OfItsBody(_) | Node::Part(..) => None,
            };
            read.unwrap_or(Leads {
                rest: true,
                ..Leads::default()
            })
        })
    }

    /// What `ask` says of a name of the file `at`, as nodes.
    fn read(&self, at: FileId, ask: impl FnOnce(Reading<'_, 'm, 'p>) -> Ways) -> Option<Leads> {
        let file = self.kept().file(at)?;
        let facts = file.facts.as_ref()?;
        let ways = ask(Reading {
            facts,
            at,
            file: &file.path,
            modules: self.modules,
            order: self.order,
        });
        let to = |way: Way| {
            let to = match &way.to {
                To::Dotted(name) => self.kept().dotted(name),
                To::Itself(names) => self.kept().id(Node::Itself(names.clone())),
                To::OfItsBody(names) => self.kept().id(Node::OfItsBody(names.clone())),
                To::Read(read) => {
                    let read = facts.references.get(*read)?;
                    let own = OfItsOwn::ByItsModule;
                    self.kept().read(at, read.into(), own)?
                }
            };
            Some((to, way))
        };
        Some(Leads {
            ways: ways.ways.into_iter().filter_map(to).collect(),
            gaps: ways.gaps,
            rest: ways.rest,
            starred: ways.starred,
            parted: ways.parted,
            value: ways.value,
            defined: ways.defined,
        })
    }

    pub(super) fn placed(&self, id: Id, name: &str) -> Arc<Placed> {
        self.once(&self.kept().placed, id, || {
            let lies = self.lies(name);
            Placed {
                spelled: spelled(name, self.order, self.modules),
                hidden: matches!(lies, Lies::Module(_)) && self.is_hidden(name),
                lies,
            }
        })
    }

    /// Whether the package of the module `name` gives that name a value or a definition of its own too (`app = make()` beside
    /// `app.py`), which none of what it is says.
    fn is_hidden(&self, name: &str) -> bool {
        let of_its_package = name.rsplit_once('.').and_then(|(package, last)| {
            match self.modules.resolver.find_in(package, self.order) {
                Found::File { path, .. } => self.of_a_module(&path, (package, true), last),
                _ => None,
            }
        });
        of_its_package.is_some_and(|id| {
            let node = self.kept().node(id);
            node.is_some_and(|node| {
                let leads = self.leads(id, &node);
                leads.value || !leads.defined.is_empty()
            })
        })
    }

    fn lies(&self, name: &str) -> Lies {
        let find = |name: &str| self.modules.found(name, self.order);
        if matches!(find(name), Found::File { .. } | Found::Namespace { .. }) {
            let package = name.rsplit_once('.');
            let bound = package.and_then(|(package, last)| match find(package) {
                Found::File { path, .. } => self.of_a_module(&path, (package, true), last),
                _ => None,
            });
            return Lies::Module(bound.and_then(|bound| self.bound(bound, name)));
        }
        let over = prefixes(name)
            .skip(1)
            .find_map(|module| match find(module) {
                Found::File { path, package, .. } => Some((module, path, package)),
                _ => None,
            });
        let Some((module, path, package)) = over else {
            return Lies::Elsewhere;
        };
        let inside = &name[module.len() + 1..];
        let Some(first) = self.of_a_module(&path, (module, package), first_of(inside)) else {
            // What has no source is passed over, as a library's is: only a source that nobody could read is a doubt.
            return if self.modules.is_unread_source(&path) {
                Lies::Unread(module.into())
            } else {
                Lies::Elsewhere
            };
        };
        let taken = inside.split('.').skip(1);
        Lies::In(taken.fold(first, |of, part| {
            self.kept().id(Node::Part(of, part.into()))
        }))
    }

    /// The name `first` of the module at `path`, where the module is the project's.
    fn of_a_module(&self, path: &Path, module: (&str, bool), first: &str) -> Option<Id> {
        let file = self.kept().file_at(path, self.modules);
        self.kept().file(file)?.facts.as_ref()?;
        Some(self.kept().id(Node::OfAModule {
            file,
            module: module.0.into(),
            package: module.1,
            first: first.into(),
        }))
    }

    /// What a package binds by `name`, that of its module `module`; `None` where it is the module and no other.
    fn bound(&self, name: Id, module: &str) -> Option<Bound> {
        let leads = self.leads(name, &*self.kept().node(name)?);
        let itself = To::Dotted(module.to_owned());
        let besides = leads.ways.iter().any(|(_, way)| way.to != itself);
        let bound = Bound {
            name,
            besides,
            itself: leads.ways.iter().any(|(_, way)| way.to == itself),
        };
        (besides || !leads.gaps.is_empty()).then_some(bound)
    }

    pub(super) fn ground(&self, id: Id) -> Arc<Ground> {
        let ground = settle(&Grounds(*self), &id);
        self.modules.resolver.turn_on(ground.tops.clone());
        ground
    }
}

/// Why what comes from a module of the project that is found and not read is not known, and what to do.
fn not_read(module: &str) -> String {
    format!(
        "`{module}`, which it comes from, is a module of the project that is not read; correct the file, or run the rules on the Python that it is written for"
    )
}

/// The first part of a dotted name.
fn first_of(name: &str) -> &str {
    name.split('.').next().unwrap_or(name)
}

/// What each name is whatever is asked for.
struct Grounds<'m, 'p>(Walk<'m, 'p>);

impl Questions for Grounds<'_, '_> {
    type Question = Id;
    type Answer = Arc<Ground>;

    fn kept(&self, id: &Id) -> Option<Arc<Ground>> {
        let grounds = self.0.kept().grounds.borrow();
        grounds.get(&(*id, self.0.order)).cloned()
    }

    fn answer(&self, id: &Id, known: &mut dyn FnMut(&Id) -> Arc<Ground>) -> Arc<Ground> {
        let resolver = self.0.modules.resolver;
        let (mut ground, tops) = resolver.turning_on(|| self.of(*id, known));
        ground.tops.extend(tops);
        Arc::new(ground)
    }

    fn keep(&self, id: Id, ground: Arc<Ground>) {
        let mut grounds = self.0.kept().grounds.borrow_mut();
        grounds.insert((id, self.0.order), ground);
    }

    #[cfg(debug_assertions)]
    fn grows(old: &Arc<Ground>, new: &Arc<Ground>) -> bool {
        old.grows_into(new)
    }
}

impl Grounds<'_, '_> {
    fn of(&self, id: Id, known: &mut dyn FnMut(&Id) -> Arc<Ground>) -> Ground {
        let (kept, mut ground) = (self.0.kept(), Ground::default());
        let Some(node) = kept.node(id) else {
            return ground;
        };
        match &*node {
            Node::Itself(names) | Node::OfItsBody(names) => {
                (ground.other, ground.besides) = (true, true);
                names.iter().for_each(|name| ground.is_called(name));
            }
            Node::Dotted(name) => {
                let placed = self.0.placed(id, name);
                for name in &placed.spelled {
                    ground.is_called(name);
                }
                ground.besides = placed.hidden;
                match &placed.lies {
                    Lies::Elsewhere => (ground.other, ground.besides) = (true, true),
                    Lies::Unread(module) => ground.is_unread(module, name),
                    Lies::In(of) => ground.take(&known(of), Stand::SURE),
                    Lies::Module(None) => {
                        ground.modules.insert(name.clone(), Stand::SURE);
                    }
                    Lies::Module(Some(bound)) => {
                        let held = known(&bound.name);
                        let stand = if bound.besides {
                            ground.take(&held, Stand::SURE);
                            // The module counts against what else it is bound to where the package binds it to the module too.
                            if bound.itself {
                                Stand::SURE
                            } else {
                                Stand::ASIDE
                            }
                        } else {
                            ground.tops.extend(held.tops.iter().cloned());
                            Stand::SURE
                        };
                        let gaps = held.gaps.iter().map(|gap| Gap {
                            of_a_module: true,
                            ..gap.clone()
                        });
                        ground.gaps = Arc::new(gaps.collect());
                        ground.modules.insert(name.clone(), stand);
                    }
                }
            }
            Node::Part(of, part) => {
                let held = known(of);
                // What is taken of a value or a definition is another, whatever the module that it may be gives.
                let otherwise = held.value == Valued::Itself || !held.defined.is_empty();
                (ground.other, ground.besides) = (held.other, held.besides || otherwise);
                ground.value = held.value.min(Valued::OfOne);
                ground.parts = held.parts.clone();
                ground.is_called(part);
                ground.tops.extend(held.tops.iter().cloned());
                for gap in held.gaps.iter().filter(|gap| !gap.of_a_module) {
                    let before = Gap {
                        last: false,
                        ..gap.clone()
                    };
                    let taken = Gap {
                        part: Some(part.clone()),
                        last: true,
                        ..gap.clone()
                    };
                    Arc::make_mut(&mut ground.gaps).extend([before, taken]);
                }
                for (file, name) in &held.defined {
                    let within = format!("{name}.{part}");
                    let file_read = kept.file(*file);
                    let facts = file_read.as_ref().and_then(|file| file.facts.as_ref());
                    if facts.is_some_and(|facts| defines(facts, &within)) {
                        ground.defined.insert((*file, within.into()));
                    }
                }
                for (module, stand) in &held.modules {
                    let taken = kept.dotted(&format!("{module}.{part}"));
                    ground.take(&known(&taken), *stand);
                }
            }
            Node::Read { file, .. } | Node::OfAModule { file, .. } => {
                let leads = self.0.leads(id, &node);
                for (to, way) in &leads.ways {
                    ground.take(&known(to), way.stand);
                }
                ground.other |= leads.rest;
                if leads.value {
                    ground.value = Valued::Itself;
                }
                for gap in &leads.gaps {
                    if let Some(part) = &gap.part {
                        ground.is_called(part);
                    }
                    Arc::make_mut(&mut ground.gaps).insert(gap.clone());
                }
                let defined = leads.defined.iter();
                ground
                    .defined
                    .extend(defined.map(|name| (*file, name.clone())));
            }
        }
        ground
    }
}

/// What a rule asks for, as one walk asks it of the names it meets.
pub(super) struct Seeking<'r, 'm, 'p> {
    pub walk: Walk<'m, 'p>,
    pub asks: Asks,
    pub goals: &'r RefCell<Goals>,
}

impl Questions for Seeking<'_, '_, '_> {
    type Question = (Id, GoalId);
    type Answer = Said;

    fn kept(&self, (id, goal): &(Id, GoalId)) -> Option<Said> {
        let goals = self.goals.borrow();
        goals.said.get(&(*id, *goal, self.walk.order)).cloned()
    }

    fn answer(
        &self,
        (id, goal): &(Id, GoalId),
        known: &mut dyn FnMut(&(Id, GoalId)) -> Said,
    ) -> Said {
        let resolver = self.walk.modules.resolver;
        let (mut said, tops) = resolver.turning_on(|| self.of(*id, *goal, known));
        said.tops.extend(tops);
        said
    }

    fn keep(&self, (id, goal): (Id, GoalId), said: Said) {
        let mut goals = self.goals.borrow_mut();
        goals.said.insert((id, goal, self.walk.order), said);
    }

    #[cfg(debug_assertions)]
    fn grows(old: &Said, new: &Said) -> bool {
        old.grows_into(new)
    }
}

impl Seeking<'_, '_, '_> {
    /// What is said of the node `id`, of `goal`.
    pub(super) fn said(&self, id: Id, goal: GoalId) -> Said {
        let said = settle(self, &(id, goal));
        self.walk.modules.resolver.turn_on(said.tops.clone());
        said
    }

    /// Whether one of the names asked for may be a name of `id`, by the last part of each.
    pub(super) fn may_be_named(&self, names: &Everywhere) -> bool {
        let lasts = &self.goals.borrow().lasts;
        names.ends.as_ref().is_none_or(|(ends, parts)| {
            let parts = match self.asks {
                Asks::It | Asks::ItOrOurs => ends,
                Asks::WhatItHolds => parts,
            };
            parts.may_hold(lasts)
        })
    }

    fn goal(&self, goal: GoalId) -> Arc<Goal> {
        let goals = self.goals.borrow();
        goals.goals.get(goal).cloned().unwrap_or_default()
    }

    /// Which of the names asked for `name` is, and why it may be another.
    pub(super) fn named(&self, goal: GoalId, name: &str) -> Option<(usize, Option<Word>)> {
        self.named_whole(goal, name).or_else(|| {
            let all = (self.asks == Asks::WhatItHolds).then(|| self.goal(ALL))?;
            prefixes(plain(name)).find_map(|name| all.names.get(name).cloned())
        })
    }

    /// The same, by the whole of `name` and by nothing that it begins with: of what the body that reads it defines, the
    /// reader writes the last part alone.
    pub(super) fn named_whole(&self, goal: GoalId, name: &str) -> Option<(usize, Option<Word>)> {
        let of = |goal| self.goal(goal).names.get(plain(name)).cloned();
        let all = || (self.asks == Asks::WhatItHolds).then(|| of(ALL)).flatten();
        of(goal).or_else(all)
    }

    /// What is said of a name that is itself and no other, by each of its `names`; `whole`: by the whole of each.
    fn itself(&self, goal: GoalId, names: &[String], whole: bool) -> Said {
        let mut said = Said::default();
        for name in names {
            let named = if whole {
                self.named_whole(goal, name)
            } else {
                self.named(goal, name)
            };
            said.is_named(named.as_ref());
        }
        said
    }

    /// What is said of a name that is asked for by its own: that it is it, whatever else it is given. Read before any other way is
    /// asked, so that the answer turns on nothing that is not settled yet. One that is a class's own or the module's, by a
    /// condition, has two such names, and is it where both are asked for.
    fn by_its_own_name(&self, goal: GoalId, leads: &Leads) -> Option<Said> {
        let own = leads.ways.iter().filter(|(_, way)| !way.stand.doubted);
        let own = own.filter_map(|(_, way)| match &way.to {
            To::Itself(names) => Some(self.itself(goal, names, false)),
            To::OfItsBody(names) => Some(self.itself(goal, names, true)),
            To::Dotted(_) | To::Read(_) => None,
        });
        let own: Vec<Said> = own.collect();
        let all = own.iter().all(|own| own.asked.is_some());
        own.into_iter().filter(|_| all).min_by_key(|own| own.asked)
    }

    fn of(&self, id: Id, goal: GoalId, known: &mut dyn FnMut(&(Id, GoalId)) -> Said) -> Said {
        let (kept, mut said) = (self.walk.kept(), Said::default());
        let Some(node) = kept.node(id) else {
            return said;
        };
        match &*node {
            Node::Itself(names) | Node::OfItsBody(names) => {
                said = self.itself(goal, names, matches!(&*node, Node::OfItsBody(_)));
                said.other = !said.may_be();
                let named = names.first().filter(|_| said.other);
                let named = named.map(|name| Else::Named(name.as_str().into()));
                self.is_else(&mut said, named);
            }
            Node::Dotted(name) => {
                let placed = self.walk.placed(id, name);
                for name in &placed.spelled {
                    said.is_named(self.named(goal, name).as_ref());
                }
                if said.asked.is_some() {
                    return said;
                }
                match &placed.lies {
                    Lies::Elsewhere | Lies::Unread(_) => {
                        said.other = !said.doubted;
                        let what = match &placed.lies {
                            Lies::Unread(module) => Else::Unread(module.clone()),
                            _ => Else::Named(name.clone()),
                        };
                        let what = said.other.then_some(what);
                        self.is_else(&mut said, what);
                    }
                    Lies::In(of) => said.take(&known(&(*of, goal)), Stand::SURE),
                    Lies::Module(Some(Bound {
                        name: of,
                        besides: true,
                        itself,
                    })) => {
                        let module = *itself && !said.doubted;
                        said.take(&known(&(*of, goal)), Stand::SURE);
                        said.module |= module;
                    }
                    Lies::Module(_) => said.module = !said.doubted,
                }
            }
            Node::Part(of, part) => {
                let held = self.walk.ground(*of);
                for (module, stand) in &held.modules {
                    let taken = kept.dotted(&format!("{module}.{part}"));
                    said.take(&known(&(taken, goal)), *stand);
                }
                // Of a class of the project's own what it holds is asked, whether one that is asked for ends so or not.
                let nothing = (self.asks == Asks::ItOrOurs).then_some(NONE);
                match self.left(goal, part).or(nothing) {
                    Some(left) => {
                        let before = known(&(*of, left));
                        let ours = self.within(&before.ours, part);
                        // What a class of the project's own does not define itself is what it has by the name.
                        let not_there = before.ours.iter().map(|(file, name)| {
                            let within = format!("{name}.{part}").into();
                            (*file, within)
                        });
                        let not_there = not_there.filter(|within| !ours.contains(within));
                        let taken = before.others.each.iter().map(|other| other.taken(part));
                        let mut others = Few {
                            each: taken.collect(),
                            many: before.others.many,
                        };
                        others.add(not_there.map(|(file, of)| Else::Of {
                            file,
                            of,
                            taken: Word::default(),
                        }));
                        let before = Said {
                            other: before.other || ours.len() < before.ours.len(),
                            ours,
                            others,
                            // What a module holds is asked of above.
                            module: false,
                            ..before
                        };
                        said.take(&before, Stand::SURE);
                    }
                    None => said.other |= held.other,
                }
            }
            Node::Read { file, first, .. } | Node::OfAModule { file, first, .. } => {
                said = self.of_a_name((id, &node), (*file, first), goal, known);
            }
        }
        said
    }

    /// What a name that a file has says by all that binds it there.
    fn of_a_name(
        &self,
        (id, node): (Id, &Node),
        (file, first): (FileId, &Word),
        goal: GoalId,
        known: &mut dyn FnMut(&(Id, GoalId)) -> Said,
    ) -> Said {
        let mut said = Said::default();
        let leads = self.walk.leads(id, node);
        if let Some(own) = self.by_its_own_name(goal, &leads) {
            return own;
        }
        // A definition counts where the name itself does: not beside an alias of the name (`Enum = _Enum` for a type
        // checker, and a class of the name for the run).
        let is_ours = self.asks == Asks::ItOrOurs && !leads.defined.is_empty();
        let (own, others): (Vec<_>, Vec<_>) = leads
            .ways
            .iter()
            .partition(|(_, way)| is_ours && way.to.is_its_own() && way.stand == Stand::SURE);
        let here = || match node {
            Node::Read { told, .. } if told.is_inner => Else::Local {
                of: first.clone(),
                taken: Word::default(),
            },
            _ => Else::Of {
                file,
                of: first.clone(),
                taken: Word::default(),
            },
        };
        let builtins = &self.walk.modules.resolver.environment().builtin_names;
        // A name that only a `*` import binds is what the module that is taken all of has, and nothing of this file's; one
        // that is a builtin's too is that where the module has not.
        let read_in = self.walk.kept().file(file);
        let facts = read_in.as_ref().and_then(|read| read.facts.as_ref());
        let of_a_star = self.asks == Asks::ItOrOurs
            && !builtins.contains(&**first)
            && matches!(node, Node::Read { told, .. } if told.of_a_star())
            && facts.is_some_and(|facts| !is_set_elsewhere(facts, first))
            && others
                .iter()
                .any(|(_, way)| way.stand.counts && !way.to.is_its_own());
        for (to, way) in others {
            if of_a_star && way.to.is_its_own() {
                continue;
            }
            let mut each = known(&(*to, goal));
            // Counting for nothing, the builtin is told as what the name may be all the same.
            if way.may_be_the_builtin() && each.other {
                self.is_else(&mut said, [Else::Perhaps(first.clone())]);
            }
            // A name given a value has its own, and is that value; and one that is no builtin and that nothing binds is
            // this file's to say.
            let is_named_here =
                way.to.is_its_own() && (leads.value || !builtins.contains(&**first));
            if is_named_here && !each.others.is_empty() {
                each.others = Few::default();
                each.others.add([here()]);
            }
            said.take(&each, way.stand);
        }
        // One that nothing but its definition gives has no way that counts: a module's own, as others take it.
        let alone = is_ours
            && leads.parted.is_none()
            && leads.ways.iter().all(|(_, way)| !way.stand.counts);
        if alone || !own.is_empty() {
            let ours = leads.defined.iter().map(|name| (file, name.clone()));
            said.ours.extend(ours);
        }
        said.other |= leads.rest && !alone;
        if leads.value && (alone || !own.is_empty()) {
            self.is_else(&mut said, Some(here()));
        }
        if leads.rest && !alone {
            // What nothing gives but a `*` import of what is not found is a name of that; else nobody says.
            let starred = leads.starred.iter();
            let starred = starred.map(|name| Else::Named(name.clone()));
            self.is_else(&mut said, starred);
            if leads.starred.is_empty() {
                self.is_else(&mut said, Some(here()));
            }
        }
        said
    }

    /// Takes in what else a name may be, where that is asked for.
    fn is_else(&self, said: &mut Said, what: impl IntoIterator<Item = Else>) {
        if self.asks == Asks::ItOrOurs {
            said.others.add(what);
        }
    }

    /// The definitions `part` that each of `ours` holds, where it does.
    fn within(&self, ours: &BTreeSet<(FileId, Word)>, part: &Word) -> BTreeSet<(FileId, Word)> {
        let kept = self.walk.kept();
        let within = ours.iter().filter_map(|(file, name)| {
            let within = format!("{name}.{part}");
            let read = kept.file(*file)?;
            let is_there = defines(read.facts.as_ref()?, &within);
            is_there.then(|| (*file, within.into()))
        });
        within.collect()
    }

    /// What is left of what is asked for once `part` is taken off the end of each that ends so; where what is under a name is
    /// asked for too, the whole is asked on.
    pub(super) fn left(&self, goal: GoalId, part: &Word) -> Option<GoalId> {
        let key = (goal, part.clone());
        if let Some(known) = self.goals.borrow().left.get(&key) {
            return *known;
        }
        let holds = self.asks == Asks::WhatItHolds;
        let whole = (holds && goal != ALL).then(|| self.goal(ALL));
        let ended = self.goal(goal);
        let sought = ended
            .sought
            .iter()
            .chain(whole.iter().flat_map(|all| &all.sought));
        let left: Vec<Sought> = sought
            .flat_map(|sought| {
                let walk = Walk {
                    order: sought.order,
                    ..self.walk
                };
                // Which order of the roots decides what is asked for is none of what the read turns on.
                let (before, _) = walk
                    .modules
                    .resolver
                    .turning_on(|| walk.before(sought.node, part));
                before.into_iter().map(|node| Sought {
                    node,
                    ..sought.clone()
                })
            })
            .collect();
        let mut goals = self.goals.borrow_mut();
        let left = (holds || !left.is_empty()).then(|| goals.add(self.walk, left, &[]));
        goals.left.insert(key, left);
        left
    }
}
