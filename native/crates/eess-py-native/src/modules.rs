//! What the modules of a project are (the reviews of plan 0686's tasks 33 to 37): which files an import, a
//! decorator's name or a rule's `modulesNamed` reaches, and what of that is not known. Every step that asks
//! for a module by name or by file asks it here, so no two of them can answer otherwise.
//!
//! A file is one file by whatever path it is reached: its real path ([`Place`]). So it has one owner, by
//! where it lies, and every name and every path the roots, the interpreter's path and the project's links
//! give it. What is not known is said, never taken for an answer: a name no folder holds, what lies
//! behind a link the walk does not follow, a module another root holds too ([`Modules::readings`]).
use std::borrow::Cow;
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use eess_kernel::words::Words;

use crate::PyVersion;
use crate::bindings::{self, Binds, always_binds};
use crate::compiled::Compiled;
use crate::facts::{Facts, Import};
use crate::imports;
use crate::names::{self, prefixes};
use crate::own_path::PathUse;
use crate::project::{self, Project, PyFile, Read, from_root, normal};
use crate::resolve::{
    Found, ImportResolution, ModuleOrigin, Order, Orders, Resolver, absolute_from, first_name,
    locations, module_at, provided_under,
};

/// One file of a module, or one folder of a namespace package.
#[derive(Debug, Default)]
pub(crate) struct Place {
    /// The file itself, its links followed: what tells it from another.
    pub file: PathBuf,
    /// Each path the project has it by, from the project's root: the walk's, or its own where the walk saw
    /// it and did not keep it.
    pub paths: Vec<String>,
    /// Its path in the project, in a folder the walk left out that the interpreter's path holds.
    pub unread: Option<String>,
    /// A path in the project that reaches, through a link, what the walk does not read.
    pub behind: Option<String>,
    /// Whose it is; `None` where that is not known.
    pub owner: Option<ModuleOrigin>,
    /// Every name it has.
    pub names: BTreeSet<String>,
}

/// A module that is found: its files, none for one only the interpreter holds.
#[derive(Debug)]
pub(crate) struct Module {
    pub name: String,
    pub places: Vec<Arc<Place>>,
    pub namespace: bool,
    /// Whether it is a package with an `__init__`, which may hold modules.
    pub package: bool,
    /// Every name its files have, `name` among them.
    pub names: BTreeSet<String>,
    /// The project's own files that bear its name, where it is found outside the project: one of them is
    /// what the code means where a root is not given, and an installed copy stands in for it.
    pub rivals: Vec<Arc<Place>>,
    /// The package over it that extends its own `__path__` by a namespace form, so that another file of its name may be found first.
    pub replaced: Option<String>,
}

/// One thing an import names.
#[derive(Debug)]
pub(crate) enum Thing {
    Module(Module),
    /// What `from m import x` may name beside `m`, a module that is found: its submodule `m.x`, which no
    /// folder holds, or only an attribute of `m`. It is whose `m` is.
    Perhaps {
        name: String,
        owner: Option<ModuleOrigin>,
        why: String,
        /// Whether `m` adds to its own `__path__`, so that the submodule may be anyone's.
        spans: bool,
        /// The project's own files that bear the submodule's name ([`Module::rivals`]).
        rivals: Vec<Arc<Place>>,
        /// The project's files it is where `m` finds it in another folder than its own.
        elsewhere: Vec<Arc<Place>>,
    },
    /// The modules of a package of which `from m import *` may take any.
    May {
        modules: Vec<Module>,
        why: String,
    },
    /// A module that cannot be placed: the names it would have (`m` and, for `from m import x`, `m.x`), why,
    /// and whether it is an absolute import that nothing holds, whose name may settle what it is not.
    Unplaced {
        names: Vec<String>,
        why: String,
        missing: bool,
        /// What to do where the project bears the name and that is why it is not known. None where what bears the name would
        /// not be it.
        where_borne: Option<WhereBorne>,
    },
}

/// Which of the two `from m import x` takes, where the package `m` holds a module `x`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Takes {
    /// The module: the package binds nothing else by that name.
    Submodule,
    /// The module, as far as is known: only the package's `__getattr__` may give another, and where there is a module of
    /// the name, that is what one gives (PEP 562's lazy modules). It is a limit the plan states.
    Served,
    /// What the package binds whenever it runs, and never the module.
    Bound,
    /// One or the other: the package may bind the name, or its source is not read.
    Either,
}

/// One more thing an import names beside the module it is written from.
#[derive(Debug)]
pub(crate) struct Other {
    pub thing: Thing,
    pub takes: Takes,
}

/// A package and its module of a name that an import takes, where it takes the module or what else the package has by that name.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Either<'n> {
    pub package: &'n str,
    pub module: &'n str,
}

/// Whether an import depends on a thing it names, so that a module that has the import cannot be without it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Depends {
    Yes,
    /// Which of several it is, or whether it is one at all, is not known.
    Perhaps,
    /// It is named and not taken: a package that is named so that its submodule can be, or a submodule whose
    /// name the package binds to something else. Whether Python runs that package is another question ([`Named::loads`]).
    No,
}

/// What an import names, with whether it depends on it: the one reading of an import, which every condition
/// takes its part of ([`Named::depends_on`]).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Dependency<'n> {
    pub thing: &'n Thing,
    pub depends: Depends,
    /// Whether it is a package that is there only so that what is under it can be: the one a submodule is named of, which
    /// `onlyImport` does not ask for, and one that Python runs on the way ([`Named::loads`]).
    pub runs_only: bool,
}

/// What one import names, under one order of the roots.
#[derive(Debug)]
pub(crate) struct Named {
    /// The module it is written from.
    pub module: Thing,
    /// What else it names: the submodule of a `from` import, or those a `*` import takes.
    pub others: Vec<Other>,
    /// Whether it is a `*` import, which takes the names of its module whatever else it takes.
    star: bool,
    /// The packages over what it names, itself among them, that Python runs before it goes on, and the module over what is
    /// not found: not the importing module, nor one over it, which are running already.
    runs: Vec<Thing>,
}

/// An import as a file writes it, and the order of the roots it is resolved in.
#[derive(Clone, Copy)]
pub(crate) struct Written<'a> {
    pub file: &'a Path,
    pub import: &'a Import,
    pub order: Order,
}

/// The modules whose names a `modulesNamed` holds: what is named, and, each ending in a dot, what a name
/// of a module under one starts with. A package's are its folder's, which a link to its `__init__` is not.
#[derive(Debug, Default)]
pub(crate) struct Asked {
    modules: BTreeSet<String>,
    under: BTreeSet<String>,
}

impl Asked {
    pub(crate) fn holds(&self, name: &str) -> bool {
        self.modules.contains(name) || self.under.iter().any(|under| name.starts_with(under))
    }
}

/// What the name of an import that nothing holds says of the modules of a `modulesNamed` ([`Modules::settles`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Settled {
    /// It is none of them.
    Yes,
    /// It would be none of them, if nothing of the project's bore the name ([`Modules::bears`]).
    ButForTheProject,
    /// It may be one of them, whatever bears it.
    No,
}

/// What to do about a name that nothing holds, where something of the project's bears it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum WhereBorne {
    /// What the reason says to do, and nothing else.
    AsSaid,
    /// One of these two, which the reason says, or to give the folder that holds it as one modules are imported from. That
    /// is spoken of nowhere else: over an import of a package that is not installed, one over a folder of its name
    /// (`docs/yaml/`) makes it the project's, and a rule that forbids what is third-party green (the architecture review of
    /// task 43, its finding 2).
    OrItsFolder([&'static str; 2]),
}

/// What to do about a name that nothing holds: what would hold it installed here, or the name another.
pub(crate) const INSTALL_OR_CORRECT: [&str; 2] = [
    "install the package that provides it in this environment",
    "correct the name",
];

/// What to do about a module that a namespace package has not: any package may add one to it.
const GENERATE_OR_CORRECT: [&str; 2] = [
    "generate or install the package that holds it in this environment",
    "correct the name",
];

/// What [`Modules::settles`] is asked: the names, those of them declared missing, and the first part of the other.
type Settling = (Vec<String>, Vec<String>, String);

/// The modules of one project, as its imports, its decorators and its rules name them, in one run: the
/// project, the run's resolver, and what the run keeps of them ([`Memo`]) for every rule judged of it.
pub(crate) struct Modules<'p> {
    pub project: &'p Project,
    pub resolver: &'p Resolver,
    pub version: PyVersion,
    /// What is said of them is said in the words of the rule's host: what a run keeps of a reason too, so runs are kept for
    /// one host alone.
    pub(crate) words: &'p Words,
    memo: &'p Memo,
    /// What the request says the standard library's modules hold, for the names its rule asks for: the
    /// rule's, never the run's ([`crate::judge`] keeps the runs for rules of other names).
    pub(crate) named_stdlib_modules: &'p BTreeMap<String, Option<BTreeSet<String>>>,
    /// What the interpreter says of the classes of Python's compiled modules; empty for a rule that does not ask what a class
    /// extends. What a run keeps by it is kept beside ([`Reads::Python`]).
    pub(crate) compiled_classes: &'p BTreeMap<String, Compiled>,
    /// The run's folder as the request spells it; empty where the request names no runs.
    pub(crate) run: String,
    /// The other runs of pytest of the request, each by its folder as the request spells it, and their
    /// resolvers: a name no root of this run holds and one of theirs does is said to be theirs, and
    /// no root is asked for (plan 0686, task 97).
    pub(crate) elsewhere: Vec<(String, &'p Resolver)>,
}

impl std::ops::Deref for Modules<'_> {
    type Target = Memo;

    fn deref(&self) -> &Memo {
        self.memo
    }
}

/// What [`Modules::binds_on_every_way`] was asked: the file, the name, and how.
type EveryWay = (PathBuf, String, bindings::Asked);

/// What one run keeps of a project's modules, whatever a rule asks for: made once for the run's resolver over
/// the project, and asked by every rule judged in that run on the handle while the project's read holds (spike 0800).
/// What a rule asks for itself is kept in its own [`names::Asked`], never here between two rules.
///
/// Why no field can depend on the rule that filled it (the enforcement review of spike 0800's build):
/// - `root`, `real_root`, `kept`, `seen`, `stems`, `bearers`, `unread`, `called`, `anchors` and `called_by` are
///   made from the project's files and the read alone, whichever rule asks first.
/// - `places`, `read`, `others_read`, `always`, `every_way` and `ours` are kept by everything their answer reads (a path, a path
///   and a name, with a line and the module's imports of itself, a first name), each made whole by a function of the project, the read and the run's resolver.
/// - `readings` is kept by the file and the whole import. Three things here are a rule's. What the rule says the standard
///   library's modules hold is a field of [`Modules`], and a reading is worked out by modules where it is empty
///   ([`Modules::of_no_rule`]), so no reading can have read it. `by_name` (below) is reached through the memo, which those
///   modules share: no reading asks it, which the test of the kept readings holds (`by_name` is unset after them), and
///   nothing in the type. The run's folder and the other runs are what the runs were made from, and the words are the
///   host's, for which alone runs are kept.
///   What the interpreter says of its classes is asked only where the sources of all are read ([`Reads::Python`]), whose memo is its
///   own (`wider`) and let go where another interpreter's word comes ([`Memo::forget_the_compiled`]).
/// - `settled` is kept by the names a rule asks for, those it declares missing and the first part asked of: the
///   rule's question is its key, so another rule's is another entry.
/// - `names` holds the nodes of the project's names and what each is under each order, whatever a rule asks for;
///   what a rule's names are said to be is in its `Asked` (`Goals`), with the budget of names to look for.
/// - `by_name` is such an `Asked`, of the functions that import by name, so it is a rule's: it is let go before
///   the runs are kept for the next rule ([`Memo::forget_the_rule`]), and each rule makes it again, with a
///   budget of its own, as before the runs were kept.
pub(crate) struct Memo {
    /// Whose sources are read for what a name of theirs is.
    reads: Reads,
    /// What is kept where more than the project's own are: of the installed packages' too, of the standard library's too, and by
    /// what the interpreter says of its classes too.
    wider: [OnceCell<Box<Memo>>; 3],
    /// The project's root, as the request spells it and with its links followed.
    root: PathBuf,
    real_root: PathBuf,
    /// Each file the walk kept and each folder that holds one, by what it is: each path it has.
    kept: BTreeMap<PathBuf, Vec<String>>,
    /// Each other path the walk saw, and each folder that holds one.
    seen: BTreeSet<String>,
    places: RefCell<BTreeMap<(PathBuf, bool), Arc<Place>>>,
    /// The facts of each module whose own names were asked of.
    read: RefCell<BTreeMap<PathBuf, Option<std::sync::Arc<Facts>>>>,
    /// Those of the modules that are not the project's, which only a rule's own names are asked of.
    others_read: RefCell<BTreeMap<PathBuf, Option<std::sync::Arc<Facts>>>>,
    /// What its names are, whatever a rule asks for.
    pub names: names::Kept,
    /// The names something in the project's folder could be imported by, each with what bears it, and whether all of it
    /// was read.
    stems: OnceCell<(BTreeMap<String, String>, bool)>,
    /// The project's files by each name they would have under a root nobody gave.
    bearers: OnceCell<BTreeMap<String, Vec<Bearer>>>,
    /// The Python files of its folder the walk did not keep, each by its path from the root.
    unread: OnceCell<Vec<String>>,
    /// Each name an absolute import of the project writes, and each it starts with.
    called: OnceCell<BTreeSet<String>>,
    /// Each folder that a relative import of the project is of.
    anchors: OnceCell<BTreeSet<PathBuf>>,
    /// What [`Modules::settles`] answered, by the names and the first part asked of.
    settled: RefCell<BTreeMap<Settling, Settled>>,
    /// Whether the module at each file always binds a name, asked once.
    always: RefCell<BTreeMap<(PathBuf, String), bool>>,
    /// Whether the module at each file binds a name on every way through it, or to a line of it, asked once.
    every_way: RefCell<BTreeMap<EveryWay, bool>>,
    /// What [`Modules::imports_by_name`] answered for the rule being judged: never kept for the next.
    by_name: OnceCell<names::Asked>,
    /// The calls whose function is being asked for a name that is given what they return ([`Modules::holding`]).
    holding: RefCell<BTreeSet<(PathBuf, usize)>>,
    /// What [`Modules::called_by`] answered.
    called_by: OnceCell<(BTreeSet<String>, bool)>,
    /// Whether each first name of an import is a module of the project's.
    ours: RefCell<BTreeMap<String, bool>>,
    /// What each import names ([`Modules::readings`]), by the file and the import as it is written (bug 0897).
    readings: RefCell<HashMap<(PathBuf, Import), Arc<Readings>>>,
}

/// Whose sources are read for what a name of a module is, the fewest first: a name that a rule asks for as a class may be reached
/// through a package's own classes, and no other question reads them (plan 1235, decision 2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Reads {
    #[default]
    Project,
    Installed,
    /// Those of the standard library, and all others.
    Stdlib,
    /// The same, and what the interpreter says of the classes that no source does ([`crate::compiled`]).
    Python,
}

impl Reads {
    /// Whether those of `owner` are among them.
    fn holds(self, owner: Option<ModuleOrigin>) -> bool {
        match owner {
            Some(ModuleOrigin::Project) => true,
            Some(ModuleOrigin::ThirdParty) => self >= Reads::Installed,
            Some(ModuleOrigin::Stdlib) => self >= Reads::Stdlib,
            None => false,
        }
    }
}

/// What an import names under each order of the roots that can be, each once; and whether no order that was not tried could
/// name another ([`Modules::readings`]).
pub(crate) type Readings = (Vec<Named>, bool);

/// How many imports this process has worked out the readings of ([`Modules::readings`]): the measure of a run that keeps
/// them for each rule after the first (bug 0897).
static READ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// How many imports this process has worked out the readings of.
pub fn readings_worked_out() -> u64 {
    READ.load(std::sync::atomic::Ordering::Relaxed)
}

/// About what one reading of an import weighs as it is kept, in bytes: each holds the modules it names whole, with their
/// names and places. Measured (bug 0897): 78 MB for 29,899 imports on Django, 18 MB for 8,172 on pydantic, 235 MB for
/// 124,178 on the largest project of the corpus, so 1.9 to 2.6 KB each.
const KEPT_READING: usize = 2048;

/// What no rule says of the standard library's modules: what a reading that is kept for every rule is worked out with.
static OF_NO_RULE: BTreeMap<String, Option<BTreeSet<String>>> = BTreeMap::new();

/// Each folder on the way to `path`, the nearest first.
fn folders_of(path: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(path.rsplit_once('/').map(|(folder, _)| folder), |folder| {
        folder.rsplit_once('/').map(|(folder, _)| folder)
    })
}

impl Memo {
    /// Lets go of what the rule just judged asked for itself, before the runs are kept for the next rule.
    pub(crate) fn forget_the_rule(&mut self) {
        self.by_name = OnceCell::new();
    }

    /// Lets go of what is kept by what an interpreter says of its classes ([`Reads::Python`]), before another is asked.
    pub(crate) fn forget_the_compiled(&mut self) {
        let [.., python] = &mut self.wider;
        *python = OnceCell::new();
    }

    /// About what it has kept weighs, in bytes: the facts it holds are the read's, weighed there.
    pub(crate) fn weight(&self) -> usize {
        let places = self.places.borrow().len() + self.read.borrow().len();
        let more = self.others_read.borrow().len()
            + self.settled.borrow().len()
            + self.always.borrow().len()
            + self.ours.borrow().len();
        let readings = self.readings.borrow();
        let named: usize = readings.values().map(|kept| kept.0.len()).sum();
        drop(readings);
        let kept = self.kept.len() + self.seen.len();
        let wider = self.wider.iter().filter_map(OnceCell::get);
        let wider: usize = wider.map(|memo| memo.weight()).sum();
        crate::resolve::KEPT_ANSWER * (places + more + kept + self.names.len())
            + KEPT_READING * named
            + wider
    }

    /// What a run whose resolver is `resolver` keeps of `project`'s modules, nothing asked yet.
    pub(crate) fn new(project: &Project, resolver: &Resolver) -> Self {
        let root = normal(&project.root_path);
        let reading = resolver.reading();
        let real = |path: &str| {
            let path = root.join(path);
            reading.real_path(&path).unwrap_or(path)
        };
        let mut kept: BTreeMap<PathBuf, Vec<String>> = BTreeMap::new();
        let files = || project.files.iter().map(|file| file.path.as_str());
        let folders: BTreeSet<&str> = files().flat_map(folders_of).collect();
        for path in files().chain(folders) {
            kept.entry(real(path)).or_default().push(path.to_owned());
        }
        let others = || {
            project
                .ignored
                .iter()
                .chain(&project.others)
                .map(String::as_str)
        };
        let seen = others()
            .flat_map(folders_of)
            .chain(others())
            .map(str::to_owned)
            .collect();
        Memo {
            reads: Reads::Project,
            wider: Default::default(),
            real_root: reading.real_path(&root).unwrap_or_else(|| root.clone()),
            root,
            kept,
            seen,
            places: RefCell::new(BTreeMap::new()),
            read: RefCell::new(BTreeMap::new()),
            others_read: RefCell::new(BTreeMap::new()),
            names: names::Kept::default(),
            stems: OnceCell::new(),
            bearers: OnceCell::new(),
            unread: OnceCell::new(),
            called: OnceCell::new(),
            anchors: OnceCell::new(),
            settled: RefCell::new(BTreeMap::new()),
            always: RefCell::new(BTreeMap::new()),
            every_way: RefCell::new(BTreeMap::new()),
            by_name: OnceCell::new(),
            holding: RefCell::new(BTreeSet::new()),
            called_by: OnceCell::new(),
            ours: RefCell::new(BTreeMap::new()),
            readings: RefCell::new(HashMap::new()),
        }
    }
}

impl<'p> Modules<'p> {
    /// The modules of `project` in the run of `resolver`, with what the run keeps of them (`memo`, made by
    /// [`Memo::new`] for that resolver and project).
    pub(crate) fn new(
        project: &'p Project,
        resolver: &'p Resolver,
        (version, words): (PyVersion, &'p Words),
        memo: &'p Memo,
    ) -> Self {
        Modules {
            project,
            resolver,
            version,
            words,
            memo,
            named_stdlib_modules: &resolver.environment().named_stdlib_modules,
            compiled_classes: &resolver.environment().compiled_classes,
            run: String::new(),
            elsewhere: Vec::new(),
        }
    }

    /// These modules with the sources of `reads` read: what is kept of them is kept beside, for the names of the project alone
    /// have another meaning there.
    pub(crate) fn reading(&self, reads: Reads) -> Modules<'p> {
        let [installed, stdlib, python] = &self.memo.wider;
        let wider = match reads {
            Reads::Project => None,
            Reads::Installed => Some(installed),
            Reads::Stdlib => Some(stdlib),
            Reads::Python => Some(python),
        };
        let memo = wider.map_or(self.memo, |wider| {
            wider.get_or_init(|| {
                let memo = Memo::new(self.project, self.resolver);
                Box::new(Memo { reads, ..memo })
            })
        });
        Modules {
            memo,
            ..self.of_the_same()
        }
    }

    /// These modules with every source read that there is, and what the interpreter says of what has none, where it was asked.
    pub(crate) fn reading_all(&self) -> Modules<'p> {
        self.reading(if self.compiled_classes.is_empty() {
            Reads::Stdlib
        } else {
            Reads::Python
        })
    }

    /// Whether what the interpreter says of its classes is asked of these modules.
    pub(crate) fn asks_python(&self) -> bool {
        self.reads == Reads::Python
    }

    /// These modules, held once more.
    pub(crate) fn of_the_same(&self) -> Modules<'p> {
        Modules {
            named_stdlib_modules: self.named_stdlib_modules,
            ..self.of_no_rule()
        }
    }

    /// What the module `name` is found as; where the standard library's sources are read, one that Python holds frozen is its
    /// file there.
    pub(crate) fn found(&self, name: &str, order: Order) -> Found {
        self.with_its_source(name, self.resolver.find_in(name, order))
    }

    fn with_its_source(&self, name: &str, found: Found) -> Found {
        if found != Found::Frozen || self.reads < Reads::Stdlib {
            return found;
        }
        let path = self.resolver.source_of(name);
        path.map_or(found, |path| Found::File {
            path,
            package: false,
            entry: None,
        })
    }

    /// The file, or the namespace package's `folder`, found at `path`.
    pub(crate) fn place(&self, path: &Path, folder: bool) -> Arc<Place> {
        let key = (path.to_path_buf(), folder);
        if let Some(place) = self.places.borrow().get(&key) {
            return place.clone();
        }
        let place = Arc::new(self.placed(path, folder));
        self.places.borrow_mut().insert(key, place.clone());
        place
    }

    fn placed(&self, path: &Path, folder: bool) -> Place {
        let written = normal(path);
        let real = (self.resolver.reading().real_path(path)).unwrap_or_else(|| written.clone());
        // As it is reached, and as the file it is.
        let (at, is_at) = (
            from_root(&written, &self.root),
            from_root(&real, &self.real_root),
        );
        let mut place = Place {
            owner: self.resolver.owner_at(path),
            ..Place::default()
        };
        if let Some(kept) = self.kept.get(&real) {
            let first =
                |path: &&String| Some(*path) == at.as_ref() || Some(*path) == is_at.as_ref();
            let (near, mut rest): (Vec<_>, Vec<_>) = kept.iter().partition(first);
            rest.sort_unstable();
            let near = [&at, &is_at]
                .into_iter()
                .flatten()
                .filter(|path| near.contains(path));
            for path in near.chain(rest) {
                if !place.paths.contains(path) {
                    place.paths.push(path.clone());
                }
            }
            // The project's, but for a link of its own to a file that lies in what is installed.
            if is_at.is_some() || place.owner.is_none() {
                place.owner = Some(ModuleOrigin::Project);
            }
        } else {
            self.not_kept(&mut place, &written, at.as_deref(), is_at.as_deref());
        }
        // An extension built beside its source hides it, and both are the module.
        if let Some(source) = self.resolver.source_beside(&real) {
            let seen = from_root(&source, &self.real_root).filter(|path| self.seen.contains(path));
            let kept = self.kept.get(&source).cloned().unwrap_or_default();
            for path in kept.into_iter().chain(seen) {
                if !place.paths.contains(&path) {
                    place.paths.push(path);
                }
            }
        }
        let mut spelled: Vec<PathBuf> = place
            .paths
            .iter()
            .map(|path| self.root.join(path))
            .collect();
        spelled.extend(is_at.map(|is_at| self.root.join(is_at)));
        spelled.extend(self.linked(&real));
        spelled.push(written);
        place.names = spelled
            .iter()
            .flat_map(|path| self.resolver.names_at(path, folder, false))
            .chain(self.resolver.names_at(&real, folder, true))
            .collect();
        place.file = real;
        place
    }

    /// Where a path the walk did not keep lies: `at` in the project as it is reached, `is_at` as the file it
    /// is.
    fn not_kept(&self, place: &mut Place, written: &Path, at: Option<&str>, is_at: Option<&str>) {
        let projects = place.owner == Some(ModuleOrigin::Project);
        let in_a_venv = || {
            [at, is_at]
                .into_iter()
                .flatten()
                .any(|path| self.in_a_venv(path))
        };
        match (at, is_at) {
            // The project's own: what its `ignore` leaves out, or no source of Python's.
            (_, Some(is_at)) if self.seen.contains(is_at) => {
                place.paths.push(is_at.to_owned());
                place.owner = Some(ModuleOrigin::Project);
            }
            // In a folder the walk leaves out: the project's where a root holds it.
            (Some(at), Some(is_at)) if at == is_at => {
                if projects {
                    place.paths.push(is_at.to_owned());
                } else if !in_a_venv() {
                    place.unread = Some(is_at.to_owned());
                }
            }
            // Through a link, from the project or into it: what the walk does not read. A venv's own links
            // are its installer's.
            (_, Some(_)) if !projects && in_a_venv() => {}
            (_, Some(is_at)) => {
                place.behind = Some(at.unwrap_or(is_at).to_owned());
                place.owner = None;
            }
            (Some(_), None) if !projects && in_a_venv() => {}
            (Some(at), None) if self.resolver.under_a_root(written) => {
                place.behind = Some(at.to_owned());
                place.owner = None;
            }
            (Some(at), None) => place.unread = Some(at.to_owned()),
            (None, None) => {}
        }
    }

    /// Whether `path`, in the project, lies in a venv: what is there is installed.
    fn in_a_venv(&self, path: &str) -> bool {
        let reading = self.resolver.reading();
        folders_of(path)
            .any(|folder| project::is_an_environment(reading, &self.real_root.join(folder)))
    }

    /// Each path in the project that the file or folder `real` has through the links to folders the walk saw,
    /// each link at most once on the way.
    fn linked(&self, real: &Path) -> Vec<PathBuf> {
        let mut through: Vec<PathBuf> = Vec::new();
        let mut queue = VecDeque::from([(real.to_path_buf(), Vec::new())]);
        while let Some((path, used)) = queue.pop_front() {
            for (index, (link, leads)) in self.project.links.iter().enumerate() {
                let Ok(rest) = path.strip_prefix(leads) else {
                    continue;
                };
                let spelled = normal(&self.real_root.join(link).join(rest));
                if !used.contains(&index) && !through.contains(&spelled) {
                    through.push(spelled.clone());
                    queue.push_back((spelled, [used.as_slice(), &[index]].concat()));
                }
            }
        }
        let under_the_root =
            |path: &PathBuf| Some(self.root.join(path.strip_prefix(&self.real_root).ok()?));
        through.iter().filter_map(under_the_root).collect()
    }

    /// What a finding names an element of `file` by that has no name of its own: the function or the class it is in, else the
    /// module the file is, or its path where it is none.
    pub(crate) fn held_in(&self, within: Option<&String>, file: &PyFile) -> String {
        let module = || self.resolver.module_of(&file.absolute);
        let named = within
            .cloned()
            .or_else(|| module().map(|(module, _)| module));
        named.unwrap_or_else(|| file.file.clone())
    }

    /// The module `name`, found as `found`.
    pub(crate) fn module(&self, name: &str, found: &Found) -> Module {
        let places: Vec<Arc<Place>> = match found {
            Found::File { path, .. } => vec![self.place(path, false)],
            Found::Namespace { portions } => {
                portions.iter().map(|path| self.place(path, true)).collect()
            }
            _ => Vec::new(),
        };
        let names = places.iter().flat_map(|place| place.names.iter().cloned());
        Module {
            names: names.chain([name.to_owned()]).collect(),
            name: name.to_owned(),
            namespace: matches!(found, Found::Namespace { .. }),
            package: matches!(found, Found::File { package: true, .. }),
            places,
            rivals: Vec::new(),
            replaced: None,
        }
    }

    /// The module `name` that an import names, found as `found`, with what may be found in its
    /// place.
    pub(crate) fn imported(&self, written: Written<'_>, name: &str, found: &Found) -> Module {
        let order = written.order;
        let mut module = self.module(name, found);
        let installed = |place: &Arc<Place>| {
            place.owner == Some(ModuleOrigin::ThirdParty) && place.paths.is_empty()
        };
        if !module.places.is_empty() && module.places.iter().all(installed) {
            // But for the file that imports it, for no module means itself by an import; and what bears the name
            // under a root that is given, where Python looked and took the other.
            let importing = self.place(written.file, false).file.clone();
            module.rivals = self.bearing(name, written.file, &entries_of(name, found));
            module
                .rivals
                .retain(|rival| rival.file != importing && !rival.names.contains(name));
        }
        // A package that adds to its path has its own module found first, but a folder that is no package
        // gives way to another's that is.
        let mut folder = matches!(found, Found::Namespace { .. });
        let parents =
            std::iter::successors(name.rsplit_once('.'), |(name, _)| name.rsplit_once('.'));
        for (parent, _) in parents {
            let found = self.resolver.find_in(parent, order);
            folder |= matches!(found, Found::Namespace { .. });
            let Found::File { path, .. } = found else {
                continue;
            };
            let sets = folder && self.resolver.path_use(&path) == PathUse::Adds;
            if sets && self.place(&path, false).owner == Some(ModuleOrigin::Project) {
                module.replaced = Some(parent.to_owned());
                break;
            }
        }
        module
    }

    /// The project's files by each name they would have under a folder over them.
    fn bearers(&self) -> &BTreeMap<String, Vec<Bearer>> {
        self.bearers.get_or_init(|| {
            let mut bearers: BTreeMap<String, Vec<Bearer>> = BTreeMap::new();
            for path in self.project.files.iter().map(|file| &file.path) {
                for root in folders_of(path).chain([""]) {
                    let relative = path[root.len()..].trim_start_matches('/');
                    if let Some(name) = module_at(Path::new(relative), false, &[".py"]) {
                        bearers.entry(name).or_default().push(Bearer {
                            path: path.clone(),
                            root: root.to_owned(),
                            in_a_package: self
                                .resolver
                                .reading()
                                .is_file(&self.root.join(root).join("__init__.py")),
                        });
                    }
                }
            }
            for named in bearers.values_mut() {
                named.sort();
            }
            bearers
        })
    }

    /// The project's files that would have the name `name` under some folder over them.
    pub(crate) fn bearers_of(&self, name: &str) -> Vec<Arc<Place>> {
        let named = self.bearers().get(name).into_iter().flatten();
        named
            .map(|bearer| self.place(&self.root.join(&bearer.path), false))
            .collect()
    }

    /// A path from the project's root as it is read.
    pub(crate) fn under_the_root(&self, path: &str) -> PathBuf {
        self.root.join(path)
    }

    /// Each module an absolute import of the project's names, and each it is under.
    fn called(&self) -> &BTreeSet<String> {
        self.called.get_or_init(|| {
            let facts = self
                .project
                .files
                .iter()
                .filter_map(|file| match &file.read {
                    Read::Facts(facts) => Some(facts),
                    _ => None,
                });
            let absolute = facts
                .flat_map(|facts| &facts.imports)
                .filter(|import| import.level == 0);
            let over = |name: &str| {
                std::iter::successors(Some(name), |name| {
                    name.rsplit_once('.').map(|(over, _)| over)
                })
                .map(str::to_owned)
                .collect::<Vec<_>>()
            };
            absolute
                .filter_map(|import| import.module.as_deref())
                .flat_map(over)
                .collect()
        })
    }

    /// The project's files that would be the module `inside` of the folder over `file`, where a build gives that folder
    /// another name than it has (`package_dir = {"mypkg": "lib"}`): a root that is given is no such folder, nor is one
    /// that some import of the project calls by the name it has, or takes a module of by a relative import.
    pub(crate) fn renamed(&self, inside: &str, file: &Path) -> Vec<Arc<Place>> {
        let called = self.called();
        let anchors = self.anchors.get_or_init(|| {
            let files = self.project.files.iter();
            files
                .filter_map(|file| match &file.read {
                    Read::Facts(facts) => Some((&file.absolute, facts)),
                    _ => None,
                })
                .flat_map(|(file, facts)| {
                    let levels = facts.imports.iter().map(|import| import.level);
                    levels
                        .filter(|level| *level > 0)
                        .filter_map(|level| file.ancestors().nth(usize::try_from(level).ok()?))
                })
                .map(Path::to_path_buf)
                .collect()
        });
        let within = |bearer: &&Bearer| {
            let folder = self.root.join(&bearer.root);
            let holds = normal(file).starts_with(&folder)
                && !self.resolver.is_root(&folder)
                && !anchors.contains(&normal(&folder));
            let mut names = self.place(&folder, true).names.clone().into_iter();
            holds && !names.any(|name| called.contains(name.as_str()))
        };
        let named = self.bearers().get(inside).into_iter().flatten();
        named
            .filter(within)
            .map(|bearer| self.place(&self.root.join(&bearer.path), false))
            .collect()
    }

    /// [`Project::python_files_not_kept`], asked once.
    fn files_not_kept(&self) -> &[String] {
        self.unread
            .get_or_init(|| self.project.python_files_not_kept(self.resolver.reading()))
    }

    /// The Python files of the project's that the walk did not keep, by its `ignore` or in a folder it leaves
    /// out, and that would have the name `name` under some folder that is no package.
    pub(crate) fn unread_bearing(&self, name: &str) -> Vec<Arc<Place>> {
        let unread = self.files_not_kept();
        let tail = name.replace('.', "/");
        let bears = |path: &&String| {
            let module = path.strip_suffix(".py").unwrap_or(path);
            let module = module.strip_suffix("/__init__").unwrap_or(module);
            let root = module.strip_suffix(&tail);
            root.is_some_and(|root| {
                (root.is_empty() || root.ends_with('/'))
                    && !(self.resolver.reading()).is_file(&self.root.join(root).join("__init__.py"))
            })
        };
        let named = unread.iter().filter(bears);
        named
            .map(|path| self.place(&self.root.join(path), false))
            .collect()
    }

    /// Whether a file of the project, read or left out, would be the module `name` under a folder that is no package and that
    /// no root gives: a script's helper beside it, or an example of an application. A package's own module is never that
    /// (`rpc/telegram.py` is `rpc.telegram`, and `import telegram` means somebody else's), nor is a file that imports the name
    /// itself (a test's `requests.py` that starts with `import requests`).
    pub(crate) fn is_off_the_path(&self, name: &str) -> bool {
        let imports_it = |bearer: &Bearer| {
            let mut files = self.project.files.iter();
            let file = files.find(|file| file.path == bearer.path);
            file.is_some_and(|file| match &file.read {
                Read::Facts(facts) => (facts.imports.iter())
                    .any(|import| import.level == 0 && import.module.as_deref() == Some(name)),
                _ => false,
            })
        };
        let mut named = self.bearers().get(name).into_iter().flatten();
        named.any(|bearer| !bearer.in_a_package && !imports_it(bearer))
            || !self.unread_bearing(name).is_empty()
    }

    /// The project's files that would have the name `name`, imported in `file`, under a root nobody gave: a
    /// folder that is no package itself, as a source root is not. One that is a package (`src/__init__.py`) is
    /// a root only where its package of that first name holds `file` and is installed as a copy: one of
    /// `entries`, the folders the name was found under, has `file` in its place. Else Python 3 means the
    /// installed one, for a package's own module is imported by its full name (`proj/celery.py` is
    /// `proj.celery`). A folder with no `__init__` holds no code that an import of its name could mean (a
    /// `docs/redis/` beside the installed `redis`).
    pub(crate) fn bearing(&self, name: &str, file: &Path, entries: &[PathBuf]) -> Vec<Arc<Place>> {
        let importing = self.place(file, false).file.clone();
        let first = first_name(name);
        let copied = |root: &str| {
            let at = importing.strip_prefix(self.real_root.join(root)).ok();
            at.filter(|at| at.starts_with(&first)).is_some_and(|at| {
                let reading = self.resolver.reading();
                entries.iter().any(|entry| reading.is_file(&entry.join(at)))
            })
        };
        let named = self.bearers().get(name).into_iter().flatten();
        named
            .filter(|bearer| !bearer.in_a_package || copied(&bearer.root))
            .map(|bearer| self.place(&self.root.join(&bearer.path), false))
            .collect()
    }

    /// Whether `found` is nothing but folders with no Python in them: Python imports such a one as a namespace
    /// package, and what is meant by its name is elsewhere.
    pub(crate) fn is_empty(&self, found: &Found) -> bool {
        let Found::Namespace { portions } = found else {
            return false;
        };
        !portions.iter().any(|folder| self.holds_python(folder))
    }

    /// Whether an import of the project's says that `name` is a module, whatever holds it.
    pub(crate) fn imports_module(&self, name: &str) -> bool {
        self.called().contains(name)
    }

    /// Whether a file, or some file under a folder, is one Python loads a module from.
    pub(crate) fn holds_python(&self, at: &Path) -> bool {
        let suffixes: Vec<&str> = self.resolver.suffixes().collect();
        let reading = self.resolver.reading();
        reading.is_file(at) || project::holds_python(reading, at, &suffixes)
    }

    /// A module no folder holds: the names it would have, and why it is not known.
    fn nowhere(&self, names: Vec<String>, level: u32, order: Order) -> Thing {
        let name = names.first().cloned().unwrap_or_default();
        let declined = match self.resolver.find_in(&name, order) {
            Found::Declined { reason, by } => Some(reason.why(&name, &by, self.words)),
            _ => None,
        };
        let missing = level == 0 && declined.is_none();
        let (why, where_borne) = match (declined, self.held_elsewhere(&name).as_slice()) {
            (Some(why), _) => (why, None),
            (None, []) => {
                let [install, correct] = INSTALL_OR_CORRECT;
                (
                    format!("{}; {install}, or {correct}", held_by_nothing(&name)),
                    Some(WhereBorne::OrItsFolder(INSTALL_OR_CORRECT)),
                )
            }
            (None, runs) => {
                let why = format!(
                    "{}, whose folders this file's run does not have on its path: pytest run as the project runs it finds no `{name}` here; import it from a module this run finds, or move it to a package every run has",
                    only_another_run_finds(&name, runs)
                );
                (why, Some(WhereBorne::AsSaid))
            }
        };
        Thing::Unplaced {
            missing,
            why,
            names,
            where_borne,
        }
    }

    /// The other runs of pytest whose roots hold a module named `name`, each by its folder.
    pub(crate) fn held_elsewhere(&self, name: &str) -> Vec<&str> {
        self.elsewhere
            .iter()
            .filter(|(_, resolver)| !resolver.found_in_any(name).is_empty())
            .map(|(run, _)| run.as_str())
            .collect()
    }

    /// What `from module import name` takes of a `module` that is found and has no `name`: nothing, and why that is, which
    /// is not the environment's doing. Of one that is no package Python asks no finder for a module of it.
    fn lacks(&self, (module, found): (&str, &Found), name: &str, order: Order) -> Thing {
        let full = format!("{module}.{name}");
        let is_plain = matches!(found, Found::File { package: false, .. });
        let declined = matches!(self.resolver.find_in(&full, order), Found::Declined { .. });
        if declined && !is_plain {
            return self.nowhere(vec![full], 0, order);
        }
        let places = self.module(module, found).places;
        let ours = places.iter().filter_map(|place| place.paths.first());
        let mut is: Vec<String> = ours
            .map(|path| project::from_cwd(&self.project.root, path))
            .collect();
        is.sort();
        if let (Found::File { path, .. }, []) = (found, is.as_slice()) {
            is.push(self.shown(path));
        }
        let is = match is.as_slice() {
            [] => "found".to_owned(),
            paths => format!("`{}`", paths.join("` and `")),
        };
        // A root with another module of its name settles nothing: which of the two comes first would decide.
        let [generate, correct] = GENERATE_OR_CORRECT;
        let (lacks, to_do, where_borne) = match found {
            Found::Namespace { .. } => (
                format!("with no module `{name}` in it"),
                format!("{generate}, or {correct}"),
                Some(WhereBorne::OrItsFolder(GENERATE_OR_CORRECT)),
            ),
            _ if is_plain => (
                format!("which binds no `{name}` that can be read"),
                "correct the name, or import it from the module that defines it".to_owned(),
                None,
            ),
            _ => (
                format!(
                    "which binds no `{name}` that can be read and holds no module of that name"
                ),
                "correct the name, generate or install the module, or import it from the module that defines it".to_owned(),
                None,
            ),
        };
        Thing::Unplaced {
            names: vec![full],
            why: format!("`{module}` is {is}, {lacks}; {to_do}"),
            missing: !declined,
            where_borne,
        }
    }

    /// The one name that the interpreter's path gives the file at `file`, which is a module of no root.
    fn only_name(&self, file: &Path) -> Option<String> {
        let mut names = self.resolver.names_at(file, false, false).into_iter();
        names.next().filter(|_| names.next().is_none())
    }

    /// The module the file at `file` is: by the roots, or, where it is of none of them, by its one name on the interpreter's path.
    pub(crate) fn name_of(&self, file: &Path) -> Option<String> {
        let module = self.resolver.module_of(file).map(|(module, _)| module);
        module.or_else(|| self.only_name(file))
    }

    /// `import` as the file at `file` means it: a relative import of a file that is no module of a root, and one of the
    /// interpreter's path by a single name (`my-lib/python/my_lib/` of an editable install), is of that module's package.
    pub(crate) fn located<'i>(&self, file: &Path, import: &'i Import) -> Cow<'i, Import> {
        if import.level == 0 || self.resolver.module_of(file).is_some() {
            return Cow::Borrowed(import);
        }
        let Some(name) = self.only_name(file) else {
            return Cow::Borrowed(import);
        };
        let is_init = file.file_name().is_some_and(|name| name == "__init__.py");
        let package = match name.rsplit_once('.') {
            _ if is_init => name.as_str(),
            Some((package, _)) => package,
            None => return Cow::Borrowed(import),
        };
        let Some(module) = absolute_from(package, import.level, import.module.as_deref()) else {
            return Cow::Borrowed(import);
        };
        Cow::Owned(Import {
            module: Some(module),
            level: 0,
            ..import.clone()
        })
    }

    /// These modules with nothing of what a rule says the standard library's modules hold: what the run keeps for every rule
    /// is worked out by these. They share the memo, and with it the rule's `by_name`, which no reading asks ([`Memo`]).
    fn of_no_rule(&self) -> Modules<'p> {
        Modules {
            project: self.project,
            resolver: self.resolver,
            version: self.version,
            words: self.words,
            memo: self.memo,
            named_stdlib_modules: &OF_NO_RULE,
            compiled_classes: self.compiled_classes,
            run: self.run.clone(),
            elsewhere: self.elsewhere.clone(),
        }
    }

    /// What `import`, in the file at `file`, names under each order of the roots that can be, each once; and
    /// whether no order that was not tried could name another. Worked out once for the run and kept for every rule judged
    /// of it (bug 0897).
    ///
    /// The resolver holds the questions about the order of the roots that were turned on since it was last asked for them
    /// ([`Resolver::turned_on`]), and working a reading out lets those go as soon as it asks an order. A reading kept is one
    /// that did, and whoever is handed it is left as if it had worked it out: with none. One that asked no order, of a
    /// relative import in a file no order loads, is worked out each time, as it was.
    pub(crate) fn readings(&self, file: &Path, import: &Import) -> Arc<Readings> {
        let key = (file.to_path_buf(), import.clone());
        let known = self.memo.readings.borrow().get(&key).cloned();
        if let Some(kept) = known {
            self.resolver.turned_on();
            return kept;
        }
        READ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let (readings, let_go) = self.of_no_rule().read(file, import);
        let readings = Arc::new(readings);
        if let_go {
            let kept = readings.clone();
            self.memo.readings.borrow_mut().insert(key, kept);
        }
        readings
    }

    /// [`Modules::readings`], worked out; and whether the questions about the order of the roots that were turned on before
    /// were let go on the way ([`Modules::asked_under_orders`]).
    fn read(&self, file: &Path, import: &Import) -> (Readings, bool) {
        let mut readings: Vec<Named> = Vec::new();
        let import = &*self.located(file, import);
        let (asked, let_go) = self.asked_under_orders(file, import.level > 0, |order| {
            self.named(Written {
                file,
                import,
                order,
            })
        });
        let Some((all, every)) = asked else {
            let no_order = Named::unplaced(Thing::Unplaced {
                names: Vec::new(),
                why: "no order of the roots loads this file as the module it is, for another of its name is found first; give its package a name of its own".to_owned(),
                missing: false,
                where_borne: None,
            });
            return ((vec![no_order], true), let_go);
        };
        for named in all {
            // A namespace package's folders are the same ones in whichever order.
            if !readings.iter().any(|known| known.same(&named)) {
                readings.push(named);
            }
        }
        ((readings, every), let_go)
    }

    /// What `ask` answers under each order of the roots that can decide it in `file`, and whether those are
    /// all that can: asked again until no name it turns on is new, for what a package binds may come from
    /// modules of other names. A file no order loads as the module it is runs as a script or not at all, so
    /// what it asks is asked of every order, but for a `relative` import, of none.
    pub(crate) fn under_orders<T>(
        &self,
        file: &Path,
        relative: bool,
        ask: impl FnMut(Order) -> T,
    ) -> Option<(Vec<T>, bool)> {
        self.asked_under_orders(file, relative, ask).0
    }

    /// [`Modules::under_orders`]; and whether the questions about the order of the roots that the resolver held as turned on
    /// before were let go: they are, as soon as an order is asked.
    fn asked_under_orders<T>(
        &self,
        file: &Path,
        relative: bool,
        mut ask: impl FnMut(Order) -> T,
    ) -> (Option<(Vec<T>, bool)>, bool) {
        let own = self.resolver.own(file);
        let own = own.as_ref().map(|(own, root)| (own.as_str(), *root));
        let mut asked = BTreeSet::new();
        let mut let_go = false;
        loop {
            let Orders { orders, mut every } = self.resolver.orders_over(own, &asked);
            let mut loading = self.resolver.that_load(file, orders);
            if loading.is_empty() {
                if relative {
                    return (None, let_go);
                }
                // None is kept back for the file's own name, which is now asked of as any other.
                let any = self.resolver.orders_over(None, &asked);
                (loading, every) = (any.orders, any.every);
            }
            self.resolver.turned_on();
            let_go = true;
            let answers = loading.into_iter().map(&mut ask).collect();
            let before = asked.len();
            asked.extend(self.resolver.turned_on());
            if asked.len() == before {
                return (Some((answers, every)), let_go);
            }
        }
    }

    /// The modules Python itself puts under the standard library's `module`: the one of the name `name`, or all
    /// of them for `*`.
    fn provided(&self, module: &str, name: &str) -> Vec<&'static str> {
        if self.resolver.owner_of(module) != Some(ModuleOrigin::Stdlib) {
            return Vec::new();
        }
        let holds = |full: &&str| name == "*" || full.rsplit('.').next() == Some(name);
        provided_under(module, self.version).filter(holds).collect()
    }

    /// What an import names.
    pub(crate) fn named(&self, written: Written<'_>) -> Named {
        let Written {
            file,
            import,
            order,
            ..
        } = written;
        let module = import.module.as_deref();
        let name = import.name.as_deref();
        let resolution = self
            .resolver
            .resolve_in(order, file, import.level, module, name);
        let runs = resolution.module.as_ref().map_or_else(Vec::new, |module| {
            let missing = matches!(resolution.found, Found::NotFound | Found::Declined { .. });
            self.run_on_the_way(written, module, missing)
        });
        Named {
            runs,
            ..self.named_things(written, &resolution)
        }
    }

    /// The same, but nothing of what the import runs on the way.
    pub(crate) fn names_alone(&self, written: Written<'_>) -> Named {
        let import = written.import;
        let (module, name) = (import.module.as_deref(), import.name.as_deref());
        let resolver = self.resolver;
        let resolution =
            resolver.resolve_in(written.order, written.file, import.level, module, name);
        self.named_things(written, &resolution)
    }

    /// The packages that an import of `module` runs ([`Named::runs`]); and, of one that is not found, the module over it that
    /// is no package, which Python runs before it says so.
    fn run_on_the_way(&self, written: Written<'_>, module: &str, missing: bool) -> Vec<Thing> {
        if first_name(module) == "__main__" {
            return Vec::new();
        }
        let own = self.resolver.own(written.file).map(|(own, _)| own);
        let own = own.or_else(|| self.only_name(written.file));
        let is_over = |package: &str| {
            let inside = own.as_deref().and_then(|own| own.strip_prefix(package));
            inside.is_some_and(|inside| inside.is_empty() || inside.starts_with('.'))
        };
        let over = prefixes(module).filter(|package| !is_over(package));
        let packages = over.filter_map(|package| {
            let found = self.resolver.find_in(package, written.order);
            let is_one = matches!(found, Found::File { package, .. } if package || missing);
            is_one.then(|| Thing::Module(self.imported(written, package, &found)))
        });
        // As Python runs them: the outermost first.
        let mut packages: Vec<Thing> = packages.collect();
        packages.reverse();
        packages
    }

    /// What `from module import name` takes of a module that is no package, at `path`: it holds no other module, so a name
    /// it does not bind is nothing's; one it may not bind is another file's where the project has one of that name.
    fn of_a_plain_module(
        &self,
        written: Written<'_>,
        (module, found): (&String, &Found),
        path: &Path,
        name: &str,
    ) -> Vec<Other> {
        let taken = self.binds_taken(written, (module, path), name);
        let served = matches!(taken, Binds::Served { .. });
        match taken.bound() {
            Binds::No => {
                let found = (module.as_str(), found);
                vec![Other::either(self.lacks(found, name, written.order))]
            }
            // Of a module whose source is read, not known whether the import takes a binding or raises: not bound, it
            // would be a cause, so this is one, whether another file bears the name or not (bug 0841). What only a
            // `__getattr__` may give, and what a module whose source is not read binds, are what another file bears.
            // So is its own import of a module of its own (`import m.x as x`), which no folder holds for one that is no package: it
            // raises, or it binds what another finder, or the module itself, puts there (bug 0854).
            Binds::Unknown | Binds::Itself if !served && self.facts_at(path).is_some() => {
                let why = not_read(module, name);
                vec![Other::either(self.perhaps(
                    written,
                    (module, path, name),
                    why,
                ))]
            }
            Binds::Served { .. } | Binds::Unknown | Binds::Itself => {
                let why = not_read(module, name);
                let perhaps = self.perhaps(written, (module, path, name), why);
                let rivalled =
                    matches!(&perhaps, Thing::Perhaps { rivals, .. } if !rivals.is_empty());
                Vec::from_iter(rivalled.then(|| Other::either(perhaps)))
            }
            Binds::Yes => Vec::new(),
        }
    }

    fn named_things(&self, written: Written<'_>, resolution: &ImportResolution) -> Named {
        let Written {
            file,
            import,
            order,
            ..
        } = written;
        let name = import.name.as_deref();
        let alone = Named::unplaced;
        let own = self.facts_at(file);
        let found_as = |star: &Import| self.resolve(file, star, order).found;
        let sets_package = own.as_deref();
        let sets_package = sets_package.is_some_and(|own| self.sets_own_package(own, &found_as));
        if import.level > 0 && sets_package {
            return alone(Thing::Unplaced {
                names: Vec::new(),
                why: "this module sets its own `__package__`, from which Python reads its relative imports; import by the module's full name".to_owned(),
                missing: false,
                where_borne: None,
            });
        }
        let Some(module) = &resolution.module else {
            return alone(Thing::Unplaced {
                names: Vec::new(),
                why: "it goes past the top-level package, or its file is no module of a root; write the module's full name".to_owned(),
                missing: false,
                where_borne: None,
            });
        };
        if matches!(resolution.found, Found::NotFound | Found::Declined { .. }) {
            let submodule = name.filter(|name| *name != "*");
            let names = std::iter::once(module.clone())
                .chain(submodule.map(|name| format!("{module}.{name}")))
                .collect();
            return alone(self.nowhere(names, import.level, order));
        }
        if let Some(folder) = self
            .empty_of(&first_name(module), order)
            .filter(|_| import.level == 0)
        {
            return alone(Thing::Unplaced {
                names: vec![module.clone()],
                why: format!(
                    "`{}` is only the folder `{}`, which holds no Python, so a package of that name is not installed; install it where the rules run, or leave the folder out of the roots",
                    first_name(module),
                    self.shown(&folder)
                ),
                missing: false,
                where_borne: None,
            });
        }
        let others = match (name, &resolution.found) {
            // A module that another puts in `sys.modules` under its own name (`from os import path`).
            (Some(name), _) if !self.provided(module, name).is_empty() => {
                let provided = self.provided(module, name).into_iter();
                let modules = provided.map(|full| self.module(full, &Found::Stdlib));
                let others = if name == "*" {
                    vec![Thing::May {
                        modules: modules.collect(),
                        why: format!(
                            "a `*` import of `{module}` takes the modules it holds; import each by name"
                        ),
                    }]
                } else {
                    modules.map(Thing::Module).collect()
                };
                others.into_iter().map(Other::either).collect()
            }
            (Some("*"), package @ Found::File { package: true, .. }) => {
                self.starred(written, module, package)
            }
            (Some(name), Found::File { package: true, .. } | Found::Namespace { .. })
                if name != "*" =>
            {
                let submodule = resolution
                    .submodule
                    .as_deref()
                    .map(|submodule| &submodule.found);
                self.named_from(written, module, &resolution.found, name, submodule)
            }
            // A module that is no package holds no other, so a name it does not bind is nothing's; one it may not
            // bind is another file's where the project has one of that name.
            (Some(name), Found::File { path, .. }) if name != "*" => {
                self.of_a_plain_module(written, (module, &resolution.found), path, name)
            }
            _ => Vec::new(),
        };
        Named {
            module: Thing::Module(self.imported(written, module, &resolution.found)),
            others,
            star: name == Some("*"),
            runs: Vec::new(),
        }
    }

    /// The first folder of the module `name` where it is nothing but folders with no Python in them.
    pub(crate) fn empty_of(&self, name: &str, order: Order) -> Option<PathBuf> {
        let found = self.resolver.find_in(name, order);
        match &found {
            Found::Namespace { portions } if self.is_empty(&found) => portions.first().cloned(),
            _ => None,
        }
    }

    /// [`Modules::empty_of`] under whichever order of the roots finds one: which root comes first says nothing of where
    /// the folder is.
    pub(crate) fn empty_in_any(&self, name: &str) -> Option<PathBuf> {
        let mut orders = self.resolver.orders_deciding(name).into_iter();
        orders.find_map(|order| self.empty_of(name, order))
    }

    /// A path as a finding writes it: from the working directory, where that holds it.
    pub(crate) fn shown(&self, path: &Path) -> String {
        let path = normal(path);
        let shown = path.strip_prefix(&self.project.cwd).unwrap_or(&path);
        shown.display().to_string()
    }

    /// What `from package import name` names beside the package `module`, and which of the two it takes.
    /// `submodule`: what its submodule of that name is found as.
    pub(crate) fn named_from(
        &self,
        written: Written<'_>,
        module: &str,
        package: &Found,
        name: &str,
        submodule: Option<&Found>,
    ) -> Vec<Other> {
        let order = written.order;
        let full = format!("{module}.{name}");
        let placed = submodule.filter(|found| {
            !matches!(
                found,
                Found::NotFound | Found::Stdlib | Found::Declined { .. }
            )
        });
        let path = match package {
            Found::File { path, .. } => path,
            // A namespace package runs nothing, so it binds nothing itself: what is no module of it, and no other module sets, is
            // nowhere.
            _ => {
                return vec![match placed {
                    Some(found) => Other {
                        thing: Thing::Module(self.imported(written, &full, found)),
                        takes: Takes::Submodule,
                    },
                    None => Other::either(self.lacks((module, package), name, order)),
                }];
            }
        };
        let binds = self.binds_taken(written, (module, path), name);
        // Python gives the package the name of each module of it that is loaded, whatever it bound by it, and what is in
        // a module is loaded with it.
        let is_inside = |full: &str| {
            let names = &self.place(written.file, false).names;
            names.iter().any(|name| {
                name.strip_prefix(full)
                    .is_some_and(|rest| rest.starts_with('.'))
            })
        };
        if let Some(found) = placed {
            let takes = match binds {
                Binds::No | Binds::Itself => Takes::Submodule,
                Binds::Served { .. } => Takes::Served,
                Binds::Yes
                    if always_binds(self.body_at(path).as_deref(), module, name)
                        && !is_inside(&full) =>
                {
                    Takes::Bound
                }
                Binds::Yes | Binds::Unknown => Takes::Either,
            };
            let thing = Thing::Module(self.imported(written, &full, found));
            return vec![Other { thing, takes }];
        }
        if self.resolver.path_use(path) != PathUse::Reads {
            // What the package binds whenever it runs is what is imported, whatever its path holds.
            if binds.bound() == Binds::Yes
                && always_binds(self.body_at(path).as_deref(), module, name)
            {
                return Vec::new();
            }
            let why = match self.resolver.find_in(&full, order) {
                Found::Declined { reason, by } => reason.why(&full, &by, self.words),
                _ => String::new(),
            };
            let perhaps = self.perhaps(written, (module, path, name), why);
            return vec![Other::either(perhaps)];
        }
        match binds.bound() {
            Binds::Yes => Vec::new(),
            Binds::No | Binds::Itself => {
                let lacks = self.lacks((module, package), name, order);
                vec![Other::either(lacks)]
            }
            Binds::Served { .. } | Binds::Unknown => {
                let perhaps = self.perhaps(written, (module, path, name), not_read(module, name));
                vec![Other::either(perhaps)]
            }
        }
    }

    /// The name `name` of the module `module`, whose source is at `path`, which may be one it binds or a module
    /// of its own, for the reason `why`.
    fn perhaps(
        &self,
        written: Written<'_>,
        (module, path, name): (&str, &Path, &str),
        why: String,
    ) -> Thing {
        let full = format!("{module}.{name}");
        let owner = self.place(path, false).owner;
        let package = path.file_stem().is_some_and(|stem| stem == "__init__");
        let entries: Vec<PathBuf> = entry_of(module, path, package).into_iter().collect();
        // A module that is no package has no path.
        let sets = package && self.resolver.path_use(path) != PathUse::Reads;
        // Under another folder the package's path may hold, the module lies by its own name; what an installed
        // package holds is the project's only by its full one.
        let elsewhere = match owner {
            _ if !sets => Vec::new(),
            Some(ModuleOrigin::Project) => self.bearers_of(name),
            _ => self.bearers_of(&full),
        };
        Thing::Perhaps {
            elsewhere,
            rivals: self.bearing(&full, written.file, &entries),
            // Python's own package (`importlib`) puts no one else's folder on its path.
            spans: sets && owner != Some(ModuleOrigin::Stdlib),
            name: full,
            owner,
            why,
        }
    }

    pub(crate) fn resolve(&self, file: &Path, import: &Import, order: Order) -> ImportResolution {
        let (module, name) = (import.module.as_deref(), import.name.as_deref());
        let resolution = self
            .resolver
            .resolve_in(order, file, import.level, module, name);
        self.with_the_source(resolution)
    }

    /// A resolution whose module is found as [`Modules::found`] says.
    pub(crate) fn with_the_source(&self, mut resolution: ImportResolution) -> ImportResolution {
        if let Some(module) = &resolution.module {
            resolution.found = self.with_its_source(module, resolution.found);
        }
        resolution
    }

    /// The functions that import a module by name when they run, as a rule would ask for them: those that import the one
    /// module they are given the name of.
    /// Why some reads were not asked all of the functions that import by name, where they were asked of (ADR-016).
    pub(crate) fn imports_by_name_ran_out(&self) -> impl Iterator<Item = String> {
        let asked = self.by_name.get().into_iter();
        asked.flat_map(names::Asked::ran_out)
    }

    /// What `ask` says of the call at `at` among the calls of `file`, for a name that is given what the call returns; none where
    /// that is being asked already: a name whose own answer it turns on is not followed.
    pub(crate) fn holding<T>(
        &self,
        file: &Path,
        at: usize,
        ask: impl FnOnce() -> Option<T>,
    ) -> Option<T> {
        let key = (file.to_path_buf(), at);
        if !self.holding.borrow_mut().insert(key.clone()) {
            return None;
        }
        let answer = ask();
        self.holding.borrow_mut().remove(&key);
        answer
    }

    pub(crate) fn imports_by_name(&self) -> &names::Asked {
        self.by_name.get_or_init(|| {
            let names = imports::AS_IMPORT.iter();
            let names: Vec<String> = names.map(|name| (*name).to_owned()).collect();
            names::Asked::of(&names, std::iter::empty(), names::Asks::It, self)
        })
    }

    /// The names by which the project may call what imports a module by name ([`imports::called_by`]), and whether every Python
    /// file of its folder was read for them.
    pub(crate) fn called_by(&self) -> &(BTreeSet<String>, bool) {
        self.called_by.get_or_init(|| {
            let files = self.project.files.iter();
            let facts: Vec<&Facts> = files
                .filter_map(|file| match &file.read {
                    Read::Facts(facts) => Some(&**facts),
                    _ => None,
                })
                .collect();
            let every = facts.len() == self.project.files.len()
                && self.files_not_kept().is_empty()
                && self.resolver.roots_lie_in(&self.real_root);
            (imports::called_by(&facts), every)
        })
    }

    /// Whether what `import`, in the file at `file`, takes may be of a module of the project: one written relative, or
    /// whose first name is found there under some order of the roots.
    pub(crate) fn is_from_the_project(&self, file: &Path, import: &Import) -> bool {
        let import = self.located(file, import);
        if import.level > 0 {
            return true;
        }
        let first = first_name(import.module.as_deref().unwrap_or_default());
        if let Some(ours) = self.ours.borrow().get(&first) {
            return *ours;
        }
        let found = self.resolver.found_in_any(&first);
        let ours = found.iter().any(|found| {
            let module = self.module(&first, found);
            module.places.iter().any(|place| {
                !place.paths.is_empty() || matches!(place.owner, None | Some(ModuleOrigin::Project))
            })
        });
        self.ours.borrow_mut().insert(first, ours);
        ours
    }

    /// Whether the module found at `path` is a source of the project's own that nobody could read (it does not parse, or is not
    /// UTF-8). What has no source is none, as a library's is none: what those hand on is passed over.
    pub(crate) fn is_unread_source(&self, path: &Path) -> bool {
        let source = self.resolver.source_beside(path);
        let source = source.as_deref().unwrap_or(path);
        self.resolver.owner_at(source) == Some(ModuleOrigin::Project)
            && source.extension().is_some_and(|suffix| suffix == "py")
            && self.facts_at(source).is_none()
    }

    /// Whether the module of the source at `path` binds `name` whenever it runs, and nothing in it takes the name away.
    pub(crate) fn always_binds(&self, path: &Path, name: &str) -> bool {
        let key = (path.to_path_buf(), name.to_owned());
        if let Some(always) = self.always.borrow().get(&key) {
            return *always;
        }
        let source = self.resolver.source_beside(path);
        let at = source.as_deref().unwrap_or(path);
        let always = always_binds(self.body_at(at).as_deref(), "", name);
        self.always.borrow_mut().insert(key, always);
        always
    }

    /// Whether the module at `path` binds `name` on every way through it, as it is `asked`
    /// ([`bindings::binds_on_every_way`]), asked once.
    pub(crate) fn binds_on_every_way(
        &self,
        path: &Path,
        name: &str,
        asked: bindings::Asked,
    ) -> bool {
        let key = (path.to_path_buf(), name.to_owned(), asked);
        if let Some(every) = self.every_way.borrow().get(&key) {
            return *every;
        }
        let source = self.resolver.source_beside(path);
        let at = source.as_deref().unwrap_or(path);
        let every = bindings::binds_on_every_way(self.body_at(at).as_deref(), name, &key.2);
        self.every_way.borrow_mut().insert(key, every);
        every
    }

    /// The own statements of the module whose text is at `at`, read once with the read ([`crate::disk::Reading::body`]).
    fn body_at(&self, at: &Path) -> Option<crate::body::Body> {
        self.resolver.reading().body(at, self.version)
    }

    /// The facts of the module whose source is at `path`; `None` for one that is not the project's, where no other's are read
    /// ([`Reads`]), or has none.
    pub(crate) fn facts_at(&self, path: &Path) -> Option<std::sync::Arc<Facts>> {
        let place = self.place(path, false);
        if !self.reads.holds(place.owner) && place.paths.is_empty() {
            return None;
        }
        if let Some(read) = self.read.borrow().get(&place.file) {
            return read.clone();
        }
        let source = self.resolver.source_beside(path);
        let path = source.as_deref().unwrap_or(path);
        // What is compiled is never read as source.
        let is_source = path.extension().is_some_and(|suffix| suffix == "py");
        let read = if is_source { self.facts_of(path) } else { None };
        self.read
            .borrow_mut()
            .insert(place.file.clone(), read.clone());
        read
    }

    /// The facts of the source at `path`, read once for the project's read: every run and rule judged on it
    /// shares them (plan 0795).
    fn facts_of(&self, path: &Path) -> Option<std::sync::Arc<Facts>> {
        let reading = self.resolver.reading();
        reading.facts(path, self.version, || {
            match project::read_file(reading, path, self.version) {
                Read::Facts(facts) => Some(facts),
                _ => None,
            }
        })
    }

    /// Why the source at `path`, shown as `shown`, has no facts ([`Modules::facts_at`]) and what to do about it, and the line it
    /// is on. Read again to tell: of a file no rule judges, a read keeps the facts alone.
    pub(crate) fn why_no_facts(&self, path: &Path, shown: &str) -> (usize, String) {
        let source = self.resolver.source_beside(path);
        let path = source.as_deref().unwrap_or(path);
        let read = project::read_file(self.resolver.reading(), path, self.version);
        (read.line(), read.why_and_mend(shown))
    }

    /// The facts of the module whose source is at `path`, whoever's it is: asked only what a name that a rule writes may be,
    /// never for what the code imports.
    pub(crate) fn any_facts_at(&self, path: &Path) -> Option<std::sync::Arc<Facts>> {
        if let Some(facts) = self.facts_at(path) {
            return Some(facts);
        }
        let source = self.resolver.source_beside(path);
        let path = source.as_deref().unwrap_or(path);
        if let Some(read) = self.others_read.borrow().get(path) {
            return read.clone();
        }
        let is_source = path.extension().is_some_and(|suffix| suffix == "py");
        let read = if is_source { self.facts_of(path) } else { None };
        self.others_read
            .borrow_mut()
            .insert(path.to_path_buf(), read.clone());
        read
    }

    /// The names of the modules `names` of a rule: each module's own, whatever path or link it is found
    /// through, under whichever root.
    pub(crate) fn asked(&self, names: &[String]) -> Asked {
        let mut asked = Asked::default();
        for name in names {
            asked.modules.insert(name.clone());
            asked.under.insert(format!("{name}."));
            let found = self.resolver.found_in_any(name);
            for found in found {
                let module = self.module(name, &found);
                asked.modules.extend(module.names);
                let folders = locations(&found).unwrap_or_default();
                for folder in folders {
                    let place = self.place(&folder, true);
                    asked
                        .under
                        .extend(place.names.iter().map(|name| format!("{name}.")));
                }
            }
        }
        asked
    }

    /// What a rule's name is found as ([`Resolver::find_named`]).
    /// A folder with no Python in it is no module.
    pub(crate) fn find_named(&self, name: &str) -> Found {
        let found = self.resolver.find_named(name, self.version);
        if !self.is_empty(&found) {
            return found;
        }
        let mut others = self.resolver.found_in_any(name).into_iter();
        others
            .find(|found| !self.is_empty(found))
            .unwrap_or_else(|| self.resolver.absent(name))
    }

    /// Whether a name nothing holds, whose first part is `first`, is certainly none of the modules `names`
    /// of a `modulesNamed`. Only where each of those lies outside the project, or is `declared` missing, and
    /// neither the project's folder nor what is named holds anything `first` could be: else it may be one
    /// of them by a root that is not given, a build that renames it, or code not generated yet.
    pub(crate) fn settles(
        &self,
        names: &[String],
        first: &str,
        declared: &dyn Fn(&str) -> bool,
    ) -> Settled {
        // A rule that declares one of them missing may settle what another does not.
        let said = names
            .iter()
            .filter(|name| declared(name))
            .cloned()
            .collect();
        let key = (names.to_vec(), said, first.to_owned());
        if let Some(settled) = self.settled.borrow().get(&key) {
            return *settled;
        }
        let settled = self.is_settled(names, first, declared);
        self.settled.borrow_mut().insert(key, settled);
        settled
    }

    fn is_settled(
        &self,
        names: &[String],
        first: &str,
        declared: &dyn Fn(&str) -> bool,
    ) -> Settled {
        let suffixes = self.suffixes_and_stubs();
        let elsewhere = |name: &String| {
            if name.split('.').any(|part| part == first) {
                return false;
            }
            let found = self.resolver.found_in_any(name);
            if found.is_empty() {
                return declared(name) || self.find_named(name) == Found::Stdlib;
            }
            found.iter().all(|found| {
                let installed = self.module(name, found).places.iter().all(|place| {
                    let outside = place.paths.is_empty() && place.behind.is_none();
                    outside && !matches!(place.owner, None | Some(ModuleOrigin::Project))
                });
                let folders = locations(found).unwrap_or_default();
                installed
                    && !folders.iter().any(|folder| {
                        project::importable_stems(
                            self.resolver.reading(),
                            folder,
                            folder,
                            &suffixes,
                        )
                        .0
                        .contains(first)
                    })
            })
        };
        if !names.iter().all(elsewhere) {
            return Settled::No;
        }
        let (stems, whole) = self.stems();
        match (*whole, stems.contains_key(first)) {
            (true, false) => Settled::Yes,
            (true, true) => Settled::ButForTheProject,
            (false, _) => Settled::No,
        }
    }

    /// The names something in the project's folder could be imported by, with what bears each, and whether all of it was
    /// read: walked for once, at the first question that needs them.
    fn stems(&self) -> &(BTreeMap<String, String>, bool) {
        self.stems.get_or_init(|| {
            let suffixes = self.suffixes_and_stubs();
            self.project.bearers(self.resolver.reading(), &suffixes)
        })
    }

    /// What the name of a file ends with that a module could be imported from, or that says there is one: a stub.
    fn suffixes_and_stubs(&self) -> Vec<&str> {
        self.resolver.suffixes().chain([".pyi"]).collect()
    }

    /// What of the project's bears the first part of `name`, which nothing holds: the file, the folder or the link that is first
    /// by its path. None where a root or a folder of the path holds that part, which is then what the name is of.
    pub(crate) fn bears(&self, name: &str) -> Option<Borne> {
        let first = first_name(name);
        let unheld = self.resolver.found_in_any(&first).is_empty();
        let bearer = self.stems().0.get(&*first).filter(|_| unheld);
        bearer.map(|path| self.borne(path, &first, name))
    }

    /// [`Modules::bears`], where a folder with no Python in it holds nothing: what a declaration of a target is asked (spike 1048,
    /// the target's door), for such a folder is nobody's module and would hide the file that bears the name.
    pub(crate) fn bears_past_folders(&self, name: &str) -> Option<Borne> {
        let first = first_name(name);
        let bearer = self.stems().0.get(&*first)?;
        self.held(&first)
            .is_empty()
            .then(|| self.borne(bearer, &first, name))
    }

    /// The file of the project that would be the module `name`, whole, under a folder that nobody gave and that is no package
    /// itself: the first by its path.
    pub(crate) fn bears_whole(&self, name: &str) -> Option<Borne> {
        let mut named = self.bearers().get(name)?.iter();
        let bearer = named.find(|bearer| !bearer.in_a_package)?;
        Some(self.borne_whole(&bearer.path, name))
    }

    /// Whether another run of pytest has `name`, with Python in it.
    pub(crate) fn another_run_has(&self, name: &str) -> bool {
        let has = |found: &Found| !self.is_empty(found);
        let mut others = self.elsewhere.iter();
        others.any(|(_, resolver)| resolver.found_in_any(name).iter().any(has))
    }

    /// What lies at `path` as the bearer of the first part of `name`, with the folder that would have Python find the name there.
    fn borne(&self, path: &str, first: &str, name: &str) -> Borne {
        Borne {
            path: path.to_owned(),
            folder: self.root_for(path, first, name),
        }
    }

    /// Whether a declaration that `name` is missing may settle an import of it (plan 0686, task 92; spike 1048, D1 and its
    /// contradiction check): asked of the project's stems whether or not something holds the name's first part.
    pub(crate) fn declarable(&self, name: &str) -> Declarable {
        let first = first_name(name);
        let (stems, whole) = self.stems();
        if let Some(path) = stems.get(&*first) {
            return Declarable::Borne(self.borne(path, &first, name));
        }
        let held = !self.resolver.found_in_any(&first).is_empty();
        match self.find_named(&first) {
            Found::NotFound if !held && *whole => Declarable::Yes,
            Found::NotFound if !held => Declarable::Open,
            // What a finder or a `.pth` line may serve is declined, not missing: its cause stays.
            Found::Declined { .. } if !held => Declarable::Open,
            _ => Declarable::Held(first),
        }
    }

    /// Whether some module that a file of the project imports by its name is found among the installed packages. Where none
    /// is, the environment holds none of what the project imports, and to declare a name missing is not what to do (spike 1048,
    /// its third step).
    pub(crate) fn holds_an_import_installed(&self) -> bool {
        let installed = |place: &Arc<Place>| place.owner == Some(ModuleOrigin::ThirdParty);
        let mut firsts = self.called().iter().filter(|name| !name.contains('.'));
        firsts.any(|name| {
            self.held(name)
                .iter()
                .any(|module| module.places.iter().any(installed))
        })
    }

    /// What is found by `name` under some order of the roots, a folder with no Python in it too.
    pub(crate) fn there_at_all(&self, name: &str) -> Option<Found> {
        self.resolver.found_in_any(name).into_iter().next()
    }

    /// What is found by `name`, but folders with no Python in them (`docs/yaml/`), which say nothing of whose a name is.
    pub(crate) fn held(&self, name: &str) -> Vec<Module> {
        let found = self.resolver.found_in_any(name);
        let found = found.iter().filter(|found| !self.is_empty(found));
        found.map(|found| self.module(name, found)).collect()
    }

    /// Whether it is the project's that lacks `module`, which nothing holds: the nearest package or module over it that is found
    /// is one of the project's. What a module there imports by that name it only hands on: whose that is, the import says.
    pub(crate) fn is_in_a_package_of_its_own(&self, module: &str) -> bool {
        if self.is_imported_there(module) {
            return false;
        }
        let over =
            std::iter::successors(module.rsplit_once('.'), |(over, _)| over.rsplit_once('.'));
        let mut held = over.map(|(over, _)| self.held(over));
        let nearest = held.find(|held| !held.is_empty()).unwrap_or_default();
        nearest.iter().any(Module::may_be_the_projects)
    }

    /// Whether the module that has `full` for a name of its own, its last part, takes it by an import.
    fn is_imported_there(&self, full: &str) -> bool {
        let Some((module, name)) = full.rsplit_once('.') else {
            return false;
        };
        self.resolver.found_in_any(module).iter().any(|found| {
            let Found::File { path, .. } = found else {
                return false;
            };
            let facts = self.facts_at(path);
            facts.is_some_and(|facts| facts.imported.iter().any(|given| given.name == name))
        })
    }

    /// What of the project's, at `path`, is `name` by a root that is not given.
    pub(crate) fn borne_whole(&self, path: &str, name: &str) -> Borne {
        Borne {
            path: path.to_owned(),
            folder: self.root_for(path, name, name),
        }
    }

    /// The folder that what lies at `path` would be imported from as `borne`, where giving it has Python find `name` there: the
    /// resolver is asked, with the folder given. So it is no advice where Python takes something else first (a package that has
    /// an `__init__.py`), nor where what lies there is no module of that name (a stub alone).
    pub(crate) fn root_for(&self, path: &str, borne: &str, name: &str) -> Option<String> {
        let folder = folder_over(path, borne)?;
        let [given, at] = [&folder, path].map(|path| project::normal(&self.root.join(path)));
        let is_there = match self.resolver.find_with(&given, name) {
            Found::File { path, .. } => path.starts_with(&at),
            Found::Namespace { portions } => portions.iter().any(|path| path.starts_with(&at)),
            _ => false,
        };
        is_there.then_some(folder)
    }
}

/// A file of the project that would have a name under the folder `root`, which nobody gave.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Bearer {
    path: String,
    root: String,
    in_a_package: bool,
}

/// Whether a name may be declared missing ([`Modules::declarable`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Declarable {
    /// Nothing holds its first part, and nothing in the project's folder could be imported by it.
    Yes,
    /// Something in the project's folder could be imported by its first part: the declaration is contradicted.
    Borne(Borne),
    /// Its first part is found: a package that is there is not missing, whatever it gives by the rest of the name, which is
    /// not read (ADR-026 clause 7).
    Held(String),
    /// Not known: a folder of the project could not be read, so what it bears is not known, or a finder may serve the name.
    /// The declaration settles nothing, and the import's own cause stays.
    Open,
}

/// What of the project's bears a name that nothing holds: its path, and the folder that would have Python find the name there
/// ([`Modules::root_for`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Borne {
    path: String,
    pub(crate) folder: Option<String>,
}

impl Borne {
    /// That it bears the name, as a reason goes on to say it.
    pub(crate) fn said(&self, modules: &Modules<'_>) -> String {
        format!(
            "though the project's `{}` bears the name",
            self.shown(modules)
        )
    }

    /// Its path, as a finding writes it.
    pub(crate) fn shown(&self, modules: &Modules<'_>) -> String {
        project::from_cwd(&modules.project.root, &self.path)
    }
}

/// That nothing holds a module of this name.
pub(crate) fn held_by_nothing(name: &str) -> String {
    format!("`{name}` is neither a module of the project nor installed in this environment")
}

/// That a module of this name is another run's, one of `runs`, each by its folder.
pub(crate) fn only_another_run_finds(name: &str, runs: &[&str]) -> String {
    let runs: Vec<_> = runs.iter().map(|run| format!("`{run}`")).collect();
    let runs = runs.join(", ");
    format!("only another run of pytest finds `{name}` (the run from {runs})")
}

/// The folder of the project's that what lies at `path` would have to be imported from to be the module `name`, or its first part;
/// `None` where it bears the name by another way than its place.
pub(crate) fn folder_over(path: &str, name: &str) -> Option<String> {
    let stem = |part: &str| part.split('.').next().unwrap_or(part).to_owned();
    let mut parts: Vec<&str> = path.split('/').collect();
    parts.pop_if(|last| stem(last) == "__init__");
    let over = parts.len().checked_sub(name.split('.').count())?;
    let (over, under) = parts.split_at(over);
    let names = under.iter().map(|part| stem(part)).eq(name.split('.'));
    names.then(|| {
        if over.is_empty() {
            ".".to_owned()
        } else {
            over.join("/")
        }
    })
}

/// The folder of the path the module `name` was found under, its file or folder being at `path`.
fn entry_of(name: &str, path: &Path, package: bool) -> Option<PathBuf> {
    let up = name.split('.').count() + usize::from(package);
    path.ancestors().nth(up).map(Path::to_path_buf)
}

/// The folders of the path the module `name` was found under.
fn entries_of(name: &str, found: &Found) -> Vec<PathBuf> {
    match found {
        Found::File { path, package, .. } => entry_of(name, path, *package).into_iter().collect(),
        Found::Namespace { portions } => {
            let entries = portions.iter();
            entries
                .filter_map(|path| entry_of(name, path, false))
                .collect()
        }
        _ => Vec::new(),
    }
}

/// Why what `from module import name` gives is not known, where the module's source does not say.
pub(crate) fn not_read(module: &str, name: &str) -> String {
    format!(
        "no folder holds `{module}.{name}`, and whether `{module}` binds `{name}` is not read; import it from the module that defines it"
    )
}

/// What tells a module from another: its name, and each file it is with whether what it is is known.
type Told = (String, BTreeSet<(PathBuf, bool)>);

impl Named {
    /// An import whose module cannot be placed.
    fn unplaced(module: Thing) -> Named {
        Named {
            module,
            others: Vec::new(),
            star: false,
            runs: Vec::new(),
        }
    }

    /// Whether it takes the package's module of the name, for one of the reasons `why`.
    fn takes(&self, why: &[Takes]) -> bool {
        let takes = |other: &Other| why.contains(&other.takes);
        !self.star && self.others.first().is_some_and(takes)
    }

    /// The package and its module of the name, where the import takes one or the other and which is not known.
    pub(crate) fn takes_either(&self) -> Option<Either<'_>> {
        let other = self.others.first().filter(|_| !self.star)?;
        self.either(other)
    }

    /// The package and `thing`, where `thing` is a module that a `*` import takes by its name and the package may bind that
    /// name to something else: the `*` takes the one or the other, as `from package import name` does
    /// ([`Named::takes_either`]), so it takes the module or none of it.
    pub(crate) fn star_takes_either(&self, thing: &Thing) -> Option<Either<'_>> {
        let mut others = self.others.iter().filter(|_| self.star);
        let other = others.find(|other| std::ptr::eq(&other.thing, thing))?;
        self.either(other)
    }

    /// The package and its module `other`, where the package may bind the module's name to something else.
    fn either<'a>(&'a self, other: &'a Other) -> Option<Either<'a>> {
        match (&self.module, &other.thing, other.takes) {
            (Thing::Module(package), Thing::Module(module), Takes::Either) if package.package => {
                Some(Either {
                    package: &package.name,
                    module: &module.name,
                })
            }
            _ => None,
        }
    }

    /// What the import depends on: the module it is written from first, then what else it names.
    pub(crate) fn depends_on(&self) -> Vec<Dependency<'_>> {
        // A module that is no package holds no module: the name it lacks is nobody's.
        let plain =
            matches!(&self.module, Thing::Module(module) if !module.package && !module.namespace);
        let others = self.others.iter().map(|other| {
            let depends = match (&other.thing, other.takes) {
                (Thing::Module(_), Takes::Bound) => Depends::No,
                (Thing::Unplaced { .. }, _) if plain => Depends::No,
                (Thing::Module(module), Takes::Submodule | Takes::Served)
                    if !module.may_be_another() =>
                {
                    Depends::Yes
                }
                _ => Depends::Perhaps,
            };
            Dependency {
                thing: &other.thing,
                depends,
                runs_only: false,
            }
        });
        // Whether what is taken may be another file than the package's own.
        let instead = self.others.iter().any(|other| match &other.thing {
            Thing::Module(_) => !self.star && other.takes == Takes::Either,
            Thing::Perhaps {
                rivals, elsewhere, ..
            } => !rivals.is_empty() || !elsewhere.is_empty(),
            Thing::May { .. } | Thing::Unplaced { .. } => false,
        });
        let module = Dependency {
            thing: &self.module,
            depends: match &self.module {
                _ if self.takes(&[Takes::Submodule, Takes::Served]) => Depends::No,
                Thing::Module(module) if !module.may_be_another() && !instead => Depends::Yes,
                _ => Depends::Perhaps,
            },
            runs_only: self.takes(&[Takes::Submodule]),
        };
        std::iter::once(module).chain(others).collect()
    }

    /// What the import loads: what it depends on of what it names, and each package that Python runs on the way. A cycle goes by
    /// these, and `notImport` and `onlyImport` by what an import names ([`Named::depends_on`]).
    pub(crate) fn loads(&self) -> Vec<Dependency<'_>> {
        let mut loads = self.depends_on();
        // What else it names first, for that says why of the two.
        loads.rotate_left(1);
        loads.retain(|dependency| dependency.depends != Depends::No);
        loads.extend(self.runs.iter().map(|package| Dependency {
            thing: package,
            depends: match package {
                Thing::Module(module) if module.is_the_one() => Depends::Yes,
                _ => Depends::Perhaps,
            },
            runs_only: true,
        }));
        loads
    }

    /// Whether the two name the same files, and nothing besides where the other does not.
    fn same(&self, other: &Named) -> bool {
        let key = |named: &Named| -> Vec<Vec<Told>> {
            let things = named.things().chain(&named.runs);
            things.map(Thing::key).collect()
        };
        let takes = |named: &Named| -> Vec<Takes> {
            named.others.iter().map(|other| other.takes).collect()
        };
        takes(self) == takes(other) && key(self) == key(other)
    }

    /// The packages that Python runs on the way to it, outermost first.
    pub(crate) fn runs(&self) -> impl Iterator<Item = &Thing> {
        self.runs.iter()
    }

    /// Everything it names: the module it is written from first.
    pub(crate) fn things(&self) -> impl Iterator<Item = &Thing> {
        std::iter::once(&self.module).chain(self.others.iter().map(|other| &other.thing))
    }
}

impl Module {
    /// Whether no other file may be found in its place, nor is meant by it.
    pub(crate) fn is_the_one(&self) -> bool {
        !self.may_be_another()
    }

    /// Whether some place of it is the project's own, one it has by a link too, or not known to be another's.
    pub(crate) fn may_be_the_projects(&self) -> bool {
        self.places.iter().any(|place| {
            matches!(place.owner, None | Some(ModuleOrigin::Project)) || !place.paths.is_empty()
        })
    }

    /// Whether another file may be found in its place, or is what is meant.
    fn may_be_another(&self) -> bool {
        self.replaced.is_some() || !self.rivals.is_empty()
    }

    /// Whether it is the files it is found as, and the walk reads what they hold.
    pub(crate) fn is_known(&self) -> bool {
        let read = |place: &Arc<Place>| place.behind.is_none() && place.unread.is_none();
        !self.may_be_another() && self.places.iter().all(read)
    }
}

impl Other {
    /// A thing named beside a module, where which of the two is taken is not asked or not known.
    pub(crate) fn either(thing: Thing) -> Other {
        Other {
            thing,
            takes: Takes::Either,
        }
    }
}

impl Thing {
    /// What tells it from another: its names, the files they are, whether each is known, and why one is not.
    fn key(&self) -> Vec<Told> {
        let of = |module: &Module| {
            let known = |place: &Arc<Place>| (place.file.clone(), place.behind.is_none());
            let files = module.places.iter().map(known);
            let replaced = module.replaced.as_deref().unwrap_or_default();
            (format!("{} {replaced}", module.name), files.collect())
        };
        match self {
            Thing::Module(module) => vec![of(module)],
            Thing::May { modules, .. } => modules.iter().map(of).collect(),
            // Missing under one order and not known under another are two answers.
            Thing::Perhaps { name, why, .. } => vec![(format!("{name}? {why}"), BTreeSet::new())],
            Thing::Unplaced { names, why, .. } => {
                vec![(format!("{} {why}", names.join(" ")), BTreeSet::new())]
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a run keeps of an import for every rule is worked out with nothing of a rule (bug 0897): the modules that work
    /// it out hold nothing of what a rule says the standard library's modules hold, and what they answer is what the next
    /// rule is handed, whatever it says of them.
    #[test]
    fn a_reading_is_worked_out_with_nothing_of_a_rule_and_kept_for_the_next() {
        let said: BTreeMap<String, Option<BTreeSet<String>>> =
            [("os".to_owned(), Some(["getenv".to_owned()].into()))].into();
        let files = [
            ("m.py", "import os\nimport other\n"),
            ("other.py", ""),
            ("os/__init__.py", "from . import x\n"),
            ("os/x.py", ""),
        ];
        crate::names::tests::over("of-no-rule", &files, |facts, file, modules| {
            let ruled = Modules {
                named_stdlib_modules: &said,
                ..modules.of_no_rule()
            };
            assert!(!ruled.named_stdlib_modules.is_empty());
            assert!(ruled.of_no_rule().named_stdlib_modules.is_empty());
            let (before, weighed) = (readings_worked_out(), modules.weight());
            let first = ruled.readings(file, &facts.imports[1]);
            assert_eq!(first.0.len(), 1, "{first:?}");
            // What is kept is weighed with the run, which the read's bound counts.
            assert!(modules.weight() >= weighed + KEPT_READING);
            let again = modules.readings(file, &facts.imports[1]);
            // Nor has working one out asked for the functions that import by name, which are the rule's own and are
            // reached through the memo these modules share.
            assert!(modules.memo.by_name.get().is_none());
            assert!(Arc::ptr_eq(&first, &again), "the reading kept is handed on");
            // Another import of the file is another reading.
            let other = modules.readings(file, &facts.imports[0]);
            assert!(!Arc::ptr_eq(&first, &other));
            assert!(readings_worked_out() - before >= 2);
            // A reading handed on leaves the resolver as one worked out does: with no question turned on.
            let import = &facts.imports[1];
            let fresh = Memo::new(modules.project, modules.resolver);
            let worked_out = Modules {
                memo: &fresh,
                ..modules.of_no_rule()
            };
            let asked = || -> BTreeSet<String> { ["x".to_owned()].into() };
            worked_out.resolver.turn_on(asked());
            worked_out.readings(file, import);
            assert_eq!(worked_out.resolver.turned_on(), BTreeSet::new());
            modules.resolver.turn_on(asked());
            modules.readings(file, import);
            assert_eq!(modules.resolver.turned_on(), BTreeSet::new());
            // A relative import in a file no order of the roots loads, for the interpreter's own `os` is found first, asks no
            // order: what was turned on stays, and it is worked out each time.
            let files = modules.project.files.iter();
            let unloaded = files.clone().find(|file| file.path == "os/__init__.py");
            let unloaded = unloaded.unwrap();
            let crate::project::Read::Facts(its) = &unloaded.read else {
                panic!("no facts")
            };
            modules.resolver.turn_on(asked());
            let first = modules.readings(&unloaded.absolute, &its.imports[0]);
            assert!(modules.resolver.turned_on().contains("x"));
            let again = modules.readings(&unloaded.absolute, &its.imports[0]);
            assert!(!Arc::ptr_eq(&first, &again), "{first:?}");
            modules.resolver.turned_on();
        });
    }
}
