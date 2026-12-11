//! eess-md's `model/fields.ts` with the label grammar of `model/label.ts`: `fieldLines`,
//! `scanFields`, `readFields`, and the value cutters `cleanValue`, `longestOf`, `untilDelimiter`.
use serde_json::{Value, json};

use crate::model::Document;
use crate::re::{Name, Re, Text, js_space, string, trim, units};
use serde_json as _;

pub const PREFIX: &str = r"^\s*(?:(?:[-*+]|\d+[.)])\s+)?";
pub const ANY_WRAPPED: &str = r"([^*_\n]+?)";
pub const PICTOGRAPH: &str = r"(?:\p{Extended_Pictographic}|\u{FE0F}|\u{200D}|\u{20E3})";

pub fn wrapped(b: &str) -> String {
    format!(r"\*\*{b}:\*\*|\*\*{b}\*\*\s*:|__{b}__\s*:")
}
fn bold_line(b: &str) -> String {
    format!(r"\*\*{b}\s*:(?!\*\*)\s*((?:(?!\*\*).)*?)\*\*\s*$")
}
/// `labelBody`
pub fn label_body(label: &str) -> String {
    let label = crate::re::trim_str(label);
    let mut parts: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut in_space = false;
    for c in label.chars() {
        if u16::try_from(u32::from(c)).is_ok_and(js_space) {
            in_space = true;
            continue;
        }
        if in_space {
            parts.push(std::mem::take(&mut current));
            in_space = false;
        }
        if r".*+?^${}()|[]\".contains(c) {
            current.push('\\');
        }
        current.push(c);
    }
    parts.push(current);
    parts.join(r"\s+")
}

/// The patterns that do not depend on a label.
pub struct Grammar {
    heading: Re,
    deep_heading: Re,
    list_item: Re,
    thematic_break: Re,
    label_heading: Re,
    plain_label: Re,
    wrapped_label: Re,
    bold_line_any: Re,
    clean: [(Re, &'static [usize]); 6],
    spaces: Re,
    leading_pictographs: Re,
    trailing_pictographs: Re,
    word_character: Re,
}

impl Grammar {
    pub fn new() -> Self {
        Self {
            heading: Re::fixed(r"^\s*#{1,6}\s", ""),
            deep_heading: Re::fixed(r"^ {0,3}#{2,6}\s", ""),
            list_item: Re::fixed(r"^\s*(?:[-*+]|\d+[.)])\s+", ""),
            thematic_break: Re::fixed(r"^\s*(?:(?:-\s*){3,}|(?:\*\s*){3,}|(?:_\s*){3,})$", ""),
            label_heading: Re::fixed(
                r"^ {0,3}#{2,6}\s+(\p{L}[\p{L}\p{M} ]{0,40}?)\s*:\s*(\S.*?)\s*$",
                "u",
            ),
            plain_label: Re::fixed(
                r"^\s*(?:(?:[-*+]|\d+[.)])\s+)?(\p{L}[\p{L}\p{M} ]{0,40}?)\s*:",
                "u",
            ),
            wrapped_label: Re::built(&format!("{PREFIX}(?:{})", wrapped(ANY_WRAPPED)), ""),
            bold_line_any: Re::built(&format!("{PREFIX}{}", bold_line(ANY_WRAPPED)), ""),
            clean: [
                (Re::fixed(r"\*\*([^*\n]+?)\*\*", ""), &[1]),
                (Re::fixed(r"~~([^~\n]+?)~~", ""), &[1]),
                (Re::fixed(r"`([^`\n]+?)`", ""), &[1]),
                (
                    Re::fixed(r"(^|[^\p{L}\p{N}_])__([^_\n]+?)__(?=[^\p{L}\p{N}_]|$)", "u"),
                    &[1, 2],
                ),
                (
                    Re::fixed(
                        r"(^|[^\p{L}\p{N}_*])\*([^*\n]+?)\*(?=[^\p{L}\p{N}_*]|$)",
                        "u",
                    ),
                    &[1, 2],
                ),
                (
                    Re::fixed(r"(^|[^\p{L}\p{N}_])_([^_\n]+?)_(?=[^\p{L}\p{N}_]|$)", "u"),
                    &[1, 2],
                ),
            ],
            spaces: Re::fixed(r"\s+", ""),
            leading_pictographs: Re::built(&format!(r"^(?:{PICTOGRAPH}\s*)+"), "u"),
            trailing_pictographs: Re::built(&format!(r"(?:\s*{PICTOGRAPH})+$"), "u"),
            word_character: Re::fixed(r"[\p{L}\p{N}_'’-]", "u"),
        }
    }
    /// `wrappedLabelOf`
    pub fn wrapped_label_of(&self, line: &[u16]) -> Option<Text> {
        let m = self.wrapped_label.exec(line, 0)?;
        m.groups
            .iter()
            .take(3)
            .find_map(|g| g.map(|(s, e)| line[s..e].to_vec()))
    }
    fn opens_with_label_shape(&self, line: &[u16]) -> bool {
        self.wrapped_label.test(line)
            || self.bold_line_any.test(line)
            || self.plain_label.test(line)
    }
    /// `cleanValue`
    pub fn clean_value(&self, raw: &[u16]) -> Text {
        let mut text = raw.to_vec();
        for ((re, keep), delimiter) in self.clean.iter().zip(*b"*~`_*_") {
            // Each of these needs its delimiter in the text.
            if text.contains(&u16::from(delimiter)) {
                text = re.replace_all(&text, keep, &[]);
            }
        }
        text = self.spaces.replace_all(&text, &[], &[0x20]);
        let text = trim(&text).to_vec();
        // No pictograph, and none of the three marks that join them, is ASCII.
        if text.iter().all(|c| *c < 0x80) {
            return text;
        }
        let text = self.leading_pictographs.remove_first(&text);
        let text = self.trailing_pictographs.remove_first(&text);
        trim(&text).to_vec()
    }
}

impl Default for Grammar {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Form {
    Heading,
    BoldLine,
    Bold,
    Plain,
}
const ORDER: [Form; 4] = [Form::Heading, Form::BoldLine, Form::Bold, Form::Plain];

impl Form {
    /// A form name that is none of the four is an error naming it.
    pub fn of(name: &str) -> Result<Self, String> {
        Ok(match name {
            "heading" => Self::Heading,
            "bold-line" => Self::BoldLine,
            "bold" => Self::Bold,
            "plain" => Self::Plain,
            other => return Err(format!("form {other}")),
        })
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Heading => "heading",
            Self::BoldLine => "bold-line",
            Self::Bold => "bold",
            Self::Plain => "plain",
        }
    }
    fn pattern(self, b: &str) -> Re {
        let l = format!("({b})");
        let source = match self {
            Self::Heading => format!(r"^\s*#{{1,6}}\s+{l}\s*:\s*(.*)$"),
            Self::BoldLine => format!("{PREFIX}{}", bold_line(&l)),
            Self::Bold => format!("{PREFIX}(?:{})(.*)$", wrapped(&l)),
            Self::Plain => format!(r"{PREFIX}{l}\s*:(.*)$"),
        };
        Re::built(&source, "i")
    }
}

pub enum Region {
    Whole,
    Header,
    Section(Name, Option<u64>),
}
impl Region {
    pub fn of(value: &Value) -> Result<Self, String> {
        Ok(match value {
            Value::Null => Self::Whole,
            Value::String(s) if s == "header" => Self::Header,
            other => Self::Section(
                Name::of(&other["section"])?,
                other.get("depth").and_then(Value::as_u64),
            ),
        })
    }
}

/// Which of a text's lines each of the two readings of what code is set aside blanks (the closed
/// fences, or every code block): `prose_lines` of both, held as a byte per line; the lines are read
/// from the text when asked (finding 4278: the lines held as UTF-16 cost three bytes per byte).
pub struct Prose {
    /// Per line: bit 0, blank where closed fences are set aside; bit 1, where every code block is.
    blank: Vec<u8>,
}

const BLANK_CLOSED: u8 = 1;
const BLANK_CODE: u8 = 2;

impl Prose {
    /// `prose_lines(lines, facts, false)` and `prose_lines(lines, facts, true)` of a text of `lines`
    /// lines, held as one.
    pub fn new(lines: usize, facts: &crate::prose::Facts) -> Prose {
        let mut blank = vec![0u8; lines];
        let mut set = |first: usize, last: usize, bits: u8| {
            let mut line = first.max(1);
            while line <= last && line <= blank.len() {
                blank[line - 1] |= bits;
                line += 1;
            }
        };
        for (first, last, shape) in &facts.blocks {
            let bits = if *shape == crate::prose::Shape::Closed {
                BLANK_CLOSED | BLANK_CODE
            } else {
                BLANK_CODE
            };
            set(*first, *last, bits);
        }
        for (first, last) in &facts.html {
            set(*first, *last, BLANK_CLOSED | BLANK_CODE);
        }
        Prose { blank }
    }

    /// Every line of `text` (the text this was made for) under a reading, as UTF-16:
    /// `prose_lines(lines, facts, code_blocks)`.
    pub fn lines<'a>(
        &'a self,
        text: &'a str,
        code_blocks: bool,
    ) -> impl Iterator<Item = Text> + 'a {
        let bit = if code_blocks {
            BLANK_CODE
        } else {
            BLANK_CLOSED
        };
        text.split('\n').zip(&self.blank).map(move |(line, blank)| {
            if blank & bit != 0 {
                Text::new()
            } else {
                line.encode_utf16().collect()
            }
        })
    }
}

/// `fieldLines`
pub fn field_lines(
    grammar: &Grammar,
    doc: &Document,
    text: &str,
    prose: &Prose,
    region: &Region,
    code_blocks: bool,
) -> Vec<Text> {
    let source = || prose.lines(text, code_blocks);
    let strip = |mut l: Text| -> Text {
        if l.last() == Some(&0x0d) {
            l.pop();
        }
        l
    };
    match region {
        Region::Whole => source().map(strip).collect(),
        Region::Header => {
            let lines: Vec<Text> = source().map(strip).collect();
            let end = lines
                .iter()
                .position(|l| {
                    l.contains(&u16::from(b'#'))
                        && grammar.deep_heading.test(l)
                        && !grammar.label_heading.test(l)
                })
                .unwrap_or(lines.len());
            lines.into_iter().take(end).collect()
        }
        Region::Section(name, depth) => {
            let bodies: Vec<(u64, u64)> = doc
                .sections_matching(name, *depth)
                .map(|s| (s.line, s.end_line))
                .collect();
            source()
                .enumerate()
                .map(|(i, l)| {
                    let line = i as u64 + 1;
                    if bodies
                        .iter()
                        .any(|(start, end)| *start < line && line <= *end)
                    {
                        strip(l)
                    } else {
                        Text::new()
                    }
                })
                .collect()
        }
    }
}

pub struct Scan {
    /// Each pattern with the longest run of ASCII characters in a word of its label, in lower
    /// case: a line that does not hold it, in either case, cannot match, since `i` without `u`
    /// relates an ASCII letter only to its other case.
    patterns: Vec<(Form, std::sync::Arc<Re>, memchr::memmem::Finder<'static>)>,
}

/// How many label patterns [`pattern_of`] keeps: a process that reads more distinct labels starts
/// again.
const PATTERNS_KEPT: usize = 4096;

/// `form`'s pattern of the label body `body`, compiled once for the process, where every field
/// reader compiled its own (finding 5992: a quarter of the second adopter's `eess:check` in the
/// engine was these compiles, four sets per `resolveFieldValue` call and per `haveField` reading).
fn pattern_of(form: Form, body: &str) -> std::sync::Arc<Re> {
    type Kept = std::collections::HashMap<(&'static str, String), std::sync::Arc<Re>>;
    static KEPT: std::sync::OnceLock<std::sync::Mutex<Kept>> = std::sync::OnceLock::new();
    let mut kept = KEPT
        .get_or_init(std::sync::Mutex::default)
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let key = (form.name(), body.to_string());
    if let Some(re) = kept.get(&key) {
        return std::sync::Arc::clone(re);
    }
    if kept.len() >= PATTERNS_KEPT {
        kept.clear();
    }
    let re = std::sync::Arc::new(form.pattern(body));
    kept.insert(key, std::sync::Arc::clone(&re));
    re
}

/// A line as bytes for the search above: ASCII in lower case, anything else as 0xff.
pub fn search_form(line: &[u16]) -> Vec<u8> {
    line.iter()
        .map(|c| {
            u8::try_from(*c)
                .ok()
                .filter(u8::is_ascii)
                .map_or(0xff, |b| b.to_ascii_lowercase())
        })
        .collect()
}
impl Scan {
    /// `compile`
    pub fn new(labels: &[String], forms: &[Form]) -> Self {
        let bodies: Vec<String> = labels.iter().map(|l| label_body(l)).collect();
        let needles: Vec<memchr::memmem::Finder<'static>> = labels
            .iter()
            .map(|l| {
                let lower = l.to_ascii_lowercase();
                let run = lower
                    .split(|c: char| !c.is_ascii() || c.is_ascii_whitespace())
                    .max_by_key(|run| run.len())
                    .unwrap_or_default();
                memchr::memmem::Finder::new(run.as_bytes()).into_owned()
            })
            .collect();
        let patterns = ORDER
            .iter()
            .filter(|f| forms.contains(f))
            .flat_map(|form| {
                bodies
                    .iter()
                    .zip(&needles)
                    .map(|(b, n)| (*form, pattern_of(*form, b), n.clone()))
            })
            .collect();
        Self { patterns }
    }
}

pub struct Hit {
    pub label: String,
    pub form: Form,
    pub line: usize,
    pub raw: Text,
    pub text: Text,
}
impl Hit {
    fn json(&self) -> Value {
        json!({ "label": self.label, "form": self.form.name(), "line": self.line, "raw": string(&self.raw), "text": string(&self.text) })
    }
}

/// `scanFields` over lines `fieldLines` gave. A line is searched in `search_form` first: a line
/// `fieldLines` kept is the document's line less a final `\r`, which no label's run holds.
pub fn scan(grammar: &Grammar, lines: &[Text], scan: &Scan) -> Vec<Hit> {
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        // Every form needs a colon on the line.
        if line.is_empty() || !line.contains(&u16::from(b':')) {
            continue;
        }
        let search = search_form(line);
        let Some((form, m)) = scan.patterns.iter().find_map(|(form, re, needle)| {
            if needle.find(&search).is_some() {
                re.exec(line, 0).map(|m| (*form, m))
            } else {
                None
            }
        }) else {
            continue;
        };
        let slice = |g: &Option<(usize, usize)>| g.map(|(s, e)| &line[s..e]);
        let rest = m.groups.last().and_then(slice).unwrap_or(&[]);
        let label = m.groups[..m.groups.len().saturating_sub(1)]
            .iter()
            .find_map(slice)
            .unwrap_or(&[]);
        let mut raw = rest.to_vec();
        if form == Form::Bold || form == Form::Plain {
            for next in &lines[i + 1..] {
                if trim(next).is_empty()
                    || grammar.heading.test(next)
                    || grammar.thematic_break.test(next)
                    || grammar.list_item.test(next)
                    || grammar.opens_with_label_shape(next)
                {
                    break;
                }
                raw.push(0x0a);
                raw.extend_from_slice(trim(next));
            }
        }
        out.push(Hit {
            label: crate::re::collapse(&string(label)),
            form,
            line: i + 1,
            raw,
            text: trim(line).to_vec(),
        });
    }
    out
}
pub fn hits_json(hits: &[Hit]) -> Value {
    hits.iter().map(Hit::json).collect()
}

/// How a value is cut from what follows its label.
pub enum Cut {
    Clean,
    LongestOf(Vec<(Text, String)>),
    UntilDelimiter(Vec<Text>),
    /// The caller's own `value`, called back on each text (`host.rs`).
    Host(std::rc::Rc<crate::host::HostCall>),
}
fn fold(text: &str) -> String {
    text.to_lowercase().replace('’', "'")
}
impl Cut {
    pub fn of(value: &Value) -> Self {
        let list = |key: &str| {
            value[key].as_array().map_or(Vec::new(), |a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            })
        };
        match value["kind"].as_str() {
            Some("longestOf") => {
                let mut words: Vec<(Text, String)> =
                    list("words").iter().map(|w| (units(w), fold(w))).collect();
                words.sort_by_key(|a| std::cmp::Reverse(a.0.len()));
                Self::LongestOf(words)
            }
            Some("untilDelimiter") => {
                Self::UntilDelimiter(list("chars").iter().map(|c| units(c)).collect())
            }
            _ => Self::Clean,
        }
    }
    /// The cut value, or `None` while the caller's own `value` has not answered for this text
    /// (`HostCall::want`: the rule is read again once it has).
    pub fn cut_known(&self, grammar: &Grammar, raw: &[u16]) -> Option<Text> {
        match self {
            Self::Host(h) => match h.want(&serde_json::Value::String(string(raw)))? {
                serde_json::Value::String(s) => Some(units(&s)),
                serde_json::Value::Null => Some(units("undefined")),
                other => Some(units(&other.to_string())),
            },
            _ => Some(self.cut(grammar, raw)),
        }
    }
    pub fn cut(&self, grammar: &Grammar, raw: &[u16]) -> Text {
        match self {
            Self::Host(_) => self.cut_known(grammar, raw).unwrap_or_else(|| raw.to_vec()),
            Self::Clean => grammar.clean_value(raw),
            Self::LongestOf(words) => {
                let text = trim(raw);
                let folded = fold(&string(text));
                for (word, folded_word) in words {
                    if !folded.starts_with(folded_word.as_str()) {
                        continue;
                    }
                    match text.get(word.len()) {
                        None => return text[..word.len().min(text.len())].to_vec(),
                        Some(next) if !grammar.word_character.test(std::slice::from_ref(next)) => {
                            return text[..word.len()].to_vec();
                        }
                        _ => {}
                    }
                }
                text.to_vec()
            }
            Self::UntilDelimiter(chars) => {
                let mut end = raw.len();
                for c in chars {
                    let at = if c.is_empty() {
                        Some(0)
                    } else {
                        raw.windows(c.len()).position(|w| w == c.as_slice())
                    };
                    if let Some(at) = at {
                        end = end.min(at);
                    }
                }
                trim(&raw[..end]).to_vec()
            }
        }
    }
}

/// `readFields`, without a `split`.
pub fn read(grammar: &Grammar, hits: &[Hit], cut: &Cut) -> Value {
    hits.iter()
        .map(|hit| {
            let mut value = hit.json();
            value["values"] = json!([string(&cut.cut(grammar, &hit.raw))]);
            value
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Form, Prose, pattern_of};
    use crate::prose::{facts, prose_lines};
    use crate::re::Text;

    /// A label's pattern of a form is compiled once for the process and shared by every reader that
    /// asks it again (finding 5992); another form or label is a pattern of its own.
    #[test]
    fn a_label_pattern_is_compiled_once_and_shared() {
        let a = pattern_of(Form::Plain, "Status");
        let again = pattern_of(Form::Plain, "Status");
        assert!(std::sync::Arc::ptr_eq(&a, &again));
        assert!(!std::sync::Arc::ptr_eq(
            &a,
            &pattern_of(Form::Heading, "Status")
        ));
        assert!(!std::sync::Arc::ptr_eq(
            &a,
            &pattern_of(Form::Plain, "State")
        ));
        assert_eq!(a.source, Form::Plain.pattern("Status").source);
    }

    /// [`Prose`] gives the lines `prose_lines` gives, under both readings.
    #[test]
    fn prose_is_the_lines_prose_lines_gives() {
        for text in [
            "",
            "# Title\n\nplain **Field:** value\n",
            "a\n```ts\ncode: here\n```\nafter\n~~~\nunclosed: fence\n",
            "<div>\nhtml: block\n</div>\n\n    indented: code\n\nend\r\nline: two\r\n",
            "---\ntitle: x\n---\n# Hé — ünï\n\n```\nclosed\n```\n",
        ] {
            let lines: Vec<Text> = text
                .split('\n')
                .map(|l| l.encode_utf16().collect())
                .collect();
            let f = facts(&crate::cmd::corpus::tree_value(text), &lines);
            let prose = Prose::new(lines.len(), &f);
            for code_blocks in [false, true] {
                let want = prose_lines(&lines, &f, code_blocks);
                let got: Vec<Text> = prose.lines(text, code_blocks).collect();
                assert_eq!(got, want, "{text:?}, code blocks {code_blocks}");
            }
        }
    }
}
