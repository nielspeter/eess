//! TypeScript's ES module mode (`EsmMode`) under `node16` and `nodenext` (finding 5741), where
//! stock eess-ts's program asks for it. ts-morph makes its files with the compiler options in place
//! of TypeScript's source-file options, so no file has a module format (`impliedNodeFormat`): an
//! import is resolved in CommonJS mode whatever its file (`.mts`, a `"type": "module"` package), and
//! only an `import()` call in ES module mode, whose mode does not depend on its file
//! (`getEmitSyntaxForUsageLocationWorker`). In that mode no extension is added to a candidate and no
//! folder's `index` is tried (`loadModuleFromFile`, `loadNodeModuleFromDirectoryWorker`), but where
//! a package's `package.json` names a file of a package that is not an ES module package.
//!
//! In the other modes the resolver is asked first, and TypeScript's search of the packages after it
//! ([`first_pass`], bug 1252).
use std::path::Path;
use std::sync::Arc;

use oxc_resolver::{FileSystem, ResolverGeneric};
use serde_json::Value;

use super::classic::{self, Files, Kinds};
use super::exports::{Place, Walk};
use super::{Asking, as_written};

/// Declarations alone, no extension added: `resolveFromTypeRoot`'s pass.
const DECLARATIONS: Kinds = Kinds {
    typescript: false,
    declaration: true,
    javascript: false,
    json: false,
    adding: false,
};

/// The first pass of a package search: TypeScript's files and declarations, no extension added.
const TYPESCRIPT: Kinds = Kinds {
    typescript: true,
    declaration: true,
    javascript: false,
    json: false,
    adding: false,
};

/// The file `specifier`, imported by an `import()` call of a file in `dir`, resolves to under
/// `node16` or `nodenext` (`nodeModuleNameResolverWorker` in ES module mode, one pass of every
/// kind; `json`: `resolveJsonModule`), before the program decides what it takes of it: `paths`,
/// `baseUrl` or `rootDirs` where the resolver's tsconfig sets them; a relative name by its
/// extension alone, never a folder; a bare one by the `imports` of its package (`#…`), by its own
/// package's name, then in each `node_modules` from `dir` up, TypeScript's files and declarations
/// (with `@types`) before JavaScript, then in each of `typeRoots`. A package's `exports` and
/// `imports` are read under the conditions `import`, `types` and `node`. Each file is named by the
/// path it is found at, a type root's by its real path unless `takes_js.preserve_symlinks`
/// (`preserveSymlinks`); the resolution names an external library's file by its real path
/// (`super::named`, findings 6189 and 6192). With `allowJs` a package's own name is looked for in one pass
/// of every kind.
pub(super) fn resolve<Fs: FileSystem + 'static>(
    resolver: &ResolverGeneric<Fs>,
    dir: &Path,
    specifier: &str,
    json: bool,
    at: &Asking,
) -> Option<String> {
    let tsconfig = classic::tsconfig_of(resolver).ok()?;
    let esm = Esm::of(resolver, at);
    let name = specifier.replace('\\', "/");
    let folder = dir.to_string_lossy();
    let every = Kinds {
        typescript: true,
        declaration: true,
        javascript: true,
        json,
        adding: false,
    };
    if let Some(settled) = esm
        .files
        .settings(tsconfig.as_deref(), every, &folder, &name)
    {
        return settled;
    }
    if classic::is_relative_or_rooted(&name) {
        let candidate = classic::normalized(&classic::joined(&folder, &name));
        return esm.relative(every, &candidate);
    }
    let from = |dir: &Path, name: &str| resolve(resolver, dir, name, json, at);
    let modules = Modules {
        esm: &esm,
        conditions: conditions(resolver),
        module: &from,
    };
    if name.starts_with('#') {
        return modules.mapped(dir, &name, every);
    }
    let javascript = Kinds {
        typescript: false,
        declaration: false,
        javascript: true,
        json,
        adding: false,
    };
    let passes = own_passes(at.takes_js, &folder, [TYPESCRIPT, javascript], every);
    if let Some(own) = modules.self_named(dir, &name, &passes) {
        return Some(own);
    }
    if name.contains(':') {
        return None;
    }
    modules
        .nearest(dir, &name, TYPESCRIPT)
        .or_else(|| modules.nearest(dir, &name, javascript))
        .or_else(|| {
            let found = in_type_roots(&esm, at.takes_js.type_roots.as_deref()?, &name)?;
            Some(if at.takes_js.preserve_symlinks {
                found
            } else {
                classic::real(resolver, found)
            })
        })
}

/// The passes in which a package is asked for a name of its own (`loadModuleFromSelfNameReference`): with
/// `allowJs`, one of `every` kind for a file outside `node_modules`.
fn own_passes<const N: usize>(
    takes_js: &super::TakesJs,
    folder: &str,
    apart: [Kinds; N],
    every: Kinds,
) -> Vec<Kinds> {
    if takes_js.js && !folder.contains("/node_modules/") {
        vec![every]
    } else {
        apart.to_vec()
    }
}

/// What TypeScript's own pass finds for a bare name in CommonJS mode and under `bundler`, where the resolver
/// says too little: it takes the first condition that holds and asks no other (bug 1252, [`super::exports`]).
/// A `#` name is asked in one pass of every kind, any other for TypeScript's files and declarations: in the
/// package's own `exports`, then in each `node_modules` from `dir` up with its `@types`. `None` where the
/// tsconfig's `paths` or `baseUrl` lead the name to a file.
pub(super) fn first_pass<Fs: FileSystem + 'static>(
    resolver: &ResolverGeneric<Fs>,
    dir: &Path,
    specifier: &str,
    at: &Asking,
) -> Option<String> {
    let esm = Esm::of(resolver, at);
    let name = specifier.replace('\\', "/");
    let typescript = Kinds {
        adding: true,
        ..TYPESCRIPT
    };
    let every = Kinds {
        javascript: true,
        json: true,
        ..typescript
    };
    let tsconfig = classic::tsconfig_of(resolver).ok()?;
    let folder = dir.to_string_lossy();
    let settings = esm
        .files
        .settings(tsconfig.as_deref(), every, &folder, &name);
    if settings.flatten().is_some() {
        return None;
    }
    let from = |dir: &Path, name: &str| {
        first_pass(resolver, dir, name, at).or_else(|| as_written(resolver, dir, name).ok())
    };
    let modules = Modules {
        esm: &esm,
        conditions: resolver.options().condition_names.clone(),
        module: &from,
    };
    if name.starts_with('#') {
        return modules.mapped(dir, &name, every);
    }
    let passes = own_passes(at.takes_js, &folder, [typescript], every);
    let own = modules.self_named(dir, &name, &passes);
    if own.is_some() || name.contains(':') {
        return own;
    }
    modules.nearest(dir, &name, typescript)
}

/// The conditions a package's `exports` and `imports` are read under in ES module mode
/// (`getConditions`): the resolver's, the `require` its resolution implied (the last) read as
/// `import` (a `customConditions` that names `require` keeps it, finding 5765), with `types` and
/// `node`.
fn conditions<Fs: FileSystem + 'static>(resolver: &ResolverGeneric<Fs>) -> Vec<String> {
    let mut list: Vec<String> = resolver.options().condition_names.clone();
    if let Some(implied) = list.iter().rposition(|c| c == "require") {
        list.remove(implied);
    }
    for implied in ["import", "types", "node"] {
        if !list.iter().any(|c| c == implied) {
            list.push(implied.to_string());
        }
    }
    list
}

/// A bare name's search through packages.
struct Modules<'r, 't, Fs> {
    esm: &'r Esm<'t, Fs>,
    conditions: Vec<String>,
    /// What a package's `imports` give a bare target ([`Place::Module`]) from the package's folder.
    module: &'r dyn Fn(&Path, &str) -> Option<String>,
}

impl<Fs: FileSystem + 'static> Modules<'_, '_, Fs> {
    /// The package that `dir` is in: its folder and its `package.json` (`getPackageScopeForPath`).
    fn scope(&self, dir: &Path) -> Option<(String, Arc<Value>)> {
        dir.ancestors().find_map(|folder| {
            let folder = folder.to_string_lossy().into_owned();
            self.esm.package_json(&folder).map(|json| (folder, json))
        })
    }

    /// `loadModuleFromImports`: a `#` name by the `imports` of the package `dir` is in, found or
    /// not. One that leads to another `#` name has nothing, as in Node: TypeScript follows it, and has no
    /// end where a name leads to itself.
    fn mapped(&self, dir: &Path, name: &str, kinds: Kinds) -> Option<String> {
        if name == "#" || name.starts_with("#/") {
            return None;
        }
        let (scope, package) = self.scope(dir)?;
        let imports = package.get("imports")?.as_object()?;
        let found_at = |place: Place| match place {
            Place::File(path) => self.file_of(kinds, &scope, path),
            Place::Module(name) if name.starts_with('#') => None,
            Place::Module(name) => (self.module)(Path::new(&scope), name),
        };
        self.walk(&found_at).mapped(imports, name)
    }

    /// `loadModuleFromSelfNameReference`: where the package `dir` is in has `exports` and a
    /// `name` that `name` starts with, the file its `exports` give in the first of `passes` that finds
    /// one; `None` also where they give the name nothing: the search goes on (finding 5762).
    fn self_named(&self, dir: &Path, name: &str, passes: &[Kinds]) -> Option<String> {
        let (scope, package) = self.scope(dir)?;
        let exports = package.get("exports").filter(|json| truthy(Some(json)))?;
        let own = package.get("name").and_then(Value::as_str)?;
        let rest = name.strip_prefix(own)?;
        if !(rest.is_empty() || rest.starts_with('/')) {
            return None;
        }
        passes
            .iter()
            .find_map(|kinds| self.exported(*kinds, &scope, exports, rest))
    }

    /// `loadModuleFromNearestNodeModulesDirectoryWorker`, one pass: from `dir` up (a folder named
    /// `node_modules` skipped), the package in each folder's `node_modules`, then, where the pass
    /// takes declarations, its `@types` package.
    fn nearest(&self, dir: &Path, name: &str, kinds: Kinds) -> Option<String> {
        let folders = self.esm.at.door.package_folders(&dir.to_string_lossy());
        folders.iter().find_map(|modules| {
            self.package(kinds, name, modules).or_else(|| {
                if !kinds.declaration {
                    return None;
                }
                let types = format!("{modules}/@types");
                let declarations = Kinds {
                    adding: kinds.adding,
                    ..DECLARATIONS
                };
                self.package(declarations, &classic::mangled(name), &types)
            })
        })
    }

    /// `loadModuleFromSpecificNodeModulesDirectory`, in ES module mode, or where `kinds` add extensions in
    /// another.
    fn package(&self, kinds: Kinds, name: &str, modules: &str) -> Option<String> {
        let candidate = classic::normalized(&classic::joined(modules, name));
        let segments = if name.starts_with('@') { 2 } else { 1 };
        let (package, rest) = match name.match_indices('/').nth(segments - 1) {
            Some((at, _)) => (&name[..at], &name[at + 1..]),
            None => (name, ""),
        };
        let root = format!("{modules}/{package}");
        let at_candidate = self.esm.package_json(&candidate);
        if !rest.is_empty() && at_candidate.is_some() {
            let root_json = self.esm.package_json(&root);
            if !root_json.is_some_and(|json| json.get("exports").is_some()) {
                return self.esm.files.load(kinds, &candidate).or_else(|| {
                    self.esm
                        .directory(kinds, &candidate, at_candidate.as_deref())
                });
            }
        }
        let info = if rest.is_empty() {
            at_candidate
        } else {
            self.esm.package_json(&root)
        };
        if let Some(json) = &info
            && let Some(exports) = json.get("exports").filter(|exports| truthy(Some(exports)))
        {
            return self.exported(kinds, &root, exports, &name[package.len()..]);
        }
        let file = (kinds.adding || !rest.is_empty())
            .then(|| self.esm.files.load(kinds, &candidate))
            .flatten();
        let at_root = info.as_deref().filter(|_| rest.is_empty());
        let found = file.or_else(|| self.esm.directory(kinds, &candidate, at_root));
        found.or_else(|| {
            // A package with no `exports` is read by its `index.js` at last.
            let fallback = !kinds.adding
                && rest.is_empty()
                && info
                    .as_ref()
                    .is_some_and(|json| matches!(json.get("exports"), None | Some(Value::Null)));
            fallback
                .then(|| self.esm.files.load(kinds, &format!("{candidate}/index.js")))
                .flatten()
        })
    }

    /// `loadModuleFromExports`: the file that the `exports` of the package at `root` give `rest`, what
    /// stands behind the package's name (`/sub`, or nothing).
    fn exported(&self, kinds: Kinds, root: &str, exports: &Value, rest: &str) -> Option<String> {
        let found_at = |place: Place| match place {
            Place::File(path) => self.file_of(kinds, root, path),
            Place::Module(_) => None,
        };
        let subpath = match rest {
            "" | "/" => ".".to_string(),
            rest => format!(".{rest}"),
        };
        self.walk(&found_at).exports(exports, &subpath)
    }

    fn walk<'w>(&'w self, found_at: &'w dyn Fn(Place) -> Option<String>) -> Walk<'w> {
        Walk {
            conditions: &self.conditions,
            found_at,
        }
    }

    /// The file at `path`, as the `package.json` in `root` names it.
    fn file_of(&self, kinds: Kinds, root: &str, path: &str) -> Option<String> {
        let candidate = classic::normalized(&classic::joined(root, path));
        self.esm.field_file(kinds, &candidate)
    }
}

/// A `package.json` field JavaScript reads as true (`exports` set to something).
pub(super) fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Number(n)) => n.as_f64().is_some_and(|n| n != 0.0),
        Some(_) => true,
    }
}

/// The probes of one resolution in ES module mode.
struct Esm<'t, Fs> {
    files: Files<Fs>,
    /// Whose `texts` read a file of the resolver's file system (the disk, or the texts a host sent).
    at: &'t Asking<'t>,
}

impl<'t, Fs: FileSystem + 'static> Esm<'t, Fs> {
    fn of(resolver: &ResolverGeneric<Fs>, at: &'t Asking<'t>) -> Esm<'t, Fs> {
        Esm {
            files: Files::of(resolver),
            at,
        }
    }

    /// `getPackageJsonInfo`: the `package.json` in `folder`, where the resolver's file system has
    /// one, read as `readJson` reads it ([`super::package_json_as_typescript`]): one that is not
    /// JSON reads as `{}`.
    fn package_json(&self, folder: &str) -> Option<Arc<Value>> {
        let path = self
            .files
            .file(&format!("{}/package.json", folder.trim_end_matches('/')))?;
        let read = || {
            (self.at.texts)(&path)
                .and_then(|text| {
                    let text = super::package_json_as_typescript(&text).unwrap_or(text);
                    serde_json::from_str(&text).ok()
                })
                .unwrap_or_else(|| Value::Object(serde_json::Map::new()))
        };
        Some(self.at.door.package_json(&path, read))
    }

    /// `loadFileNameFromPackageJsonField`: a file a `package.json` names, as written where its
    /// extension is one `kinds` looks for, else with its extension replaced.
    fn field_file(&self, kinds: Kinds, file: &str) -> Option<String> {
        let typescript = [".ts", ".tsx", ".mts", ".cts"]
            .iter()
            .any(|e| file.ends_with(e));
        let declaration = [".d.ts", ".d.mts", ".d.cts"]
            .iter()
            .any(|e| file.ends_with(e));
        if (kinds.typescript && typescript) || (kinds.declaration && declaration) {
            return self.files.file(file);
        }
        self.files.load(
            Kinds {
                adding: false,
                ..kinds
            },
            file,
        )
    }

    /// `nodeLoadModuleByRelativeName` with no `package.json` read: the file, then, where an
    /// extension is added (not in ES module mode), the folder's `index`.
    fn relative(&self, kinds: Kinds, candidate: &str) -> Option<String> {
        if !candidate.ends_with('/')
            && let Some(found) = self.files.load(kinds, candidate)
        {
            return Some(found);
        }
        if !kinds.adding {
            return None;
        }
        self.directory(kinds, candidate, None)
    }

    /// `loadNodeModuleFromDirectoryWorker`: the file `package` (the folder's `package.json`) names
    /// in `typings` or `types` (where `kinds` takes declarations), else in `main`: as written, then
    /// as a relative name, in ES module mode only where the package is `"type": "module"`; then,
    /// not in ES module mode (`kinds.adding`), the folder's `index`.
    fn directory(&self, kinds: Kinds, candidate: &str, package: Option<&Value>) -> Option<String> {
        let field = |key: &str| {
            package
                .and_then(|p| p.get(key))
                .and_then(Value::as_str)
                .filter(|named| !named.is_empty())
        };
        let named = kinds
            .declaration
            .then(|| field("typings").or_else(|| field("types")))
            .flatten()
            .or_else(|| field("main"));
        if let Some(named) = named {
            let file = classic::normalized(&classic::joined(candidate, named));
            let module =
                package.and_then(|p| p.get("type")).and_then(Value::as_str) == Some("module");
            let declarations_only = kinds.declaration && !kinds.typescript && !kinds.javascript;
            let expanded = Kinds {
                typescript: kinds.typescript || declarations_only,
                adding: kinds.adding || !module,
                ..kinds
            };
            if let Some(found) = self
                .field_file(kinds, &file)
                .or_else(|| self.relative(expanded, &file))
            {
                return Some(found);
            }
        }
        if !kinds.adding {
            return None;
        }
        let index = format!("{}/index", candidate.trim_end_matches('/'));
        self.files.load(kinds, &index)
    }
}

/// `resolveFromTypeRoot` in ES module mode: a bare name in each type root, a declaration file by
/// the extension it is written with (`foo.js` is `foo.d.ts`, `foo` nothing), then a folder whose
/// `package.json` names its declarations (no `index`).
fn in_type_roots<Fs: FileSystem + 'static>(
    esm: &Esm<Fs>,
    roots: &[String],
    name: &str,
) -> Option<String> {
    roots.iter().find_map(|root| {
        let candidate = classic::in_type_root(root, name);
        esm.files.load(DECLARATIONS, &candidate).or_else(|| {
            let package = esm.package_json(&candidate);
            esm.directory(DECLARATIONS, &candidate, package.as_deref())
        })
    })
}
