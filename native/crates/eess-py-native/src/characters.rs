//! The character names a string's `\N{…}` reads (plan 0686, task 6). Ruff's tables, vendored, hold
//! those of Unicode 17.0; a CPython reads those of its own Unicode, so each name newer than 3.12's
//! is recorded with the version that added it ([`crate::tables`], written by
//! `conformance/record/py/tables.py`), and the forms 3.12 reads otherwise are here.

use crate::PyVersion;
use crate::tables::{ALIASED_SINCE, NAMED_SINCE};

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
    let code = u32::from(character);
    let newer = NAMED_SINCE
        .iter()
        .find(|(_, ranges)| ranges.iter().any(|&(lo, hi)| (lo..=hi).contains(&code)))
        .map(|&(since, _)| since)
        .into_iter()
        .chain(
            ALIASED_SINCE
                .iter()
                .find(|&&(alias, _)| alias == name_in_capitals)
                .map(|&(_, since)| since),
        );
    newer.max().is_none_or(|since| since <= version)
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
