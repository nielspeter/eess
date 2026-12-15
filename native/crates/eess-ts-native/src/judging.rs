//! Module resolution outside any project's read: a rule's judgement, a project the host holds (bug
//! 0716). What these probe beside the resolver they probe through [`crate::disk::plain`], which
//! records nothing; each is denied to the modules of a project's read (`native/clippy.toml`), where a
//! call must say why it is outside a read.
use crate::disk::Door;
use crate::project::{Mode, Resolver, TakesJs, Texts, resolve_through, resolver_through};

/// A resolver of the disk outside any project's read (a rule's judgement): [`resolver_through`]
/// [`crate::disk::plain`].
pub fn resolver(custom_conditions: &[String], tsconfig: Option<&str>) -> Resolver {
    let door: Door = crate::disk::plain();
    resolver_through(custom_conditions, tsconfig, door)
}

/// What the compiler resolves a specifier to, or `None` where it resolves to no source file.
///
/// A package that ships no types of its own is looked up under `@types`, as the compiler does:
/// `picomatch` is `@types/picomatch`, and `@scope/name` is `@types/scope__name`.
///
/// A JavaScript file with no declaration file for it is the program's only where it takes that
/// file ([`TakesJs`]) and the file is outside `node_modules` (`processImportedModules`:
/// `shouldAddFile` needs `getAllowJSCompilerOption`, and a JavaScript file a package search
/// found past `maxNodeModuleJsDepth`, 0, is elided); it is the last answer, after every
/// declaration a package or `@types` gives, as the compiler looks for JavaScript last
/// (finding 5540). A file that waits on `jsx` ([`TakesJs::wants_jsx`]) is the import's only where
/// the program holds it otherwise (`holds`: the checker's `resolveExternalModule` accepts that one
/// diagnostic and gives the file the program holds, findings 5580 and 5680), also from a file
/// outside the project. It is a resolution outside any project's read (a rule's judgement): what it
/// probes beside the resolver, it probes through [`crate::disk::plain`].
pub fn resolve<Fs: oxc_resolver::FileSystem + 'static>(
    resolver: &oxc_resolver::ResolverGeneric<Fs>,
    file: &str,
    specifier: &str,
    takes_js: &TakesJs,
    holds: &dyn Fn(&str) -> bool,
) -> Option<String> {
    resolve_imported(resolver, file, specifier, takes_js)
        .filter(|path| !takes_js.wants_jsx(path) || holds(path))
}

/// [`resolve`], keeping a file that waits on `jsx` ([`TakesJs::wants_jsx`]): a project's load
/// follows none, and gives an import one only where its program holds the file
/// (`project::unresolve_unheld_jsx`).
pub fn resolve_imported<Fs: oxc_resolver::FileSystem + 'static>(
    resolver: &oxc_resolver::ResolverGeneric<Fs>,
    file: &str,
    specifier: &str,
    takes_js: &TakesJs,
) -> Option<String> {
    resolve_imported_in(resolver, file, specifier, takes_js, Mode::Plain, &|_| None)
}

/// [`resolve_imported`], in the mode of the import ([`Mode`]); `texts` reads a file of the
/// resolver's file system, where the mode asks for one. A resolution outside any project's read
/// (a rule's judgement, a project the host holds): what it probes beside the resolver, it probes
/// through [`crate::disk::plain`].
pub fn resolve_imported_in<Fs: oxc_resolver::FileSystem + 'static>(
    resolver: &oxc_resolver::ResolverGeneric<Fs>,
    file: &str,
    specifier: &str,
    takes_js: &TakesJs,
    mode: Mode,
    texts: Texts,
) -> Option<String> {
    let door: Door = crate::disk::plain();
    resolve_through(resolver, file, specifier, takes_js, mode, texts, door)
}
