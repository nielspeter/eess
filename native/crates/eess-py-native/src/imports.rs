//! What a module's imports name, and what `notImport` and `onlyImport` say of each (plan 0686, tasks
//! 36 and 37; spike 0695 points 7, 8 and 11). An import names the module it resolves to and, for
//! `from m import x`, its submodule `m.x` where there is one; never the parents it runs. A file has one
//! identity, its real path: an import that reaches the project through a link names the file the walk
//! read. What eess-py cannot place (an import that resolves to nothing, one it declines, one reached
//! through a link to a file the walk did not read, one made by a call when it runs) is a cause where
//! the condition needs to know, never an import that passes.
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use eess_kernel::glob::Glob;

use crate::facts::{Facts, Import, ImportKind};
use crate::globs;
use crate::names::{self, Names};
use crate::project::{self, Project};
use crate::resolve::{Found, ImportResolution, ModuleOrigin, Resolver};
use crate::targets::Target;

/// What a condition says of one import, or of one call that imports.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Said {
    pub line: usize,
    pub message: String,
    /// Whether the condition cannot judge it, rather than finds it wrong.
    pub cause: bool,
}

/// What is wrong with a target of the rule, whatever the modules import.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Fault {
    /// The target names nothing, so the condition can never find what it was written for.
    Dead { message: String, fix: String },
    /// `.expectMissing()` declares a name that has a module.
    Expired(String),
    /// Whether the target names anything is not known.
    Open(String),
}

/// Strong Kleene's three values: whether a target names what an import names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Named {
    Yes,
    No,
    Unknown,
}

/// Where a found module's files lie in the project.
#[derive(Clone, Debug, Default)]
struct Place {
    /// Their paths from the project's root: the walk's own file where a link reaches one, a folder
    /// for a namespace package's portion.
    paths: Vec<String>,
    /// A path that reaches, through a link, what the walk does not read.
    behind: Option<String>,
}

/// A target as it is compared: its globs read, its names with the others the same modules have.
enum Asked {
    Files(Vec<Glob>),
    Modules(BTreeSet<String>),
    Origin(ModuleOrigin),
}

/// Whether the module `name` is one of `asked`, or lies under one, part by part.
fn under(name: &str, asked: &BTreeSet<String>) -> bool {
    asked.iter().any(|asked| {
        name.strip_prefix(asked.as_str())
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
    })
}

/// An import as it is written, one name of it: `from .a import b as c`.
fn statement(import: &Import) -> String {
    let module = import.module.as_deref().unwrap_or_default();
    let renamed = import
        .asname
        .as_ref()
        .map_or_else(String::new, |asname| format!(" as {asname}"));
    let lazy = if import.lazy { "lazy " } else { "" };
    match (import.kind, &import.name) {
        (ImportKind::From, Some(name)) => {
            let dots = ".".repeat(usize::try_from(import.level).unwrap_or_default());
            format!("{lazy}from {dots}{module} import {name}{renamed}")
        }
        _ => format!("{lazy}import {module}{renamed}"),
    }
}

/// The reads of the module that import another by name when they run: `importlib.import_module` and
/// `__import__`, called or handed on, whatever they are imported as. Each is a cause: no import
/// statement says which module it names.
fn dynamic(file: &Path, module: Option<&str>, facts: &Facts, resolver: &Resolver) -> Vec<Said> {
    let asked = [
        "importlib.import_module".to_owned(),
        "__import__".to_owned(),
    ];
    facts
        .references
        .iter()
        .filter(|read| {
            // Only an import, a `*` import or no binding at all can give either name.
            (read.resolved.qualified.is_some() || read.resolved.declined.is_some())
                && names::candidates(read, facts, file, module, resolver).names_one_of(&asked)
                    != Names::No
        })
        .map(|read| Said {
            line: read.line,
            message: format!(
                "what `{}` imports is not known: it imports a module by name when it runs; write an import statement, or leave this module out of the rule",
                read.name
            ),
            cause: true,
        })
        .collect()
}

/// One module an import names.
#[derive(Debug)]
enum Thing {
    Module {
        name: String,
        /// Every name the project's roots and links give it, `name` among them.
        names: BTreeSet<String>,
        origin: Option<ModuleOrigin>,
        place: Place,
    },
    /// What `from m import x` may name beside `m`, a module that is found: its submodule `m.x`, which no
    /// folder holds, where `m` sets its own `__path__`; or only an attribute of `m`. It comes from where
    /// `m` does.
    Perhaps {
        name: String,
        origin: Option<ModuleOrigin>,
        why: String,
    },
    /// A module that cannot be placed: the names it would have (`m` and, for `from m import x`,
    /// `m.x`), and why.
    Unplaced { names: Vec<String>, why: String },
}

/// One import and what it names.
struct Imported<'f> {
    import: &'f Import,
    things: Vec<Thing>,
}

impl Imported<'_> {
    /// Whether the code handles its absence (`try: … except ImportError`).
    fn optional(&self) -> bool {
        self.import.context.try_import_error
    }
}

/// The modules of one project, as its imports and its rules name them.
pub(crate) struct Modules<'p> {
    project: &'p Project,
    resolver: &'p Resolver,
    /// The project's root, as the request spells it and with its links followed.
    root: PathBuf,
    real_root: PathBuf,
    /// The Python files the walk kept, and each folder that holds one.
    walked: BTreeSet<&'p str>,
    /// Where each found path lies, as the project's own or as another's.
    places: RefCell<BTreeMap<(PathBuf, bool), Place>>,
}

impl<'p> Modules<'p> {
    pub(crate) fn new(project: &'p Project, resolver: &'p Resolver) -> Self {
        let root = project::normal(&project.root_path);
        let mut walked = BTreeSet::new();
        for file in &project.files {
            let mut path = file.path.as_str();
            walked.insert(path);
            while let Some((folder, _)) = path.rsplit_once('/') {
                walked.insert(folder);
                path = folder;
            }
        }
        Modules {
            real_root: std::fs::canonicalize(&root).unwrap_or_else(|_| root.clone()),
            project,
            resolver,
            root,
            walked,
            places: RefCell::new(BTreeMap::new()),
        }
    }

    /// Where `path`, a module's file or a portion's folder, lies in the project.
    fn place_of(&self, path: &Path, origin: Option<ModuleOrigin>) -> Place {
        let own = origin == Some(ModuleOrigin::Project);
        let key = (path.to_path_buf(), own);
        if let Some(place) = self.places.borrow().get(&key) {
            return place.clone();
        }
        let place = self.placed(path, own);
        self.places.borrow_mut().insert(key, place.clone());
        place
    }

    fn placed(&self, path: &Path, own: bool) -> Place {
        let from = |path: &Path, root: &Path| {
            path.strip_prefix(root).ok().map(|relative| {
                let parts: Vec<String> = relative
                    .components()
                    .map(|part| part.as_os_str().to_string_lossy().into_owned())
                    .collect();
                parts.join("/")
            })
        };
        let written = from(&project::normal(path), &self.root);
        let real = std::fs::canonicalize(path)
            .ok()
            .and_then(|path| from(&path, &self.real_root));
        let is_walked = |path: &Option<String>| {
            path.as_deref()
                .filter(|path| self.walked.contains(path))
                .map(str::to_owned)
        };
        // The file as the import reaches it, where the walk read that path too (a link to a file is
        // read as a file of its own), and the file it is.
        let mut paths: Vec<String> = is_walked(&written).into_iter().collect();
        if let Some(real) = is_walked(&real)
            && !paths.contains(&real)
        {
            paths.push(real);
        }
        if !paths.is_empty() {
            return Place {
                paths,
                behind: None,
            };
        }
        // Not walked: what the interpreter's path holds is no file of the project, and a file of the
        // project that the walk left out is where it is written, but behind a link.
        match written {
            Some(written) if own => {
                if real.as_ref() == Some(&written) {
                    Place {
                        paths: vec![written],
                        behind: None,
                    }
                } else {
                    Place {
                        paths: Vec::new(),
                        behind: Some(written),
                    }
                }
            }
            _ => Place::default(),
        }
    }

    /// Where `found` lies, and every name its files have from the project's roots.
    fn located(
        &self,
        name: &str,
        found: &Found,
        origin: Option<ModuleOrigin>,
    ) -> (Place, BTreeSet<String>) {
        let mut place = Place::default();
        let mut names = BTreeSet::from([name.to_owned()]);
        let (files, is_folder): (Vec<&PathBuf>, bool) = match found {
            Found::File { path, .. } => (vec![path], false),
            Found::Namespace { portions } => (portions.iter().collect(), true),
            _ => (Vec::new(), false),
        };
        for file in files {
            let at = self.place_of(file, origin);
            for path in &at.paths {
                let path = self.root.join(path);
                // A folder's module is the one its `__init__` would be.
                let module = if is_folder {
                    path.join("__init__.py")
                } else {
                    path
                };
                names.extend(self.resolver.modules_of(&module));
            }
            place.paths.extend(at.paths);
            place.behind = place.behind.or(at.behind);
        }
        (place, names)
    }

    fn thing(&self, resolution: &ImportResolution, submodule: Option<&str>) -> Thing {
        let Some(name) = &resolution.module else {
            return Thing::Unplaced {
                names: Vec::new(),
                why: "it goes past the top-level package, or its file is no module of a root; write the module's full name"
                    .to_owned(),
            };
        };
        let names = || {
            std::iter::once(name.clone())
                .chain(submodule.map(|submodule| format!("{name}.{submodule}")))
                .collect()
        };
        match &resolution.found {
            Found::NotFound => Thing::Unplaced {
                names: names(),
                why: format!(
                    "no root and no folder of the environment's path holds `{name}`; correct the name, install it where the rules run, or give the root that holds it"
                ),
            },
            Found::Declined { reason, by } => Thing::Unplaced {
                names: names(),
                why: reason.why(name, by),
            },
            found => {
                let (place, names) = self.located(name, found, resolution.origin);
                Thing::Module {
                    name: name.clone(),
                    names,
                    origin: resolution.origin,
                    place,
                }
            }
        }
    }

    /// What `import`, in the file at `file`, names.
    fn things(&self, file: &Path, import: &Import) -> Vec<Thing> {
        let name = import.name.as_deref().filter(|name| *name != "*");
        let resolution =
            self.resolver
                .resolve_import(file, import.level, import.module.as_deref(), name);
        let mut things = vec![self.thing(&resolution, name)];
        if let Some(submodule) = &resolution.submodule {
            things.push(match (&submodule.found, &submodule.module) {
                (Found::Declined { reason, by }, Some(name)) => Thing::Perhaps {
                    name: name.clone(),
                    origin: resolution.origin,
                    why: reason.why(name, by),
                },
                _ => self.thing(submodule, None),
            });
        }
        things
    }

    /// What each target of `targets` that names nothing says (spike 0695, point 7): a `files` glob that
    /// matches no file the walk kept, a `modulesNamed` name no module has, but for one `missing`
    /// declares, and a `missing` name that has one after all. A name eess-py declines is a cause: it
    /// may be misspelt, and only the caller can say it is meant.
    pub(crate) fn faults<'t>(
        &self,
        targets: impl Iterator<Item = &'t Target>,
        missing: &BTreeSet<&String>,
    ) -> Result<Vec<Fault>, String> {
        let mut faults = Vec::new();
        for target in targets {
            match target {
                Target::Files(globs) => {
                    for glob in globs {
                        if globs::may_match_unread(glob, self.project)? {
                            faults.push(Fault::Open(format!(
                                "what the target files('{glob}') names is not known: it may name a file in a folder that cannot be read"
                            )));
                            continue;
                        }
                        if let Some(why) = globs::names_nothing(glob, self.project)? {
                            faults.push(Fault::Dead {
                                message: format!("files('{glob}') names no file: {why}"),
                                fix: "Correct the glob.".to_owned(),
                            });
                        }
                    }
                }
                Target::ModulesNamed(names) => {
                    faults.extend(names.iter().filter_map(|name| self.fault(name, missing)));
                }
                Target::Stdlib | Target::ThirdParty => {}
            }
        }
        Ok(faults)
    }

    /// What is wrong with the `modulesNamed` name `name`, if anything.
    fn fault(&self, name: &String, missing: &BTreeSet<&String>) -> Option<Fault> {
        match (self.resolver.find(name), missing.contains(name)) {
            (Found::NotFound | Found::Declined { .. }, true) => None,
            (Found::NotFound, false) => Some(Fault::Dead {
                message: format!(
                    "modulesNamed('{name}') names no module: no root and no folder of the environment's path holds `{name}`"
                ),
                fix: format!(
                    "Correct the name; where no environment is meant to hold it, declare it with .expectMissing('{name}')."
                ),
            }),
            (Found::Declined { reason, by }, false) => Some(Fault::Open(format!(
                "whether the target modulesNamed('{name}') names a module is not known: {}, or declare it with .expectMissing('{name}')",
                reason.why(name, &by)
            ))),
            (_, false) => None,
            (found, true) => Some(Fault::Expired(format!(
                ".expectMissing('{name}') has expired: `{name}` is {}. Remove the declaration.",
                self.resolved_to(&found)
            ))),
        }
    }

    /// What a found module is, as an expired declaration names it.
    fn resolved_to(&self, found: &Found) -> String {
        // From the working directory, where the folder of the environment's path lies under it.
        let shown = |path: &Path| {
            let path = project::normal(path);
            let shown = path.strip_prefix(&self.project.cwd).unwrap_or(&path);
            shown.display().to_string()
        };
        match found {
            Found::File { path, .. } => format!("`{}`", shown(path)),
            Found::Namespace { portions } => portions
                .iter()
                .map(|path| format!("`{}`", shown(path)))
                .collect::<Vec<_>>()
                .join(" and "),
            _ => "the standard library's".to_owned(),
        }
    }

    /// The names a `modulesNamed` name has: itself, and where it is reached through a link or under
    /// another root, the names of the files it is.
    fn names_of(&self, name: &str) -> BTreeSet<String> {
        let resolution = self
            .resolver
            .resolve_import(&self.root, 0, Some(name), None);
        self.located(name, &resolution.found, resolution.origin).1
    }

    /// Whether `target` names `thing`. `every`: all a namespace package's portions must be among a
    /// target's files, not one of them; `optional`: the import is one the code handles the absence of.
    fn named(&self, target: &Asked, thing: &Thing, every: bool, optional: bool) -> Named {
        let of = |named: bool| if named { Named::Yes } else { Named::No };
        match thing {
            Thing::Module {
                names,
                origin,
                place,
                ..
            } => {
                let named = match target {
                    Asked::Files(globs) => {
                        let matched = |path: &String| globs.iter().any(|glob| glob.is_match(path));
                        if every {
                            !place.paths.is_empty() && place.paths.iter().all(matched)
                        } else {
                            place.paths.iter().any(matched)
                        }
                    }
                    Asked::Modules(asked) => names.iter().any(|name| under(name, asked)),
                    // What the walk read is the project's, whichever path the interpreter found it by.
                    Asked::Origin(asked) => {
                        return of(*origin == Some(*asked) && place.paths.is_empty());
                    }
                };
                // What lies behind the link is a file of some name, and of some path.
                match (named, &place.behind) {
                    (true, Some(_)) if every && matches!(target, Asked::Files(_)) => Named::Unknown,
                    (true, _) => Named::Yes,
                    (false, Some(_)) => Named::Unknown,
                    (false, None) => Named::No,
                }
            }
            Thing::Perhaps { name, origin, .. } => match target {
                // Allowed whichever it is, as an attribute is of a module the name lies under.
                Asked::Modules(asked) if under(name, asked) && every => Named::Yes,
                Asked::Modules(asked) if under(name, asked) => Named::Unknown,
                Asked::Files(_) if *origin == Some(ModuleOrigin::Project) => Named::Unknown,
                Asked::Origin(asked) => of(*origin == Some(*asked)),
                Asked::Modules(_) | Asked::Files(_) => Named::No,
            },
            Thing::Unplaced { names, .. } => match target {
                Asked::Modules(asked) if names.first().is_some_and(|name| under(name, asked)) => {
                    Named::Yes
                }
                // An import the code handles the absence of names the module it names: its name
                // answers, but for the submodule `x` may be, and nothing else does.
                Asked::Modules(asked)
                    if optional
                        && !names.is_empty()
                        && !names.iter().any(|name| under(name, asked)) =>
                {
                    Named::No
                }
                Asked::Origin(ModuleOrigin::Stdlib) if optional => Named::No,
                _ => Named::Unknown,
            },
        }
    }

    /// The module the file at `path` is, by the longest root that holds it.
    pub(crate) fn module_of(&self, path: &Path) -> Option<String> {
        self.resolver.module_of(path).map(|(module, _)| module)
    }

    /// What `notImport` (`only` false) or `onlyImport` says of the imports of the module `facts`, read
    /// at `file`.
    pub(crate) fn judge(
        &self,
        only: bool,
        targets: &[Target],
        file: &Path,
        facts: &Facts,
    ) -> Result<Vec<Said>, String> {
        let asked: Vec<(Asked, &Target)> = targets
            .iter()
            .map(|target| Ok((self.asked(target)?, target)))
            .collect::<Result<_, String>>()?;
        let mut said = Vec::new();
        for import in &facts.imports {
            // `from __future__ import …` tells the compiler how to read the file: no dependency.
            if import.level == 0 && import.module.as_deref() == Some("__future__") {
                continue;
            }
            let named = Imported {
                import,
                things: self.things(file, import),
            };
            said.extend(if only {
                self.allowed(&asked, &named)
            } else {
                self.forbidden(&asked, &named)
            });
        }
        let module = self.module_of(file);
        said.extend(dynamic(file, module.as_deref(), facts, self.resolver));
        Ok(said)
    }

    /// `notImport`: an import that names a module some target names, the submodule before the module
    /// it is imported from; or why that is not known.
    fn forbidden(&self, asked: &[(Asked, &Target)], imported: &Imported<'_>) -> Option<Said> {
        let mut open = None;
        for thing in imported.things.iter().rev() {
            for (target, written) in asked {
                match self.named(target, thing, false, imported.optional()) {
                    Named::Yes => {
                        return Some(Said {
                            line: imported.import.line,
                            message: format!(
                                "`{}` imports {}, which the rule forbids: {}",
                                statement(imported.import),
                                self.shown(thing),
                                written.describe()
                            ),
                            cause: false,
                        });
                    }
                    Named::Unknown => open = open.or(Some(thing)),
                    Named::No => {}
                }
            }
        }
        open.map(|thing| self.cause(imported.import, thing))
    }

    /// `onlyImport`: an import that names a module no target names, or why that is not known.
    fn allowed(&self, asked: &[(Asked, &Target)], imported: &Imported<'_>) -> Option<Said> {
        let import = imported.import;
        let mut open = None;
        for thing in &imported.things {
            let answers: Vec<Named> = asked
                .iter()
                .map(|(target, _)| self.named(target, thing, true, imported.optional()))
                .collect();
            // An import that resolves to nothing is broken whatever it would name, so a name that is
            // allowed does not settle it, but for one the code handles the absence of.
            let broken = matches!(thing, Thing::Unplaced { .. }) && !imported.optional();
            if answers.contains(&Named::Yes) && !broken {
                continue;
            }
            if broken || answers.contains(&Named::Unknown) {
                open = open.or(Some(thing));
                continue;
            }
            let targets: Vec<String> = asked.iter().map(|(_, target)| target.describe()).collect();
            return Some(Said {
                line: import.line,
                message: format!(
                    "`{}` imports {}, which is none of what the rule allows: {}",
                    statement(import),
                    self.shown(thing),
                    targets.join(" or ")
                ),
                cause: false,
            });
        }
        open.map(|thing| self.cause(import, thing))
    }

    /// A module an import names, with the project's file it is, where it is one.
    fn shown(&self, thing: &Thing) -> String {
        match thing {
            Thing::Module { name, place, .. } => match place.paths.first() {
                Some(path) => format!(
                    "`{name}` (`{}`)",
                    project::from_cwd(&self.project.root, path)
                ),
                None => format!("`{name}`"),
            },
            Thing::Perhaps { name, .. } => format!("`{name}`"),
            Thing::Unplaced { names, .. } => {
                format!("`{}`", names.first().map_or("", String::as_str))
            }
        }
    }

    fn cause(&self, import: &Import, thing: &Thing) -> Said {
        let why = match thing {
            Thing::Perhaps { why, .. } | Thing::Unplaced { why, .. } => why.clone(),
            Thing::Module { name, place, .. } => format!(
                "`{name}` is `{}`, reached through a link to what the walk does not read; set project(root=…) to a folder that holds both",
                project::from_cwd(
                    &self.project.root,
                    place.behind.as_deref().unwrap_or_default()
                )
            ),
        };
        Said {
            line: import.line,
            message: format!("what `{}` imports is not known: {why}", statement(import)),
            cause: true,
        }
    }

    fn asked(&self, target: &Target) -> Result<Asked, String> {
        Ok(match target {
            Target::Files(globs) => Asked::Files(
                globs
                    .iter()
                    .map(|glob| Glob::new(glob, false))
                    .collect::<Result<_, _>>()?,
            ),
            Target::ModulesNamed(names) => {
                Asked::Modules(names.iter().flat_map(|name| self.names_of(name)).collect())
            }
            Target::Stdlib => Asked::Origin(ModuleOrigin::Stdlib),
            Target::ThirdParty => Asked::Origin(ModuleOrigin::ThirdParty),
        })
    }
}
