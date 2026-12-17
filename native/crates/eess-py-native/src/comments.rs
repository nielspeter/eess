//! The comments a rule reads (`comments()`; plan 0686, task 41): the type ignores, which silence a type checker on their line;
//! and whether one says why. A comment is read from its token, so what a string holds is none, and as a whole: what is left
//! once every instruction to a tool is taken off is the reason, wherever in the comment it is.
//!
//! What silences a whole file is none of them: mypy and pyrefly read `ignore-errors` only where nothing follows it, so no
//! reason can stand beside it. What each tool reads was asked of it (mypy 2.5.0, pyright 1.1.414, ty 1.4.0, pyrefly 1.5.3).
use crate::facts::{Comment, CommentKind};

/// The type checkers whose `<name>: ignore` silences them on its line. mypy's is `type: ignore`, which the others read too.
const CHECKERS: [&str; 4] = ["type", "pyright", "ty", "pyrefly"];

/// The tools a comment instructs by `<name>: <word>`, each with the words it knows: any other is said to a reader.
const TOOLS: [(&str, &[&str]); 10] = [
    ("codespell", &["ignore"]),
    (
        "cspell",
        &[
            "ignore",
            "disable",
            "enable",
            "disable-line",
            "disable-next-line",
            "words",
        ],
    ),
    ("fmt", &["off", "on", "skip"]),
    ("isort", &["off", "on", "skip", "skip_file", "split"]),
    (
        "mypy",
        &[
            "ignore-errors",
            "ignore_errors",
            "disable-error-code",
            "enable-error-code",
        ],
    ),
    (
        "pragma",
        &[
            "no cover",
            "no-cover",
            "nocover",
            "no branch",
            "no-branch",
            "nobranch",
        ],
    ),
    (
        "pylint",
        &["disable", "disable-next", "enable", "skip-file"],
    ),
    ("pyrefly", &["ignore-errors"]),
    ("ruff", &["disable", "enable", "file-ignore", "ignore"]),
    ("yapf", &["disable", "enable"]),
];

/// The tools whose word takes whatever follows it: the words that a spelling checker passes over.
const TAKES_WORDS: [&str; 2] = ["codespell", "cspell"];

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

/// What follows the instruction to a type checker that `text` begins with: `type: ignore[code]`, as CPython reads one, or
/// another checker's own. `ignore` ends there: before an ASCII letter or digit, or a character outside ASCII, it is another
/// word, and so it is before a hyphen for the others.
fn past_type_ignore(text: &str) -> Option<&str> {
    CHECKERS.iter().find_map(|checker| {
        let rest = named(text, checker)?.strip_prefix("ignore")?;
        let next = rest.chars().next();
        let goes_on =
            |c: char| !c.is_ascii() || c.is_ascii_alphanumeric() || c == '-' && *checker != "type";
        (!next.is_some_and(goes_on)).then(|| past_codes(rest))
    })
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
    let ends = !rest.starts_with(|c: char| c.is_alphanumeric() || "-_".contains(c));
    (ends && head.eq_ignore_ascii_case(word)).then_some(rest)
}

/// What follows the list that `text` begins with, apart by commas, blanks after them or not: `=no-member, invalid-name`.
fn past_list(text: &str) -> &str {
    let is_of_a_name = |c: char| c.is_ascii_alphanumeric() || "-_\"".contains(c);
    let Some(mut rest) = text.strip_prefix('=') else {
        return text;
    };
    loop {
        rest = blanks(rest).trim_start_matches(is_of_a_name);
        match blanks(rest).strip_prefix(',') {
            Some(more) => rest = more,
            None => return rest,
        }
    }
}

/// What follows the instruction to a tool that `text` begins with.
fn past_instruction(text: &str) -> Option<&str> {
    if let Some(rest) = past_type_ignore(text) {
        return Some(rest);
    }
    // A waiver of eess's is its own rule's, with its own reason.
    if text.starts_with("eess-exclude") {
        return Some("");
    }
    let of_a_linter = ["ruff", "flake8"].iter().find_map(|tool| named(text, tool));
    for linter in ["noqa", "nosec"] {
        if let Some(rest) = past_word(of_a_linter.unwrap_or(text), linter) {
            return Some(past_linter_codes(rest));
        }
    }
    TOOLS.iter().find_map(|(tool, words)| {
        let said = named(text, tool)?;
        let rest = words.iter().find_map(|word| past_word(said, word))?;
        let takes_words = TAKES_WORDS.contains(tool);
        Some(if takes_words {
            ""
        } else {
            past_codes(past_list(rest))
        })
    })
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

/// `haveAReason()`: that the type ignore `comment` gives none, or `None` where it does: by a word or a number in it that
/// instructs no tool.
pub(crate) fn without_a_reason(comment: &Comment) -> Option<String> {
    let has = parts(&comment.text).any(says_something);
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
            "# mypy: ignore-errors",
            "# pyrefly: ignore-errors",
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
        let has = |comment: &str| {
            assert_eq!(kind(comment), Some(CommentKind::TypeIgnore), "{comment}");
            parts(comment).any(says_something)
        };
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
            "# type: ignore[misc]  # mypy: false-positive",
            "# type: ignore[misc]  # pyright: bug",
            "# type: ignore[misc]  # pylint: no such member",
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
            "# type: ignore  # pragma: nocover",
            "# type: ignore  # pragma: no-cover",
            "# type: ignore  # ruff: noqa: E501",
            "# type: ignore  # ruff: ignore[E501]",
            "# type: ignore  # pylint: disable=no-member,invalid-name",
            "# type: ignore  # fmt: skip",
            "# type: ignore  # nosec B101",
            "# type: ignore[a], pyright: ignore[b]",
            "# type: ignore  # pylint: disable=no-member, invalid-name",
            "# type: ignore  # mypy: disable-error-code=\"misc, assignment\"",
            "# type: ignore  # mypy: ignore-errors",
            "# type: ignore  # pyrefly: ignore-errors",
            "# type: ignore  # isort: skip_file",
            "# type: ignore  # codespell:ignore fo, ba",
            "# type: ignore  # eess-exclude a/b",
            "# type: ignore  # eess-exclude a/b: the waiver's own",
            "# noqa: F401  # type: ignore",
        ] {
            assert!(!has(comment), "{comment}");
        }
    }
}
