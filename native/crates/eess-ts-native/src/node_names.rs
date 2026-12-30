//! The modules of Node's own that an import may write in two ways: `fs` and `node:fs` are one module (bug
//! 1240). An import that leads to a file of the project is that file, whatever its name, and one of a package
//! that the project asks for is that package: a bundler takes npm's `buffer` for a browser.
//!
//! The names are `module.builtinModules` of Node 24.22.0 (2026-12-30). They stand here for the engine has no
//! Node to ask, and a rule may be written in a language that has none either (ADR-027). Left out are those that
//! Node has with the prefix alone, as its newer modules are: `node:test`, `node:sea`, `node:sqlite`. There the bare name is a package.
//! `a-module-of-node-has-two-names.test.ts` holds the list against the Node that runs it.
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
