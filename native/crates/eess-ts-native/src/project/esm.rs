//! TypeScript's ES module mode (`EsmMode`) under `node16` and `nodenext` (finding 5741), where
//! stock eess-ts's program asks for it. ts-morph makes its files with the compiler options in place
//! of TypeScript's source-file options, so no file has a module format (`impliedNodeFormat`): an
//! import is resolved in CommonJS mode whatever its file (`.mts`, a `"type": "module"` package), and
//! only an `import()` call in ES module mode, whose mode does not depend on its file
//! (`getEmitSyntaxForUsageLocationWorker`). In that mode no extension is added to a candidate and no
//! folder's `index` is tried (`loadModuleFromFile`, `loadNodeModuleFromDirectoryWorker`), but where
//! a package's `package.json` names a file of a package that is not an ES module package.
use std::path::Path;

use oxc_resolver::{EnforceExtension, FileSystem, ResolveOptions, ResolverGeneric};
use serde_json::Value;

use super::as_written;
use super::classic::{self, Files, Kinds};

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
/// (with `@types`) before JavaScript, then in each of `type_roots`. A package's `exports` and
/// `imports` are read under the conditions `import`, `types` and `node`. Each file is named by the
/// path it is found at, a type root's by its real path unless `preserve_symlinks`
/// (`preserveSymlinks`); the resolution names an external library's file by its real path
/// (`super::named`, findings 6189 and 6192).
pub(super) fn resolve<Fs: FileSystem + 'static>(
    resolver: &ResolverGeneric<Fs>,
    dir: &Path,
    specifier: &str,
    json: bool,
    type_roots: Option<&[String]>,
    preserve_symlinks: bool,
    texts: super::Texts,
) -> Option<String> {
    let tsconfig = classic::tsconfig_of(resolver).ok()?;
    let esm = Esm::of(resolver, texts);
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
    let modules = Modules {
        esm: &esm,
        resolver,
        conditions: conditions(resolver),
    };
    if name.starts_with('#') {
        return modules.mapped(dir, &name);
    }
    if let Some(settled) = modules.self_named(dir, &name) {
        return settled;
    }
    if name.contains(':') {
        return None;
    }
    let javascript = Kinds {
        typescript: false,
        declaration: false,
        javascript: true,
        json,
        adding: false,
    };
    modules
        .nearest(dir, &name, TYPESCRIPT)
        .or_else(|| modules.nearest(dir, &name, javascript))
        .or_else(|| {
            let found = in_type_roots(&esm, type_roots?, &name)?;
            Some(if preserve_symlinks {
                found
            } else {
                classic::real(resolver, found)
            })
        })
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

/// Whether `path` is a file of a kind `kinds` looks for.
fn of_kind(kinds: Kinds, path: &str) -> bool {
    let declaration = [".d.ts", ".d.mts", ".d.cts"]
        .iter()
        .any(|e| path.ends_with(e));
    let typescript = !declaration
        && [".ts", ".tsx", ".mts", ".cts"]
            .iter()
            .any(|e| path.ends_with(e));
    let javascript = [".js", ".jsx", ".mjs", ".cjs"]
        .iter()
        .any(|e| path.ends_with(e));
    (kinds.declaration && declaration)
        || (kinds.typescript && typescript)
        || (kinds.javascript && javascript)
        || (kinds.json && path.ends_with(".json"))
}

/// The extensions a file a package's `exports` names is read with (`loadFileNameFromPackageJsonField`:
/// its extension replaced by each `kinds` looks for). A declaration is taken as it is named, and the
/// resolver knows it by its last extension: `index.d` with `.ts` is `index.d.ts` (bug 1251). What that finds
/// beside a declaration, [`of_kind`] leaves out.
fn replaced(kinds: Kinds) -> Vec<(String, Vec<String>)> {
    let pick = |items: &[(bool, &str)]| {
        items
            .iter()
            .filter(|(on, _)| *on)
            .map(|(_, e)| (*e).to_string())
            .collect::<Vec<_>>()
    };
    let (ts, dts, js) = (kinds.typescript, kinds.declaration, kinds.javascript);
    let common = pick(&[
        (ts, ".ts"),
        (ts, ".tsx"),
        (dts, ".d.ts"),
        (js, ".js"),
        (js, ".jsx"),
    ]);
    let named = |mut list: Vec<String>, extension: &str| {
        if dts && !ts {
            list.push(extension.to_string());
        }
        list
    };
    vec![
        (".js".into(), common.clone()),
        (".ts".into(), named(common, ".ts")),
        (
            ".jsx".into(),
            pick(&[
                (ts, ".tsx"),
                (ts, ".ts"),
                (dts, ".d.ts"),
                (js, ".jsx"),
                (js, ".js"),
            ]),
        ),
        (
            ".tsx".into(),
            pick(&[(ts, ".tsx"), (ts, ".ts"), (dts, ".d.ts")]),
        ),
        (
            ".mjs".into(),
            pick(&[(ts, ".mts"), (dts, ".d.mts"), (js, ".mjs")]),
        ),
        (
            ".mts".into(),
            named(pick(&[(ts, ".mts"), (dts, ".d.mts")]), ".mts"),
        ),
        (
            ".cjs".into(),
            pick(&[(ts, ".cts"), (dts, ".d.cts"), (js, ".cjs")]),
        ),
        (
            ".cts".into(),
            named(pick(&[(ts, ".cts"), (dts, ".d.cts")]), ".cts"),
        ),
        (".json".into(), pick(&[(kinds.json, ".json")])),
    ]
}

/// A bare name's search through packages in ES module mode.
struct Modules<'r, 't, Fs> {
    esm: &'r Esm<'t, Fs>,
    resolver: &'r ResolverGeneric<Fs>,
    conditions: Vec<String>,
}

impl<Fs: FileSystem + 'static> Modules<'_, '_, Fs> {
    /// The resolver's options read under [`conditions`], with no tsconfig.
    fn options(&self) -> ResolveOptions {
        ResolveOptions {
            condition_names: self.conditions.clone(),
            tsconfig: None,
            ..self.resolver.options().clone()
        }
    }

    /// `loadModuleFromImports`: a `#` name by the `imports` of the package `dir` is in, found or
    /// not.
    fn mapped(&self, dir: &Path, name: &str) -> Option<String> {
        let resolver = self.resolver.clone_with_options(self.options());
        as_written(&resolver, dir, name).ok()
    }

    /// `loadModuleFromSelfNameReference`: where the package `dir` is in has `exports` and a
    /// `name` that `name` starts with, the file its `exports` give; `None` where it has not, or
    /// where they give the name nothing: the search goes on (finding 5762).
    fn self_named(&self, dir: &Path, name: &str) -> Option<Option<String>> {
        let (scope, package) = dir.ancestors().find_map(|folder| {
            let folder = folder.to_string_lossy().into_owned();
            self.esm.package_json(&folder).map(|json| (folder, json))
        })?;
        if !truthy(package.get("exports")) {
            return None;
        }
        let own = package.get("name").and_then(Value::as_str)?;
        let rest = name.strip_prefix(own)?;
        if !(rest.is_empty() || rest.starts_with('/')) {
            return None;
        }
        self.mapped(dir, name)
            .filter(|path| {
                Path::new(path).starts_with(&scope)
                    && !path[scope.len()..].contains("/node_modules/")
            })
            .map(Some)
    }

    /// `loadModuleFromNearestNodeModulesDirectoryWorker`, one pass: from `dir` up (a folder named
    /// `node_modules` skipped), the package in each folder's `node_modules`, then, where the pass
    /// takes declarations, its `@types` package.
    fn nearest(&self, dir: &Path, name: &str, kinds: Kinds) -> Option<String> {
        dir.ancestors()
            .filter(|folder| folder.file_name().is_none_or(|n| n != "node_modules"))
            .find_map(|folder| {
                let modules = folder.join("node_modules").to_string_lossy().into_owned();
                self.package(kinds, name, &modules).or_else(|| {
                    if !kinds.declaration {
                        return None;
                    }
                    let types = format!("{modules}/@types");
                    self.package(DECLARATIONS, &classic::mangled(name), &types)
                })
            })
    }

    /// `loadModuleFromSpecificNodeModulesDirectory` in ES module mode.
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
                return self
                    .esm
                    .files
                    .load(kinds, &candidate)
                    .or_else(|| self.esm.directory(kinds, &candidate, at_candidate.as_ref()));
            }
        }
        let info = if rest.is_empty() {
            at_candidate
        } else {
            self.esm.package_json(&root)
        };
        if let Some(json) = &info
            && truthy(json.get("exports"))
        {
            return self.exported(kinds, modules, name);
        }
        let found = if rest.is_empty() {
            self.esm.directory(kinds, &candidate, info.as_ref())
        } else {
            self.esm.files.load(kinds, &candidate)
        };
        found.or_else(|| {
            // A package with no `exports` is read by its `index.js` at last.
            let fallback = rest.is_empty()
                && info
                    .as_ref()
                    .is_some_and(|json| matches!(json.get("exports"), None | Some(Value::Null)));
            fallback
                .then(|| self.esm.files.load(kinds, &format!("{candidate}/index.js")))
                .flatten()
        })
    }

    /// `loadModuleFromExports`: the file the package's `exports` give `name` in `modules`, read
    /// with `kinds`.
    fn exported(&self, kinds: Kinds, modules: &str, name: &str) -> Option<String> {
        let options = ResolveOptions {
            modules: vec![modules.to_string()],
            extensions: Vec::new(),
            extension_alias: replaced(kinds),
            enforce_extension: EnforceExtension::Enabled,
            main_fields: Vec::new(),
            main_files: Vec::new(),
            ..self.options()
        };
        // From the root, which no package scope names itself from (finding 5762).
        let from = Path::new(modules)
            .ancestors()
            .last()
            .unwrap_or(Path::new("/"));
        as_written(&self.resolver.clone_with_options(options), from, name)
            .ok()
            .filter(|path| of_kind(kinds, path))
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
    /// The text of a file of the resolver's file system (the disk, or the texts a host sent).
    texts: super::Texts<'t>,
}

impl<'t, Fs: FileSystem + 'static> Esm<'t, Fs> {
    fn of(resolver: &ResolverGeneric<Fs>, texts: super::Texts<'t>) -> Esm<'t, Fs> {
        Esm {
            files: Files::of(resolver),
            texts,
        }
    }

    /// `getPackageJsonInfo`: the `package.json` in `folder`, where the resolver's file system has
    /// one, read as `readJson` reads it ([`super::package_json_as_typescript`]): one that is not
    /// JSON reads as `{}`.
    fn package_json(&self, folder: &str) -> Option<Value> {
        let path = self
            .files
            .file(&format!("{}/package.json", folder.trim_end_matches('/')))?;
        let read = (self.texts)(&path).and_then(|text| {
            let text = super::package_json_as_typescript(&text).unwrap_or(text);
            serde_json::from_str::<Value>(&text).ok()
        });
        Some(read.unwrap_or_else(|| Value::Object(serde_json::Map::new())))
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
            esm.directory(DECLARATIONS, &candidate, package.as_ref())
        })
    })
}
