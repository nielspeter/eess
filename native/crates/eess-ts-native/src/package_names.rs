//! The name that an import of a package has by the package's folder, `node_modules/express/index.d.ts` (bug 1281).
//!
//! An import is known by the file it leads to and by what is written. For `express` that file is `@types/express/index.d.ts`, wherever a
//! package manager put it, and `'**/node_modules/express/**'` holds for neither. This name is the same for a package with types of
//! its own, with types in `@types` or with none, and in each layout: hoisted, beside the project, in pnpm's store.
//!
//! Where TypeScript gives no file, the package has to be one that is installed ([`crate::project::is_installed`]). So a name that leads to nothing is
//! of no package, a broken alias neither, and a workspace's own package behind a link is its source.
use eess_kernel::glob_syntax::globs_of_braces;
use eess_kernel::path_universe::PathGlob;

/// The folder that packages are installed in.
pub(crate) const MODULES: &str = "node_modules";

/// The name by its folder of the package's file at `path`; `None` for a file in no `node_modules`. It has that folder's name once,
/// at its beginning, so a glob that names the folder holds for it by no other folder of that name.
pub(crate) fn by_folder(path: &str) -> Option<String> {
    let (_, file) = path.rsplit_once("/node_modules/")?;
    let of_types = file
        .strip_prefix("@types/")
        .and_then(|types| types.split_once('/'));
    let Some((package, rest)) = of_types else {
        return Some(format!("{MODULES}/{file}"));
    };
    // As TypeScript writes a scope there: `@types/scope__name` is `@scope/name`.
    Some(match package.split_once("__") {
        Some((scope, name)) => format!("{MODULES}/@{scope}/{name}/{rest}"),
        None => format!("{MODULES}/{package}/{rest}"),
    })
}

/// Whether a glob names the folder that packages are in, in letters.
fn names_modules(glob: &str) -> bool {
    glob.split('/').any(|name| name == MODULES)
}

/// `glob`, one of a package's folder, as it is of the package's name: `zod/**` of `**/node_modules/zod/**`. `None` where it names
/// another folder before it, or that folder alone.
pub(crate) fn by_name(glob: &str) -> Option<&str> {
    let (before, name) = glob.rsplit_once(MODULES)?;
    let mut before = before.split('/');
    let by_itself = before.all(|name| matches!(name, "" | "." | "**"));
    name.strip_prefix('/')
        .filter(|name| by_itself && !name.is_empty())
}

/// The globs of an import target that are asked of [`by_folder`]'s name: those that name the folder, each that braces make by itself
/// (bug 1225). To another the name says nothing: `'*/lib/**'` is the project's own folder `lib`, and not a package of that name.
pub(crate) struct Folders(Vec<PathGlob>);

impl Folders {
    /// Those of `glob`, as it is without its `!`.
    pub(crate) fn of(glob: &str) -> Result<Folders, String> {
        let globs = globs_of_braces(glob)?.into_iter();
        let globs = globs.filter(|glob| names_modules(glob));
        let globs = globs.map(|glob| PathGlob::import(&glob));
        Ok(Folders(globs.collect::<Result<_, _>>()?))
    }
    /// Whether there are none, so that no name is asked for.
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    /// Whether one of them holds for `name`, one by its folder.
    pub(crate) fn hold(&self, name: &str) -> bool {
        let mut globs = self.0.iter();
        globs.any(|glob| glob.target(None, [name]).is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_of_a_package_is_named_by_the_package_that_is_imported() {
        for (path, name) in [
            (
                "/a/node_modules/zod/index.d.cts",
                Some("node_modules/zod/index.d.cts"),
            ),
            (
                "/a/node_modules/@types/express/index.d.ts",
                Some("node_modules/express/index.d.ts"),
            ),
            (
                "/a/node_modules/@types/acme__kit/lib/x.d.ts",
                Some("node_modules/@acme/kit/lib/x.d.ts"),
            ),
            // Two underscores that are of no scope, below the package's own folder.
            (
                "/a/node_modules/@types/kit/lib/x__y.d.ts",
                Some("node_modules/kit/lib/x__y.d.ts"),
            ),
            (
                "/a/node_modules/@types/index.d.ts",
                Some("node_modules/@types/index.d.ts"),
            ),
            // The last such folder is the package's: pnpm's store, and a package within a package.
            (
                "/a/node_modules/.pnpm/zod@4/node_modules/zod/x.js",
                Some("node_modules/zod/x.js"),
            ),
            (
                "/a/node_modules/b/node_modules/zod/x.js",
                Some("node_modules/zod/x.js"),
            ),
            ("/a/src/x.ts", None),
            ("/a/my_node_modules/zod/x.ts", None),
        ] {
            assert_eq!(by_folder(path).as_deref(), name, "{path}");
        }
    }

    #[test]
    fn a_glob_of_a_package_s_folder_is_one_of_its_name_too() {
        for (glob, name) in [
            ("**/node_modules/zod/**", Some("zod/**")),
            ("node_modules/@acme/*/lib/**", Some("@acme/*/lib/**")),
            ("./node_modules/zod", Some("zod")),
            ("**/node_modules/a/node_modules/b/**", None),
            ("packages/app/node_modules/zod/**", None),
            ("**/my_node_modules/zod/**", None),
            ("**/node_modules/", None),
            ("**/node_modules", None),
            ("zod/**", None),
        ] {
            assert_eq!(by_name(glob), name, "{glob}");
        }
    }

    #[test]
    fn a_glob_that_names_no_folder_of_packages_is_not_asked() {
        let holds = |glob: &str, name: &str| Folders::of(glob).unwrap().hold(name);
        let zod = "node_modules/zod/index.d.cts";
        for glob in [
            "**/node_modules/zod/**",
            "node_modules/zod/**",
            "**/node_modules/*/**",
            "**/node_modules/**",
        ] {
            assert!(holds(glob, zod), "{glob}");
            // The folder, of a package whose file is not known.
            assert!(holds(glob, "node_modules/zod/"), "{glob}");
        }
        for glob in [
            "**",
            "**/zod/**",
            "*/zod/**",
            "node_module?/zod/**",
            "*node_modules/**",
            "**/node_modules/zod",
        ] {
            assert!(!holds(glob, zod), "{glob}");
        }
    }
}
