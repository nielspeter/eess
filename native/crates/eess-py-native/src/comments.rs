//! The comments a rule reads (`comments()`; plan 0686, task 41): those that silence a type checker, and eess's own
//! waivers; and whether one says why. A comment is read from its token, so what a string holds is none, and as a whole:
//! what is left once every instruction to a tool is taken off is the reason, wherever in the comment it is.
use eess_kernel::exclusion_comments::{WarningKind, parse_exclusion_comments};

use crate::facts::{Comment, CommentKind};

/// The type checkers whose `<name>: ignore` silences them on its line. mypy's is `type: ignore`, which the others read too.
const CHECKERS: [&str; 4] = ["type", "pyright", "ty", "pyrefly"];

/// The tools a comment instructs by `<name>: <word>`.
const TOOLS: [&str; 12] = [
    "black",
    "codespell",
    "cspell",
    "flake8",
    "fmt",
    "isort",
    "mypy",
    "pragma",
    "pylint",
    "pyright",
    "ruff",
    "yapf",
];

/// `text` with the blanks before it taken off.
fn blanks(text: &str) -> &str {
    text.trim_start_matches([' ', '\t'])
}

/// What follows `<name>:` and its blanks, where `text` begins so.
fn named<'t>(text: &'t str, name: &str) -> Option<&'t str> {
    text.strip_prefix(name)?.strip_prefix(':').map(blanks)
}

/// What follows the codes in brackets that `text` begins with, or all of it.
fn past_codes(text: &str) -> &str {
    let codes = blanks(text).strip_prefix('[');
    codes
        .and_then(|rest| rest.split_once(']'))
        .map_or(text, |(_, rest)| rest)
}

/// What follows the instruction to a type checker that `text` begins with: `type: ignore[code]`, as CPython reads one, the
/// other checkers' own, and mypy's for a whole file. `ignore` ends there: before an ASCII letter or digit, or a character
/// outside ASCII, it is another word.
fn past_type_ignore(text: &str) -> Option<&str> {
    if let Some(rest) = named(text, "mypy") {
        return rest.strip_prefix("ignore-errors");
    }
    let rest = CHECKERS
        .iter()
        .find_map(|checker| named(text, checker)?.strip_prefix("ignore"))?;
    let next = rest.chars().next();
    let ends = next.is_none_or(|c| c.is_ascii() && !c.is_ascii_alphanumeric());
    ends.then(|| past_codes(rest))
}

/// Whether `word` is a rule's code as a linter writes one: letters, then digits (`E501`, `BLE001`).
fn is_a_code(word: &str) -> bool {
    let digits = word.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    digits.len() < word.len() && !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())
}

/// What follows the linters' codes that `text` begins with, apart by commas or blanks.
fn past_linter_codes(mut text: &str) -> &str {
    loop {
        let next = text.trim_start_matches([' ', '\t', ',', ':']);
        let end = next.find(|c: char| !c.is_ascii_alphanumeric());
        let (word, rest) = next.split_at(end.unwrap_or(next.len()));
        if !is_a_code(word) {
            return text;
        }
        text = rest;
    }
}

/// `text` without `word`, where it begins with it as a word, in any letter case.
fn past_word<'t>(text: &'t str, word: &str) -> Option<&'t str> {
    let (head, rest) = text.split_at_checked(word.len())?;
    let ends = !rest.starts_with(|c: char| c.is_alphanumeric());
    (ends && head.eq_ignore_ascii_case(word)).then_some(rest)
}

/// What follows the instruction to a tool that `text` begins with.
fn past_instruction(text: &str) -> Option<&str> {
    if let Some(rest) = past_type_ignore(text) {
        return Some(rest);
    }
    for linter in ["noqa", "nosec"] {
        if let Some(rest) = past_word(text, linter) {
            return Some(past_linter_codes(rest));
        }
    }
    let rest = TOOLS.iter().find_map(|tool| named(text, tool))?;
    if past_word(rest, "noqa").is_some() {
        return past_instruction(rest);
    }
    for said in ["no cover", "no branch"] {
        if let Some(rest) = past_word(rest, said) {
            return Some(rest);
        }
    }
    // `skip`, `off`, `disable=no-member,invalid-name`, `ignore[E501]`.
    let word = |c: char| !(c.is_ascii_alphanumeric() || "-_=,".contains(c));
    let end = rest.find(word).unwrap_or(rest.len());
    Some(past_codes(rest.split_at(end).1))
}

/// The parts of a comment, each after a `#` of it, its blanks taken off.
fn parts(comment: &str) -> impl Iterator<Item = &str> {
    comment.split('#').skip(1).map(blanks)
}

/// The kind of a comment a rule reads. An instruction begins the comment, or what follows another `#` in it, as pyright
/// reads one; a sentence that speaks of `type: ignore` is none.
pub(crate) fn kind(comment: &str) -> Option<CommentKind> {
    if parts(comment).any(|part| past_type_ignore(part).is_some()) {
        Some(CommentKind::TypeIgnore)
    } else if comment.contains("eess-exclude") {
        Some(CommentKind::EessExclude)
    } else {
        None
    }
}

/// Whether `part` holds a letter or a digit that is no instruction's.
fn says_something(mut part: &str) -> bool {
    loop {
        part = part.trim_start_matches(|c: char| !c.is_alphanumeric());
        match past_instruction(part) {
            Some(rest) => part = rest,
            None => return !part.is_empty(),
        }
    }
}

/// Whether a comment says why it is there: a waiver as the kernel's one parser reads it (ADR-012), which says what it
/// waives and then why, and any other by a word or a number in it that instructs no tool.
fn has_a_reason(comment: &str, kind: CommentKind) -> bool {
    match kind {
        CommentKind::TypeIgnore => parts(comment).any(says_something),
        CommentKind::EessExclude => {
            let as_code = format!("//{}", comment.trim_start_matches('#'));
            let read = parse_exclusion_comments(&as_code, "waiver.ts", None);
            let undocumented = |kind| kind == WarningKind::Undocumented;
            !read
                .warnings
                .iter()
                .any(|warning| undocumented(warning.kind))
        }
    }
}

/// `haveAReason()`: that `comment` gives none, or `None` where it does.
pub(crate) fn without_a_reason(comment: &Comment) -> Option<String> {
    let has = has_a_reason(&comment.text, comment.kind);
    (!has).then(|| format!("`{}` gives no reason", comment.text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_comment_that_silences_a_type_checker_is_one_by_its_grammar() {
        let is = |comment: &str| kind(comment) == Some(CommentKind::TypeIgnore);
        for comment in [
            "# type: ignore",
            "#type:ignore[attr-defined]  # because",
            // As CPython 3.12 to 3.15 read them (`type_ignores`).
            "# type: ignore_foo",
            "#\ttype:\tignore-x",
            "# pyright: ignore[reportMissingImports]",
            "# ty: ignore[invalid-argument-type]",
            "# pyrefly: ignore",
            "# mypy: ignore-errors",
            "# noqa: F401  # type: ignore",
            "# a reason first  # type: ignore[misc]",
        ] {
            assert!(is(comment), "{comment}");
        }
        for comment in [
            "# type: ignored",
            "# type: int",
            "# type: ignoreé",
            "# type : ignore",
            "# Type: ignore",
            "# remove the type: ignore below",
            "# mypy: disallow-untyped-defs",
            "# pyright: basic",
            "# noqa",
        ] {
            assert!(!is(comment), "{comment}");
        }
        assert_eq!(
            kind("# eess-exclude a/b: why"),
            Some(CommentKind::EessExclude)
        );
        assert_eq!(kind("# plain"), None);
    }

    #[test]
    fn a_reason_is_what_is_left_once_the_instructions_are_taken_off() {
        let has = |comment: &str| has_a_reason(comment, kind(comment).unwrap());
        for comment in [
            "# type: ignore  # the stubs are wrong",
            "# type: ignore[attr-defined] - set by the plugin",
            "# type: ignore[misc] (see the docs)",
            "# type: ignore[misc]  # mypy#4125  # noqa: E501",
            "# type: ignore  # noqa: F401 used by the tests",
            "# the stubs are wrong  # type: ignore[misc]",
            "# type: ignore[misc]  # GH-12",
            "# type: ignore[misc]  # 1234",
            "# type: ignore  # årsag",
            "# pyright: ignore[reportPrivateUsage]  # ty: ignore — narrows it",
            "# type: ignore[misc  # an open bracket",
            "# type: ignore  # pragma: no cover on Windows",
            "# eess-exclude a/b: why",
            "# eess-exclude-end",
        ] {
            assert!(has(comment), "{comment}");
        }
        for comment in [
            "# type: ignore",
            "# type: ignore[attr-defined]",
            "# type: ignore [attr-defined]",
            "# type: ignore[a, b]  #",
            "# type: ignore[misc] --",
            "# type: ignore[misc]  # noqa: E501, F401",
            "# type: ignore[misc]  # NOQA E501",
            "# type: ignore  # noqa:E501,F401 # pragma: no cover",
            "# type: ignore  # ruff: noqa: E501",
            "# type: ignore  # ruff: ignore[E501]",
            "# type: ignore  # pylint: disable=no-member,invalid-name",
            "# type: ignore  # fmt: skip",
            "# type: ignore  # nosec B101",
            "# type: ignore[a], pyright: ignore[b]",
            "# mypy: ignore-errors",
            "# noqa: F401  # type: ignore",
            "# eess-exclude a/b",
            "# eess-exclude-start a/b",
        ] {
            assert!(!has(comment), "{comment}");
        }
    }
}
