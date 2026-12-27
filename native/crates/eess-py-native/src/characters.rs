//! The character names a string's `\N{…}` reads (plan 0686, task 6). Ruff's tables, vendored, hold
//! those of Unicode 17.0; a CPython reads those of its own Unicode, so each name newer than 3.12's
//! is recorded with the version that added it ([`crate::tables`], written by
//! `conformance/record/py/tables.py`), and the forms 3.12 reads otherwise are here. So are the
//! characters a name may hold (task 7), which Ruff's lexer reads by a Unicode newer than any CPython's
//! that eess-py claims, and those printed.

use ruff_python_ast::token::{TokenKind, Tokens};
use ruff_text_size::{Ranged, TextLen};

use crate::PyVersion;
use crate::checks::Refused;
use crate::tables::{ALIASED_SINCE, CHARACTERS};

/// The names CPython makes of a character's own code point or syllable, by what each begins with.
const MADE: [&str; 3] = [
    "CJK UNIFIED IDEOGRAPH-",
    "TANGUT IDEOGRAPH-",
    "HANGUL SYLLABLE ",
];

/// Whether `\N{name}` in a string names a character as `version` reads it.
pub(crate) fn reads(name: &str, version: PyVersion) -> bool {
    let Some(character) = unicode_names2::character(name) else {
        return false;
    };
    let name_in_capitals = name.to_ascii_uppercase();
    let made = MADE
        .iter()
        .find_map(|start| name_in_capitals.strip_prefix(start));
    if let Some(rest) = made {
        // CPython 3.12 reads a made name in capitals only, and a code point of four digits after a
        // zero; 3.13 reads it in either case, and no leading zero.
        let as_written = if version == PyVersion::Py312 {
            name == name_in_capitals
        } else {
            !rest.starts_with('0')
        };
        if !as_written {
            return false;
        }
    }
    let newer = since(character).named.into_iter().chain(
        ALIASED_SINCE
            .iter()
            .find(|&&(alias, _)| alias == name_in_capitals)
            .map(|&(_, since)| since),
    );
    newer.max().is_none_or(|since| since <= version)
}

/// The first version that reads a character so; `None` where none does ([`CHARACTERS`]).
#[derive(Default)]
struct Since {
    in_a_name: Option<PyVersion>,
    printed: Option<PyVersion>,
    /// `None` too where the oldest version reads its name.
    named: Option<PyVersion>,
}

fn since(character: char) -> Since {
    let code = u32::from(character);
    let at = CHARACTERS.partition_point(|&(_, last, ..)| last < code);
    match CHARACTERS.get(at) {
        Some(&(first, _, in_a_name, printed, named)) if first <= code => Since {
            in_a_name,
            printed,
            named,
        },
        _ => Since::default(),
    }
}

/// Whether `version` reads `character` in a name, where Ruff's lexer does.
fn in_a_name(character: char, version: PyVersion) -> bool {
    character.is_ascii()
        || since(character)
            .in_a_name
            .is_some_and(|since| since <= version)
}

/// The first character in a name of `source` that `version` does not read there: its Unicode has not
/// the character, or not as one of a name.
pub(crate) fn first_refused(source: &str, tokens: &Tokens, version: PyVersion) -> Option<Refused> {
    if source.is_ascii() {
        return None;
    }
    let names = tokens
        .iter()
        .filter(|token| token.kind() == TokenKind::Identifier);
    names.into_iter().find_map(|token| {
        let name = &source[token.range()];
        let (at, character) = name
            .char_indices()
            .find(|&(_, character)| !in_a_name(character, version))?;
        Some(Refused {
            message: in_no_token(character, version).into(),
            offset: token.start() + name[..at].text_len(),
        })
    })
}

/// CPython's words for a character that is in no token. One that `version` does not print is said by
/// its number alone, so none is written into a message that a terminal does not show (bug 0871).
pub(crate) fn in_no_token(character: char, version: PyVersion) -> String {
    let point = u32::from(character);
    let printed = if character.is_ascii() {
        character.is_ascii_graphic()
    } else {
        since(character)
            .printed
            .is_some_and(|since| since <= version)
    };
    if printed {
        format!("invalid character '{character}' (U+{point:04X})")
    } else {
        format!("invalid non-printable character U+{point:04X}")
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;
    use std::path::Path;

    use serde_json::Value;
    use sha2::{Digest, Sha256};

    use super::*;
    use crate::tables::{ASCII, UTF_8};

    /// Every character name CPython was asked, as the recorder asks them: each code point's, in
    /// order, then the aliases, in their file's order.
    fn asked() -> Vec<String> {
        let mut names: Vec<String> = ('\0'..=char::MAX)
            .filter_map(|c| match u32::from(c) {
                code @ (0x17000..=0x187FF | 0x18D00..=0x18D1E) => {
                    Some(format!("TANGUT IDEOGRAPH-{code:X}"))
                }
                _ => unicode_names2::name(c).map(|name| name.to_string()),
            })
            .collect();
        let aliases = include_str!("../vendor/ruff/ruff_unicode_names2/data/NameAliases.txt");
        names.extend(
            aliases
                .lines()
                .filter(|line| !line.is_empty() && !line.starts_with('#'))
                .filter_map(|line| line.split(';').nth(1))
                .map(str::to_owned),
        );
        names
    }

    /// What each CPython was asked (`conformance/cases/py-names`).
    fn recorded() -> Value {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../conformance/cases/py-names/cases.json");
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    /// The count of `lines` and the hash of their list are those recorded.
    fn assert_held(want: &Value, lines: impl Iterator<Item = String>, version: PyVersion) {
        let mut read = 0;
        let mut hash = Sha256::new();
        for line in lines {
            read += 1;
            hash.update(line);
            hash.update("\n");
        }
        let sha256 = hash.finalize().iter().fold(String::new(), |mut hex, byte| {
            write!(hex, "{byte:02x}").unwrap();
            hex
        });
        assert_eq!(
            (&want["read"], &want["sha256"]),
            (&Value::from(read), &Value::from(sha256)),
            "Python {}",
            version.name()
        );
    }

    /// Each version reads in a name, reads first in one, and prints exactly the characters its CPython
    /// does. Which begin a name is Ruff's to say, by its newer Unicode: none that a version reads in a
    /// name began to begin one later.
    #[test]
    fn each_version_reads_and_prints_the_characters_its_cpython_does() {
        let doc = recorded();
        let begins = |c: char| {
            matches!(
                crate::parse(&format!("{c}=1"), PyVersion::Py315),
                crate::Parse::Module { .. }
            )
        };
        let all = || '\u{80}'..=char::MAX;
        let begin: Vec<char> = all()
            .filter(|&c| in_a_name(c, PyVersion::Py315) && begins(c))
            .collect();
        let written = |c: char| format!("{:X}", u32::from(c));
        for version in PyVersion::ALL {
            let want = &doc["answers"][version.name()];
            let reads = |c: &char| in_a_name(*c, version);
            assert_held(
                &want["in_a_name"],
                all().filter(reads).map(written),
                version,
            );
            let first = begin.iter().copied().filter(reads);
            assert_held(&want["first_in_a_name"], first.map(written), version);
            let printed = |c: &char| in_no_token(*c, version).starts_with("invalid character");
            assert_held(
                &want["printed"],
                all().filter(printed).map(written),
                version,
            );
        }
    }

    /// Each version finds its UTF-8 and its ASCII codec by exactly the names its CPython has for them.
    #[test]
    fn each_version_knows_the_codec_names_its_cpython_knows() {
        let doc = recorded();
        for version in PyVersion::ALL {
            let of = |names: &[(&str, PyVersion)], codec: &str| -> Vec<String> {
                let known = names.iter().filter(|(_, since)| *since <= version);
                known.map(|(name, _)| format!("{name} {codec}")).collect()
            };
            let mut known = [of(&UTF_8, "utf_8"), of(&ASCII, "ascii")].concat();
            known.sort();
            let want = &doc["answers"][version.name()]["codecs"];
            assert_held(want, known.into_iter(), version);
        }
    }

    /// Each version reads exactly the names its CPython reads, of every one there is: their count and
    /// the hash of their list.
    #[test]
    fn each_version_reads_the_names_its_cpython_reads() {
        let doc = recorded();
        let names = asked();
        assert_eq!(doc["asked"], names.len());
        for version in PyVersion::ALL {
            let read = names.iter().filter(|name| reads(name, version)).cloned();
            assert_held(&doc["answers"][version.name()], read, version);
        }
        assert_eq!(
            doc["answers"].as_object().unwrap().len(),
            PyVersion::ALL.len()
        );
    }
}
