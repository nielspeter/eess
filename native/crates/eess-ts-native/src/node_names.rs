//! The modules of Node's own that an import may write in two ways: `fs` and `node:fs` are one module (bug
//! 1240). An import that leads to a file of the project is that file, whatever its name, and one of a package
//! that the project asks for is that package: a bundler takes npm's `buffer` for a browser.
//!
//! The names are `module.builtinModules` of Node 24.22.0 (2026-12-30). They stand here for the engine has no
//! Node to ask, and a rule may be written in a language that has none either (ADR-027). Left out are those that
//! Node has with the prefix alone, as its newer modules are: `node:test`, `node:sea`, `node:sqlite`. There the bare name is a package.
//! `a-module-of-node-has-two-names.test.ts` holds the list against the Node that runs it.
use eess_kernel::glob_syntax::halves_of_the_first_name;
use eess_kernel::path_universe::PathGlob;
use serde_json::Value;

/// Each with its prefix, in order.
const NAMES: [&str; 68] = [
    "node:_http_agent",
    "node:_http_client",
    "node:_http_common",
    "node:_http_incoming",
    "node:_http_outgoing",
    "node:_http_server",
    "node:_stream_duplex",
    "node:_stream_passthrough",
    "node:_stream_readable",
    "node:_stream_transform",
    "node:_stream_wrap",
    "node:_stream_writable",
    "node:_tls_common",
    "node:_tls_wrap",
    "node:assert",
    "node:assert/strict",
    "node:async_hooks",
    "node:buffer",
    "node:child_process",
    "node:cluster",
    "node:console",
    "node:constants",
    "node:crypto",
    "node:dgram",
    "node:diagnostics_channel",
    "node:dns",
    "node:dns/promises",
    "node:domain",
    "node:events",
    "node:fs",
    "node:fs/promises",
    "node:http",
    "node:http2",
    "node:https",
    "node:inspector",
    "node:inspector/promises",
    "node:module",
    "node:net",
    "node:os",
    "node:path",
    "node:path/posix",
    "node:path/win32",
    "node:perf_hooks",
    "node:process",
    "node:punycode",
    "node:querystring",
    "node:readline",
    "node:readline/promises",
    "node:repl",
    "node:stream",
    "node:stream/consumers",
    "node:stream/promises",
    "node:stream/web",
    "node:string_decoder",
    "node:sys",
    "node:timers",
    "node:timers/promises",
    "node:tls",
    "node:trace_events",
    "node:tty",
    "node:url",
    "node:util",
    "node:util/types",
    "node:v8",
    "node:vm",
    "node:wasi",
    "node:worker_threads",
    "node:zlib",
];
const PREFIX: &str = "node:";

/// The other name of the module of Node's own that `specifier` names, where that has two.
fn other_name(specifier: &str) -> Option<&'static str> {
    let bare = |name: &'static str| name.strip_prefix(PREFIX);
    if specifier.starts_with(PREFIX) {
        let at = NAMES.binary_search(&specifier).ok()?;
        return bare(NAMES[at]);
    }
    let at = NAMES.binary_search_by(|name| bare(name).cmp(&Some(specifier)));
    Some(NAMES[at.ok()?])
}

/// Each name that is written with no prefix.
pub(crate) fn bare_names() -> impl Iterator<Item = &'static str> {
    NAMES.iter().filter_map(|name| name.strip_prefix(PREFIX))
}

/// Each name that an import may write one of these by, `fs` and `node:fs`.
pub(crate) fn names() -> impl Iterator<Item = &'static str> {
    bare_names().chain(NAMES)
}

/// The other name of the module of Node's own that an import of `specifier` names; `asked`: whether the
/// nearest `package.json` asks for a package. With the prefix it is Node's wherever it is written.
pub(crate) fn other_name_beside(
    specifier: &str,
    asked: impl FnOnce(&str) -> bool,
) -> Option<&'static str> {
    let other = other_name(specifier)?;
    let package = specifier.split('/').next().unwrap_or(specifier);
    (specifier.starts_with(PREFIX) || !asked(package)).then_some(other)
}

/// The halves of a glob that name a module, and not a place in the project (bug 1279). A glob is asked of what a file writes,
/// whatever it looks like. The other name of a module of Node's own is one that the file did not write, and it is asked of these
/// alone: `**/events/**` is the project's folder `src/events`, and says nothing of `node:events`.
pub(crate) struct Modules(Vec<Module>);

struct Module {
    glob: PathGlob,
    /// Its first name, where more follows it: a folder of the project may have that name.
    folder: Option<PathGlob>,
}

impl Modules {
    /// Those of `glob`, as it is without its `!`.
    pub(crate) fn of(glob: &str) -> Result<Modules, String> {
        let mut found = Vec::new();
        add_modules(glob, glob, &mut found)?;
        Ok(Modules(found))
    }
    /// Whether one of them holds for `name`; `is_ours`: whether a path of the project begins with a name that a glob holds for.
    pub(crate) fn hold(&self, name: &str, is_ours: impl Fn(&PathGlob) -> bool) -> bool {
        let mut meant = self.0.iter();
        meant.any(|half| {
            half.glob.target(None, [name]).is_some() && !half.folder.as_ref().is_some_and(&is_ours)
        })
    }
}

/// Those of `glob`; `written`: the glob as it is read, with the braces that it was a half of.
fn add_modules(glob: &str, written: &str, found: &mut Vec<Module>) -> Result<(), String> {
    let halves = halves_of_the_first_name(glob);
    if !halves.is_empty() {
        let mut halves = halves.iter();
        return halves.try_for_each(|half| add_modules(&half.glob, &half.in_braces, found));
    }
    let (first, more) = glob
        .split_once('/')
        .map_or((glob, false), |(it, _)| (it, true));
    if names_a_module(first) {
        found.push(Module {
            glob: PathGlob::import(written)?,
            folder: more.then(|| PathGlob::import(first)).transpose()?,
        });
    }
    Ok(())
}

/// Whether the first name of a glob says which module is meant. A path begins with `**`, `*`, `.` or `/`, and `!(fs)` and `[^f]*`
/// say what the name is not: that one of the two names is not it says nothing.
fn names_a_module(first: &str) -> bool {
    let another = ["*", ".", "!", "[^"].iter();
    first.contains(char::is_alphanumeric) && !another.into_iter().any(|by| first.starts_with(by))
}

/// The names of the packages that a `package.json` asks for, by its text.
pub(crate) fn packages_asked_for(package_json: &str) -> Vec<String> {
    let read: Value = serde_json::from_str(package_json).unwrap_or_default();
    let lists = [
        "dependencies",
        "devDependencies",
        "peerDependencies",
        "optionalDependencies",
    ];
    let lists = lists.iter().filter_map(|list| read[*list].as_object());
    lists.flat_map(|list| list.keys().cloned()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_module_of_node_s_own_has_two_names_and_no_other_has() {
        assert_eq!(other_name("fs"), Some("node:fs"));
        assert_eq!(other_name("node:fs/promises"), Some("fs/promises"));
        for alone in [
            "test",
            "node:test",
            "util/",
            "node:",
            "",
            "library",
            "node:library",
        ] {
            assert_eq!(other_name(alone), None, "{alone}");
        }
        for name in NAMES {
            let bare = other_name(name).unwrap();
            assert_eq!(other_name(bare), Some(name));
        }
        assert!(NAMES.is_sorted());
    }
}
