//! Import resolution (plan 0686, tasks 24 and 25; ADR-026 clauses 2 to 4): which module an import
//! names, found as importlib's finders would find it, over the data the host hands over, running
//! nothing.
//!
//! The finders are importlib's, in `sys.meta_path`'s order: the built-in importer (a top-level name
//! the interpreter is built with), the frozen importer (a name it froze, at any depth), and the
//! path finder. The path finder searches the roots, then the interpreter's `sys.path`, for a
//! top-level module, and a package's locations for a submodule, as `FileFinder` searches a folder:
//! a package's `__init__` by each suffix of its loaders (the extension suffixes, `.py`, `.pyc`),
//! then a module by each, then the folder as a portion of a namespace package, found only when no
//! entry holds a module. An import whose top-level name is the standard library's, and which no
//! folder holds, is a standard-library module, never "not found" (decision 1, clause 4); whether
//! `from m import x` names a submodule is decided by the files, never by that name.
//!
//! The folders are read once each, through the project's read ([`crate::disk::Reading`], plan 0795),
//! which every run's resolver shares. A path entry that is a file (a zip
//! archive) cannot be searched here: a search that reaches one is declined by name (task 27 widens
//! the declines).

use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Serialize;

use crate::PyVersion;
use crate::disk::Reading;
use crate::facts::{Facts, ImportKind};
use crate::own_path::{self, PathUse};
use crate::project::normal;
use eess_kernel::stamp::Kind;
use eess_kernel::words::Words;

mod orders;
mod stars;
use orders::Question;
pub(crate) use orders::{Order, Orders};

/// What only the interpreter knows, as the host reads it (ADR-026 clause 1).
#[derive(Debug, Clone, Default)]
pub struct Environment {
    /// `sys.path` as `python -I` gives it.
    pub sys_path: Vec<PathBuf>,
    pub builtin_module_names: BTreeSet<String>,
    pub frozen_module_names: BTreeSet<String>,
    /// Which of those are packages (`_imp.is_frozen_package`): `__phello__` is, `os` is not.
    pub frozen_package_names: BTreeSet<String>,
    pub stdlib_module_names: BTreeSet<String>,
    /// `importlib.machinery.EXTENSION_SUFFIXES`, in its order.
    pub extension_suffixes: Vec<String>,
    /// The finders on `sys.meta_path` that are not importlib's own, by class name (an editable
    /// install's, a plugin's).
    pub meta_path_finders: Vec<String>,
    /// The lines of the `.pth` files on the path that run code (`import …`).
    pub pth_import_lines: Vec<String>,
    /// `dir(builtins)`; empty where the host does not send it.
    pub builtin_names: BTreeSet<String>,
    /// Each module of the standard library that a name the rule asks for lies in, with the names it holds as that
    /// interpreter imports it; `None` for one that cannot be imported there (another platform's).
    pub named_stdlib_modules: BTreeMap<String, Option<BTreeSet<String>>>,
}

/// A source root and why it is one (ADR-026 clause 2).
#[derive(Debug, Clone)]
pub struct Root {
    pub path: PathBuf,
    pub reason: String,
}

/// What a module name is found as.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "found", rename_all = "kebab-case")]
pub enum Found {
    /// Built into the interpreter (`sys.builtin_module_names`).
    Builtin,
    /// Frozen into the interpreter.
    Frozen,
    /// A module's file, or a regular package's `__init__` (`package`), in the search entry it was
    /// found in: a root (`root`, its index) or `sys.path` (`path`, its index).
    File {
        path: PathBuf,
        package: bool,
        #[serde(flatten)]
        entry: Option<Entry>,
    },
    /// A namespace package: its portions, in the search's order.
    Namespace { portions: Vec<PathBuf> },
    /// The standard library's, by its top-level name: no folder holds it (clause 4).
    Stdlib,
    /// No finder finds it.
    NotFound,
    /// What the host's data cannot answer, declined by name, never "not found" (clause 3), `by`
    /// what caused it.
    Declined { reason: Decline, by: String },
}

/// Why a module is declined (ADR-026 clause 3), each with its remedy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Decline {
    /// A path entry that is a file (a zip archive), which `zipimporter` would search; `by` its path.
    ZipPathEntry,
    /// No file found while a finder of the environment's own is on `sys.meta_path` (an editable
    /// install's); `by` their class names.
    MetaPathFinder,
    /// No file found while a `.pth` line runs code; `by` the lines.
    PthImport,
    /// A submodule no file holds, of a package whose `__init__` names its own `__path__`; `by` the
    /// package.
    AssignsPath,
    /// `__main__`, the script that runs.
    Main,
    /// A name under a module of the standard library that no folder holds; `by` that module.
    StdlibByName,
}

impl Decline {
    /// Why the module `name` is not known, of what `by` names ([`Found::Declined`]), and what to do, in `words`.
    pub fn why(self, name: &str, by: &str, words: &Words) -> String {
        let why = self.cause(name, by);
        format!("{why}; {}", self.remedy(words))
    }

    fn cause(self, name: &str, by: &str) -> String {
        match self {
            Decline::ZipPathEntry => {
                format!("`{by}` on the path is a file, whose modules eess-py does not read")
            }
            Decline::MetaPathFinder => {
                format!(
                    "no folder holds `{name}`, and the environment's own import finder (`{by}`) may"
                )
            }
            Decline::PthImport => {
                format!("no folder holds `{name}`, and what a `.pth` line runs (`{by}`) may")
            }
            Decline::AssignsPath => {
                format!(
                    "no folder holds `{name}`, and the package `{by}` sets, or may set, its own `__path__`"
                )
            }
            Decline::Main => "`__main__` is whichever script runs".to_owned(),
            Decline::StdlibByName => {
                format!(
                    "`{by}` is the standard library's by its name alone, and no folder of the environment's path holds it"
                )
            }
        }
    }

    /// What a user can do about it. A folder modules are imported from is given by the option that gives one.
    pub fn remedy(self, words: &Words) -> String {
        let named = |folder: &str| {
            let option = words.option_of("project", "scriptDirs");
            format!("name the folder {folder} in {option}")
        };
        match self {
            Decline::ZipPathEntry => {
                "unpack the archive onto a folder of the path, or leave it off the path".to_owned()
            }
            Decline::MetaPathFinder => format!(
                "install the project as a plain package, or {}",
                named("the finder serves")
            ),
            Decline::PthImport => format!(
                "leave the `.pth` import line out of the environment eess-py reads, or {}",
                named("it serves")
            ),
            Decline::AssignsPath => format!(
                "make the package a namespace package (no `__init__.py`), and {}",
                named("the module is imported from")
            ),
            Decline::Main => "import the module by its name, not as `__main__`".to_owned(),
            Decline::StdlibByName => "send the path of the interpreter the rules run in".to_owned(),
        }
    }
}

/// Where a module comes from, as the rules ask it: the project's, the standard library's or a third
/// party's, by where its file lies ([`Resolver::owner_at`]), never by the name it is imported as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ModuleOrigin {
    Project,
    Stdlib,
    ThirdParty,
}

/// Which search entry a file was found in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "entry", content = "index", rename_all = "kebab-case")]
pub enum Entry {
    Root(usize),
    Path(usize),
}

/// What an import statement's alias names (task 24): the module it names, absolute (`None` for a
/// relative import past the top-level package), what that module is found as, and for a
/// `from m import x` whether `x` is a submodule of `m` and what it is found as.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImportResolution {
    pub module: Option<String>,
    #[serde(flatten)]
    pub found: Found,
    /// Where the module comes from; `None` for one not found or declined, and for a namespace package
    /// whose folders are not all one's.
    pub origin: Option<ModuleOrigin>,
    /// For a `from` import, `x` of `from m import x`: the submodule `m.x` when the files make it
    /// one, else `None` (an attribute of `m`).
    pub submodule: Option<Box<ImportResolution>>,
}

/// A folder's entries, as `FileFinder` caches them: its files and its folders, by name.
#[derive(Debug, Default)]
pub(crate) struct Listing {
    files: BTreeSet<String>,
    dirs: BTreeSet<String>,
}

/// What a search entry is.
enum Searched {
    Folder(Arc<Listing>),
    /// A file: a zip archive importlib would search with `zipimporter`.
    File,
    /// Missing or unreadable: importlib skips it.
    Nothing,
}

/// About what one answer a resolver or a run's modules keep weighs, in bytes, with its key: a path or a name,
/// what was found, and the questions it turned on.
pub(crate) const KEPT_ANSWER: usize = 256;

/// An answer, and the questions about the order of the roots that turned on.
type Asked<T> = (T, BTreeSet<String>);

/// The roots that have something of each name, by their indices, and those that are a file.
type OfEachName = (HashMap<String, BTreeSet<usize>>, BTreeSet<usize>);

#[cfg(test)]
thread_local! {
    /// How many folders were asked on this thread, whether one is the root that a file is of, or whether it holds a module
    /// (bug 0934).
    pub(crate) static FOLDERS_ASKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The resolver of one project: its environment, its roots, and the folders it has read.
pub struct Resolver {
    /// The project's read: every folder, path and file this resolver asks of the disk.
    reading: Arc<Reading>,
    environment: Environment,
    roots: Vec<Root>,
    /// What [`Resolver::roots_with`] looks up: made once, of the roots and the read alone, whichever name is asked for first.
    by_name: OnceCell<OfEachName>,
    /// The roots, then the path's entries, each by its index at the folder it is: as they are given, and with their links
    /// followed.
    entries: [HashMap<PathBuf, Vec<usize>>; 2],
    /// Each module found, by its name and the order of the roots it was found in.
    found: RefCell<BTreeMap<(String, Order), Asked<Found>>>,
    /// What decides each name asked of among the roots, where their order does; and those names among what
    /// was found since [`Resolver::turned_on`] was asked last.
    questions: RefCell<BTreeMap<String, Option<Arc<Question>>>>,
    turned_on: RefCell<BTreeSet<String>>,
    /// Whose each found file or folder is.
    owners: RefCell<BTreeMap<PathBuf, Option<ModuleOrigin>>>,
    /// What each package does with its own `__path__`, by its name, its `__init__` and the order it was found in.
    path_uses: RefCell<BTreeMap<(String, PathBuf, Order), Asked<PathUse>>>,
    /// The Python that reads them.
    version: PyVersion,
    /// The files the walk of the project met, each its real path: none of them is an installed one.
    walked: Arc<BTreeSet<PathBuf>>,
}

impl Resolver {
    /// The resolver of `roots`, then the interpreter's path, reading the disk through `reading`.
    pub fn new(
        reading: Arc<Reading>,
        environment: Environment,
        mut roots: Vec<Root>,
        version: PyVersion,
    ) -> Self {
        // One spelling of each: a file's folders are looked up among them, and what is in one is asked of the disk once.
        for root in &mut roots {
            root.path = normal(&root.path);
        }
        let mut entries = <[HashMap<PathBuf, Vec<usize>>; 2]>::default();
        let paths = roots.iter().map(|root| &root.path);
        for (at, path) in paths.chain(&environment.sys_path).enumerate() {
            let given = normal(path);
            let real = reading.real_path(path).unwrap_or_else(|| given.clone());
            for (entries, folder) in entries.iter_mut().zip([given, real]) {
                entries.entry(folder).or_default().push(at);
            }
        }
        Resolver {
            reading,
            environment,
            by_name: OnceCell::new(),
            roots,
            entries,
            found: RefCell::new(BTreeMap::new()),
            questions: RefCell::new(BTreeMap::new()),
            turned_on: RefCell::new(BTreeSet::new()),
            owners: RefCell::new(BTreeMap::new()),
            path_uses: RefCell::new(BTreeMap::new()),
            version,
            walked: Arc::default(),
        }
    }

    /// With the files the walk of the project met, each its real path.
    pub(crate) fn of_the_project(self, walked: BTreeSet<PathBuf>) -> Self {
        Resolver {
            walked: Arc::new(walked),
            ..self
        }
    }

    /// What `name` would be found as with `folder` given too: after the roots there are and before the interpreter's path, where
    /// a host puts one that its caller names. Asked of a resolver of its own, which reads the disk through the same read.
    pub(crate) fn find_with(&self, folder: &Path, name: &str) -> Found {
        let mut roots = self.roots.clone();
        roots.push(Root {
            path: folder.to_path_buf(),
            reason: String::new(),
        });
        let reading = Arc::clone(&self.reading);
        let with = Resolver {
            walked: Arc::clone(&self.walked),
            ..Resolver::new(reading, self.environment.clone(), roots, self.version)
        };
        with.find_by_finders(name, Order::default())
    }

    /// Whether the file at `path` lies in what is installed, and is none the walk of the project met.
    fn is_installed(&self, path: &Path) -> bool {
        let owner = self.owner_at(path);
        let real = || self.reading.real_path(path).unwrap_or_else(|| normal(path));
        matches!(owner, Some(ModuleOrigin::ThirdParty | ModuleOrigin::Stdlib))
            && !self.walked.contains(&real())
    }

    /// The module a file of the project is, by the longest root that holds it (pytest's reading):
    /// its dotted name and whether it is a package's `__init__`; `None` when no root holds it or a
    /// part of its path is not a name.
    pub fn module_of(&self, file: &Path) -> Option<(String, bool)> {
        let root = self.roots.get(self.root_of(file)?)?;
        let relative = file.strip_prefix(&root.path).ok()?;
        let package = relative.file_stem().is_some_and(|stem| stem == "__init__");
        Some((module_at(relative, false, &[".py", ".pyi"])?, package))
    }

    /// The longest root that holds `file`, by its index.
    fn root_of(&self, file: &Path) -> Option<usize> {
        let mut over = self.entries_over(file, false).map(|(at, _)| at);
        over.find(|at| *at < self.roots.len())
    }

    /// Every module name `path`, a file or a namespace package's `folder`, has: from each root and each
    /// entry of the interpreter's path that holds it, as they are given, or with their links followed
    /// for a path that is (`real`). One file under two of them is imported by either name.
    pub(crate) fn names_at(&self, path: &Path, folder: bool, real: bool) -> Vec<String> {
        let suffixes: Vec<&str> = self.suffixes().chain([".pyi"]).collect();
        let inside = self.entries_over(path, real).map(|(_, inside)| inside);
        inside
            .filter_map(|inside| module_at(inside, folder, &suffixes))
            .collect()
    }

    /// Each entry over `path`, by its index, the longest first and of two at one folder the first, with what of the path is
    /// inside it: as the entries are given, or with their links followed (`real`). Looked up by the folders over the path, and
    /// not looked for among the entries: it is asked of a file for each of its imports and each name taken of it, and a large
    /// project has hundreds of roots (bug 0934).
    fn entries_over<'a>(
        &'a self,
        path: &'a Path,
        real: bool,
    ) -> impl Iterator<Item = (usize, &'a Path)> {
        let [given, followed] = &self.entries;
        let at = if real { followed } else { given };
        path.ancestors().flat_map(move |over| {
            #[cfg(test)]
            FOLDERS_ASKED.with(|asked| asked.set(asked.get() + 1));
            let here = at.get(over).into_iter().flatten();
            here.filter_map(move |entry| Some((*entry, path.strip_prefix(over).ok()?)))
        })
    }

    /// Whose the found file or folder at `path` is: the longest root's or path entry's that holds the
    /// file itself, its links followed, else of those that hold it as it is found; a root's where both are
    /// as long. A path entry's is the standard library's where its first name is one of its modules'.
    pub(crate) fn owner_at(&self, path: &Path) -> Option<ModuleOrigin> {
        if let Some(owner) = self.owners.borrow().get(path) {
            return *owner;
        }
        let written = normal(path);
        let real = self
            .reading
            .real_path(path)
            .unwrap_or_else(|| written.clone());
        let owner = self
            .holder(&real, true)
            .or_else(|| self.holder(&written, false));
        self.owners.borrow_mut().insert(path.to_path_buf(), owner);
        owner
    }

    /// Whose `path` is by the longest entry that holds it, each with its links followed where `real`.
    pub(crate) fn holder(&self, path: &Path, real: bool) -> Option<ModuleOrigin> {
        let (at, inside) = self.entries_over(path, real).next()?;
        if at < self.roots.len() {
            return Some(ModuleOrigin::Project);
        }
        let first = inside.components().next()?.as_os_str().to_string_lossy();
        let stem = first.split('.').next().unwrap_or_default();
        Some(if self.environment.stdlib_module_names.contains(stem) {
            ModuleOrigin::Stdlib
        } else {
            ModuleOrigin::ThirdParty
        })
    }

    pub(crate) fn environment(&self) -> &Environment {
        &self.environment
    }

    /// The source of the top-level module `name` in the folders of the interpreter's path, where Python holds the module
    /// itself (`os`, which is frozen).
    pub(crate) fn source_of(&self, name: &str) -> Option<PathBuf> {
        let file = format!("{}.py", name.replace('.', "/"));
        let mut at = self
            .environment
            .sys_path
            .iter()
            .map(|path| path.join(&file));
        at.find(|path| self.reading.is_file(path))
    }

    /// Whether `folder` is a root that is given.
    pub(crate) fn is_root(&self, folder: &Path) -> bool {
        self.roots
            .iter()
            .any(|root| normal(&root.path) == normal(folder))
    }

    /// Whether every root lies in the folder `real`, its links followed.
    pub(crate) fn roots_lie_in(&self, real: &Path) -> bool {
        let is_root = |at: &usize| *at < self.roots.len();
        let [_, followed] = &self.entries;
        let mut roots = followed.iter().filter(|(_, at)| at.iter().any(is_root));
        roots.all(|(root, _)| root.starts_with(real))
    }

    /// Whether a root holds `path` as it is written.
    pub(crate) fn under_a_root(&self, path: &Path) -> bool {
        self.holder(path, false) == Some(ModuleOrigin::Project)
    }

    /// What the import of `module`, `level` dots up from the file `file` (0 for an absolute
    /// import), names; with `name`, the `x` of `from … import x`.
    pub fn resolve_import(
        &self,
        file: &Path,
        level: u32,
        module: Option<&str>,
        name: Option<&str>,
    ) -> ImportResolution {
        // A relative import means the package of the module that runs it: asked in the order that loads
        // this file.
        let order = match level {
            0 => Order::default(),
            _ => {
                let own = self.own(file);
                let own = own.as_ref().map(|(own, root)| (own.as_str(), *root));
                let orders = self.orders_over(own, &BTreeSet::new()).orders;
                let orders = self.that_load(file, orders);
                orders.first().copied().unwrap_or_default()
            }
        };
        self.resolve_in(order, file, level, module, name)
    }

    /// [`Resolver::resolve_import`] in `order`.
    pub(crate) fn resolve_in(
        &self,
        order: Order,
        file: &Path,
        level: u32,
        module: Option<&str>,
        name: Option<&str>,
    ) -> ImportResolution {
        let absolute = if level == 0 {
            module.map(str::to_owned)
        } else {
            self.relative(file, level, module)
        };
        self.resolve_absolute(order, absolute, name)
    }

    /// What `absolute`, the module an import names (`None`: past the top-level package), is found as in
    /// `order`, with `name`, the `x` of `from … import x`.
    fn resolve_absolute(
        &self,
        order: Order,
        absolute: Option<String>,
        name: Option<&str>,
    ) -> ImportResolution {
        let Some(absolute) = absolute else {
            return ImportResolution {
                module: None,
                found: Found::NotFound,
                origin: None,
                submodule: None,
            };
        };
        let found = self.find_in(&absolute, order);
        let submodule = name.filter(|name| *name != "*").and_then(|name| {
            let full = format!("{absolute}.{name}");
            // Only a package has submodules: a frozen package's are frozen (it has no folder of
            // the project's to search), another's are searched in its locations.
            let frozen_package =
                found == Found::Frozen && self.environment.frozen_package_names.contains(&absolute);
            let found = match self.frozen(&full) {
                Some(frozen) if frozen_package || locations(&found).is_some() => frozen,
                _ => {
                    let locations = locations(&found)?;
                    self.ask(&full);
                    let searched =
                        self.search(name, locations.iter().map(|path| (path.as_path(), None)));
                    self.unless_assigned(searched, &absolute, order)
                }
            };
            matches!(
                found,
                Found::File { .. }
                    | Found::Namespace { .. }
                    | Found::Frozen
                    | Found::Declined { .. }
            )
            .then(|| {
                let origin = self.origin_of(&found);
                Box::new(ImportResolution {
                    module: Some(full),
                    found,
                    origin,
                    submodule: None,
                })
            })
        });
        let origin = self.origin_of(&found);
        ImportResolution {
            module: Some(absolute),
            found,
            origin,
            submodule,
        }
    }

    /// Where the module `name` comes from.
    pub(crate) fn owner_of(&self, name: &str) -> Option<ModuleOrigin> {
        self.origin_of(&self.find(name))
    }

    /// Where `found` comes from.
    pub(crate) fn origin_of(&self, found: &Found) -> Option<ModuleOrigin> {
        match found {
            Found::NotFound | Found::Declined { .. } => None,
            Found::Builtin | Found::Frozen | Found::Stdlib => Some(ModuleOrigin::Stdlib),
            Found::File { path, .. } => self.owner_at(path),
            Found::Namespace { portions } => {
                let owners: Vec<_> = portions.iter().map(|path| self.owner_at(path)).collect();
                let (first, rest) = owners.split_first()?;
                first.filter(|_| rest.iter().all(|owner| owner == first))
            }
        }
    }

    /// Whether a root holds `found`, a top-level module.
    fn in_roots(&self, found: &Found) -> bool {
        match found {
            Found::File { entry, .. } => matches!(entry, Some(Entry::Root(_))),
            Found::Namespace { portions } => portions.iter().any(|portion| {
                self.roots
                    .iter()
                    .any(|root| portion.starts_with(&root.path))
            }),
            _ => false,
        }
    }

    /// `searched`, a submodule of `parent`; declined when no file holds it and the `__init__` of a package over
    /// it, however far up, sets its own `__path__`, or may, which the files cannot answer.
    fn unless_assigned(&self, searched: Found, parent: &str, order: Order) -> Found {
        if searched != Found::NotFound {
            return searched;
        }
        let over = std::iter::successors(Some(parent), |name| {
            name.rsplit_once('.').map(|(parent, _)| parent)
        });
        let assigns = |name: &&str| match self.find_by_finders(name, order) {
            Found::File {
                path,
                package: true,
                ..
            } => self.path_use(name, &path, order) != PathUse::Reads,
            _ => false,
        };
        over.into_iter()
            .find(assigns)
            .map_or(Found::NotFound, |by| Found::Declined {
                reason: Decline::AssignsPath,
                by: by.to_owned(),
            })
    }

    /// What the package `name`, whose `__init__` is at `path`, does with its own `__path__`, asked once in each
    /// order of the roots.
    pub(crate) fn path_use(&self, name: &str, path: &Path, order: Order) -> PathUse {
        let key = (name.to_owned(), path.to_path_buf(), order);
        let known = self.path_uses.borrow().get(&key).cloned();
        let (used, asked) = known.unwrap_or_else(|| {
            let answer = self.turning_on(|| self.path_use_of(name, path, order));
            self.path_uses.borrow_mut().insert(key, answer.clone());
            answer
        });
        self.turned_on.borrow_mut().extend(asked);
        used
    }

    /// What `ask` answers, and the questions about the order of the roots that turned on, which are kept with it:
    /// whoever is told it again turns on them too.
    pub(crate) fn turning_on<T>(&self, ask: impl FnOnce() -> T) -> (T, BTreeSet<String>) {
        let outer = self.turned_on();
        let answer = ask();
        (answer, self.turned_on.replace(outer))
    }

    /// Keeps that an answer which was kept turned on `asked`, for [`Resolver::turned_on`].
    pub(crate) fn turn_on(&self, asked: BTreeSet<String>) {
        self.turned_on.borrow_mut().extend(asked);
    }

    /// What the package `name`, whose `__init__` is at `path`, does with its own `__path__` ([`PathUse`]). What may
    /// change it without naming it only adds to it, as far as is known: a module its own folder holds is taken for
    /// the one found, which is a limit the plan states; and of an installed package it is not asked at all, which is
    /// another.
    fn path_use_of(&self, name: &str, path: &Path, order: Order) -> PathUse {
        let read = self.reading.own_path(path, self.version, || {
            let at = self.source_beside(path);
            let source = self.reading.bytes(at.as_deref().unwrap_or(path));
            // A byte that is not UTF-8 stands in a text or a comment, or the parse fails.
            let source = source.map(|source| String::from_utf8_lossy(&source).into_owned());
            let read = source.map(|source| own_path::read(&source, self.version));
            read.unwrap_or_else(own_path::OwnPath::not_read)
        });
        if read.how == PathUse::Replaces || self.is_installed(path) {
            return read.how;
        }
        let unseen = if read.unseen {
            PathUse::Adds
        } else {
            PathUse::Reads
        };
        let given = self.path_of_stars(name, &read.stars, order);
        read.how.max(unseen).max(given)
    }

    /// The Python source beside the extension module at `path`, if it is one and has one.
    pub(crate) fn source_beside(&self, path: &Path) -> Option<PathBuf> {
        let name = path.file_name()?.to_str()?;
        let mut suffixes = self.environment.extension_suffixes.iter();
        let stem = suffixes.find_map(|suffix| name.strip_suffix(suffix.as_str()))?;
        Some(path.with_file_name(format!("{stem}.py")))
            .filter(|source| self.reading.is_file(source))
    }

    /// The absolute name of a relative import, `level` dots up from `file`'s package; `None` past
    /// the top-level package, or for a file no root holds.
    fn relative(&self, file: &Path, level: u32, module: Option<&str>) -> Option<String> {
        let (name, package) = self.module_of(file)?;
        relative_to(&package_of(&name, package), level, module)
    }

    /// What an import written in the module `name`, a package's `__init__` where `package`, names, whatever
    /// root its file lies under: the module is the one it was found as, by a link or the interpreter's path.
    pub(crate) fn resolve_inside(
        &self,
        order: Order,
        (name, package): (&str, bool),
        level: u32,
        module: Option<&str>,
        imported: Option<&str>,
    ) -> ImportResolution {
        let absolute = match level {
            0 => module.map(str::to_owned),
            _ => relative_to(&package_of(name, package), level, module),
        };
        self.resolve_absolute(order, absolute, imported)
    }

    /// What the absolute module `name` is found as.
    pub fn find(&self, name: &str) -> Found {
        self.find_in(name, Order::default())
    }

    /// What `name`, a name a rule writes, is found as: in the order given, or in the first other that holds
    /// it. A dotted name of the standard library that no folder holds is one only where Python itself puts
    /// it in `sys.modules` (`provided`): a package whose folder is read says what it holds.
    pub(crate) fn find_named(&self, name: &str, version: PyVersion) -> Found {
        let found = self.find(name);
        // Declined in the order given, it may still be found in another.
        if let Some(found) = self.found_in_any(name).into_iter().next() {
            return found;
        }
        match (found, name.rsplit_once('.')) {
            (Found::Stdlib, Some((parent, _))) if !provided(name, version) => {
                if self.found_in_any(parent).is_empty() {
                    return Found::Declined {
                        reason: Decline::StdlibByName,
                        by: parent.to_owned(),
                    };
                }
                Found::NotFound
            }
            (found, _) => found,
        }
    }

    /// Everything a finder finds `name` as, in one order of the roots or another, each once, the order
    /// given first.
    pub(crate) fn found_in_any(&self, name: &str) -> Vec<Found> {
        let top = name.split('.').next().unwrap_or(name);
        let mut all = Vec::new();
        if top == "__main__" {
            return all;
        }
        for order in self.orders_deciding(name) {
            let found = self.find_by_finders(name, order);
            let placed = !matches!(
                found,
                Found::NotFound | Found::Stdlib | Found::Declined { .. }
            );
            if placed && !all.contains(&found) {
                all.push(found);
            }
        }
        all
    }

    /// The name of each module the folders of `package` hold, and of each folder in them.
    pub(crate) fn children(&self, package: &Found) -> BTreeSet<String> {
        let mut names = BTreeSet::new();
        for folder in locations(package).unwrap_or_default() {
            let Searched::Folder(listing) = self.searched(&folder) else {
                continue;
            };
            let files = listing.files.iter().filter_map(|file| {
                self.suffixes()
                    .find_map(|suffix| file.strip_suffix(suffix))
                    .map(str::to_owned)
            });
            names.extend(files.chain(listing.dirs.iter().cloned()));
        }
        names.retain(|name| is_name(name) && name != "__init__" && name != "__pycache__");
        names
    }

    /// What the absolute module `name` is found as in `order`.
    pub(crate) fn find_in(&self, name: &str, order: Order) -> Found {
        let top = name.split('.').next().unwrap_or(name);
        if top == "__main__" {
            return Found::Declined {
                reason: Decline::Main,
                by: "__main__".to_owned(),
            };
        }
        let found = self.find_by_finders(name, order);
        let environment = &self.environment;
        // The standard library by its name (clause 4), but never a module a root holds: the
        // project's own `calendar` package is the project's, its missing submodule not found.
        let stdlib = || {
            environment.stdlib_module_names.contains(top)
                && !self.in_roots(&self.find_by_finders(top, order))
        };
        match found {
            Found::NotFound if stdlib() => Found::Stdlib,
            Found::NotFound => self.unless_served(name, order),
            found => found,
        }
    }

    /// What the absolute module `name` is where the folders found for it are no module: nothing, or declined
    /// where a package over it, or another finder, may have one elsewhere.
    pub(crate) fn absent(&self, name: &str) -> Found {
        let parent = name.rsplit_once('.').map(|(parent, _)| parent);
        let found = parent.map_or(Found::NotFound, |parent| {
            self.unless_assigned(Found::NotFound, parent, Order::default())
        });
        match found {
            Found::NotFound => self.unless_served(name, Order::default()),
            found => found,
        }
    }

    /// `name`, which importlib's own finders do not find, unless another finder may.
    fn unless_served(&self, name: &str, order: Order) -> Found {
        let environment = &self.environment;
        if self.is_of_a_plain_module(name, order) {
            return Found::NotFound;
        }
        if !environment.meta_path_finders.is_empty() {
            return Found::Declined {
                reason: Decline::MetaPathFinder,
                by: environment.meta_path_finders.join(", "),
            };
        }
        if !environment.pth_import_lines.is_empty() {
            return Found::Declined {
                reason: Decline::PthImport,
                by: environment.pth_import_lines.join("; "),
            };
        }
        Found::NotFound
    }

    /// Whether `name` is of a module that is no package: Python asks no finder for it, whichever there are (bug 0854). One that gives
    /// itself a `__path__` may have it as well.
    fn is_of_a_plain_module(&self, name: &str, order: Order) -> bool {
        let Some((parent, _)) = name.rsplit_once('.') else {
            return false;
        };
        match self.find_by_finders(parent, order) {
            Found::File {
                path,
                package: false,
                ..
            } => self.path_use(parent, &path, order) == PathUse::Reads,
            _ => false,
        }
    }

    /// Keeps what decides `name` among the roots, for [`Resolver::turned_on`].
    fn ask(&self, name: &str) {
        if let Some(question) = self.question(name) {
            let name = question.name().to_owned();
            self.turned_on.borrow_mut().insert(name);
        }
    }

    fn find_by_finders(&self, name: &str, order: Order) -> Found {
        let key = (name.to_owned(), order);
        let known = self.found.borrow().get(&key).cloned();
        let (found, asked) = known.unwrap_or_else(|| {
            let answer = self.turning_on(|| {
                self.ask(name);
                self.search_by_finders(name, order)
            });
            self.found.borrow_mut().insert(key, answer.clone());
            answer
        });
        self.turned_on.borrow_mut().extend(asked);
        found
    }

    fn search_by_finders(&self, name: &str, order: Order) -> Found {
        match (self.by_files(name, order), name.rsplit_once('.')) {
            (Found::NotFound, Some((parent, _))) => {
                self.unless_assigned(Found::NotFound, parent, order)
            }
            (found, _) => found,
        }
    }

    /// What `name` is found as by its files alone, whatever a package over it does with its path.
    fn by_files(&self, name: &str, order: Order) -> Found {
        if !name.contains('.') && self.environment.builtin_module_names.contains(name) {
            return Found::Builtin;
        }
        if let Some(frozen) = self.frozen(name) {
            return frozen;
        }
        match name.rsplit_once('.') {
            None => {
                let with = self.roots_with(name);
                let roots = order.over(&with).filter_map(|at| {
                    let root = self.roots.get(at)?;
                    Some((root.path.as_path(), Some(Entry::Root(at))))
                });
                let path = self
                    .environment
                    .sys_path
                    .iter()
                    .enumerate()
                    .map(|(at, path)| (path.as_path(), Some(Entry::Path(at))));
                self.search(name, roots.chain(path))
            }
            Some((parent_name, tail)) => {
                let parent = self.by_files(parent_name, order);
                match locations(&parent) {
                    Some(locations) => {
                        self.search(tail, locations.iter().map(|path| (path.as_path(), None)))
                    }
                    None => match parent {
                        declined @ Found::Declined { .. } => declined,
                        _ => Found::NotFound,
                    },
                }
            }
        }
    }

    /// The roots, by their indices, in which a search for the top-level `part` could end or find a folder: those with a folder
    /// of the name, or a file of the name and a loader's suffix, as [`Resolver::search`] reads them, and those that are a file.
    /// A name is looked for in these alone, for most of a large project's roots are test folders that hold nothing of the name
    /// (bug 0934).
    fn roots_with(&self, part: &str) -> BTreeSet<usize> {
        let (names, files) = self.by_name.get_or_init(|| {
            let mut names: HashMap<String, BTreeSet<usize>> = HashMap::new();
            let mut files = BTreeSet::new();
            for (at, root) in self.roots.iter().enumerate() {
                match self.searched(&root.path) {
                    Searched::Folder(listing) => {
                        let modules = listing.files.iter().flat_map(|file| {
                            self.suffixes()
                                .filter_map(move |suffix| file.strip_suffix(suffix))
                        });
                        for name in modules.chain(listing.dirs.iter().map(String::as_str)) {
                            names.entry(name.to_owned()).or_default().insert(at);
                        }
                    }
                    Searched::File => {
                        files.insert(at);
                    }
                    Searched::Nothing => {}
                }
            }
            (names, files)
        });
        let named = names.get(part).into_iter().flatten();
        named.chain(files).copied().collect()
    }

    fn frozen(&self, name: &str) -> Option<Found> {
        self.environment
            .frozen_module_names
            .contains(name)
            .then_some(Found::Frozen)
    }

    /// `PathFinder` over `entries`, each a folder and, for a top-level search, which entry it is:
    /// in each folder as `FileFinder` searches it, a regular package, else a module, else a
    /// portion of a namespace package; the first package or module found, else the portions.
    fn search<'p>(
        &self,
        tail: &str,
        entries: impl Iterator<Item = (&'p Path, Option<Entry>)>,
    ) -> Found {
        let mut portions = Vec::new();
        for (folder, entry) in entries {
            #[cfg(test)]
            FOLDERS_ASKED.with(|asked| asked.set(asked.get() + 1));
            let listing = match self.searched(folder) {
                Searched::Folder(listing) => listing,
                Searched::File => {
                    return Found::Declined {
                        reason: Decline::ZipPathEntry,
                        by: folder.display().to_string(),
                    };
                }
                Searched::Nothing => continue,
            };
            let package = folder.join(tail);
            let is_folder = listing.dirs.contains(tail);
            if is_folder && let Searched::Folder(inside) = self.searched(&package) {
                let init = self
                    .suffixes()
                    .map(|suffix| format!("__init__{suffix}"))
                    .find(|init| inside.files.contains(init));
                if let Some(init) = init {
                    return Found::File {
                        path: package.join(init),
                        package: true,
                        entry,
                    };
                }
            }
            let module = self
                .suffixes()
                .map(|suffix| format!("{tail}{suffix}"))
                .find(|file| listing.files.contains(file));
            if let Some(file) = module {
                return Found::File {
                    path: folder.join(file),
                    package: false,
                    entry,
                };
            }
            if is_folder {
                portions.push(package);
            }
        }
        if portions.is_empty() {
            Found::NotFound
        } else {
            Found::Namespace { portions }
        }
    }

    /// The suffixes of importlib's file loaders, in `FileFinder`'s order.
    pub(crate) fn suffixes(&self) -> impl Iterator<Item = &str> {
        self.environment
            .extension_suffixes
            .iter()
            .map(String::as_str)
            .chain([".py", ".pyc"])
    }

    /// What `folder` is, read once for the project's read.
    fn searched(&self, folder: &Path) -> Searched {
        match self
            .reading
            .folder(folder, || read_listing(&self.reading, folder))
        {
            Some(listing) => Searched::Folder(listing),
            None if self.reading.is_file(folder) => Searched::File,
            None => Searched::Nothing,
        }
    }

    /// The project's read, which every disk question of this resolver goes through.
    pub(crate) fn reading(&self) -> &Reading {
        &self.reading
    }

    /// About what the answers it has kept weigh, in bytes: a kept resolver is weighed with its read (spike 0800).
    pub(crate) fn weight(&self) -> usize {
        let found = self.found.borrow().len() + self.path_uses.borrow().len();
        let other = self.questions.borrow().len() + self.owners.borrow().len();
        let names = self.by_name.get().map_or(0, |(names, _)| names.len());
        KEPT_ANSWER * (found + other + names)
    }
}

fn read_listing(reading: &Reading, folder: &Path) -> Option<Listing> {
    let mut listing = Listing::default();
    for entry in reading.entries(folder)? {
        let Some(name) = entry
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::to_owned)
        else {
            continue;
        };
        // A link is what it points to, as `os.path.isdir` and `isfile` read it.
        match reading.kind(&entry) {
            Some(Kind::Folder) => {
                listing.dirs.insert(name);
            }
            Some(Kind::File) => {
                listing.files.insert(name);
            }
            _ => {}
        }
    }
    Some(listing)
}

/// The locations a submodule of `found` is searched in: a regular package's folder, a namespace
/// package's portions; `None` for what holds no submodules.
pub(crate) fn locations(found: &Found) -> Option<Vec<PathBuf>> {
    match found {
        Found::File {
            path,
            package: true,
            ..
        } => path.parent().map(|folder| vec![folder.to_path_buf()]),
        Found::Namespace { portions } => Some(portions.clone()),
        _ => None,
    }
}

/// The package the module `name` is in, itself where it is a `package`.
fn package_of(name: &str, package: bool) -> String {
    match name.rsplit_once('.') {
        _ if package => name.to_owned(),
        Some((parent, _)) => parent.to_owned(),
        None => String::new(),
    }
}

/// The absolute name of `module`, `level` dots up from the package `package`; `None` past the top level.
fn relative_to(package: &str, level: u32, module: Option<&str>) -> Option<String> {
    let mut parts: Vec<&str> = package.split('.').filter(|part| !part.is_empty()).collect();
    for _ in 1..level {
        parts.pop()?;
    }
    if parts.is_empty() {
        return None;
    }
    parts.extend(module);
    Some(parts.join("."))
}

/// The absolute name of the module an import written in the `__init__` of `package` is from; `None` past the
/// top-level package.
pub(crate) fn absolute_from(package: &str, level: u32, module: Option<&str>) -> Option<String> {
    if level == 0 {
        return module.map(str::to_owned);
    }
    relative_to(package, level, module)
}

/// The first part of a dotted name.
pub(crate) fn first_name(name: &str) -> String {
    name.split('.').next().unwrap_or_default().to_owned()
}

/// The module that lies at `relative` from a search entry, a file or a namespace package's `folder`: its
/// dotted name, a package's for its `__init__`; `None` for a file of another suffix, the entry's own
/// `__init__`, and where a part of the path is no name.
pub(crate) fn module_at(relative: &Path, folder: bool, suffixes: &[&str]) -> Option<String> {
    let mut parts: Vec<&str> = relative
        .components()
        .map(|part| part.as_os_str().to_str())
        .collect::<Option<_>>()?;
    if !folder {
        let last = parts.pop()?;
        let stem = suffixes
            .iter()
            .find_map(|suffix| last.strip_suffix(suffix))?;
        if stem != "__init__" {
            parts.push(stem);
        }
    }
    (!parts.is_empty() && parts.iter().all(|part| is_name(part))).then(|| parts.join("."))
}

/// The modules Python has only because another puts them in `sys.modules`, so that no finder finds them, with
/// the versions each is there in: measured on each Python eess-py reads, by importing each module of the
/// standard library and asking the finders for what it left there (the reviews of plan 0686's tasks 33 to 37).
const PROVIDED: &[(&str, &[PyVersion])] = &[
    ("os.path", &PyVersion::ALL),
    ("pyexpat.errors", &PyVersion::ALL),
    ("pyexpat.model", &PyVersion::ALL),
    ("xml.parsers.expat.errors", &PyVersion::ALL),
    ("xml.parsers.expat.model", &PyVersion::ALL),
    (
        "collections.abc",
        &[PyVersion::Py313, PyVersion::Py314, PyVersion::Py315],
    ),
    ("typing.io", &[PyVersion::Py312]),
    ("typing.re", &[PyVersion::Py312]),
    ("math.integer", &[PyVersion::Py315]),
];

/// The modules Python `version` puts under `module` itself ([`PROVIDED`]).
pub(crate) fn provided_under(
    module: &str,
    version: PyVersion,
) -> impl Iterator<Item = &'static str> {
    let provided = PROVIDED.iter().filter(move |(name, versions)| {
        let parent = name.rsplit_once('.').map(|(parent, _)| parent);
        parent == Some(module) && versions.contains(&version)
    });
    provided.map(|(name, _)| *name)
}

/// Whether Python `version` has the module `name` only because another puts it in `sys.modules`.
pub(crate) fn provided(name: &str, version: PyVersion) -> bool {
    let module = name.rsplit_once('.').map_or("", |(module, _)| module);
    provided_under(module, version).any(|provided| provided == name)
}

/// Whether `text` is a name or a dotted name.
pub(crate) fn is_dotted(text: &str) -> bool {
    text.split('.').all(is_name)
}

/// Whether `part` can be a module's name: an identifier.
pub(crate) fn is_name(part: &str) -> bool {
    let mut chars = part.chars();
    chars
        .next()
        .is_some_and(|first| first == '_' || first.is_alphabetic())
        && chars.all(|c| c == '_' || c.is_alphanumeric())
}

/// Fills the qualified name of each call and reference a relative import binds, which the scopes
/// decline as `relative-import` (task 19), from what each import resolves to (`resolutions`, one
/// per import of `facts`): `from ..core import VALUE` names `app.core.VALUE`. One past the top-level
/// package stays declined; two imports naming different modules decline as `imported-twice`.
pub fn qualify_relative(facts: &mut Facts, resolutions: &[ImportResolution]) {
    let imports = &facts.imports;
    let origin = |index: usize| {
        let import = imports.get(index)?;
        let module = resolutions.get(index)?.module.as_deref()?;
        Some(match (import.kind, import.name.as_deref()) {
            (ImportKind::From, Some(name)) => format!("{module}.{name}"),
            _ => module.to_owned(),
        })
    };
    let resolved = facts
        .calls
        .iter_mut()
        .map(|call| (&mut call.resolved, call.parts.as_deref()))
        .chain(
            facts
                .references
                .iter_mut()
                .map(|reference| (&mut reference.resolved, Some(reference.parts.as_slice()))),
        );
    for (resolution, parts) in resolved {
        if resolution.declined != Some("relative-import") {
            continue;
        }
        let origins: Option<BTreeSet<String>> =
            resolution.imports.iter().map(|at| origin(*at)).collect();
        let (Some(origins), Some([_, rest @ ..])) = (origins, parts) else {
            continue;
        };
        match origins.into_iter().collect::<Vec<_>>().as_slice() {
            [origin] => {
                let qualified = std::iter::once(origin.as_str())
                    .chain(rest.iter().map(String::as_str))
                    .collect::<Vec<_>>()
                    .join(".");
                resolution.qualified = Some(qualified);
                resolution.declined = None;
            }
            _ => resolution.declined = Some("imported-twice"),
        }
    }
}

/// The calls that import a module by name when they run (`importlib.import_module(…)`,
/// `importlib.__import__(…)`, `__import__(…)`), whether the name is a literal or computed: no import statement says which
/// module. A rule reads one of a literal as the import it is ([`crate::imports`]); this fact tells them apart by nothing.
pub fn dynamic_imports(facts: &Facts) -> Vec<&crate::facts::Call> {
    facts
        .calls
        .iter()
        .filter(|call| {
            matches!(
                call.resolved.qualified.as_deref(),
                Some(
                    "importlib.import_module"
                        | "importlib.__import__"
                        | "__import__"
                        | "builtins.__import__"
                )
            )
        })
        .collect()
}
