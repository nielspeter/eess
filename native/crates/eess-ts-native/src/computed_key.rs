//! The name of a class's or an object's member, as TypeScript's name node has it. A computed one runs from
//! its `[` to its `]`, and what stands between them besides the expression is part of its text: spaces,
//! comments (`[/* why */ X]`). The one place that finds the brackets, for every name of a member that a
//! finding shows or is known by (bug 1161).
use oxc_ast::ast::PropertyKey;
use oxc_span::{GetSpan, Span};

use crate::ts_kinds::is_js_whitespace;

/// Whether a key is written as a name, a string or a number, and not computed.
pub(crate) fn plain_key(key: &PropertyKey) -> bool {
    matches!(
        key,
        PropertyKey::StaticIdentifier(_)
            | PropertyKey::PrivateIdentifier(_)
            | PropertyKey::StaticStringLiteral(_)
            | PropertyKey::StaticNumericLiteral(_)
            | PropertyKey::StaticBigIntLiteral(_)
    )
}

/// `getName()` of a member: its key as written, brackets and what is in them when computed.
pub(crate) fn name_as_written(source: &str, key: &PropertyKey) -> String {
    let span = match computed_span(source, key) {
        Some(brackets) => brackets,
        None if plain_key(key) => key.span(),
        None => return member_named(source, key),
    };
    source[span.start as usize..span.end as usize].to_string()
}

/// The member a key names, however its brackets are spaced: `[X]` for `[ X ]`, by which a signature is
/// told from another member's.
pub(crate) fn member_named(source: &str, key: &PropertyKey) -> String {
    let span = key.span();
    let text = &source[span.start as usize..span.end as usize];
    if plain_key(key) {
        text.to_string()
    } else {
        format!("[{text}]")
    }
}

/// `ComputedPropertyName`: from its `[` to after its `]`; `None` of a key that is not computed.
pub(crate) fn computed_span(source: &str, key: &PropertyKey) -> Option<Span> {
    if plain_key(key) {
        return None;
    }
    let span = key.span();
    let open = open_bracket(&source[..span.start as usize])?;
    let close = close_bracket(source, span.end as usize)?;
    Some(Span::new(
        u32::try_from(open).ok()?,
        u32::try_from(close + 1).ok()?,
    ))
}

/// The `]` from `at` on, over spaces and comments.
fn close_bracket(source: &str, at: usize) -> Option<usize> {
    let rest = source.get(at..)?.trim_start_matches(is_js_whitespace);
    let at = source.len() - rest.len();
    if rest.starts_with(']') {
        return Some(at);
    }
    let comment = if rest.starts_with("/*") {
        rest.find("*/")? + 2
    } else if rest.starts_with("//") {
        rest.find(['\n', '\r'])?
    } else {
        return None;
    };
    close_bracket(source, at + comment)
}

/// The `[` that `before` ends with, over spaces and comments. A comment is met at its end, so where it
/// starts is tried from the nearest `/*` or `//` outward, and is the one a `[` stands before.
fn open_bracket(before: &str) -> Option<usize> {
    let text = before.trim_end_matches(is_js_whitespace);
    // After a line break, what the last line ends with may be a line comment's: `[ // [`.
    if before[text.len()..].contains(['\n', '\r']) {
        let line = text.rfind(['\n', '\r']).map_or(0, |at| at + 1);
        let found = text[line..]
            .rmatch_indices("//")
            .find_map(|(at, _)| open_bracket(&text[..line + at]));
        if found.is_some() {
            return found;
        }
    }
    if text.ends_with('[') {
        return Some(text.len() - 1);
    }
    let comment = text.strip_suffix("*/")?;
    let from = comment.rfind("*/").map_or(0, |at| at + 2);
    comment[from..]
        .rmatch_indices("/*")
        .find_map(|(at, _)| open_bracket(&comment[..from + at]))
}

#[cfg(test)]
mod tests {
    use super::{close_bracket, open_bracket};

    /// The text from the bracket found before `X` to the one found after it.
    fn brackets(source: &str) -> Option<&str> {
        let at = source.rfind('X').unwrap();
        let open = open_bracket(&source[..at])?;
        source.get(open..=close_bracket(source, at + 1)?)
    }

    #[test]
    fn a_computed_name_runs_from_bracket_to_bracket_over_spaces_and_comments() {
        for name in [
            "[X]",
            "[ X\t]",
            "[/* why */ X]",
            "[X /* after */]",
            "[ // a line\n    X // and\n  ]",
            "[/* a [ b */ X]",
            "[/* a /* b */ X]",
            "[/* one */ /* two */ X /* three */ /* ] */]",
            "[ // [\n X]",
            "[ // a // [\r\n X]",
            "[ /* over\n lines */\n X]",
        ] {
            for before in ["", "static ", "a = b[0]; ", "'/*' + c; /* d */ ", "// e\n"] {
                let source = format!("{before}{name}() {{}}");
                assert_eq!(brackets(&source), Some(name), "{source}");
            }
        }
        assert_eq!(brackets("a(X)"), None);
        assert_eq!(brackets("/* [ */ X]"), None);
    }
}
