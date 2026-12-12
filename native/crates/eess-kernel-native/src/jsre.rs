//! A JavaScript pattern, matched as JavaScript matches it. Case-insensitive matching without `u`
//! is JavaScript's own since the workspace's regress is patched (`vendor/regress/src/js_canon.rs`).
use std::sync::atomic::{AtomicUsize, Ordering};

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
        let flags: String = flags
            .chars()
            .filter(|c| !matches!(c, 'g' | 'y' | 'd'))
            .collect();
        Ok(Self {
            regex: regress::Regex::with_flags(source, flags.as_str()).map_err(|e| e.to_string())?,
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
mod tests {
    use super::JsRegex;
    use serde_json::Value;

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
