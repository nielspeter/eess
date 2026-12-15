//! What the modules of a project are (the reviews of plan 0686's tasks 33 to 37): which files an import, a
//! decorator's name or a rule's `modulesNamed` reaches, and what of that is not known. Every step that asks
//! for a module by name or by file asks it here, so no two of them can answer otherwise.
//!
//! A file is one file by whatever path it is reached: its real path ([`Place`]). So it has one owner, by
//! where it lies, and every name and every path the roots, the interpreter's path and the project's links
//! give it. What is not known is said, never taken for an answer: a name no folder holds, what lies
//! behind a link the walk does not follow, a module another root holds too ([`Modules::readings`]).
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::PyVersion;
use crate::bindings::Binds;
use crate::facts::{Facts, Import};
use crate::project::{self, Project, Read, from_root, normal};
use crate::resolve::{
    Found, ImportResolution, ModuleOrigin, Order, Resolver, first_name, locations,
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
    pub places: Vec<Rc<Place>>,
    pub namespace: bool,
    /// Every name its files have, `name` among them.
    pub names: BTreeSet<String>,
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
    },
}

/// What one import names, under one order of the roots.
#[derive(Debug)]
pub(crate) struct Named {
    /// The module it is written from.
    pub module: Thing,
    /// What else it names: the submodule of a `from` import, or those a `*` import takes.
    pub others: Vec<Thing>,
    /// Whether the submodule is all it names: the package binds nothing else by that name.
    pub alone: bool,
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

/// The modules of one project, as its imports, its decorators and its rules name them.
pub(crate) struct Modules<'p> {
    pub project: &'p Project,
    pub resolver: &'p Resolver,
    version: PyVersion,
    /// The project's root, as the request spells it and with its links followed.
    root: PathBuf,
    real_root: PathBuf,
    /// Each file the walk kept and each folder that holds one, by what it is: each path it has.
    kept: BTreeMap<PathBuf, Vec<String>>,
    /// Each other path the walk saw, and each folder that holds one.
    seen: BTreeSet<String>,
    places: RefCell<BTreeMap<(PathBuf, bool), Rc<Place>>>,
    /// The facts of each module whose own names were asked of.
    read: RefCell<BTreeMap<PathBuf, Option<Rc<Facts>>>>,
    /// The names something in the project's folder could be imported by, and whether all of it was read.
    stems: OnceCell<(BTreeSet<String>, bool)>,
    /// What [`Modules::settles`] answered, by the names and the first part asked of.
    settled: RefCell<BTreeMap<(Vec<String>, String), bool>>,
}

/// Each folder on the way to `path`, the nearest first.
fn folders_of(path: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(path.rsplit_once('/').map(|(folder, _)| folder), |folder| {
        folder.rsplit_once('/').map(|(folder, _)| folder)
    })
}

impl<'p> Modules<'p> {
    pub(crate) fn new(project: &'p Project, resolver: &'p Resolver, version: PyVersion) -> Self {
        let root = normal(&project.root_path);
        let real = |path: &str| {
            let path = root.join(path);
            std::fs::canonicalize(&path).unwrap_or(path)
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
        Modules {
            real_root: std::fs::canonicalize(&root).unwrap_or_else(|_| root.clone()),
            project,
            resolver,
            version,
            root,
            kept,
            seen,
            places: RefCell::new(BTreeMap::new()),
            read: RefCell::new(BTreeMap::new()),
            stems: OnceCell::new(),
            settled: RefCell::new(BTreeMap::new()),
        }
    }

    /// The file, or the namespace package's `folder`, found at `path`.
    pub(crate) fn place(&self, path: &Path, folder: bool) -> Rc<Place> {
        let key = (path.to_path_buf(), folder);
        if let Some(place) = self.places.borrow().get(&key) {
            return place.clone();
        }
        let place = Rc::new(self.placed(path, folder));
        self.places.borrow_mut().insert(key, place.clone());
        place
    }

    fn placed(&self, path: &Path, folder: bool) -> Place {
        let written = normal(path);
        let real = std::fs::canonicalize(path).unwrap_or_else(|_| written.clone());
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
        folders_of(path).any(|folder| self.real_root.join(folder).join("pyvenv.cfg").is_file())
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

    /// The module `name`, found as `found`.
    pub(crate) fn module(&self, name: &str, found: &Found) -> Module {
        let places: Vec<Rc<Place>> = match found {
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
            places,
        }
    }

    /// A module no folder holds: the names it would have, and why it is not known.
    fn nowhere(&self, names: Vec<String>, level: u32, order: Order) -> Thing {
        let name = names.first().cloned().unwrap_or_default();
        let declined = match self.resolver.find_in(&name, order) {
            Found::Declined { reason, by } => Some(reason.why(&name, &by)),
            _ => None,
        };
        Thing::Unplaced {
            missing: level == 0 && declined.is_none(),
            why: declined.unwrap_or_else(|| {
                format!(
                    "no root and no folder of the environment's path holds `{name}`; correct the name, install it where the rules run, or give the root that holds it"
                )
            }),
            names,
        }
    }

    /// What `import`, in the file at `file`, names under each order of the roots that can be, each once.
    pub(crate) fn readings(&self, file: &Path, import: &Import) -> Vec<Named> {
        let mut tops = self.first_names(file, std::iter::once(import));
        loop {
            let Some(orders) = self.orders(file, import.level, &tops) else {
                return vec![Named {
                    module: Thing::Unplaced {
                        names: Vec::new(),
                        why: "no order of the roots loads this file as the module it is, for another of its name is found first; give its package a name of its own, or set project(root=…) to a folder that holds one of them".to_owned(),
                        missing: false,
                    },
                    others: Vec::new(),
                    alone: false,
                }];
            };
            self.resolver.turned_on();
            let mut readings: Vec<Named> = Vec::new();
            for order in orders {
                let named = self.named(file, import, order);
                // A namespace package's folders are the same ones in whichever order.
                if !readings.iter().any(|known| known.same(&named)) {
                    readings.push(named);
                }
            }
            // What its package binds may come from modules of other names that turn on the order too.
            let seen = tops.len();
            tops.extend(self.resolver.turned_on());
            if tops.len() == seen {
                return readings;
            }
        }
    }

    /// The first names of the module the file at `file` is and of the modules `imports` are written from.
    fn first_names<'i>(
        &self,
        file: &Path,
        imports: impl Iterator<Item = &'i Import>,
    ) -> BTreeSet<String> {
        let own = self
            .resolver
            .module_of(file)
            .map(|(own, _)| first_name(&own));
        let absolute = imports.filter(|import| import.level == 0);
        absolute
            .filter_map(|import| import.module.as_deref().map(first_name))
            .chain(own)
            .collect()
    }

    /// The orders of the roots an import in `file` can be resolved in, where what it names turns on modules of
    /// the first names `tops`. A file no order loads as the module it is runs as a script or not at all, so an
    /// absolute import of it is asked of every order, and a relative one of none.
    fn orders(&self, file: &Path, level: u32, tops: &BTreeSet<String>) -> Option<Vec<Order>> {
        let every = self.resolver.orders_over(tops);
        let orders = self.resolver.that_load(file, every.clone());
        match (orders.is_empty(), level) {
            (false, _) => Some(orders),
            (true, 0) => Some(every),
            (true, _) => None,
        }
    }

    /// The orders of the roots the names `imports` give in `file` can be resolved in.
    pub(crate) fn orders_of(&self, file: &Path, imports: &[&Import]) -> Vec<Order> {
        let tops = self.first_names(file, imports.iter().copied());
        self.orders(file, 0, &tops).unwrap_or_default()
    }

    fn named(&self, file: &Path, import: &Import, order: Order) -> Named {
        let module = import.module.as_deref();
        let name = import.name.as_deref();
        let resolution = self
            .resolver
            .resolve_in(order, file, import.level, module, name);
        let alone = |thing: Thing| Named {
            module: thing,
            others: Vec::new(),
            alone: false,
        };
        let Some(module) = &resolution.module else {
            return alone(Thing::Unplaced {
                names: Vec::new(),
                why: "it goes past the top-level package, or its file is no module of a root; write the module's full name".to_owned(),
                missing: false,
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
            });
        }
        let (others, is_alone) = match (name, &resolution.found) {
            (Some("*"), package @ Found::File { package: true, .. }) => (
                self.starred(
                    Written {
                        file,
                        import,
                        order,
                    },
                    module,
                    package,
                ),
                false,
            ),
            (Some(name), Found::File { package: true, .. } | Found::Namespace { .. })
                if name != "*" =>
            {
                let submodule = resolution
                    .submodule
                    .as_deref()
                    .map(|submodule| &submodule.found);
                let written = Written {
                    file,
                    import,
                    order,
                };
                self.named_from(written, module, &resolution.found, name, submodule)
            }
            _ => (Vec::new(), false),
        };
        Named {
            module: Thing::Module(self.module(module, &resolution.found)),
            others,
            alone: is_alone,
        }
    }

    /// The first folder of the package `top` where it is nothing but folders with no Python in them: Python
    /// imports such a one as a namespace package, and what the code means by the name is elsewhere.
    fn empty_of(&self, top: &str, order: Order) -> Option<PathBuf> {
        let Found::Namespace { portions } = self.resolver.find_in(top, order) else {
            return None;
        };
        let suffixes: Vec<&str> = self.resolver.suffixes().collect();
        let holds = |folder: &PathBuf| project::holds_python(folder, &suffixes);
        (!portions.iter().any(holds)).then(|| portions.first().cloned())?
    }

    /// A path as a finding writes it: from the working directory, where that holds it.
    pub(crate) fn shown(&self, path: &Path) -> String {
        let path = normal(path);
        let shown = path.strip_prefix(&self.project.cwd).unwrap_or(&path);
        shown.display().to_string()
    }

    /// What `from package import name` names beside the package `module`, and whether it names that alone.
    /// `submodule`: what its submodule of that name is found as.
    pub(crate) fn named_from(
        &self,
        written: Written<'_>,
        module: &str,
        package: &Found,
        name: &str,
        submodule: Option<&Found>,
    ) -> (Vec<Thing>, bool) {
        let (level, order) = (written.import.level, written.order);
        let full = format!("{module}.{name}");
        let placed = submodule.filter(|found| {
            !matches!(
                found,
                Found::NotFound | Found::Stdlib | Found::Declined { .. }
            )
        });
        let path = match package {
            Found::File { path, .. } => path,
            // A namespace package runs nothing, so it binds nothing: what is no module of it is nowhere.
            _ => {
                return match placed {
                    Some(found) => (vec![Thing::Module(self.module(&full, found))], true),
                    None => (vec![self.nowhere(vec![full], level, order)], false),
                };
            }
        };
        let binds = || self.binds(written, module, path, name);
        if let Some(found) = placed {
            let alone = matches!(binds(), Binds::No | Binds::Itself);
            return (vec![Thing::Module(self.module(&full, found))], alone);
        }
        let perhaps = |why: String| Thing::Perhaps {
            name: full.clone(),
            owner: self.place(path, false).owner,
            why,
        };
        if self.resolver.assigns_path_at(path) {
            let why = match self.resolver.find_in(&full, order) {
                Found::Declined { reason, by } => reason.why(&full, &by),
                _ => String::new(),
            };
            return (vec![perhaps(why)], false);
        }
        let others = match binds() {
            Binds::Yes => Vec::new(),
            Binds::No | Binds::Itself => vec![self.nowhere(vec![full], level, order)],
            Binds::Unknown => vec![perhaps(format!(
                "no folder holds `{full}`, and whether `{module}` binds `{name}` is not read; import it from the module that defines it"
            ))],
        };
        (others, false)
    }

    pub(crate) fn resolve(&self, file: &Path, import: &Import, order: Order) -> ImportResolution {
        let (module, name) = (import.module.as_deref(), import.name.as_deref());
        self.resolver
            .resolve_in(order, file, import.level, module, name)
    }

    /// The facts of the module whose source is at `path`; `None` for one that is not the project's, or has
    /// none.
    pub(crate) fn facts_at(&self, path: &Path) -> Option<Rc<Facts>> {
        let place = self.place(path, false);
        if place.owner != Some(ModuleOrigin::Project) && place.paths.is_empty() {
            return None;
        }
        if let Some(read) = self.read.borrow().get(&place.file) {
            return read.clone();
        }
        let read = match project::read_file(path, self.version) {
            Read::Facts(facts) => Some(Rc::new(*facts)),
            _ => None,
        };
        self.read
            .borrow_mut()
            .insert(place.file.clone(), read.clone());
        read
    }

    /// The names of the modules `names` of a rule: each module's own, whatever path or link it is found
    /// through, under whichever root.
    pub(crate) fn asked(&self, names: &[String]) -> Asked {
        let mut asked = Asked::default();
        for name in names {
            asked.modules.insert(name.clone());
            asked.under.insert(format!("{name}."));
            for found in self.resolver.found_in_any(name) {
                asked.modules.extend(self.module(name, &found).names);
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
    pub(crate) fn find_named(&self, name: &str) -> Found {
        self.resolver.find_named(name, self.version)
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
    ) -> bool {
        let key = (names.to_vec(), first.to_owned());
        if let Some(settled) = self.settled.borrow().get(&key) {
            return *settled;
        }
        let settled = self.is_settled(names, first, declared);
        self.settled.borrow_mut().insert(key, settled);
        settled
    }

    fn is_settled(&self, names: &[String], first: &str, declared: &dyn Fn(&str) -> bool) -> bool {
        let suffixes: Vec<&str> = self.resolver.suffixes().chain([".pyi"]).collect();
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
                        project::importable_stems(folder, &suffixes)
                            .0
                            .contains(first)
                    })
            })
        };
        if !names.iter().all(elsewhere) {
            return false;
        }
        let (stems, whole) = self
            .stems
            .get_or_init(|| project::importable_stems(&self.root, &suffixes));
        *whole && !stems.contains(first)
    }
}

/// What tells a module from another: its name, and each file it is with whether what it is is known.
type Told = (String, BTreeSet<(PathBuf, bool)>);

impl Named {
    /// Whether the two name the same files, and nothing besides where the other does not.
    fn same(&self, other: &Named) -> bool {
        let key = |named: &Named| -> Vec<Vec<Told>> {
            let things = std::iter::once(&named.module).chain(&named.others);
            things.map(Thing::key).collect()
        };
        self.alone == other.alone && key(self) == key(other)
    }
}

impl Thing {
    /// What tells it from another: its names, the files they are, and whether each is known.
    fn key(&self) -> Vec<Told> {
        let of = |module: &Module| {
            let known = |place: &Rc<Place>| (place.file.clone(), place.behind.is_none());
            let files = module.places.iter().map(known);
            (module.name.clone(), files.collect())
        };
        match self {
            Thing::Module(module) => vec![of(module)],
            Thing::May { modules, .. } => modules.iter().map(of).collect(),
            Thing::Perhaps { name, .. } => vec![(format!("{name}?"), BTreeSet::new())],
            Thing::Unplaced { names, .. } => vec![(names.join(" "), BTreeSet::new())],
        }
    }
}
