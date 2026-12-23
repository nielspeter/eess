//! A JavaScript pattern, matched as JavaScript matches it. Case-insensitive matching without `u`
//! is JavaScript's own since the workspace's regress is patched (`vendor/regress/src/js_canon.rs`).
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::Value;

use crate::words::Words;

/// A rule file's pattern compiled, for each of the family's matchers ([`JsRegex`], [`crate::jsre16::Re`] and eess-md's
/// mentions): `source` with its `flags`, or why it is refused, naming the pattern. What `RegExp` refuses of the flags is
/// refused here (one that ECMAScript lacks, one written twice, `u` with `v`), for the reader beneath skips what it does
/// not know and would judge another pattern (bug 0865). `read` is what is compiled where a matcher wrote the source
/// again; `g`, `y` and `d` say where a search goes on, which is the matcher's.
pub fn compiled(source: &str, flags: &str, read: Option<&str>) -> Result<regress::Regex, String> {
    let pattern = JsRegex::display(source, flags);
    let refused = |why: String| format!("pattern {pattern}: {why}");
    for (at, flag) in flags.char_indices() {
        if !"dgimsuvy".contains(flag) {
            return Err(refused(format!(
                "ECMAScript has no flag `{flag}`; its flags are d, g, i, m, s, u, v and y"
            )));
        }
        if flags[..at].contains(flag) {
            return Err(refused(format!("the flag `{flag}` is written twice")));
        }
    }
    if flags.contains('u') && flags.contains('v') {
        return Err(refused("the flags `u` and `v` exclude each other".into()));
    }
    let kept: String = flags.chars().filter(|c| !"gyd".contains(*c)).collect();
    regress::Regex::with_flags(read.unwrap_or(source), kept.as_str())
        .map_err(|e| format!("pattern {pattern} is not read by the native engine: {e}"))
}

/// Why a plan was refused, as a dialect says it: where the plan holds a pattern that is refused, that one and the step it
/// was given to, as the rule's host spells it (bug 0866); else `why`, the reader's own reason. A reader that takes a text or a pattern says of one it
/// could not compile that it is neither, or says the compiler's words alone, in a rule that may hold several.
pub fn why_refused(plan: &Value, words: &Words, why: String) -> String {
    refused_pattern(plan, None, words).unwrap_or(why)
}

/// The first pattern of a plan (`{ regex, flags }`) that is refused, with the innermost step it was given to.
fn refused_pattern(value: &Value, step: Option<&str>, words: &Words) -> Option<String> {
    match value {
        Value::Array(items) => items.iter().find_map(|v| refused_pattern(v, step, words)),
        Value::Object(fields) => {
            if let Some(source) = fields.get("regex").and_then(Value::as_str) {
                let flags = fields.get("flags").and_then(Value::as_str);
                let why = compiled(source, flags.unwrap_or_default(), None).err()?;
                let Some(step) = step else { return Some(why) };
                return Some(format!("{}(): {why}", words.step(step)));
            }
            let named = fields.get("args").and(fields.get("name"));
            let step = named.and_then(Value::as_str).or(step);
            fields
                .values()
                .find_map(|v| refused_pattern(v, step, words))
        }
        _ => None,
    }
}

/// What is wrong with a pattern an author wrote in a language whose patterns are not ECMAScript's, with what to write;
/// `None` for one ECMAScript reads as that author does. Its host asks at the call (ADR-027 clause 4).
///
/// Refused beside what [`compiled`] refuses: what both languages take and read otherwise, over texts of ASCII. A waiver
/// that means another pattern waives another finding, or none, and nothing says so. Which forms those are was measured,
/// Python's `re` against `RegExp` (`jsre/python.rs`). A backreference is one of them, whatever its group: ECMAScript
/// matches an empty text for a group that took no part, and empties each at every round of a loop it is in.
pub fn pattern_fault(source: &str, flags: &str) -> Option<String> {
    let why = read_otherwise(source, flags).or_else(|| flag_refused(flags));
    match why {
        Some(why) => Some(format!(
            "pattern {}: {why}",
            JsRegex::display(source, flags)
        )),
        None => compiled(source, flags, None).err(),
    }
}

/// A flag a rule's pattern has no use for, or that ECMAScript lacks, with those it takes.
fn flag_refused(flags: &str) -> Option<String> {
    let flag = flags.chars().find(|c| !"imsuv".contains(*c))?;
    Some(if "dgy".contains(flag) {
        format!(
            "the flag `{flag}` says where a search goes on, and a rule asks only whether a text holds the pattern: leave it out"
        )
    } else {
        format!("ECMAScript has no flag `{flag}`; a rule's pattern takes i, m, s, u and v")
    })
}

/// The first form of `source` that another language reads and ECMAScript does not, or reads otherwise.
fn read_otherwise(source: &str, flags: &str) -> Option<String> {
    if let Some(c) = source.chars().find(|c| ('\u{1}'..='\u{8}').contains(c)) {
        return Some(format!(
            "it holds the character U+{:04X}, which a text that is not raw makes of a backslash and what follows it: write the pattern as a raw text",
            u32::from(c)
        ));
    }
    let by_property = flags.contains(['u', 'v']);
    let mut in_class = false;
    let mut rest = source;
    while let Some(c) = rest.chars().next() {
        let after = &rest[c.len_utf8()..];
        let found = match c {
            '\\' => reference_back(after)
                .filter(|_| !in_class)
                .or_else(|| foreign_escape(after, by_property, flags.contains('m'))),
            '[' if !in_class && after.starts_with(']') => {
                Some("`[]` is a class of no character in ECMAScript: write `[\\]` for one that begins with `]`".into())
            }
            '[' if !in_class && after.starts_with("^]") => {
                Some("`[^]` is a class of every character in ECMAScript: write `[^\\]` for one that leaves `]` out".into())
            }
            '{' if !in_class => open_repeat(after),
            '(' if !in_class => foreign_group(after),
            _ => None,
        };
        if found.is_some() {
            return found;
        }
        match c {
            '[' => in_class = true,
            ']' => in_class = false,
            _ => {}
        }
        // An escape is read with what it escapes.
        let escaped = after.chars().next().filter(|_| c == '\\');
        rest = &after[escaped.map_or(0, char::len_utf8)..];
    }
    None
}

/// `\1` or `\k<name>`, read after its backslash.
fn reference_back(after: &str) -> Option<String> {
    let end = match after.as_bytes().first()? {
        b'1'..=b'9' => after.find(|c: char| !c.is_ascii_digit()),
        b'k' if after.starts_with("k<") => after.find('>').map(|at| at + 1),
        _ => return None,
    };
    let written = &after[..end.unwrap_or(after.len())];
    Some(refused_reference(&format!("\\{written}")))
}

/// Why no pattern refers back to a group, however that is written.
fn refused_reference(written: &str) -> String {
    format!(
        "`{written}` refers back to a group, and ECMAScript takes an empty text where the group took no part, or took it in an earlier round of a loop: it may match more than you meant, so write out what the group may hold"
    )
}

/// `\Z` and its like: a letter after a backslash that is no escape of ECMAScript's, which reads it as the letter.
fn foreign_escape(after: &str, by_property: bool, by_line: bool) -> Option<String> {
    let letter = after.chars().next().filter(char::is_ascii_alphabetic)?;
    let hex =
        |n: usize| after.len() > n && after.bytes().skip(1).take(n).all(|b| b.is_ascii_hexdigit());
    let known = match letter {
        'b' | 'B' | 'd' | 'D' | 'w' | 'W' | 's' | 'S' | 'n' | 'r' | 't' | 'f' | 'v' => true,
        'x' => hex(2),
        'u' => hex(4) || (by_property && after[1..].starts_with('{')),
        'p' | 'P' => by_property,
        'c' => after[1..].starts_with(|c: char| c.is_ascii_alphabetic()),
        _ => false,
    };
    if known {
        return None;
    }
    let write = match letter {
        // With `m` both are a line's, so what is advised would match more than what was written.
        'A' if by_line => {
            ": write `^`, and leave out the flag `m`, with which that is the start of every line"
        }
        'Z' | 'z' if by_line => {
            ": write `$`, and leave out the flag `m`, with which that is the end of every line"
        }
        'A' => ": write `^` for the start of the text",
        'Z' | 'z' => ": write `$` for the end of the text",
        'p' | 'P' => " without the flag `u`: give it",
        _ => ": write the character itself, or `\\u` and its four digits",
    };
    Some(format!(
        "`\\{letter}` is no escape of ECMAScript's, which reads it as the letter{write}"
    ))
}

/// `{,3}`: at most three in another language, and those four characters in ECMAScript.
fn open_repeat(after: &str) -> Option<String> {
    let most = after.strip_prefix(',')?.split_once('}')?.0;
    most.bytes().all(|b| b.is_ascii_digit()).then(|| {
        format!("`{{,{most}}}` repeats nothing in ECMAScript, which reads it as text: write `{{0,{most}}}`")
    })
}

/// `(?P<name>…)`, `(?P=name)`, `(?i)` and `(?#…)`: groups of another language's, each with ECMAScript's.
fn foreign_group(after: &str) -> Option<String> {
    let inner = after.strip_prefix('?')?;
    if let Some(name) = inner.strip_prefix("P<") {
        let name = name.split('>').next().unwrap_or_default();
        return Some(format!(
            "ECMAScript has no `(?P<{name}>`: write `(?<{name}>`"
        ));
    }
    if let Some(name) = inner.strip_prefix("P=") {
        let name = name.split(')').next().unwrap_or_default();
        return Some(refused_reference(&format!("(?P={name})")));
    }
    if inner.starts_with('#') {
        return Some("ECMAScript has no comment within a pattern: leave it out".into());
    }
    let (letters, _) = inner.split_once(')')?;
    (!letters.is_empty() && letters.bytes().all(|b| b.is_ascii_alphabetic())).then(|| {
        format!("ECMAScript has no `(?{letters})`: its flags stand beside the text, `i`, `m` and `s` among them")
    })
}

#[derive(Debug)]
pub struct JsRegex {
    regex: regress::Regex,
    /// The `g` or `y` flag: `test` then starts where the last match ended.
    keeps_place: bool,
    sticky: bool,
    /// The source names a character outside the BMP: the engine then has to read pairs as characters.
    pairs: bool,
    /// `lastIndex`, in UTF-16 units.
    last_index: AtomicUsize,
}

impl Clone for JsRegex {
    fn clone(&self) -> Self {
        Self {
            regex: self.regex.clone(),
            keeps_place: self.keeps_place,
            sticky: self.sticky,
            pairs: self.pairs,
            last_index: AtomicUsize::new(self.last_index.load(Ordering::Relaxed)),
        }
    }
}

impl JsRegex {
    pub fn new(source: &str, flags: &str) -> Result<Self, String> {
        let (global, sticky) = (flags.contains('g'), flags.contains('y'));
        Ok(Self {
            regex: compiled(source, flags, None)?,
            keeps_place: global || sticky,
            sticky,
            pairs: source.chars().any(|c| c.len_utf16() == 2),
            last_index: AtomicUsize::new(0),
        })
    }

    /// The first match in a text of UTF-16 units, from a unit. Without `u`, JavaScript matches unit
    /// by unit, so `.` takes half of a character outside the BMP; the engine does that unless the
    /// pattern itself names such a character, which it can only match as a pair. (A pattern that
    /// does both is matched as pairs: the one case left where this differs from JavaScript.)
    fn first(&self, units: &[u16], from: usize) -> Option<regress::Match> {
        if self.pairs {
            self.regex.find_from_utf16(units, from).next()
        } else {
            self.regex.find_from_ucs2(units, from).next()
        }
    }

    /// Whether the pattern matches anywhere in the text: a search from the start, whatever the flags.
    pub fn is_match(&self, text: &str) -> bool {
        // Without `u` a pattern sees UTF-16 units, so half of a character outside the BMP can
        // match on its own: such a text is searched as units.
        if text.chars().any(|c| c.len_utf16() == 2) {
            let units: Vec<u16> = text.encode_utf16().collect();
            return self.first(&units, 0).is_some();
        }
        self.regex.find(text).is_some()
    }

    /// `pattern.test(text)`. With `g` or `y` the pattern remembers where its last match ended and
    /// starts there, on whatever text comes next; a miss sends it back to the start.
    pub fn test(&self, text: &str) -> bool {
        if !self.keeps_place {
            return self.is_match(text);
        }
        // `lastIndex` counts UTF-16 units, and may stand between the halves of a character.
        let units: Vec<u16> = text.encode_utf16().collect();
        let from = self.last_index.load(Ordering::Relaxed);
        let found = if from > units.len() {
            None
        } else {
            self.first(&units, from)
                .filter(|m| !self.sticky || m.start() == from)
        };
        match found {
            Some(m) => {
                self.last_index.store(m.end(), Ordering::Relaxed);
                true
            }
            None => {
                self.last_index.store(0, Ordering::Relaxed);
                false
            }
        }
    }

    /// `String(pattern)`: `/source/flags`, with the flags as they were written.
    pub fn display(source: &str, flags: &str) -> String {
        format!("/{source}/{flags}")
    }
}

#[cfg(test)]
mod python;

#[cfg(test)]
mod tests {
    use super::{JsRegex, why_refused};
    use crate::words::{TYPESCRIPT, Words};
    use serde_json::{Value, json};

    /// Node's `RegExp` (`tests/eess_pool/record.mjs`), each pattern handed over as its `source` and
    /// `flags`: `String(pattern)`, and each `test` in turn with the `lastIndex` it leaves (`g`,
    /// `y`, both; a match at the end; an index past a shorter text; halves of a character outside
    /// the BMP).
    #[test]
    fn patterns_test_as_javascript_s_do() {
        let doc: Value = serde_json::from_str(include_str!("../tests/eess_pool/js.json")).unwrap();
        assert_eq!(doc["schema"], "eess-pool-answers/1");
        for case in doc["regexes"].as_array().unwrap() {
            let (source, flags) = (
                case["source"].as_str().unwrap(),
                case["flags"].as_str().unwrap(),
            );
            assert_eq!(
                JsRegex::display(source, flags),
                case["shown"].as_str().unwrap()
            );
            let re = JsRegex::new(source, flags).unwrap();
            for t in case["tests"].as_array().unwrap() {
                let text = t[0].as_str().unwrap();
                assert_eq!(
                    re.test(text),
                    t[1] == true,
                    "{source}/{flags} on {text}: {case}"
                );
                assert_eq!(
                    re.last_index.load(std::sync::atomic::Ordering::Relaxed),
                    t[2].as_u64().unwrap() as usize,
                    "lastIndex after {text}: {case}"
                );
            }
        }
    }

    /// A refused pattern is named with the innermost step it was given to, and a plan with none keeps the reader's reason.
    #[test]
    fn a_refused_pattern_is_named_with_its_innermost_step() {
        let plan = |regex: &str| {
            serde_json::json!({ "chain": [
                { "name": "should", "args": [] },
                { "name": "notContain", "args": [{ "chain": [{ "name": "call", "args": [{ "regex": regex, "flags": "" }] }] }] },
            ] })
        };
        let why =
            |regex: &str, words: &Words| why_refused(&plan(regex), words, "the reader's".into());
        let named = why("(a", &TYPESCRIPT);
        assert!(
            named.starts_with("call(): pattern /(a/ is not read"),
            "{named}"
        );
        assert_eq!(why("a", &TYPESCRIPT), "the reader's");
        // Named as the rule's host spells it (plan 0686, task 43).
        let spelling = json!({ "notContain": "not_contain", "call": "a_call" });
        let python = json!({ "language": "python", "spelling": spelling });
        let named = why("(a", &Words::of_host(Some(&python)).unwrap());
        assert!(
            named.starts_with("a_call(): pattern /(a/ is not read"),
            "{named}"
        );
    }

    /// A quantified `\b` or `\B` is refused as Node's `new RegExp` refuses it ("Nothing to
    /// repeat"), with or without flags; a braced text that is no quantifier, a class, an escaped
    /// backslash, a quantified lookahead and a quantified group are not (finding 5626).
    #[test]
    fn a_quantified_word_boundary_is_refused_as_javascript_refuses_it() {
        for (source, flags, compiles) in [
            ("\\b+", "", false),
            ("x\\B?", "", false),
            ("\\b{2}", "", false),
            ("\\b{2,}", "", false),
            ("\\b*?", "", false),
            ("x\\b{1,3}", "u", false),
            ("\\B+", "i", false),
            ("\\b{a}", "", true),
            ("[\\b+]", "", true),
            ("\\\\b+", "", true),
            ("(?=a)*", "", true),
            ("\\b", "u", true),
            ("(\\b)+", "", true),
        ] {
            assert_eq!(
                JsRegex::new(source, flags).is_ok(),
                compiles,
                "/{source}/{flags}"
            );
        }
    }
}
