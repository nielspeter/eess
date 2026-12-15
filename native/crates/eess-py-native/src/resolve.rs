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
//! The folders are read once each and kept (`Listings`). A path entry that is a file (a zip
//! archive) cannot be searched here: a search that reaches one is declined by name (task 27 widens
//! the declines).

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use serde::Serialize;

use crate::facts::{Facts, ImportKind};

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
}

impl Decline {
    /// Why the module `name` is not known, of what `by` names ([`Found::Declined`]), and what to do.
    pub fn why(self, name: &str, by: &str) -> String {
        let why = self.cause(name, by);
        format!("{why}; {}", self.remedy())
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
                format!("no folder holds `{name}`, and the package `{by}` sets its own `__path__`")
            }
            Decline::Main => "`__main__` is whichever script runs".to_owned(),
        }
    }

    /// What a user can do about it.
    pub fn remedy(self) -> &'static str {
        match self {
            Decline::ZipPathEntry => {
                "unpack the archive onto a folder of the path, or leave it off the path"
            }
            Decline::MetaPathFinder => {
                "install the project as a plain package, or add the folder the finder serves as a root"
            }
            Decline::PthImport => {
                "leave the `.pth` import line out of the environment eess-py reads, or add the folder it serves as a root"
            }
            Decline::AssignsPath => {
                "make the package a namespace package (no `__init__.py`), or import its submodules by their full names"
            }
            Decline::Main => "import the module by its name, not as `__main__`",
        }
    }
}

/// Where a module comes from, as the rules ask it: the project's (a root holds it), the standard
/// library's (the interpreter's own, or its name is the standard library's), or a third party's (the
/// interpreter's path holds it).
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
    /// Where the module comes from; `None` for one not found or declined.
    pub origin: Option<ModuleOrigin>,
    /// For a `from` import, `x` of `from m import x`: the submodule `m.x` when the files make it
    /// one, else `None` (an attribute of `m`).
    pub submodule: Option<Box<ImportResolution>>,
}

/// A folder's entries, as `FileFinder` caches them: its files and its folders, by name.
#[derive(Debug, Default)]
struct Listing {
    files: BTreeSet<String>,
    dirs: BTreeSet<String>,
}

/// What a search entry is.
enum Searched {
    Folder(Rc<Listing>),
    /// A file: a zip archive importlib would search with `zipimporter`.
    File,
    /// Missing or unreadable: importlib skips it.
    Nothing,
}

/// The resolver of one project: its environment, its roots, and the folders it has read.
pub struct Resolver {
    environment: Environment,
    roots: Vec<Root>,
    /// Each folder read, as read (`None`: missing or unreadable), and the entries that are files.
    listings: RefCell<BTreeMap<PathBuf, Option<Rc<Listing>>>>,
    files: RefCell<BTreeSet<PathBuf>>,
    /// Whether each package `__init__` read names its own `__path__`.
    assigners: RefCell<BTreeMap<PathBuf, bool>>,
}

impl Resolver {
    pub fn new(environment: Environment, roots: Vec<Root>) -> Self {
        Resolver {
            environment,
            roots,
            listings: RefCell::new(BTreeMap::new()),
            files: RefCell::new(BTreeSet::new()),
            assigners: RefCell::new(BTreeMap::new()),
        }
    }

    /// The module a file of the project is, by the longest root that holds it (pytest's reading):
    /// its dotted name and whether it is a package's `__init__`; `None` when no root holds it or a
    /// part of its path is not a name.
    pub fn module_of(&self, file: &Path) -> Option<(String, bool)> {
        let root = self
            .roots
            .iter()
            .filter(|root| file.starts_with(&root.path))
            .max_by_key(|root| root.path.components().count())?;
        Self::module_under(root, file)
    }

    /// Every module name the project's roots give the file: one under two roots is imported by either
    /// name.
    pub fn modules_of(&self, file: &Path) -> Vec<String> {
        self.roots
            .iter()
            .filter_map(|root| Self::module_under(root, file))
            .map(|(name, _)| name)
            .collect()
    }

    /// The module `file` is from `root`, and whether it is a package's `__init__`.
    fn module_under(root: &Root, file: &Path) -> Option<(String, bool)> {
        let relative = file.strip_prefix(&root.path).ok()?;
        let mut parts: Vec<String> = relative
            .components()
            .map(|part| part.as_os_str().to_str().map(str::to_owned))
            .collect::<Option<_>>()?;
        let last = parts.pop()?;
        let stem = last
            .strip_suffix(".py")
            .or_else(|| last.strip_suffix(".pyi"))?;
        let package = stem == "__init__";
        if !package {
            parts.push(stem.to_owned());
        }
        (!parts.is_empty() && parts.iter().all(|part| is_name(part)))
            .then(|| (parts.join("."), package))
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
        let absolute = if level == 0 {
            module.map(str::to_owned)
        } else {
            self.relative(file, level, module)
        };
        let Some(absolute) = absolute else {
            return ImportResolution {
                module: None,
                found: Found::NotFound,
                origin: None,
                submodule: None,
            };
        };
        let found = self.find(&absolute);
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
                    let searched =
                        self.search(name, locations.iter().map(|path| (path.as_path(), None)));
                    self.unless_assigned(searched, &found, &absolute)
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
                let origin = self.origin_of(&full, &found);
                Box::new(ImportResolution {
                    module: Some(full),
                    found,
                    origin,
                    submodule: None,
                })
            })
        });
        let origin = self.origin_of(&absolute, &found);
        ImportResolution {
            module: Some(absolute),
            found,
            origin,
            submodule,
        }
    }

    /// Where `name`, found as `found`, comes from.
    fn origin_of(&self, name: &str, found: &Found) -> Option<ModuleOrigin> {
        let top = name.split('.').next().unwrap_or(name);
        match found {
            Found::NotFound | Found::Declined { .. } => None,
            Found::Builtin | Found::Frozen | Found::Stdlib => Some(ModuleOrigin::Stdlib),
            Found::File { .. } | Found::Namespace { .. } => {
                Some(if self.in_roots(&self.find_by_finders(top)) {
                    ModuleOrigin::Project
                } else if self.environment.stdlib_module_names.contains(top) {
                    ModuleOrigin::Stdlib
                } else {
                    ModuleOrigin::ThirdParty
                })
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

    /// `searched`, a submodule of `parent` (found as `found`); declined when no file holds it and
    /// the package's `__init__` names its own `__path__`, which the files cannot answer.
    fn unless_assigned(&self, searched: Found, found: &Found, parent: &str) -> Found {
        let Found::File {
            path,
            package: true,
            ..
        } = found
        else {
            return searched;
        };
        if searched != Found::NotFound || !self.assigns_path_at(path) {
            return searched;
        }
        Found::Declined {
            reason: Decline::AssignsPath,
            by: parent.to_owned(),
        }
    }

    /// Whether the package `__init__` at `path` names its own `__path__`, read once.
    fn assigns_path_at(&self, path: &Path) -> bool {
        if let Some(read) = self.assigners.borrow().get(path) {
            return *read;
        }
        let read = std::fs::read(path)
            .ok()
            .is_some_and(|source| assigns_path(&String::from_utf8_lossy(&source)));
        self.assigners.borrow_mut().insert(path.to_path_buf(), read);
        read
    }

    /// The absolute name of a relative import, `level` dots up from `file`'s package; `None` past
    /// the top-level package, or for a file no root holds.
    fn relative(&self, file: &Path, level: u32, module: Option<&str>) -> Option<String> {
        let (name, package) = self.module_of(file)?;
        let mut parts: Vec<&str> = name.split('.').collect();
        if !package {
            parts.pop();
        }
        for _ in 1..level {
            parts.pop()?;
        }
        if parts.is_empty() {
            return None;
        }
        let base = parts.join(".");
        Some(match module {
            Some(module) => format!("{base}.{module}"),
            None => base,
        })
    }

    /// What the absolute module `name` is found as.
    pub fn find(&self, name: &str) -> Found {
        let top = name.split('.').next().unwrap_or(name);
        if top == "__main__" {
            return Found::Declined {
                reason: Decline::Main,
                by: "__main__".to_owned(),
            };
        }
        let found = self.find_by_finders(name);
        let environment = &self.environment;
        // The standard library by its name (clause 4), but never a module a root holds: the
        // project's own `calendar` package is the project's, its missing submodule not found.
        let stdlib = || {
            environment.stdlib_module_names.contains(top)
                && !self.in_roots(&self.find_by_finders(top))
        };
        match found {
            Found::NotFound if stdlib() => Found::Stdlib,
            // What importlib's own finders do not find, another may.
            Found::NotFound if !environment.meta_path_finders.is_empty() => Found::Declined {
                reason: Decline::MetaPathFinder,
                by: environment.meta_path_finders.join(", "),
            },
            Found::NotFound if !environment.pth_import_lines.is_empty() => Found::Declined {
                reason: Decline::PthImport,
                by: environment.pth_import_lines.join("; "),
            },
            found => found,
        }
    }

    fn find_by_finders(&self, name: &str) -> Found {
        if !name.contains('.') && self.environment.builtin_module_names.contains(name) {
            return Found::Builtin;
        }
        if let Some(frozen) = self.frozen(name) {
            return frozen;
        }
        match name.rsplit_once('.') {
            None => {
                let roots = self
                    .roots
                    .iter()
                    .enumerate()
                    .map(|(at, root)| (root.path.as_path(), Some(Entry::Root(at))));
                let path = self
                    .environment
                    .sys_path
                    .iter()
                    .enumerate()
                    .map(|(at, path)| (path.as_path(), Some(Entry::Path(at))));
                self.search(name, roots.chain(path))
            }
            Some((parent_name, tail)) => {
                let parent = self.find_by_finders(parent_name);
                match locations(&parent) {
                    Some(locations) => {
                        let searched =
                            self.search(tail, locations.iter().map(|path| (path.as_path(), None)));
                        self.unless_assigned(searched, &parent, parent_name)
                    }
                    None => match parent {
                        declined @ Found::Declined { .. } => declined,
                        _ => Found::NotFound,
                    },
                }
            }
        }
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
    fn suffixes(&self) -> impl Iterator<Item = &str> {
        self.environment
            .extension_suffixes
            .iter()
            .map(String::as_str)
            .chain([".py", ".pyc"])
    }

    /// What `folder` is, read once.
    fn searched(&self, folder: &Path) -> Searched {
        if self.files.borrow().contains(folder) {
            return Searched::File;
        }
        if let Some(read) = self.listings.borrow().get(folder) {
            return read.clone().map_or(Searched::Nothing, Searched::Folder);
        }
        let read = read_listing(folder).map(Rc::new);
        let is_file = read.is_none() && folder.is_file();
        self.listings
            .borrow_mut()
            .insert(folder.to_path_buf(), read.clone());
        if is_file {
            self.files.borrow_mut().insert(folder.to_path_buf());
            return Searched::File;
        }
        read.map_or(Searched::Nothing, Searched::Folder)
    }
}

fn read_listing(folder: &Path) -> Option<Listing> {
    let mut listing = Listing::default();
    for entry in std::fs::read_dir(folder).ok()? {
        let entry = entry.ok()?;
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        // A link is what it points to, as `os.path.isdir` and `isfile` read it.
        match std::fs::metadata(entry.path()) {
            Ok(meta) if meta.is_dir() => {
                listing.dirs.insert(name);
            }
            Ok(meta) if meta.is_file() => {
                listing.files.insert(name);
            }
            _ => {}
        }
    }
    Some(listing)
}

/// The locations a submodule of `found` is searched in: a regular package's folder, a namespace
/// package's portions; `None` for what holds no submodules.
fn locations(found: &Found) -> Option<Vec<PathBuf>> {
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

/// Whether a package's `__init__`, by its source, names its own `__path__` or declares a namespace
/// (`__path__ = extend_path(…)`, `__path__[:] = …`, `__path__.append(…)`,
/// `sys.modules[__name__].__path__`, `declare_namespace(…)`): which submodules it has is then not the
/// files' to say. Read by the word, as no form of it is left out; a package that only reads its
/// `__path__` is declined too, which fails closed.
pub fn assigns_path(source: &str) -> bool {
    source.contains("__path__") || source.contains("declare_namespace")
}

/// The calls that import a module by name when they run (`importlib.import_module(…)`,
/// `__import__(…)`), whether the name is a literal or computed: no import statement says which
/// module. Which are literal, and so an edge, is task 38's (the call's argument is not a fact yet).
pub fn dynamic_imports(facts: &Facts) -> Vec<&crate::facts::Call> {
    facts
        .calls
        .iter()
        .filter(|call| {
            matches!(
                call.resolved.qualified.as_deref(),
                Some("importlib.import_module" | "__import__" | "builtins.__import__")
            )
        })
        .collect()
}
