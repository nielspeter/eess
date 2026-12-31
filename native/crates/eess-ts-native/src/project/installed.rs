//! Whether a package that an import names is installed, for an import that TypeScript gives no file: one of a package with no types, or
//! of a package's stylesheet (bug 1281).
use std::path::Path;

use oxc_resolver::{FileSystem, ResolverGeneric};

use super::cache::is_bare;
use super::classic::{Files, real};
use super::typescript_first::{package_name, types_name};

/// Whether the package that `specifier` names from a file in `folder` is installed: the first `node_modules` that has it, beside the
/// file or above it, where Node looks, has it as a package and not as a link to a folder of the workspace. Types with no package
/// beside them count too: `@types/geojson` is what `geojson` is.
pub(crate) fn is_installed<Fs: FileSystem + 'static>(
    resolver: &ResolverGeneric<Fs>,
    folder: &str,
    specifier: &str,
) -> bool {
    if !is_bare(specifier) {
        return false;
    }
    let files = Files::of(resolver);
    let package = package_name(super::without_mark(specifier));
    let names = [package.to_string(), types_name(package)];
    let above = Path::new(folder).ancestors();
    let mut above = above.filter(|at| !at.ends_with("node_modules"));
    let found = above.find_map(|at| {
        let modules = at.join("node_modules");
        let mut names = names.iter();
        names
            .find_map(|name| files.file(&modules.join(name).join("package.json").to_string_lossy()))
    });
    found.is_some_and(|file| real(resolver, file).contains("/node_modules/"))
}
