//! The words a body matcher's pattern cannot match without: runs of ASCII letters, digits and `_`
//! that every text it matches holds (finding 4722). The texts a body matcher tests are the file's
//! own source text (a node's span; a callee or an access with `?.` written as `.`, which joins no
//! two words), so a file that lacks one of a matcher's words has nothing that matcher can match.
//! The words are read conservatively: what this reader cannot be sure is required is left out, so a
//! pattern with no word found is a pattern that may match anywhere.

/// A pattern's required words, and whether they match ignoring ASCII case.
#[derive(Default)]
pub struct Words {
    words: Vec<String>,
    ignore_case: bool,
}

fn word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// A run of word characters of a text, each of them.
fn runs(text: &str) -> Vec<String> {
    text.split(|c: char| !word_char(c))
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

impl Words {
    /// A plain string compared exactly, or looked for: every word of it is in the text.
    pub fn of_text(text: &str) -> Words {
        Words {
            words: runs(text),
            ignore_case: false,
        }
    }

    /// A JavaScript regular expression's words. Read at its top level only: a group, a class, an
    /// escape, `.` and an anchor end a word and add none; a character a quantifier may repeat zero
    /// times is no part of a word. Of a top-level alternation, the words of its first branch that
    /// every other branch holds a word around. With `i` and
    /// without `u` or `v` an ASCII letter matches only an ASCII letter (JavaScript's
    /// `Canonicalize` keeps a character from outside ASCII out of it), so the words are compared
    /// ignoring ASCII case; with `i` and `u`, or with `v`, case folding reaches past ASCII (`ſ` is
    /// `s`) or classes nest, and the pattern has no words.
    pub fn of_regex(source: &str, flags: &str) -> Words {
        let ignore_case = flags.contains('i');
        let unicode = flags.contains('u');
        if flags.contains('v') || (ignore_case && unicode) {
            return Words::default();
        }
        let chars: Vec<char> = source.chars().collect();
        let mut branches = top_level_branches(&chars).into_iter();
        let Some(first) = branches.next() else {
            return Words::default();
        };
        let Some(mut words) = branch_words(first, unicode) else {
            return Words::default();
        };
        for branch in branches {
            let Some(theirs) = branch_words(branch, unicode) else {
                return Words::default();
            };
            let fold = |w: &str| {
                if ignore_case {
                    w.to_ascii_lowercase()
                } else {
                    w.to_string()
                }
            };
            words.retain(|w| theirs.iter().any(|t| fold(t).contains(fold(w).as_str())));
        }
        Words { words, ignore_case }
    }

    /// The longest word, where there is one: the one a search of a text is gated on.
    pub fn longest(&self) -> Option<&str> {
        self.words
            .iter()
            .max_by_key(|w| w.len())
            .map(String::as_str)
    }

    pub fn ignore_case(&self) -> bool {
        self.ignore_case
    }

    /// Whether the text holds every word. `lower` is the text with ASCII letters lowered, which
    /// a pattern that ignores case is tested on: [`Lowered`] makes it once per text.
    pub fn all_in(&self, text: &str, lower: &Lowered) -> bool {
        if self.ignore_case {
            let lower = lower.get(text);
            self.words
                .iter()
                .all(|w| lower.contains(w.to_ascii_lowercase().as_str()))
        } else {
            self.words.iter().all(|w| text.contains(w.as_str()))
        }
    }
}

/// A text with its ASCII letters lowered, made the first time it is asked for.
#[derive(Default)]
pub struct Lowered(std::cell::OnceCell<String>);

impl Lowered {
    pub fn get(&self, text: &str) -> &str {
        self.0.get_or_init(|| text.to_ascii_lowercase())
    }
}

/// The top-level branches of a pattern: split at each `|` outside a group, a class or an escape.
fn top_level_branches(chars: &[char]) -> Vec<&[char]> {
    let mut out = Vec::new();
    let (mut from, mut i) = (0, 0);
    while i < chars.len() {
        match chars[i] {
            '\\' => i += 2,
            '[' => i = past_class(chars, i + 1),
            '(' => i = past_group(chars, i + 1).unwrap_or(chars.len()),
            '|' => {
                out.push(&chars[from..i]);
                i += 1;
                from = i;
            }
            _ => i += 1,
        }
    }
    out.push(&chars[from.min(chars.len())..]);
    out
}

/// The words of one branch (no `|` at its top level); `None` where a group is not closed.
fn branch_words(chars: &[char], unicode: bool) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '\\' => {
                end(&mut word, &mut words);
                i = past_escape(chars, i + 1, unicode);
            }
            '[' => {
                end(&mut word, &mut words);
                i = past_class(chars, i + 1);
            }
            '(' => {
                end(&mut word, &mut words);
                i = past_group(chars, i + 1)?;
            }
            '*' | '+' | '?' => {
                // A quantifier after something that is not a word character, or a lazy `?`.
                end(&mut word, &mut words);
                i += 1;
            }
            '{' => {
                end(&mut word, &mut words);
                i = quantifier_end(chars, i).unwrap_or(i + 1);
            }
            c if word_char(c) => {
                match chars.get(i + 1) {
                    // Zero or more of it: no part of a word.
                    Some('*' | '?') => {
                        end(&mut word, &mut words);
                        i += 2;
                    }
                    Some('{') if quantifier_end(chars, i + 1).is_some() => {
                        end(&mut word, &mut words);
                        i = quantifier_end(chars, i + 1).unwrap_or(i + 1);
                    }
                    // One or more: it ends the word it is in.
                    Some('+') => {
                        word.push(c);
                        end(&mut word, &mut words);
                        i += 2;
                    }
                    _ => {
                        word.push(c);
                        i += 1;
                    }
                }
            }
            _ => {
                end(&mut word, &mut words);
                i += 1;
            }
        }
    }
    end(&mut word, &mut words);
    Some(words)
}

fn end(word: &mut String, words: &mut Vec<String>) {
    if !word.is_empty() {
        words.push(std::mem::take(word));
    }
}

/// The index past an escape whose letter is at `i`: `\u{…}` and `\uXXXX`, `\xXX`, `\cX`, `\p{…}`,
/// `\k<…>` and a run of digits are read whole, anything else is one character. What follows an
/// escape that is not one of these (`\x` without two hex digits) is literal text.
fn past_escape(chars: &[char], i: usize, unicode: bool) -> usize {
    let hex = |from: usize, count: usize| {
        (from..from + count).all(|j| chars.get(j).is_some_and(char::is_ascii_hexdigit))
    };
    let braced = |from: usize| {
        if chars.get(from) != Some(&'{') {
            return None;
        }
        chars[from..]
            .iter()
            .position(|&c| c == '}')
            .map(|p| from + p + 1)
    };
    match chars.get(i) {
        None => i,
        Some('u') => {
            if let Some(next) = braced(i + 1).filter(|_| unicode) {
                next
            } else if hex(i + 1, 4) {
                i + 5
            } else {
                i + 1
            }
        }
        Some('x') if hex(i + 1, 2) => i + 3,
        Some('c') if chars.get(i + 1).is_some_and(char::is_ascii_alphabetic) => i + 2,
        Some('p' | 'P') if unicode => braced(i + 1).unwrap_or(i + 1),
        Some('k') if chars.get(i + 1) == Some(&'<') => chars[i..]
            .iter()
            .position(|&c| c == '>')
            .map_or(chars.len(), |p| i + p + 1),
        Some(d) if d.is_ascii_digit() => {
            let mut j = i;
            while chars.get(j).is_some_and(char::is_ascii_digit) {
                j += 1;
            }
            j
        }
        Some(_) => i + 1,
    }
}

/// The index past a class whose first character is at `i` (JavaScript's `[]` is an empty class:
/// its first `]` closes it).
fn past_class(chars: &[char], mut i: usize) -> usize {
    while i < chars.len() {
        match chars[i] {
            '\\' => i += 2,
            ']' => return i + 1,
            _ => i += 1,
        }
    }
    i
}

/// The index past the group whose first character is at `i`, past classes and escapes inside it;
/// `None` where it is not closed.
fn past_group(chars: &[char], mut i: usize) -> Option<usize> {
    let mut depth = 1usize;
    while i < chars.len() {
        match chars[i] {
            '\\' => i += 2,
            '[' => i = past_class(chars, i + 1),
            '(' => {
                depth += 1;
                i += 1;
            }
            ')' => {
                depth -= 1;
                i += 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => i += 1,
        }
    }
    None
}

/// The index past a `{n}`, `{n,}` or `{n,m}` quantifier opening at `i`, and a lazy `?` after it;
/// `None` where the `{` opens no quantifier (a literal `{` without `u`).
fn quantifier_end(chars: &[char], i: usize) -> Option<usize> {
    let close = i + chars[i..].iter().position(|&c| c == '}')?;
    let body: String = chars[i + 1..close].iter().collect();
    let (low, high) = body.split_once(',').unwrap_or((&body, "0"));
    let digits = |t: &str| !t.is_empty() && t.chars().all(|c| c.is_ascii_digit());
    if !(digits(low) && (high.is_empty() || digits(high))) {
        return None;
    }
    Some(if chars.get(close + 1) == Some(&'?') {
        close + 2
    } else {
        close + 1
    })
}

#[cfg(test)]
mod tests {
    use super::{Lowered, Words};

    fn words(source: &str, flags: &str) -> Vec<String> {
        Words::of_regex(source, flags).words
    }

    #[test]
    fn a_regex_s_words_are_the_literal_runs_at_its_top_level_that_must_occur() {
        assert_eq!(
            words("plan[\\s\\S]*\\.limits\\.entries$", "i"),
            ["plan", "limits", "entries"]
        );
        assert_eq!(words("\\bnodeEnvSetting\\s*\\(", ""), ["nodeEnvSetting"]);
        assert_eq!(
            words("process\\.env(?:\\?\\.|\\.)NODE_ENV\\b", ""),
            ["process", "env", "NODE_ENV"]
        );
        // A character that may be absent is no part of a word; one that repeats ends it.
        assert_eq!(words("colou?r", ""), ["colo", "r"]);
        assert_eq!(words("ab*c", ""), ["a", "c"]);
        assert_eq!(words("ab+c", ""), ["ab", "c"]);
        assert_eq!(words("ab{0,2}c", ""), ["a", "c"]);
        assert_eq!(words("a{2}bc", ""), ["bc"]);
        // An escape is read whole: its digits and letters are not words.
        assert_eq!(words("\\u0041bc", ""), ["bc"]);
        assert_eq!(words("\\x41yz", ""), ["yz"]);
        assert_eq!(words("\\xzzab", ""), ["zzab"]);
        assert_eq!(words("(a)\\1x", ""), ["x"]);
        assert_eq!(words("\\cJab", ""), ["ab"]);
        assert_eq!(words("\\u{41}bc", "u"), ["bc"]);
        assert_eq!(words("\\p{Lu}bc", "u"), ["bc"]);
        // A literal `{` without `u` is not a quantifier.
        assert_eq!(words("a{b", ""), ["a", "b"]);
        // Of an alternation, the words every branch holds.
        assert!(words("foo|bar", "").is_empty());
        assert_eq!(
            words(
                "process\\.env(?:\\?\\.|\\.)NODE_ENV\\b|process\\.env(?:\\?\\.)?\\[\\s*['\"`]NODE_ENV['\"`]\\s*\\]",
                ""
            ),
            ["process", "env", "NODE_ENV"]
        );
        assert_eq!(words("foo|getFoo", "i"), ["foo"]);
        assert!(words("foo|getFoo", "").is_empty());
        // None: case folding past ASCII, nested classes.
        assert!(words("foo", "iu").is_empty());
        assert!(words("foo", "v").is_empty());
        // A group, a class and a lookaround add none.
        assert_eq!(words("(?:foo|bar)baz[xy]q(?=r)", ""), ["baz", "q"]);
    }

    /// Every word of a pattern is in every text it matches: the patterns above and more, against
    /// texts that hold the words in other cases, other characters that fold to them, and none.
    #[test]
    fn a_text_a_pattern_matches_holds_its_words() {
        let patterns = [
            ("plan[\\s\\S]*\\.limits\\.entries$", "i"),
            ("plan[\\s\\S]*\\.limits\\.entries$", ""),
            ("colou?r", ""),
            ("ab+c", "i"),
            ("\\bnodeEnv(?:Setting\\(\\))?\\s*[!=]==?", ""),
            ("\\u0041bc", ""),
            ("a{2}bc", "i"),
            ("k", "i"),
            ("s", "i"),
            ("a{b", ""),
            ("x\\d+y", "g"),
            ("foo|getFoo", "i"),
            ("ab|(c|ab)x", ""),
        ];
        let texts = [
            "PLAN.limits.ENTRIES",
            "plan x .limits.entries",
            "color",
            "colour",
            "ABBBC",
            "abc",
            "nodeEnv ===",
            "nodeEnvSetting() !=",
            "Abc",
            "aabc",
            "AABC",
            "\u{212A}",
            "\u{17F}",
            "K",
            "a{b",
            "x12y",
            "GETFOO",
            "cx",
            "abx",
            "",
        ];
        for (source, flags) in patterns {
            let regex = crate::jsre::JsRegex::new(source, flags).unwrap();
            let words = Words::of_regex(source, flags);
            for text in texts {
                if regex.is_match(text) {
                    assert!(
                        words.all_in(text, &Lowered::default()),
                        "/{source}/{flags} matches {text:?} without its words {:?}",
                        words.words
                    );
                }
            }
        }
    }
}
