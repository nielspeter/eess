//! TypeScript's `classic` module resolution (`classicNameResolver`, finding 5683): what a project
//! resolves with where `moduleResolution` is `classic`, or unset with a `module` that is none of
//! CommonJS, the `node*` kinds and `preserve` (`getEmitModuleResolutionKind`).
//!
//! Two passes, TypeScript's own files and declarations first, then JavaScript (and JSON with
//! `resolveJsonModule`). Each pass tries the tsconfig's `paths` (a name they match is looked for
//! there alone), else `baseUrl` for a bare name; then a relative name (or a rooted one) is the file
//! beside the importer, and a bare one the file of that name in the importer's folder or the
//! nearest ancestor that has one, then, in the first pass, a package under a `node_modules/@types`,
//! then in each of `typeRoots` (finding 5700). A name is only ever a file: no folder's `index`, no
//! package's `main` outside `@types` and the type roots.
use std::path::{Path, PathBuf};

use oxc_resolver::{FileSystem, ResolveOptions, ResolverGeneric, TsConfig, TsconfigDiscovery};

use super::as_written;

/// Which files a pass looks for (`Extensions`), and whether an extension is added to a name
/// (`adding`: not in ES module mode, `EsmMode`, finding 5741).
#[derive(Clone, Copy)]
pub(super) struct Kinds {
    pub(super) typescript: bool,
    pub(super) declaration: bool,
    pub(super) javascript: bool,
    pub(super) json: bool,
    pub(super) adding: bool,
}

/// The first pass: TypeScript's own files and declarations.
pub(super) const TYPESCRIPT: Kinds = Kinds {
    typescript: true,
    declaration: true,
    javascript: false,
    json: false,
    adding: true,
};

/// The file `specifier`, imported from a file in `dir`, resolves to under `classic`, as the
/// compiler names it; `json`: `resolveJsonModule`; `type_roots`: `typeRoots`, each an absolute
/// folder, where the options name them. Where `resolver` was given a tsconfig, its `paths`,
/// `baseUrl` and `rootDirs` apply; one it cannot load gives no file, as every resolution through it
/// fails.
pub(super) fn resolve<Fs: FileSystem + 'static>(
    resolver: &ResolverGeneric<Fs>,
    dir: &Path,
    specifier: &str,
    json: bool,
    type_roots: Option<&[String]>,
) -> Option<String> {
    let tsconfig = tsconfig_of(resolver).ok()?;
    let files = Files::of(resolver);
    let javascript = Kinds {
        typescript: false,
        declaration: false,
        javascript: true,
        json,
        adding: true,
    };
    let dir = dir.to_string_lossy();
    let name = specifier.replace('\\', "/");
    [TYPESCRIPT, javascript].into_iter().find_map(|kinds| {
        files
            .pass(resolver, tsconfig.as_deref(), kinds, &dir, &name)
            .or_else(|| {
                if !kinds.declaration || is_relative_or_rooted(&name) {
                    return None;
                }
                files.in_type_roots(resolver, type_roots?, &name)
            })
    })
}

/// The tsconfig `resolver` applies (`Ok(None)`: none); `Err` where it cannot load it, which fails
/// every resolution through it.
pub(super) fn tsconfig_of<Fs: FileSystem + 'static>(
    resolver: &ResolverGeneric<Fs>,
) -> Result<Option<std::sync::Arc<TsConfig>>, oxc_resolver::ResolveError> {
    match &resolver.options().tsconfig {
        Some(TsconfigDiscovery::Manual(options)) => {
            resolver.resolve_tsconfig(&options.config_file).map(Some)
        }
        _ => Ok(None),
    }
}

/// `loadModuleFromFile`'s first pass for a relative or rooted name whose extension TypeScript does
/// not know (`./style.css`), under the resolutions the resolver answers otherwise (finding 6055):
/// `Some` where it settles the answer. A declaration of that extension (`style.d.css.ts`) is the
/// answer before any file with an extension added (`style.css.d.ts`); a file with one added is,
/// where the name is itself a file (TypeScript never takes `style.css`, where the resolver stops at
/// it). Elsewhere the resolver's answer stands.
pub(super) fn of_other_extension<Fs: FileSystem + 'static>(
    resolver: &ResolverGeneric<Fs>,
    dir: &Path,
    specifier: &str,
) -> Option<Option<String>> {
    let name = specifier.replace('\\', "/");
    if !is_relative_or_rooted(&name) || name.ends_with('/') {
        return None;
    }
    let candidate = normalized(&joined(&dir.to_string_lossy(), &name));
    let base = base_name(&candidate);
    if !base.contains('.') || removed_extension(&candidate).is_some() {
        return None;
    }
    let files = Files::of(resolver);
    let found = files.load(TYPESCRIPT, &candidate)?;
    let at = candidate.rfind('.')?;
    let declared = found == format!("{}.d{}.ts", &candidate[..at], &candidate[at..]);
    (declared || files.file(&candidate).is_some()).then_some(Some(found))
}

/// Options that find a file by its exact path and nothing else: no extension added, no folder's
/// index or package, no alias, and the path kept as written (the compiler realpaths only what a
/// package search finds).
fn exact_options() -> ResolveOptions {
    ResolveOptions {
        extensions: Vec::new(),
        extension_alias: Vec::new(),
        main_fields: Vec::new(),
        main_files: Vec::new(),
        exports_fields: Vec::new(),
        imports_fields: Vec::new(),
        condition_names: Vec::new(),
        symlinks: false,
        tsconfig: None,
        ..ResolveOptions::default()
    }
}

/// A package under `node_modules/@types` as `loadModuleFromSpecificNodeModulesDirectory` reads it
/// for declarations, with no resolution feature (no `exports`): the file with `.d.ts`, else the
/// folder's `typings`, `types` or `main` (a JavaScript name read as its declaration), else its
/// `index.d.ts`.
fn types_options() -> ResolveOptions {
    let list = |items: &[&str]| items.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
    ResolveOptions {
        extensions: list(&[".d.ts"]),
        extension_alias: vec![
            (".js".into(), list(&[".d.ts"])),
            (".jsx".into(), list(&[".d.ts"])),
            (".mjs".into(), list(&[".d.mts"])),
            (".cjs".into(), list(&[".d.cts"])),
        ],
        main_fields: list(&["typings", "types", "main"]),
        main_files: list(&["index"]),
        exports_fields: Vec::new(),
        imports_fields: Vec::new(),
        condition_names: Vec::new(),
        // The path as found; the resolution takes the real path where the compiler does
        // (`super::named`, findings 6189 and 6192).
        symlinks: false,
        tsconfig: None,
        ..ResolveOptions::default()
    }
}

/// The real path of the file at `path`, through `resolver`'s file system and cache (`realPath`:
/// what the compiler names an external library's file by, findings 6189 and 6192), the path itself
/// where it has none.
pub(super) fn real<Fs: FileSystem + 'static>(
    resolver: &ResolverGeneric<Fs>,
    path: String,
) -> String {
    let resolver = resolver.clone_with_options(ResolveOptions {
        symlinks: true,
        ..exact_options()
    });
    as_written(&resolver, Path::new("/"), &path).unwrap_or(path)
}

/// The paths of one resolution, probed through the resolver's file system.
pub(super) struct Files<Fs> {
    exact: ResolverGeneric<Fs>,
}

impl<Fs: FileSystem + 'static> Files<Fs> {
    /// Probes through `resolver`'s file system and cache.
    pub(super) fn of(resolver: &ResolverGeneric<Fs>) -> Files<Fs> {
        Files {
            exact: resolver.clone_with_options(exact_options()),
        }
    }

    /// `tryFile`: the file at `path`, if there is one.
    pub(super) fn file(&self, path: &str) -> Option<String> {
        as_written(&self.exact, Path::new("/"), path).ok()
    }

    /// `tryResolve` of `classicNameResolver`: one pass.
    fn pass(
        &self,
        resolver: &ResolverGeneric<Fs>,
        tsconfig: Option<&TsConfig>,
        kinds: Kinds,
        dir: &str,
        name: &str,
    ) -> Option<String> {
        if let Some(settled) = self.settings(tsconfig, kinds, dir, name) {
            return settled;
        }
        if is_relative_or_rooted(name) {
            return self.load(kinds, &normalized(&joined(dir, name)));
        }
        let mut folder = Some(Path::new(dir));
        while let Some(at) = folder {
            let candidate = normalized(&joined(&at.to_string_lossy(), name));
            if let Some(found) = self.load(kinds, &candidate) {
                return Some(found);
            }
            folder = at.parent();
        }
        if !(kinds.typescript || kinds.declaration) {
            return None;
        }
        // `loadModuleFromNearestNodeModulesDirectoryTypesScope`: the nearest `@types` package
        let mangled = match name.strip_prefix('@') {
            Some(scoped) if scoped.contains('/') => scoped.replacen('/', "__", 1),
            _ => name.to_string(),
        };
        let types = resolver.clone_with_options(types_options());
        as_written(&types, Path::new(dir), &format!("@types/{mangled}"))
            .ok()
            .filter(|path| {
                [".d.ts", ".d.mts", ".d.cts"]
                    .iter()
                    .any(|e| path.ends_with(e))
            })
    }

    /// `resolveFromTypeRoot`: a bare name in each type root in turn, a declaration file of that
    /// name (`loadModuleFromFile`), then a folder (`loadNodeModuleFromDirectory`: its `typings`,
    /// `types` or `main` read as a declaration, else its `index.d.ts`); a root that ends in
    /// `node_modules/@types` names a scoped package mangled (`getCandidateFromTypeRoot`). The Node
    /// resolutions look here too (finding 5717, [`super::in_type_roots`]).
    pub(super) fn in_type_roots(
        &self,
        resolver: &ResolverGeneric<Fs>,
        roots: &[String],
        name: &str,
    ) -> Option<String> {
        let declarations = Kinds {
            typescript: false,
            declaration: true,
            javascript: false,
            json: false,
            adding: true,
        };
        let folders = resolver.clone_with_options(types_options());
        roots.iter().find_map(|root| {
            let candidate = in_type_root(root, name);
            self.load(declarations, &candidate).or_else(|| {
                as_written(&folders, Path::new("/"), &format!("{candidate}/"))
                    .ok()
                    .filter(|path| {
                        [".d.ts", ".d.mts", ".d.cts"]
                            .iter()
                            .any(|e| path.ends_with(e))
                    })
            })
        })
    }

    /// `tryLoadModuleUsingOptionalResolutionSettings`: `Some` where the settings decide the
    /// answer: a `paths` pattern the name matches (its substitutions alone are tried, found or
    /// not), else what `baseUrl` (a bare name) or `rootDirs` (a relative one) finds.
    pub(super) fn settings(
        &self,
        tsconfig: Option<&TsConfig>,
        kinds: Kinds,
        dir: &str,
        name: &str,
    ) -> Option<Option<String>> {
        let options = &tsconfig?.compiler_options;
        if let Some(paths) = &options.paths
            && !is_relative(name)
            && let Some((pattern, star)) = matched_pattern(paths.keys(), name)
        {
            let found = paths.get(pattern)?.iter().find_map(|substitution| {
                let substitution = substitution.to_string_lossy();
                let path = match star {
                    Some(star) => substitution.replacen('*', star, 1),
                    None => substitution.to_string(),
                };
                let candidate = normalized(&path);
                if has_known_extension(&substitution)
                    && let Some(found) = self.file(&candidate)
                {
                    return Some(found);
                }
                self.load(kinds, &candidate)
            });
            return Some(found);
        }
        if !is_relative_or_rooted(name) {
            let base = options.base_url.as_ref()?;
            let candidate = normalized(&joined(&base.to_string_lossy(), name));
            return self.load(kinds, &candidate).map(Some);
        }
        self.root_dirs(options.root_dirs.as_deref()?, kinds, dir, name)
            .map(Some)
    }

    /// `tryLoadModuleUsingRootDirs`: the root folder that is the longest prefix of the candidate,
    /// then the same rest under each other root folder.
    fn root_dirs(&self, roots: &[PathBuf], kinds: Kinds, dir: &str, name: &str) -> Option<String> {
        let candidate = normalized(&joined(dir, name));
        let prefixes: Vec<(usize, String)> = roots
            .iter()
            .enumerate()
            .map(|(i, root)| {
                let mut prefix = normalized(&root.to_string_lossy());
                if !prefix.ends_with('/') {
                    prefix.push('/');
                }
                (i, prefix)
            })
            .collect();
        let mut matched: Option<&(usize, String)> = None;
        for entry in &prefixes {
            if candidate.starts_with(&entry.1) && matched.is_none_or(|m| m.1.len() < entry.1.len())
            {
                matched = Some(entry);
            }
        }
        let (index, prefix) = matched?;
        if let Some(found) = self.load(kinds, &candidate) {
            return Some(found);
        }
        let rest = &candidate[prefix.len()..];
        roots
            .iter()
            .enumerate()
            .filter(|(i, _)| i != index)
            .find_map(|(_, root)| {
                let other = joined(&normalized(&root.to_string_lossy()), rest);
                self.load(kinds, &other)
            })
    }

    /// `loadModuleFromFile`: the candidate with its extension replaced by each the pass looks for
    /// (`loadModuleFromFileNoImplicitExtensions`), then, where `kinds` adds them, with each added
    /// to it.
    pub(super) fn load(&self, kinds: Kinds, candidate: &str) -> Option<String> {
        if base_name(candidate).contains('.') {
            let extensionless = removed_extension(candidate)
                .or_else(|| candidate.rfind('.').map(|at| &candidate[..at]))
                .unwrap_or(candidate);
            let extension = &candidate[extensionless.len()..];
            if let Some(found) = self.adding(kinds, extensionless, extension) {
                return Some(found);
            }
        }
        if !kinds.adding {
            return None;
        }
        self.adding(kinds, candidate, "")
    }

    /// `tryAddingExtensions`: the extensions tried for a candidate written with `original`.
    fn adding(&self, kinds: Kinds, candidate: &str, original: &str) -> Option<String> {
        let wanted: Vec<String> = match original {
            ".mjs" | ".mts" | ".d.mts" => [
                (kinds.typescript, ".mts"),
                (kinds.declaration, ".d.mts"),
                (kinds.javascript, ".mjs"),
            ]
            .iter()
            .filter(|(on, _)| *on)
            .map(|(_, e)| (*e).to_string())
            .collect(),
            ".cjs" | ".cts" | ".d.cts" => [
                (kinds.typescript, ".cts"),
                (kinds.declaration, ".d.cts"),
                (kinds.javascript, ".cjs"),
            ]
            .iter()
            .filter(|(on, _)| *on)
            .map(|(_, e)| (*e).to_string())
            .collect(),
            ".json" => [(kinds.declaration, ".d.json.ts"), (kinds.json, ".json")]
                .iter()
                .filter(|(on, _)| *on)
                .map(|(_, e)| (*e).to_string())
                .collect(),
            ".tsx" | ".jsx" => [
                (kinds.typescript, ".tsx"),
                (kinds.typescript, ".ts"),
                (kinds.declaration, ".d.ts"),
                (kinds.javascript, ".jsx"),
                (kinds.javascript, ".js"),
            ]
            .iter()
            .filter(|(on, _)| *on)
            .map(|(_, e)| (*e).to_string())
            .collect(),
            ".ts" | ".d.ts" | ".js" | "" => [
                (kinds.typescript, ".ts"),
                (kinds.typescript, ".tsx"),
                (kinds.declaration, ".d.ts"),
                (kinds.javascript, ".js"),
                (kinds.javascript, ".jsx"),
            ]
            .iter()
            .filter(|(on, _)| *on)
            .map(|(_, e)| (*e).to_string())
            .collect(),
            other => {
                let declared = [".d.ts", ".d.mts", ".d.cts"]
                    .iter()
                    .any(|e| format!("{candidate}{other}").ends_with(e));
                if kinds.declaration && !declared {
                    vec![format!(".d{other}.ts")]
                } else {
                    Vec::new()
                }
            }
        };
        wanted
            .iter()
            .find_map(|extension| self.file(&format!("{candidate}{extension}")))
    }
}

/// `getCandidateFromTypeRoot`: where a bare name is looked for in a type root; a root that ends in
/// `node_modules/@types` names a scoped package mangled (`@scope/name` is `scope__name`).
pub(super) fn in_type_root(root: &str, name: &str) -> String {
    let root = root.trim_end_matches('/');
    let looked_up = if root.ends_with("/node_modules/@types") {
        mangled(name)
    } else {
        name.to_string()
    };
    normalized(&joined(root, &looked_up))
}

/// `mangleScopedPackageName`: `@scope/name` is looked up under `@types` as `scope__name`.
pub(super) fn mangled(name: &str) -> String {
    match name.strip_prefix('@') {
        Some(scoped) if scoped.contains('/') => scoped.replacen('/', "__", 1),
        _ => name.to_string(),
    }
}

/// `pathIsRelative`: `.` or `..`, alone or before a separator.
pub(super) fn is_relative(name: &str) -> bool {
    let rest = name.strip_prefix("..").or_else(|| name.strip_prefix('.'));
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// `isExternalModuleNameRelative`: relative, or rooted.
pub(super) fn is_relative_or_rooted(name: &str) -> bool {
    is_relative(name) || name.starts_with('/')
}

/// `combinePaths`: a rooted `name` alone, else `dir` and `name`.
pub(super) fn joined(dir: &str, name: &str) -> String {
    if name.starts_with('/') {
        name.to_string()
    } else if dir.ends_with('/') {
        format!("{dir}{name}")
    } else {
        format!("{dir}/{name}")
    }
}

/// `normalizePath`: `.` and `..` folded, a trailing separator kept.
pub(super) fn normalized(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    let mut out = format!("/{}", parts.join("/"));
    let trailing = path.ends_with('/') || path.ends_with("/.") || path.ends_with("/..");
    if trailing && !out.ends_with('/') {
        out.push('/');
    }
    out
}

/// `getBaseFileName`: the last name of the path, a trailing separator left out.
fn base_name(path: &str) -> &str {
    let path = path.trim_end_matches('/');
    path.rsplit('/').next().unwrap_or(path)
}

/// The extensions `removeFileExtension` knows, in its order (`extensionsToRemove`).
const KNOWN: [&str; 12] = [
    ".d.ts", ".d.mts", ".d.cts", ".mjs", ".mts", ".cjs", ".cts", ".ts", ".js", ".tsx", ".jsx",
    ".json",
];

/// `removeFileExtension`, where the path has an extension it knows.
fn removed_extension(path: &str) -> Option<&str> {
    KNOWN
        .iter()
        .find(|e| path.len() > e.len() && path.ends_with(*e))
        .map(|e| &path[..path.len() - e.len()])
}

/// `tryGetExtensionFromPath`: whether a `paths` substitution names a file with an extension.
pub(super) fn has_known_extension(path: &str) -> bool {
    KNOWN
        .iter()
        .any(|e| path.len() > e.len() && path.ends_with(e))
}

/// What the `paths` and the `baseUrl` of the resolver's tsconfig call `folder`: each `paths` key with what
/// stands for its `*` there, and the folder's path from `baseUrl`; and each key with no `*`, whatever it
/// names. Whether such a name leads to a file is the resolver's to say.
pub(crate) fn names_by_options<Fs: FileSystem + 'static>(
    resolver: &ResolverGeneric<Fs>,
    folder: &str,
) -> Vec<String> {
    let Ok(Some(tsconfig)) = tsconfig_of(resolver) else {
        return Vec::new();
    };
    let options = &tsconfig.compiler_options;
    let mut names = Vec::new();
    for (key, substitutions) in options.paths.iter().flatten() {
        for substitution in substitutions {
            let to = normalized(&substitution.to_string_lossy());
            names.extend(match to.split_once('*') {
                Some((before, after)) => folder
                    .strip_prefix(before)
                    .and_then(|rest| rest.strip_suffix(after))
                    .map(|star| key.replacen('*', star, 1)),
                None => Some(key.clone()),
            });
        }
    }
    let from_base = options.base_url.as_ref().and_then(|base| {
        crate::eval::under(&normalized(&base.to_string_lossy()), folder).map(str::to_string)
    });
    names.extend(from_base);
    names
}

/// `matchPatternOrExact`: a key equal to the name, else the key with one `*` whose prefix is the
/// longest that, with its suffix, matches the name; and the text the `*` stands for.
pub(super) fn matched_pattern<'a, 'n>(
    keys: impl Iterator<Item = &'a String>,
    name: &'n str,
) -> Option<(&'a String, Option<&'n str>)> {
    let mut best: Option<(&String, &str, usize)> = None;
    for key in keys {
        if key == name {
            return Some((key, None));
        }
        let mut pieces = key.split('*');
        let (Some(prefix), Some(suffix), None) = (pieces.next(), pieces.next(), pieces.next())
        else {
            continue;
        };
        if name.len() >= prefix.len() + suffix.len()
            && name.starts_with(prefix)
            && name.ends_with(suffix)
            && best.is_none_or(|(_, _, longest)| prefix.len() > longest)
        {
            best = Some((
                key,
                &name[prefix.len()..name.len() - suffix.len()],
                prefix.len(),
            ));
        }
    }
    best.map(|(key, star, _)| (key, Some(star)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_relative_as_typescript_reads_it() {
        assert!(is_relative("."));
        assert!(is_relative(".."));
        assert!(is_relative("./a"));
        assert!(is_relative("../a"));
        assert!(!is_relative(".a"));
        assert!(!is_relative("..a"));
        assert!(!is_relative("/a"));
        assert!(is_relative_or_rooted("/a"));
        assert!(!is_relative_or_rooted("a/b"));
    }

    #[test]
    fn a_path_is_normalised_with_its_trailing_separator() {
        assert_eq!(normalized("/p/src/../lib/s"), "/p/lib/s");
        assert_eq!(normalized("/p/src/."), "/p/src/");
        assert_eq!(normalized("/p/src/.."), "/p/");
        assert_eq!(normalized("/p/lib/"), "/p/lib/");
    }

    #[test]
    fn the_exact_key_wins_then_the_longest_prefix() {
        let keys = ["*".to_string(), "@a/*".to_string(), "@a/b".to_string()];
        assert_eq!(matched_pattern(keys.iter(), "@a/b"), Some((&keys[2], None)));
        assert_eq!(
            matched_pattern(keys.iter(), "@a/c"),
            Some((&keys[1], Some("c")))
        );
        assert_eq!(
            matched_pattern(keys.iter(), "x"),
            Some((&keys[0], Some("x")))
        );
        let two = ["a*b*".to_string()];
        assert_eq!(matched_pattern(two.iter(), "ab"), None);
    }

    #[test]
    fn an_extension_is_replaced_as_typescript_removes_it() {
        assert_eq!(removed_extension("/p/a.d.ts"), Some("/p/a"));
        assert_eq!(removed_extension("/p/a.js"), Some("/p/a"));
        assert_eq!(removed_extension("/p/a.css"), None);
        assert_eq!(base_name("/p/lib.d/"), "lib.d");
    }
}
