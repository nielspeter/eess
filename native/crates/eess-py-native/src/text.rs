//! A source's text from its bytes, as CPython reads a module's (plan 0686, task 8, decision 3;
//! ADR-026 clause 5): UTF-8, with a byte-order mark or a coding cookie that agrees, and ASCII under
//! an ASCII cookie. A cookie naming any other codec, and bytes that are not UTF-8, are declined by
//! name. This is the one place a source's bytes become text: whatever reads a module reads it here,
//! which the lint configuration holds (`disallowed-methods` in `native/clippy.toml`).

use crate::tables::{ASCII, UTF_8};
use crate::{Declined, Parse, PyVersion};

const MARK: &[u8] = "\u{feff}".as_bytes();

/// `bytes` as UTF-8.
#[expect(
    clippy::disallowed_methods,
    reason = "the door itself: `text` reads the cookie before, and `shown` judges nothing"
)]
fn utf_8(bytes: &[u8]) -> Option<&str> {
    std::str::from_utf8(bytes).ok()
}

/// The text of a source of these `bytes` as a report shows it, its byte-order mark taken off as [`text`] takes it, so a line of
/// one is a line of the other; `None` of bytes that are not UTF-8. A source that Python refuses is shown too, so nothing is
/// judged by this text.
pub(crate) fn shown(bytes: &[u8]) -> Option<&str> {
    utf_8(bytes.strip_prefix(MARK).unwrap_or(bytes))
}

/// The text of a source of these `bytes` as `version` reads them, its byte-order mark taken off as
/// CPython's tokenizer takes it, so a place in the text is a place CPython counts; else the answer
/// the source gives, in CPython's order: a NUL byte, then its cookie, then its bytes.
pub fn text(bytes: &[u8], version: PyVersion) -> Result<&str, Parse> {
    if memchr::memchr(0, bytes).is_some() {
        return Err(refused(
            "source code string cannot contain null bytes".to_owned(),
        ));
    }
    let (marked, bytes) = match bytes.strip_prefix(MARK) {
        Some(rest) => (true, rest),
        None => (false, bytes),
    };
    if let Some(name) = cookie(bytes) {
        let normal = normal(name);
        if marked && normal != "utf-8" {
            return Err(refused(format!("encoding problem: {normal} with BOM")));
        }
        if normal != "utf-8" && !finds(&["utf_8", "utf_8_sig"], &UTF_8, name, version) {
            if !finds(&["ascii"], &ASCII, name, version) {
                return Err(Parse::Declined {
                    reason: Declined::Encoding(name.to_owned()),
                });
            }
            if let Some(message) = not_ascii(bytes) {
                return Err(refused(message));
            }
        }
    }
    let text = utf_8(bytes).ok_or(Parse::Declined {
        reason: Declined::NotUtf8,
    })?;
    // Ruff's lexer takes a mark at the start of what it reads off again, where CPython refuses a
    // second.
    if text.starts_with('\u{feff}') {
        return Err(refused("invalid non-printable character U+FEFF".to_owned()));
    }
    Ok(text)
}

/// The syntax error of a source as a whole, at its start: CPython names no place, or the first
/// character.
fn refused(message: String) -> Parse {
    Parse::SyntaxError { message, offset: 0 }
}

/// The codec name of a source's coding cookie, as it is written (PEP 263), as CPython's tokenizer
/// finds it (`check_coding_spec`): `coding:` or `coding=`, blanks, and a name, in a comment alone on
/// the first line, or on the second where the first is blank or a comment.
fn cookie(bytes: &[u8]) -> Option<&str> {
    let (first, rest) = first_line(bytes);
    if let Some(name) = named(first) {
        return Some(name);
    }
    if !first.is_empty() && !first.starts_with(b"#") {
        return None;
    }
    let rest = rest.strip_prefix(b"\r\n").or_else(|| rest.get(1..))?;
    named(first_line(rest).0)
}

/// The first line of `bytes`, without the blanks it starts with, and the rest from its break on.
fn first_line(bytes: &[u8]) -> (&[u8], &[u8]) {
    let is_break = |byte: &u8| matches!(byte, b'\n' | b'\r');
    let end = bytes.iter().position(is_break).unwrap_or(bytes.len());
    let (line, rest) = bytes.split_at(end);
    let is_blank = |byte: &u8| matches!(byte, b' ' | b'\t' | b'\x0c');
    let blanks = line.iter().take_while(|byte| is_blank(byte)).count();
    (line.split_at(blanks).1, rest)
}

/// The codec named by `comment`, where it is one and names one.
fn named(comment: &[u8]) -> Option<&str> {
    comment.strip_prefix(b"#")?;
    memchr::memmem::find_iter(comment, b"coding").find_map(|at| {
        let after = comment.get(at + b"coding".len()..)?;
        let after = after
            .strip_prefix(b":")
            .or_else(|| after.strip_prefix(b"="))?;
        let blanks = after.iter().take_while(|byte| matches!(byte, b' ' | b'\t'));
        let name = after.get(blanks.count()..)?;
        let length = name
            .iter()
            .take_while(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'));
        utf_8(name.get(..length.count())?).filter(|name| !name.is_empty())
    })
}

/// A cookie's codec name as CPython's tokenizer compares it (`get_normal_name`): the spellings of
/// UTF-8 and of Latin-1 it knows by their first twelve characters, any other as it is written.
fn normal(name: &str) -> &str {
    let start: String = name
        .chars()
        .take(12)
        .map(|c| {
            if c == '_' {
                '-'
            } else {
                c.to_ascii_lowercase()
            }
        })
        .collect();
    let is = |known: &str| {
        start
            .strip_prefix(known)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
    };
    if is("utf-8") {
        "utf-8"
    } else if ["latin-1", "iso-8859-1", "iso-latin-1"].into_iter().any(is) {
        "iso-8859-1"
    } else {
        name
    }
}

/// Whether Python's `encodings` finds one of the codecs `modules` for `name`, by its own name or by
/// one of its `aliases` that `version` has: the name in lower case, whatever is neither a letter, a
/// digit nor a dot between two of its parts read as one `_`, and for an alias its dots as `_` too.
fn finds(modules: &[&str], aliases: &[(&str, PyVersion)], name: &str, version: PyVersion) -> bool {
    let lower = name.to_ascii_lowercase();
    let parts: Vec<&str> = lower
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '.'))
        .filter(|part| !part.is_empty())
        .collect();
    let spelled = parts.join("_");
    let known = |name: &str| {
        aliases
            .iter()
            .any(|&(alias, since)| alias == name && since <= version)
    };
    modules.contains(&spelled.as_str()) || known(&spelled) || known(&spelled.replace('.', "_"))
}

/// Python's ASCII codec's message for the first byte of `bytes` that is not ASCII, which counts each
/// line break as one byte; `None` where there is none.
fn not_ascii(bytes: &[u8]) -> Option<String> {
    let at = bytes.iter().position(|byte| !byte.is_ascii())?;
    let (before, rest) = bytes.split_at(at);
    let at = at - memchr::memmem::find_iter(before, b"\r\n").count();
    Some(format!(
        "'ascii' codec can't decode byte {:#04x} in position {at}: ordinal not in range(128)",
        rest.first()?
    ))
}
