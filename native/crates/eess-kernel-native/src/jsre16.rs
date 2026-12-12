//! JavaScript regular expressions over UTF-16 text, with match positions, groups and replacement,
//! and the string helpers that go with them. (The Markdown and cross-dialect readers' matcher;
//! [`crate::jsre::JsRegex`] only tests. The two hide the engine's extra case folds differently and
//! have not been made one: see each type's note.)
pub type Text = Vec<u16>;

pub fn units(s: &str) -> Text {
    s.encode_utf16().collect()
}
pub fn string(t: &[u16]) -> String {
    String::from_utf16_lossy(t)
}
/// JavaScript's `\s`, which is also what `trim()` removes.
pub fn js_space(c: u16) -> bool {
    matches!(c, 0x09..=0x0d | 0x20 | 0xa0 | 0x1680 | 0x2000..=0x200a | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000 | 0xfeff)
}
fn js_space_char(c: char) -> bool {
    u16::try_from(u32::from(c)).is_ok_and(js_space)
}
pub fn trim(t: &[u16]) -> &[u16] {
    let start = t.iter().position(|c| !js_space(*c)).unwrap_or(t.len());
    let end = t
        .iter()
        .rposition(|c| !js_space(*c))
        .map_or(start, |i| i + 1);
    &t[start..end]
}
pub fn trim_str(s: &str) -> &str {
    s.trim_matches(js_space_char)
}
/// `s.replace(/\s+/g, ' ').trim()`
pub fn collapse(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut pending = false;
    for c in s.chars() {
        if js_space_char(c) {
            pending = true;
        } else {
            if pending && !out.is_empty() {
                out.push(' ');
            }
            pending = false;
            out.push(c);
        }
    }
    out
}

pub struct Found {
    pub start: usize,
    pub end: usize,
    pub groups: Vec<Option<(usize, usize)>>,
}

pub struct Re {
    re: regress::Regex,
    unicode: bool,
    pub source: String,
    pub flags: String,
}

impl Re {
    /// A pattern written in this program's source, not by a user: it compiles, and every test
    /// that runs the reader holding it would fail if it did not.
    pub fn fixed(source: &'static str, flags: &'static str) -> Self {
        #[expect(
            clippy::expect_used,
            reason = "a pattern written in this program's source compiles; every test runs it"
        )]
        Self::new(source, flags).expect("a pattern in this program's source compiles")
    }
    /// A pattern this program builds from constant parts and from text it has escaped (every
    /// metacharacter backslashed): it compiles, and every test that runs its reader would fail if
    /// it did not.
    pub fn built(source: &str, flags: &str) -> Self {
        #[expect(
            clippy::expect_used,
            reason = "a pattern built from constant parts and escaped text compiles; every test runs it"
        )]
        Self::new(source, flags).expect("a pattern built from constants and escaped text compiles")
    }
    /// A pattern this reader does not compile is an error naming it.
    pub fn new(source: &str, flags: &str) -> Result<Self, String> {
        // `g` and `y` are dropped, as `stateless()` drops them.
        let kept: String = flags.chars().filter(|c| "imsuv".contains(*c)).collect();
        let re = regress::Regex::with_flags(source, kept.as_str())
            .map_err(|e| format!("pattern /{source}/{flags}: {e}"))?;
        let unicode = kept.contains('u') || kept.contains('v');
        Ok(Self {
            re,
            unicode,
            source: source.to_string(),
            flags: flags.to_string(),
        })
    }
    pub fn exec(&self, text: &[u16], from: usize) -> Option<Found> {
        let m = if self.unicode {
            self.re.find_from_utf16(text, from).next()
        } else {
            self.re.find_from_ucs2(text, from).next()
        }?;
        Some(Found {
            start: m.range.start,
            end: m.range.end,
            groups: m
                .captures
                .iter()
                .map(|g| g.as_ref().map(|r| (r.start, r.end)))
                .collect(),
        })
    }
    pub fn test(&self, text: &[u16]) -> bool {
        if self.unicode {
            self.re.find_from_utf16(text, 0).next().is_some()
        } else {
            self.re.find_from_ucs2(text, 0).next().is_some()
        }
    }
    pub fn test_str(&self, text: &str) -> bool {
        self.test(&units(text))
    }
    /// `text.replace(re, ...)` for a global pattern whose replacement is its groups `keep`, joined.
    pub fn replace_all(&self, text: &[u16], keep: &[usize], literal: &[u16]) -> Text {
        let mut out = Text::with_capacity(text.len());
        let (mut last, mut at) = (0, 0);
        while at <= text.len() {
            let Some(m) = self.exec(text, at) else { break };
            out.extend_from_slice(&text[last..m.start]);
            for k in keep {
                if let Some(Some((s, e))) = m.groups.get(*k - 1) {
                    out.extend_from_slice(&text[*s..*e]);
                }
            }
            out.extend_from_slice(literal);
            last = m.end;
            at = if m.end == m.start { m.end + 1 } else { m.end };
        }
        out.extend_from_slice(&text[last.min(text.len())..]);
        out
    }
    /// `text.replace(re, '')` for a pattern without `g`.
    pub fn remove_first(&self, text: &[u16]) -> Text {
        match self.exec(text, 0) {
            Some(m) => [&text[..m.start], &text[m.end..]].concat(),
            None => text.to_vec(),
        }
    }
}

/// A section or column name as a rule gives it: a string matched exactly, or a pattern.
pub enum Name {
    Exact(String),
    Pattern(Re),
}

impl Name {
    /// A name that is neither a string nor `{ source, flags }` with a pattern that compiles is an
    /// error naming what is wrong.
    pub fn of(value: &serde_json::Value) -> Result<Self, String> {
        match value.as_str() {
            Some(s) => Ok(Self::Exact(s.to_string())),
            None => Ok(Self::Pattern(Re::new(
                value["source"].as_str().ok_or_else(|| {
                    format!("a name that is neither a string nor a pattern: {value}")
                })?,
                value["flags"].as_str().unwrap_or(""),
            )?)),
        }
    }
    pub fn matches(&self, value: &str) -> bool {
        match self {
            Self::Exact(s) => s == value,
            Self::Pattern(re) => re.test_str(value),
        }
    }
    /// `String(name)`
    pub fn written(&self) -> String {
        match self {
            Self::Exact(s) => s.clone(),
            Self::Pattern(re) => format!("/{}/{}", re.source, re.flags),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// UTF-16 units and back, a surrogate pair included.
    #[test]
    fn text_goes_to_units_and_back() {
        let t = units("é😀x");
        assert_eq!(t, vec![0xe9, 0xd83d, 0xde00, 0x78]);
        assert_eq!(string(&t), "é😀x");
    }

    /// JavaScript's `\s`: a space of the basic plane is one; a character above it whose low 16 bits
    /// would be a space is not.
    #[test]
    fn a_space_is_javascripts_space() {
        assert!(js_space(0x20) && js_space(0x3000) && js_space(0xfeff));
        assert!(!js_space(u16::from(b'a')) && !js_space(0x200b));
        assert!(js_space_char('\u{3000}') && js_space_char('\t'));
        assert!(!js_space_char('a'));
        // U+10020's low 16 bits are 0x20, a space.
        assert!(!js_space_char('\u{10020}'));
    }

    /// `trim()` and `s.replace(/\s+/g, ' ').trim()` with JavaScript's spaces, not Rust's alone.
    #[test]
    fn trim_and_collapse_remove_javascripts_spaces() {
        assert_eq!(trim(&units("\u{a0} a b \u{3000}")), units("a b").as_slice());
        assert_eq!(trim(&units("a ")), units("a").as_slice());
        assert_eq!(trim(&units(" a")), units("a").as_slice());
        assert!(trim(&units(" \t ")).is_empty());
        assert_eq!(trim_str("\u{feff} a b\u{2028}"), "a b");
        assert_eq!(trim_str("ab"), "ab");
        assert_eq!(collapse("  a \t\n b\u{3000}c  "), "a b c");
        assert_eq!(collapse("ab"), "ab");
    }

    /// `exec` gives the match's place and each group's, an unmatched group as none; `test` answers
    /// whether there is one; `replace(re, '')` without `g` removes the first only.
    #[test]
    fn a_pattern_finds_its_match_and_groups() {
        let re = Re::new("(a)(x)?(b)", "g").unwrap();
        let text = units("ccab ab");
        let m = re.exec(&text, 0).unwrap();
        assert_eq!((m.start, m.end), (2, 4));
        assert_eq!(m.groups, vec![Some((2, 3)), None, Some((3, 4))]);
        assert_eq!(re.exec(&text, 3).map(|m| m.start), Some(5));
        assert!(re.test_str("xab") && !re.test_str("ba"));
        assert_eq!(re.remove_first(&text), units("cc ab"));
        assert_eq!(re.remove_first(&units("cc")), units("cc"));
    }

    /// `text.replace(/(a)(b)/g, '$1-')`: the kept groups by their number, then the literal; an
    /// empty match moves on by one, as JavaScript's does.
    #[test]
    fn replace_all_keeps_the_groups_it_is_given() {
        let re = Re::new("(a)(b)", "g").unwrap();
        assert_eq!(
            re.replace_all(&units("xabyab"), &[1], &units("-")),
            units("xa-ya-")
        );
        assert_eq!(re.replace_all(&units("ab"), &[2, 1], &[]), units("ba"));
        // "ab".replace(/x*/g, '-') is "-a-b-". Run apart: a loop that does not move on never ends.
        let (send, receive) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let empty = Re::new("x*", "g").unwrap();
            let _ = send.send(empty.replace_all(&units("ab"), &[], &units("-")));
        });
        let replaced = receive
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("an empty match moves on");
        assert_eq!(replaced, units("-a-b-"));
    }

    /// A name given as a string matches that string only; one given as a pattern, what it matches.
    #[test]
    fn a_name_matches_exactly_or_by_its_pattern() {
        let exact = Name::of(&serde_json::json!("Usage")).unwrap();
        assert!(exact.matches("Usage") && !exact.matches("Usage notes"));
        let pattern = Name::of(&serde_json::json!({ "source": "^us", "flags": "i" })).unwrap();
        assert!(pattern.matches("Usage") && !pattern.matches("Misuse"));
        assert_eq!(pattern.written(), "/^us/i");
    }

    /// A name that is neither a string nor a pattern, or whose pattern does not compile, is refused
    /// by what is wrong with it, never read as some name.
    #[test]
    fn a_name_that_is_not_one_is_refused_by_name() {
        let refused = |v: serde_json::Value| Name::of(&v).err().unwrap_or_default();
        assert_eq!(
            refused(serde_json::json!(5)),
            "a name that is neither a string nor a pattern: 5"
        );
        assert!(
            refused(serde_json::json!({ "source": "(", "flags": "u" }))
                .starts_with("pattern /(/u: ")
        );
    }
}
