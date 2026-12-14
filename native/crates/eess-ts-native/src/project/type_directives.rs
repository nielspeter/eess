//! The type reference directives a program reads, resolved as TypeScript 5.9 resolves them
//! (`resolveTypeReferenceDirective`, `getAutomaticTypeDirectiveNames`): a file's `/// <reference
//! types>` and the type packages the tsconfig reads without one (finding 3850). What decides the
//! loaded project is a file outside `node_modules`: a type root inside the project, or a relative
//! name. A form this reader cannot follow as the compiler does refuses the project by name.
use std::path::Path;

use serde_json::Value;

use crate::disk::Door;
use crate::tsconfig::{Config, absolute};

/// The extensions `removeFileExtension` takes off a name.
const REMOVED: [&str; 12] = [
    ".d.ts", ".d.mts", ".d.cts", ".mjs", ".mts", ".cjs", ".cts", ".ts", ".js", ".tsx", ".jsx",
    ".json",
];

/// The name TypeScript gives the file the automatic type directives are resolved from
/// (`inferredTypesContainingFile`).
const INFERRED: &str = "__inferred type names__.ts";

/// The type roots the program looks in (`getEffectiveTypeRoots`): `typeRoots`, else
/// `node_modules/@types` of the tsconfig's folder and of each folder above it.
fn type_roots(config: &Config) -> Vec<String> {
    if let Some(roots) = &config.type_roots {
        return roots.clone();
    }
    Path::new(&config.root)
        .ancestors()
        .map(|folder| absolute(folder, "node_modules/@types"))
        .collect()
}

/// `mangleScopedPackageName`: `@scope/name` is looked up under `@types` as `scope__name`.
fn mangled(name: &str) -> String {
    match name.strip_prefix('@') {
        Some(scoped) if scoped.contains('/') => scoped.replacen('/', "__", 1),
        _ => name.to_string(),
    }
}

/// `isExternalModuleNameRelative`: `./`, `../`, `.`, `..` or a rooted path.
fn relative(name: &str) -> bool {
    name.starts_with('/')
        || name == "."
        || name == ".."
        || name.starts_with("./")
        || name.starts_with("../")
}

fn in_node_modules(path: &str) -> bool {
    path.contains("/node_modules/")
}

/// How one directive is looked up: its name, the file it is resolved from, and whether that file
/// resolves it in ES module mode (where no extension is added to a candidate).
struct Lookup<'c> {
    name: &'c str,
    config: &'c Config,
    esm: bool,
    door: Door<'c>,
}

impl Lookup<'_> {
    fn refuse(&self, why: &str) -> String {
        format!(
            "the type reference `{}`: {why}, which this engine does not look up as TypeScript does (finding 3850)",
            self.name
        )
    }

    /// `loadModuleFromFile` for declarations: a name with an extension first by the declaration
    /// that extension implies (`loadModuleFromFileNoImplicitExtensions`), then, not in ES module
    /// mode, the candidate with `.d.ts` added.
    fn file(&self, candidate: &str) -> Option<String> {
        let exists = |file: String| self.door.is_file(Path::new(&file)).then_some(file);
        let base = candidate.rsplit('/').next().unwrap_or_default();
        if base.contains('.') {
            let extensionless = REMOVED
                .iter()
                .find_map(|e| candidate.strip_suffix(e))
                .or_else(|| candidate.rfind('.').map(|dot| &candidate[..dot]))
                .unwrap_or(candidate);
            let extension = &candidate[extensionless.len()..];
            let declaration = match extension {
                ".mjs" | ".mts" | ".d.mts" => Some(".d.mts".to_string()),
                ".cjs" | ".cts" | ".d.cts" => Some(".d.cts".to_string()),
                ".json" => Some(".d.json.ts".to_string()),
                ".tsx" | ".jsx" | ".ts" | ".d.ts" | ".js" => Some(".d.ts".to_string()),
                other
                    if ![".d.ts", ".d.mts", ".d.cts"]
                        .iter()
                        .any(|e| candidate.ends_with(e)) =>
                {
                    Some(format!(".d{other}.ts"))
                }
                _ => None,
            };
            if let Some(found) = declaration.and_then(|d| exists(format!("{extensionless}{d}"))) {
                return Some(found);
            }
        }
        if self.esm {
            return None;
        }
        exists(format!("{candidate}.d.ts"))
    }

    /// `loadNodeModuleFromDirectory` for declarations: the file the folder's `package.json`
    /// names in `typings` or `types`, else its `index.d.ts`.
    fn directory(&self, candidate: &str) -> Result<Option<String>, String> {
        if !self.door.is_dir(Path::new(candidate)) {
            return Ok(None);
        }
        let outside = !in_node_modules(candidate);
        let manifest = Path::new(candidate).join("package.json");
        if self.door.is_file(&manifest) {
            let read = self
                .door
                .read_to_string(&manifest)
                .ok()
                .and_then(|text| serde_json::from_str::<Value>(&text).ok());
            let Some(json) = read else {
                if outside {
                    return Err(self.refuse(&format!("{} cannot be read", manifest.display())));
                }
                return Ok(None);
            };
            if outside && json.get("typesVersions").is_some() {
                return Err(self.refuse(&format!("{} has `typesVersions`", manifest.display())));
            }
            let field = ["typings", "types"]
                .iter()
                .find_map(|key| json.get(*key).and_then(Value::as_str));
            if let Some(field) = field {
                let named = absolute(Path::new(candidate), field);
                let declared = [".d.ts", ".d.mts", ".d.cts"]
                    .iter()
                    .any(|e| named.ends_with(e));
                if declared && self.door.is_file(Path::new(&named)) {
                    return Ok(Some(named));
                }
                if outside {
                    return Err(self.refuse(&format!(
                        "{} names `{field}`, not a declaration file",
                        manifest.display()
                    )));
                }
            }
        }
        Ok(self.file(&format!("{candidate}/index")))
    }

    /// `primaryLookup`, then `secondaryLookup` from `containing`'s folder (not for the automatic
    /// directives of a tsconfig with `typeRoots`).
    fn resolve(&self, containing: &str) -> Result<Option<String>, String> {
        let custom = self.config.type_roots.is_some();
        for root in type_roots(self.config) {
            // A root that does not exist is looked into for nothing (`onlyRecordFailures`).
            if !self.door.is_dir(Path::new(&root)) {
                continue;
            }
            let name = if root.ends_with("/node_modules/@types") {
                mangled(self.name)
            } else {
                self.name.to_string()
            };
            let candidate = absolute(Path::new(&root), &name);
            if custom && let Some(found) = self.file(&candidate) {
                return Ok(Some(found));
            }
            if let Some(found) = self.directory(&candidate)? {
                return Ok(Some(found));
            }
        }
        if custom && containing.ends_with(INFERRED) {
            return Ok(None);
        }
        let folder = Path::new(containing).parent().unwrap_or(Path::new("/"));
        if relative(self.name) {
            let candidate = absolute(folder, self.name);
            if let Some(found) = self.file(&candidate) {
                return Ok(Some(found));
            }
            if self.esm {
                return Ok(None);
            }
            return self.directory(&candidate);
        }
        self.nearest_package(folder)
    }

    /// `loadModuleFromNearestNodeModulesDirectory`: the package in the nearest `node_modules`
    /// that has it, or its `@types`. Whatever it names lies in `node_modules`, where it does not
    /// change the project, unless the package is a link to a folder outside: refused.
    fn nearest_package(&self, folder: &Path) -> Result<Option<String>, String> {
        for up in folder.ancestors() {
            if up.file_name().is_some_and(|n| n == "node_modules") {
                continue;
            }
            let modules = up.join("node_modules");
            let found = [
                modules.join(self.name),
                modules.join(format!("{}.d.ts", self.name)),
                modules.join("@types").join(mangled(self.name)),
            ]
            .into_iter()
            .find(|p| self.door.exists(p));
            if let Some(found) = found {
                let real = self.door.canonicalize(&found).unwrap_or(found);
                let real = real.to_string_lossy();
                if in_node_modules(&real) {
                    return Ok(None);
                }
                return Err(self.refuse(&format!("it names a package linked from {real}")));
            }
        }
        Ok(None)
    }
}

/// A resolved file as the program holds it: its real path, unless `preserveSymlinks`.
fn real(config: &Config, found: String, door: Door) -> String {
    if config.preserve_symlinks {
        return found;
    }
    door.canonicalize(Path::new(&found))
        .map_or(found, |p| p.to_string_lossy().into_owned())
}

/// The file a `/// <reference types="name">` of `file` names, as the program finds it: in ES module
/// mode where its `resolution-mode` is `import` under `node16` or `nodenext`. A directive with none
/// takes its file's format (`getModeForFileReference`), and stock's ts-morph program gives no file
/// one, an `.mts` file or one of a `"type": "module"` package alike (finding 5741).
pub(super) fn referenced(
    config: &Config,
    file: &str,
    name: &str,
    mode: Option<&str>,
    door: Door,
) -> Result<Option<String>, String> {
    let esm = config.node_resolution && mode == Some("import");
    let lookup = Lookup {
        name,
        config,
        esm,
        door,
    };
    Ok(lookup.resolve(file)?.map(|found| real(config, found, door)))
}

/// The files of the automatic type directives (`getAutomaticTypeDirectiveNames`), in the order
/// the program reads them after the root files: each name of `types`, else each folder of each
/// type root that exists, not hidden and not marked `"typings": null`.
pub(super) fn automatic(config: &Config, door: Door) -> Result<Vec<String>, String> {
    let names: Vec<String> = match &config.types {
        Some(types) => types.clone(),
        None => {
            let mut names = Vec::new();
            for root in type_roots(config) {
                let Ok(entries) = door.read_dir(Path::new(&root)) else {
                    continue;
                };
                let mut folders: Vec<String> = entries
                    .iter()
                    .filter(|e| door.is_dir(e))
                    .filter_map(|e| Some(e.file_name()?.to_string_lossy().into_owned()))
                    .collect();
                folders.sort();
                for folder in folders {
                    let manifest = Path::new(&root).join(&folder).join("package.json");
                    let not_needed = door
                        .read_to_string(&manifest)
                        .ok()
                        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
                        .is_some_and(|json| json.get("typings") == Some(&Value::Null));
                    if !not_needed && !folder.starts_with('.') {
                        names.push(folder);
                    }
                }
            }
            names
        }
    };
    let containing = absolute(Path::new(&config.root), INFERRED);
    let mut files = Vec::new();
    for name in &names {
        let lookup = Lookup {
            name,
            config,
            esm: false,
            door,
        };
        if let Some(found) = lookup.resolve(&containing)? {
            let found = real(config, found, door);
            if !files.contains(&found) {
                files.push(found);
            }
        }
    }
    Ok(files)
}
