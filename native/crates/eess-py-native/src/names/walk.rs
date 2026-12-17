//! What the names of a project are, followed from module to module, and whether one is what a rule asks for (plan 0686,
//! task 93; spike 0759).
//!
//! A name is a node, told by what it is read from, and what gives it what it is ([`super::ways`]) leads to others. Two
//! questions are asked of one, each over nodes that the source has, so a loop (`node = node.next`) has an end and nothing
//! says how far to look. What it is whatever a rule asks for ([`Ground`]): the modules it may be, for what is taken of a module
//! is looked up there. And whether it is one of the names asked for ([`Said`]), their parts matched from the last: what is left
//! of them is asked of the node before. The names asked for are nodes too ([`Goal`]), for the project may take one from
//! elsewhere, as `app.old` from `app.legacy`.
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::sought::{Goal, Goals, Sought};
use super::ways::{Gap, Kind, Reading, Stand, To, Told, Way, Ways, Word, defines};
use super::{Asks, OfItsOwn, Read, last_part, plain, prefixes, spelled};
use crate::facts::Facts;
use crate::modules::Modules;
use crate::project;
use crate::resolve::{Found, Order};
use crate::settle::{Questions, settle};

/// A node, by its place among those of the project.
pub(super) type Id = u32;
type FileId = u32;
pub(super) type GoalId = usize;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Node {
    /// A name as a file reads it, by all that its ways are read from.
    Read {
        file: FileId,
        first: Word,
        told: Told,
    },
    /// A name of a module of the project, as others take it of the module, found by its name.
    OfAModule {
        file: FileId,
        module: Word,
        package: bool,
        first: Word,
    },
    /// What a dotted name is.
    Dotted(Word),
    /// A name that is itself and no other, by each name that it has.
    Itself(Vec<String>),
    /// What is taken of another.
    Part(Id, Word),
}

/// The facts of a file: one that the project holds, or one that is read for what others take of it.
enum Source<'p> {
    Held(&'p Facts),
    Read(Rc<Facts>),
}

impl Deref for Source<'_> {
    type Target = Facts;

    fn deref(&self) -> &Facts {
        match self {
            Source::Held(facts) => facts,
            Source::Read(facts) => facts,
        }
    }
}

struct File<'p> {
    path: PathBuf,
    /// `None` for a module that is not the project's, or has no facts.
    facts: Option<Source<'p>>,
}

/// What a node leads to.
#[derive(Debug, Default)]
pub(super) struct Leads {
    pub ways: Vec<(Id, Way)>,
    pub gaps: Vec<Gap>,
    pub rest: bool,
    pub parted: Option<Word>,
    pub value: bool,
    pub defined: bool,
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
}

/// What a package binds by the name of a module of its own, which is found.
#[derive(Clone, Copy, Debug)]
pub(super) struct Bound {
    pub name: Id,
    /// Whether that is something else than the module: the package's binding is what the name is then.
    pub besides: bool,
}

/// A dotted name: each name it has, and where it lies.
#[derive(Debug)]
pub(super) struct Placed {
    pub spelled: BTreeSet<String>,
    pub lies: Lies,
}

/// What is kept of an answer beside it: the questions on the order of the roots that it turned on.
type Tops = BTreeSet<String>;
type ByOrder<T> = RefCell<HashMap<(Id, Order), (Rc<T>, Tops)>>;

/// Some words, or that there are more than are worth keeping: they only spare a question whose answer is no, so where there are
/// many it is asked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Few {
    words: BTreeSet<Word>,
    many: bool,
}

impl Few {
    fn add(&mut self, words: impl IntoIterator<Item = Word>) {
        if !self.many {
            self.words.extend(words);
            self.many = self.words.len() > 64;
        }
        if self.many {
            self.words.clear();
        }
    }

    fn join(&mut self, other: &Few) {
        self.many |= other.many;
        self.add(other.words.iter().cloned());
    }

    fn may_hold(&self, some: &HashSet<Word>) -> bool {
        self.many || self.words.iter().any(|word| some.contains(word))
    }
}

/// What a name is, whatever a rule asks for, under one order of the roots.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Ground {
    /// The modules it may be.
    pub modules: BTreeMap<Word, Stand>,
    /// Whether it may be anything but a module that is found.
    pub other: bool,
    pub gaps: BTreeSet<Gap>,
    pub value: bool,
    /// The classes and the functions of the project that it may be, each by its file and its qualname.
    pub defined: BTreeSet<(FileId, Word)>,
    /// The last part of each name it may have, and every part of each.
    pub ends: Few,
    pub parts: Few,
    pub tops: Tops,
}

impl Ground {
    /// Takes in what another is, which it may be.
    fn take(&mut self, other: &Ground, stand: Stand) {
        for (module, held) in &other.modules {
            let held = stand.then(*held);
            let known = self.modules.entry(module.clone()).or_insert(held);
            *known = known.or(held);
        }
        self.other |= other.other && stand.counts;
        self.gaps.extend(other.gaps.iter().cloned());
        self.value |= other.value;
        self.defined.extend(other.defined.iter().cloned());
        self.ends.join(&other.ends);
        self.parts.join(&other.parts);
        self.tops.extend(other.tops.iter().cloned());
    }

    fn is_called(&mut self, name: &str) {
        self.ends.add([last_part(name).into()]);
        self.parts.add(name.split('.').map(Word::from));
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
    tops: Tops,
}

impl Said {
    /// Takes in what is said of another, which it may be.
    fn take(&mut self, other: &Said, stand: Stand) {
        if stand.doubted {
            self.doubted |= other.asked.is_some();
        } else {
            self.asked = self.asked.into_iter().chain(other.asked).min();
        }
        self.doubted |= other.doubted;
        self.module |= other.module && stand.counts;
        self.other |= other.other && stand.counts;
        self.tops.extend(other.tops.iter().cloned());
    }

    pub(super) fn may_be(&self) -> bool {
        self.asked.is_some() || self.doubted
    }

    /// Whether it is one of them, whichever of the things it may be it is.
    pub(super) fn is_certain(&self) -> bool {
        self.asked.is_some() && !self.module && !self.other
    }
}

/// What is kept of a project's names whatever a rule asks for, for every rule that is judged of it.
#[derive(Default)]
pub(crate) struct Kept<'p> {
    held: OnceCell<HashMap<&'p Path, &'p Facts>>,
    files: RefCell<Vec<Rc<File<'p>>>>,
    by_path: RefCell<HashMap<PathBuf, FileId>>,
    nodes: RefCell<Vec<Rc<Node>>>,
    ids: RefCell<HashMap<Rc<Node>, Id>>,
    leads: ByOrder<Leads>,
    placed: ByOrder<Placed>,
    grounds: RefCell<HashMap<(Id, Order), Rc<Ground>>>,
    everywhere: RefCell<HashMap<Id, Rc<Everywhere>>>,
}

/// What a name is under each order of the roots that can decide it.
pub(super) struct Everywhere {
    pub gaps: Vec<BTreeSet<Gap>>,
    pub value: bool,
    pub defined: BTreeSet<(PathBuf, Word)>,
    /// The last parts and the parts of its names, where every order was tried.
    ends: Option<(Few, Few)>,
}

/// The whole of what is asked for.
pub(super) const ALL: GoalId = 0;

/// The walk of one project's names, under one order of the roots.
#[derive(Clone, Copy)]
pub(super) struct Walk<'m, 'p> {
    pub modules: &'m Modules<'p>,
    pub order: Order,
}

impl<'p> Kept<'p> {
    pub(super) fn node(&self, id: Id) -> Option<Rc<Node>> {
        self.nodes.borrow().get(id as usize).cloned()
    }

    fn id(&self, node: Node) -> Id {
        if let Some(id) = self.ids.borrow().get(&node) {
            return *id;
        }
        let (node, mut nodes) = (Rc::new(node), self.nodes.borrow_mut());
        let id = Id::try_from(nodes.len()).unwrap_or(Id::MAX);
        nodes.push(node.clone());
        self.ids.borrow_mut().insert(node, id);
        id
    }

    pub(super) fn dotted(&self, name: &str) -> Id {
        self.id(Node::Dotted(name.into()))
    }

    fn file(&self, id: FileId) -> Option<Rc<File<'p>>> {
        self.files.borrow().get(id as usize).cloned()
    }

    fn file_at(&self, path: &Path, modules: &Modules<'p>) -> FileId {
        if let Some(id) = self.by_path.borrow().get(path) {
            return *id;
        }
        let held = self.held.get_or_init(|| {
            let files = modules.project.files.iter();
            let held = files.filter_map(|file| match &file.read {
                project::Read::Facts(facts) => Some((file.absolute.as_path(), &**facts)),
                _ => None,
            });
            held.collect()
        });
        let facts = match held.get(path) {
            Some(facts) => Some(Source::Held(facts)),
            None => modules.facts_at(path).map(Source::Read),
        };
        let mut files = self.files.borrow_mut();
        let id = FileId::try_from(files.len()).unwrap_or(FileId::MAX);
        let path = path.to_path_buf();
        self.by_path.borrow_mut().insert(path.clone(), id);
        files.push(Rc::new(File { path, facts }));
        id
    }

    /// The node of what is read in a file, taken of a name there part by part; `None` for no name.
    fn read(&self, file: FileId, read: Read<'_>, own: OfItsOwn) -> Option<Id> {
        let (first, rest) = read.parts.split_first()?;
        let first = self.id(Node::Read {
            file,
            first: first.as_str().into(),
            told: Told::of(read.resolved, own),
        });
        Some(rest.iter().fold(first, |of, part| {
            self.id(Node::Part(of, part.as_str().into()))
        }))
    }
}

/// The node of what `read`, in the file at `file`, reads.
pub(super) fn node_of(
    read: Read<'_>,
    file: &Path,
    own: OfItsOwn,
    modules: &Modules<'_>,
) -> Option<Id> {
    let kept = &modules.names;
    kept.read(kept.file_at(file, modules), read, own)
}

/// What the node `id`, read in the file at `file`, is under each order of the roots, asked once.
pub(super) fn everywhere(id: Id, file: &Path, modules: &Modules<'_>) -> Rc<Everywhere> {
    if let Some(known) = modules.names.everywhere.borrow().get(&id) {
        return known.clone();
    }
    let ground = |order| Walk { modules, order }.ground(id);
    let (all, every) = modules
        .under_orders(file, false, ground)
        .unwrap_or_default();
    let mut ends = (Few::default(), Few::default());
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
    let found = Rc::new(Everywhere {
        gaps: all.iter().map(|ground| ground.gaps.clone()).collect(),
        value: all.iter().any(|ground| ground.value),
        defined,
        ends: every.then_some(ends),
    });
    let mut known = modules.names.everywhere.borrow_mut();
    known.insert(id, found.clone());
    found
}

impl<'m, 'p> Walk<'m, 'p> {
    fn kept(&self) -> &'m Kept<'p> {
        &self.modules.names
    }

    /// What `ask` says of a node under this order, asked once; whoever is told it again turns on the roots that it did.
    fn once<T>(&self, known: &ByOrder<T>, id: Id, ask: impl FnOnce() -> T) -> Rc<T> {
        let resolver = self.modules.resolver;
        let kept = known.borrow().get(&(id, self.order)).cloned();
        let (found, tops) = kept.unwrap_or_else(|| {
            let (found, tops) = resolver.turning_on(ask);
            let found = (Rc::new(found), tops);
            known.borrow_mut().insert((id, self.order), found.clone());
            found
        });
        resolver.turn_on(tops);
        found
    }

    /// What the name `id`, of a file or of a module, leads to.
    pub(super) fn leads(&self, id: Id, node: &Node) -> Rc<Leads> {
        self.once(&self.kept().leads, id, || {
            let (Node::Read { file: at, .. } | Node::OfAModule { file: at, .. }) = node else {
                return Leads::default();
            };
            let Some(file) = self.kept().file(*at) else {
                return Leads::default();
            };
            let Some(facts) = &file.facts else {
                return Leads {
                    rest: true,
                    ..Leads::default()
                };
            };
            let reading = Reading {
                facts,
                file: &file.path,
                modules: self.modules,
                order: self.order,
            };
            let ways = match node {
                Node::OfAModule {
                    module,
                    package,
                    first,
                    ..
                } => reading.of_the_module((module, *package), first),
                Node::Read { first, told, .. } => reading.of_a_read(first, told),
                _ => Ways::default(),
            };
            let to = |way: Way| {
                let to = match &way.to {
                    To::Dotted(name) => self.kept().dotted(name),
                    To::Itself(names) => self.kept().id(Node::Itself(names.clone())),
                    To::Read(read) => {
                        let read = facts.references.get(*read)?;
                        let own = OfItsOwn::ByItsModule;
                        self.kept().read(*at, read.into(), own)?
                    }
                };
                Some((to, way))
            };
            Leads {
                ways: ways.ways.into_iter().filter_map(to).collect(),
                gaps: ways.gaps,
                rest: ways.rest,
                parted: ways.parted,
                value: ways.value,
                defined: ways.defined,
            }
        })
    }

    pub(super) fn placed(&self, id: Id, name: &str) -> Rc<Placed> {
        self.once(&self.kept().placed, id, || Placed {
            spelled: spelled(name, self.order, self.modules),
            lies: self.lies(name),
        })
    }

    fn lies(&self, name: &str) -> Lies {
        let find = |name: &str| self.modules.resolver.find_in(name, self.order);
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
            return Lies::Elsewhere;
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
        (besides || !leads.gaps.is_empty()).then_some(Bound { name, besides })
    }

    pub(super) fn ground(&self, id: Id) -> Rc<Ground> {
        let ground = settle(&Grounds(*self), &id);
        self.modules.resolver.turn_on(ground.tops.clone());
        ground
    }
}

/// The first part of a dotted name.
fn first_of(name: &str) -> &str {
    name.split('.').next().unwrap_or(name)
}

/// What each name is whatever is asked for.
struct Grounds<'m, 'p>(Walk<'m, 'p>);

impl Questions for Grounds<'_, '_> {
    type Question = Id;
    type Answer = Rc<Ground>;

    fn kept(&self, id: &Id) -> Option<Rc<Ground>> {
        let grounds = self.0.kept().grounds.borrow();
        grounds.get(&(*id, self.0.order)).cloned()
    }

    fn answer(&self, id: &Id, known: &mut dyn FnMut(&Id) -> Rc<Ground>) -> Rc<Ground> {
        let resolver = self.0.modules.resolver;
        let (mut ground, tops) = resolver.turning_on(|| self.of(*id, known));
        ground.tops.extend(tops);
        Rc::new(ground)
    }

    fn keep(&self, id: Id, ground: Rc<Ground>) {
        let mut grounds = self.0.kept().grounds.borrow_mut();
        grounds.insert((id, self.0.order), ground);
    }
}

impl Grounds<'_, '_> {
    fn of(&self, id: Id, known: &mut dyn FnMut(&Id) -> Rc<Ground>) -> Ground {
        let (kept, mut ground) = (self.0.kept(), Ground::default());
        let Some(node) = kept.node(id) else {
            return ground;
        };
        match &*node {
            Node::Itself(names) => {
                ground.other = true;
                names.iter().for_each(|name| ground.is_called(name));
            }
            Node::Dotted(name) => {
                let placed = self.0.placed(id, name);
                for name in &placed.spelled {
                    ground.is_called(name);
                }
                match &placed.lies {
                    Lies::Elsewhere => ground.other = true,
                    Lies::In(of) => ground.take(&known(of), Stand::SURE),
                    Lies::Module(None) => {
                        ground.modules.insert(name.clone(), Stand::SURE);
                    }
                    Lies::Module(Some(bound)) => {
                        let held = known(&bound.name);
                        let stand = if bound.besides {
                            ground.take(&held, Stand::SURE);
                            Stand::ASIDE
                        } else {
                            ground.tops.extend(held.tops.iter().cloned());
                            Stand::SURE
                        };
                        let gaps = held.gaps.iter().filter(|gap| gap.kind != Kind::Served);
                        let gaps = gaps.map(|gap| Gap {
                            kind: Kind::OfAModule,
                            ..gap.clone()
                        });
                        ground.gaps = gaps.collect();
                        ground.modules.insert(name.clone(), stand);
                    }
                }
            }
            Node::Part(of, part) => {
                let held = known(of);
                ground.other = held.other;
                ground.parts = held.parts.clone();
                ground.is_called(part);
                ground.tops.extend(held.tops.iter().cloned());
                for gap in held.gaps.iter().filter(|gap| gap.kind != Kind::OfAModule) {
                    let before = Gap {
                        last: false,
                        ..gap.clone()
                    };
                    let taken = Gap {
                        part: Some(part.clone()),
                        last: true,
                        ..gap.clone()
                    };
                    ground.gaps.extend([before, taken]);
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
            Node::Read { file, first, .. } | Node::OfAModule { file, first, .. } => {
                let leads = self.0.leads(id, &node);
                for (to, way) in &leads.ways {
                    ground.take(&known(to), way.stand);
                }
                ground.other |= leads.rest;
                ground.value |= leads.value;
                for gap in &leads.gaps {
                    if let Some(part) = &gap.part {
                        ground.is_called(part);
                    }
                    ground.gaps.insert(gap.clone());
                }
                if leads.defined {
                    ground.defined.insert((*file, first.clone()));
                }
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
}

impl Seeking<'_, '_, '_> {
    /// What is said of the node `id`, of the whole of what is asked for.
    pub(super) fn said(&self, id: Id) -> Said {
        self.said_of(id, ALL)
    }

    pub(super) fn said_of(&self, id: Id, goal: GoalId) -> Said {
        let said = settle(self, &(id, goal));
        self.walk.modules.resolver.turn_on(said.tops.clone());
        said
    }

    /// Whether one of the names asked for may be a name of `id`, by the last part of each.
    pub(super) fn may_be_named(&self, names: &Everywhere) -> bool {
        let lasts = &self.goals.borrow().lasts;
        names.ends.as_ref().is_none_or(|(ends, parts)| {
            let parts = match self.asks {
                Asks::It => ends,
                Asks::WhatItHolds => parts,
            };
            parts.may_hold(lasts)
        })
    }

    fn goal(&self, goal: GoalId) -> Rc<Goal> {
        let goals = self.goals.borrow();
        goals.goals.get(goal).cloned().unwrap_or_default()
    }

    /// Which of the names asked for `name` is, and why it may be another.
    pub(super) fn named(&self, goal: GoalId, name: &str) -> Option<(usize, Option<Word>)> {
        let name = plain(name);
        let alone = self.goal(goal).names.get(name).cloned();
        if alone.is_some() || self.asks == Asks::It {
            return alone;
        }
        let all = self.goal(ALL);
        prefixes(name).find_map(|name| all.names.get(name).cloned())
    }

    fn name(&self, goal: GoalId, name: &str, said: &mut Said) {
        match self.named(goal, name) {
            Some((of, None)) => said.asked = Some(said.asked.map_or(of, |known| known.min(of))),
            Some((_, Some(_))) => said.doubted = true,
            None => {}
        }
    }

    fn of(&self, id: Id, goal: GoalId, known: &mut dyn FnMut(&(Id, GoalId)) -> Said) -> Said {
        let (kept, mut said) = (self.walk.kept(), Said::default());
        let Some(node) = kept.node(id) else {
            return said;
        };
        match &*node {
            Node::Itself(names) => {
                for name in names {
                    self.name(goal, name, &mut said);
                }
                said.other = !said.may_be();
            }
            Node::Dotted(name) => {
                let placed = self.walk.placed(id, name);
                for name in &placed.spelled {
                    self.name(goal, name, &mut said);
                }
                if said.asked.is_some() {
                    return said;
                }
                match &placed.lies {
                    Lies::Elsewhere => said.other = !said.doubted,
                    Lies::In(of)
                    | Lies::Module(Some(Bound {
                        name: of,
                        besides: true,
                    })) => said.take(&known(&(*of, goal)), Stand::SURE),
                    Lies::Module(_) => said.module = !said.doubted,
                }
            }
            Node::Part(of, part) => {
                let held = self.walk.ground(*of);
                for (module, stand) in &held.modules {
                    let taken = kept.dotted(&format!("{module}.{part}"));
                    said.take(&known(&(taken, goal)), *stand);
                }
                match self.left(goal, part) {
                    Some(left) => {
                        let before = known(&(*of, left));
                        // What a module holds is asked of above.
                        let before = Said {
                            module: false,
                            ..before
                        };
                        said.take(&before, Stand::SURE);
                    }
                    None => said.other |= held.other,
                }
            }
            Node::Read { .. } | Node::OfAModule { .. } => {
                let leads = self.walk.leads(id, &node);
                for (to, way) in &leads.ways {
                    let of = known(&(*to, goal));
                    // One that is asked for by its own name is it, whatever else it is given.
                    if matches!(way.to, To::Itself(_)) && !way.stand.doubted && of.asked.is_some() {
                        return of;
                    }
                    said.take(&of, way.stand);
                }
                said.other |= leads.rest;
            }
        }
        said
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
