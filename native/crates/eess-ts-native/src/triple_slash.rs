//! The `/// <reference path="…" />` directives of a file, read as the TypeScript compiler reads
//! them (`processCommentPragmas`, `processPragmasIntoFields`): from the comments before the first
//! token only, each `///` line that opens an XML-like `<reference … />` tag, its `path` taken when
//! the tag names no `types`, no `lib` and is no `no-default-lib="true"`.
use std::sync::OnceLock;

use regress::Regex;

/// A compiled pattern the compiler uses, written out as it is.
fn pattern(cell: &'static OnceLock<Regex>, source: &str, flags: &str) -> &'static Regex {
    cell.get_or_init(|| {
        #[expect(
            clippy::expect_used,
            reason = "a constant pattern, copied from the compiler, that compiles"
        )]
        Regex::with_flags(source, flags).expect("a constant pattern")
    })
}

/// `tripleSlashXMLCommentStartRegEx`.
fn tag() -> &'static Regex {
    static CELL: OnceLock<Regex> = OnceLock::new();
    pattern(&CELL, r"^\/\/\/\s*<(\S+)\s.*?\/>", "m")
}

/// `getNamedArgRegEx(name)` for the four arguments read here.
fn argument(name: &str) -> Option<&'static Regex> {
    static TYPES: OnceLock<Regex> = OnceLock::new();
    static LIB: OnceLock<Regex> = OnceLock::new();
    static PATH: OnceLock<Regex> = OnceLock::new();
    static NO_DEFAULT_LIB: OnceLock<Regex> = OnceLock::new();
    static RESOLUTION_MODE: OnceLock<Regex> = OnceLock::new();
    let cell = match name {
        "resolution-mode" => &RESOLUTION_MODE,
        "types" => &TYPES,
        "lib" => &LIB,
        "path" => &PATH,
        "no-default-lib" => &NO_DEFAULT_LIB,
        _ => return None,
    };
    Some(pattern(
        cell,
        &format!(r#"(\s{name}\s*=\s*)(?:(?:'([^']*)')|(?:"([^"]*)"))"#),
        "im",
    ))
}

/// The value an argument is given in a tag, when the tag has it.
fn value<'t>(text: &'t str, name: &str) -> Option<&'t str> {
    let found = argument(name)?.find(text)?;
    let range = found.group(2).or_else(|| found.group(3))?;
    text.get(range)
}

/// The line comments before the file's first token, as `getLeadingCommentRanges(text, 0)` finds
/// them: after a shebang, through white space, line breaks and block comments.
fn leading_line_comments(source: &str) -> Vec<&str> {
    let mut comments = Vec::new();
    let mut rest = source.strip_prefix('\u{feff}').unwrap_or(source);
    if rest.starts_with("#!") {
        rest = rest.find(['\n', '\r']).map_or("", |end| &rest[end..]);
    }
    let line_break = |c: char| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}');
    // `isWhiteSpaceLike`: Rust's white space and the two the compiler adds to it.
    let space = |c: char| c.is_whitespace() || matches!(c, '\u{200b}' | '\u{feff}');
    loop {
        let trimmed = rest.trim_start_matches(space);
        if let Some(after) = trimmed.strip_prefix("//") {
            let end = after.find(line_break).unwrap_or(after.len());
            comments.push(&trimmed[..end + 2]);
            rest = &after[end..];
        } else if let Some(after) = trimmed.strip_prefix("/*") {
            match after.find("*/") {
                Some(end) => rest = &after[end + 2..],
                None => break,
            }
        } else {
            break;
        }
    }
    comments
}

/// The paths a file's `/// <reference path>` directives name, in their order, as written.
pub fn reference_paths(source: &str) -> Vec<String> {
    reference_tags(source)
        .into_iter()
        .filter(|comment| value(comment, "types").is_none() && value(comment, "lib").is_none())
        .filter_map(|comment| value(comment, "path").map(str::to_string))
        .collect()
}

/// The packages a file's `/// <reference types>` directives name, in their order, as written,
/// each with its `resolution-mode` where it has one (`processPragmasIntoFields`: a tag that names
/// `types` is a type reference, whatever else it names, finding 3850).
pub fn reference_types(source: &str) -> Vec<(String, Option<String>)> {
    reference_tags(source)
        .into_iter()
        .filter_map(|comment| {
            let types = value(comment, "types")?;
            Some((
                types.to_string(),
                value(comment, "resolution-mode").map(str::to_string),
            ))
        })
        .collect()
}

/// The `lib` names a file's `/// <reference lib>` directives name, in their order, lower-cased as
/// the compiler looks them up (finding 5858).
pub fn reference_libs(source: &str) -> Vec<String> {
    reference_tags(source)
        .into_iter()
        .filter_map(|comment| value(comment, "lib").map(str::to_ascii_lowercase))
        .collect()
}

/// Whether a file has a `/// <reference no-default-lib="true" />` directive (finding 5858).
pub fn no_default_lib(source: &str) -> bool {
    leading_line_comments(source).into_iter().any(|comment| {
        tag()
            .find(comment)
            .and_then(|found| found.group(1).and_then(|range| comment.get(range)))
            .is_some_and(|name| name.eq_ignore_ascii_case("reference"))
            && value(comment, "no-default-lib") == Some("true")
    })
}

/// The `/// <reference … />` tags before the file's first token that are no
/// `no-default-lib="true"`.
fn reference_tags(source: &str) -> Vec<&str> {
    let mut tags = Vec::new();
    for comment in leading_line_comments(source) {
        let Some(found) = tag().find(comment) else {
            continue;
        };
        let named = found
            .group(1)
            .and_then(|range| comment.get(range))
            .is_some_and(|name| name.eq_ignore_ascii_case("reference"));
        if named && value(comment, "no-default-lib") != Some("true") {
            tags.push(comment);
        }
    }
    tags
}

#[cfg(test)]
mod tests {
    use super::{reference_paths, reference_types};

    #[test]
    fn reads_the_libraries_a_file_names() {
        let source = "/// <reference lib=\"DOM\" />\n/// <reference lib='es2015.core' />\n/// <reference path=\"a.d.ts\" />\nconst x = 1\n/// <reference lib=\"late\" />\n";
        assert_eq!(super::reference_libs(source), ["dom", "es2015.core"]);
        assert!(!super::no_default_lib(source));
        assert!(super::no_default_lib(
            "/// <reference no-default-lib=\"true\"/>\n"
        ));
    }

    #[test]
    fn reads_the_paths_before_the_first_token() {
        let source = "#!/usr/bin/env node\n/* a */\n/// <reference path=\"a.d.ts\" />\n\n// plain\n///<Reference   PATH='./b' />\nconst x = 1\n/// <reference path=\"late.d.ts\" />\n";
        assert_eq!(reference_paths(source), ["a.d.ts", "./b"]);
    }

    #[test]
    fn a_tag_naming_types_or_lib_or_no_default_lib_names_no_file() {
        let source = "/// <reference types=\"node\" path=\"x.d.ts\" />\n/// <reference lib=\"dom\" />\n/// <reference no-default-lib=\"true\" path=\"y.d.ts\" />\n/// <reference path=\"z.d.ts\">\n/// <amd-module path=\"w.d.ts\" />\n";
        assert!(reference_paths(source).is_empty());
        assert_eq!(reference_types(source), [("node".to_string(), None)]);
    }

    #[test]
    fn reads_the_types_and_their_resolution_mode() {
        let source = "/// <reference types=\"./local\" />\n/// <reference types='pkg' resolution-mode=\"import\" />\n/// <reference no-default-lib=\"true\" types=\"skipped\" />\n";
        assert_eq!(
            reference_types(source),
            [
                ("./local".to_string(), None),
                ("pkg".to_string(), Some("import".to_string()))
            ]
        );
    }
}
