//! `cli-config.ts`'s `isTypeScriptSpecifierMiss`: did Node fail to resolve a `./sibling.js` whose
//! file on disk is `./sibling.ts`? A function of the error Node threw and of what is on disk: it
//! reads the error's `code` and `url` and asks whether the TypeScript source the URL stands for
//! exists (`fs.existsSync`). It does not ask the loader anything; the hook that teaches the loader
//! the substitution (`enableTypeScriptSpecifierResolution`) is Node's alone and not ported.
use std::path::Path;

/// `TS_SPECIFIER_SUBSTITUTIONS`: each emitted extension, and the sources TypeScript emits it from,
/// in the order they are tried.
const SUBSTITUTIONS: [(&str, &[&str]); 4] = [
    (".js", &[".ts", ".tsx"]),
    (".jsx", &[".tsx"]),
    (".mjs", &[".mts"]),
    (".cjs", &[".cts"]),
];

/// What the thrown value holds, as `isTypeScriptSpecifierMiss` reads it: its own `code` and `url`
/// when it is a record and they are strings (`None` otherwise, which answers no).
#[derive(Clone, Copy, Debug, Default)]
pub struct ThrownValue<'a> {
    pub code: Option<&'a str>,
    pub url: Option<&'a str>,
}

/// `isTypeScriptSpecifierMiss`. `Err` names a URL this reader does not turn into a path as WHATWG's
/// `new URL` and `fileURLToPath` would (anything but a plain `file:///` URL): a decline, never a
/// guess.
pub fn is_typescript_specifier_miss(error: ThrownValue<'_>) -> Result<bool, String> {
    if error.code != Some("ERR_MODULE_NOT_FOUND") {
        return Ok(false);
    }
    let Some(url) = error.url else {
        return Ok(false);
    };
    Ok(typescript_source_for(url)?.is_some())
}

/// `typeScriptSourceFor`: the TypeScript file a JavaScript-family URL stands for, if one is on disk.
fn typescript_source_for(url: &str) -> Result<Option<String>, String> {
    for (emitted, sources) in SUBSTITUTIONS {
        let Some(stem) = url.strip_suffix(emitted) else {
            continue;
        };
        for source in sources {
            let candidate = format!("{stem}{source}");
            if Path::new(&file_url_path(&candidate)?).exists() {
                return Ok(Some(candidate));
            }
        }
    }
    Ok(None)
}

/// The path of a plain `file:` URL (`file:///abs/path`, or `file://localhost/abs/path`), without
/// its query or fragment. One that needs WHATWG's parser to read (percent escapes, backslashes,
/// dot segments, tabs or line breaks, another scheme or host) is refused by name.
fn file_url_path(url: &str) -> Result<String, String> {
    let refuse = || Err(format!("a URL this reader does not parse: {url}"));
    let Some(rest) = url
        .strip_prefix("file:///")
        .or_else(|| url.strip_prefix("file://localhost/"))
    else {
        return refuse();
    };
    let path = rest.split(['?', '#']).next().unwrap_or(rest);
    if path.contains(['%', '\\', '\t', '\n', '\r'])
        || path
            .split('/')
            .any(|segment| segment == "." || segment == "..")
    {
        return refuse();
    }
    Ok(format!("/{path}"))
}

#[cfg(test)]
mod tests {
    use super::file_url_path;

    /// A plain `file:` URL is its path, without query or fragment; one with a dot segment, an
    /// escape or another host is refused by name.
    #[test]
    fn a_plain_file_url_is_its_path_and_any_other_is_refused() {
        assert_eq!(
            file_url_path("file:///a/b.ts?x#y"),
            Ok("/a/b.ts".to_string())
        );
        assert_eq!(file_url_path("file://localhost/a"), Ok("/a".to_string()));
        assert_eq!(
            file_url_path("file:///a/.b/c..d"),
            Ok("/a/.b/c..d".to_string())
        );
        for url in [
            "file:///a/./b",
            "file:///a/../b",
            "file:///./b",
            "file:///a/..",
            "file:///a%20b",
            "file:///a\\b",
            "file://host/a",
            "http://x/a",
        ] {
            assert_eq!(
                file_url_path(url),
                Err(format!("a URL this reader does not parse: {url}")),
                "{url}"
            );
        }
    }
}
