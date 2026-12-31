//! TypeScript looks for its own files and declarations before JavaScript and JSON (findings 5582
//! and 5681): under `node10` everywhere (`nodeModuleNameResolverWorker` resolves the name twice,
//! TypeScript's extensions, then JavaScript's: `paths`, `baseUrl`, the file and folder, every
//! ancestor's `node_modules`), and in a package search under every resolution
//! (`loadModuleFromNearestNodeModulesDirectoryWorker` walks every ancestor's `node_modules` for
//! TypeScript's files before any for JavaScript). The resolver looks once, any extension at each
//! place, so its first pass is asked of a resolver that takes TypeScript's files alone; a package
//! search is asked of one `node_modules` at a time, the package's own files and declarations, then
//! its `@types` package, then the next folder up (finding 5703, [`nearest_package`]).
use std::path::Path;

use oxc_resolver::{EnforceExtension, FileSystem, ResolveOptions, ResolverGeneric};

use super::{as_written, classic};

/// `resolver`'s options for TypeScript's files and declarations alone: never a file of another
/// kind by its exact name, and no `paths` (applied here, [`node10`]). A name written with one of
/// TypeScript's extensions is tried with those it stands for; one written with JavaScript's is left
/// to the second pass (the full resolver replaces it, and finds no TypeScript file the first pass
/// would): an alias from it would end the walk at a package's JavaScript file, where TypeScript goes
/// on to the next `node_modules`.
fn options(full: &ResolveOptions) -> ResolveOptions {
    let list = |items: &[&str]| items.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
    ResolveOptions {
        extensions: list(&[".ts", ".tsx", ".d.ts"]),
        extension_alias: vec![
            (".ts".into(), list(&[".ts", ".tsx", ".d.ts"])),
            (".tsx".into(), list(&[".tsx", ".ts", ".d.ts"])),
            (".mts".into(), list(&[".mts", ".d.mts"])),
            (".cts".into(), list(&[".cts", ".d.cts"])),
        ],
        enforce_extension: EnforceExtension::Enabled,
        tsconfig: None,
        ..full.clone()
    }
}

/// One of TypeScript's files or declarations.
fn is_typescript(path: &str) -> bool {
    [".ts", ".tsx", ".mts", ".cts"]
        .iter()
        .any(|e| path.ends_with(e))
}

/// The first pass's answer, where it found one: what `specifier`, imported from a file in `dir`,
/// resolves to under `node10` before JavaScript is looked for. `bare`: no relative or rooted name.
pub(super) fn node10<Fs: FileSystem + 'static>(
    resolver: &ResolverGeneric<Fs>,
    dir: &Path,
    specifier: &str,
) -> Option<String> {
    let first = resolver.clone_with_options(options(resolver.options()));
    let found = |dir: &Path, name: &str| {
        as_written(&first, dir, name)
            .ok()
            .filter(|path| is_typescript(path))
    };
    if classic::is_relative_or_rooted(specifier) {
        return found(dir, specifier);
    }
    // `tryLoadModuleUsingOptionalResolutionSettings`: a `paths` pattern the name matches is tried
    // alone (a substitution with an extension as written first), else `baseUrl`; then packages
    if let Ok(Some(tsconfig)) = classic::tsconfig_of(resolver) {
        let options = &tsconfig.compiler_options;
        let matched = options
            .paths
            .as_ref()
            .filter(|_| !classic::is_relative(specifier))
            .and_then(|paths| {
                let (pattern, star) = classic::matched_pattern(paths.keys(), specifier)?;
                Some((paths.get(pattern)?, star))
            });
        if let Some((substitutions, star)) = matched {
            let files = classic::Files::of(resolver);
            let settled = substitutions.iter().find_map(|substitution| {
                let substitution = substitution.to_string_lossy();
                let candidate = classic::normalized(&match star {
                    Some(star) => substitution.replacen('*', star, 1),
                    None => substitution.to_string(),
                });
                if classic::has_known_extension(&substitution)
                    && let Some(file) = files.file(&candidate)
                {
                    return Some(file);
                }
                found(Path::new("/"), &candidate)
            });
            if settled.is_some() {
                return settled;
            }
        } else if let Some(base) = &options.base_url {
            let candidate =
                classic::normalized(&classic::joined(&base.to_string_lossy(), specifier));
            if let Some(file) = found(Path::new("/"), &candidate) {
                return Some(file);
            }
        }
    }
    nearest_package(resolver, dir, specifier)
}

/// The first pass's answer where it has one, else `found`, what the resolver finds for `specifier` from a file
/// in `dir`: TypeScript's files and declarations in every ancestor's `node_modules` come first (`pkg/sub` with
/// `sub.js` and `sub/index.d.ts` is `sub/index.d.ts`; a package's JavaScript in a nearer
/// `node_modules` loses to its declarations in a farther one), and a nearer `@types` package before
/// a farther package's declarations. A declaration found where no `@types` package of the name is
/// is the first pass's answer already: the search found the nearest package that has the name.
pub(super) fn package<Fs: FileSystem + 'static>(
    resolver: &ResolverGeneric<Fs>,
    dir: &Path,
    specifier: &str,
    found: Option<String>,
    at: &super::Asking,
) -> Option<String> {
    let settled = |found: &String| {
        if !found.contains("/node_modules/") {
            return super::is_declared(found);
        }
        is_typescript(found)
            && as_written(
                &resolver.clone_with_options(level_options(resolver.options(), None)),
                dir,
                &types_name(specifier),
            )
            .is_err()
    };
    if classic::is_relative_or_rooted(specifier) || found.as_ref().is_some_and(settled) {
        return found;
    }
    super::esm::first_pass(resolver, dir, specifier, at).or(found)
}

/// `@types/<name>` of a package name, a scoped one mangled (`@scope/name` is `scope__name`), with
/// its subpath.
pub(super) fn types_name(specifier: &str) -> String {
    let mangled = match specifier.strip_prefix('@') {
        Some(scoped) => scoped.replacen('/', "__", 1),
        None => specifier.to_string(),
    };
    format!("@types/{mangled}")
}

/// [`options`] for one folder's packages (`modules`: that `node_modules` alone; `None`: every
/// ancestor's), a name written with JavaScript's extension tried with TypeScript's in its place:
/// a `main` of `lib/index.js` is `lib/index.d.ts` (`loadFileNameFromPackageJsonField`). One folder
/// at a time, an alias that finds nothing ends that folder's search only.
fn level_options(full: &ResolveOptions, modules: Option<String>) -> ResolveOptions {
    let list = |items: &[&str]| items.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
    let mut level = options(full);
    level.extension_alias.extend([
        (".js".into(), list(&[".ts", ".tsx", ".d.ts"])),
        (".jsx".into(), list(&[".tsx", ".d.ts"])),
        (".mjs".into(), list(&[".mts", ".d.mts"])),
        (".cjs".into(), list(&[".cts", ".d.cts"])),
    ]);
    if let Some(modules) = modules {
        level.modules = vec![modules];
    }
    level
}

/// `loadModuleFromNearestNodeModulesDirectoryWorker`'s first pass for a bare name imported from a
/// file in `dir`: from `dir` up, in each folder's `node_modules` the package's own TypeScript files
/// and declarations (`loadModuleFromImmediateNodeModulesDirectory`: its `index` where its `main`
/// names none), then its `@types` package; the nearest that has one.
fn nearest_package<Fs: FileSystem + 'static>(
    resolver: &ResolverGeneric<Fs>,
    dir: &Path,
    specifier: &str,
) -> Option<String> {
    let types = types_name(specifier);
    let package = package_name(specifier);
    // Where the folder's package names itself and its `exports` give the name nothing, asked again
    // from the root, which no package scope names itself from (finding 5762).
    let root = dir.ancestors().last()?;
    dir.ancestors().find_map(|folder| {
        let modules = folder.join("node_modules").to_string_lossy().into_owned();
        let level =
            resolver.clone_with_options(level_options(resolver.options(), Some(modules.clone())));
        let resolved = |name: &str| {
            as_written(&level, folder, name)
                .or_else(|error| match error {
                    oxc_resolver::ResolveError::NotFound(_) => Err(error),
                    _ => as_written(&level, root, name),
                })
                .ok()
                .filter(|path| is_typescript(path))
        };
        resolved(specifier)
            .or_else(|| {
                (package == specifier)
                    .then(|| resolved(&format!("{modules}/{package}/index")))
                    .flatten()
            })
            .or_else(|| resolved(&types))
    })
}

/// The package a bare name names: its first segment, or its first two where it is scoped.
pub(super) fn package_name(specifier: &str) -> &str {
    let segments = if specifier.starts_with('@') { 2 } else { 1 };
    match specifier.match_indices('/').nth(segments - 1) {
        Some((at, _)) => &specifier[..at],
        None => specifier,
    }
}
