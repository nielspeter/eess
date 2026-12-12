//! COPIED, unchanged, from proto/md-corpus/src/mention.rs (lines 242-456, 463 and 505-521): the
//! waiver directive reader that proto/md-corpus/src/kernel.rs calls. The reference this crate's
//! parser is compared with; `js_trim` is proto/md-corpus/src/html.rs's.
#![expect(
    dead_code,
    reason = "the reference copy is compiled whole; the tests call only part of it"
)]

pub fn js_ws(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

/// JavaScript's `s.trim()`.
pub fn js_trim(s: &str) -> &str {
    s.trim_matches(js_ws)
}

// ---------- the kernel's exclusion comments (core/src/exclusion-comments.ts) ----------

pub struct Exclusion {
    pub rule_id: String,
    pub line: usize,
    pub end_line: Option<usize>,
    pub is_block: bool,
}

pub struct Directives {
    pub exclusions: Vec<Exclusion>,
    /// The line of each `undocumented` warning.
    pub undocumented: Vec<usize>,
    /// Every warning, in the order the kernel's parser gives them.
    pub warnings: Vec<Warning>,
}

pub enum Warning {
    Malformed(String),
    Undocumented {
        directive: &'static str,
        rule_id: String,
        line: usize,
    },
}

impl Warning {
    /// `warning.message`, for the file as the kernel was given it.
    pub fn message(&self, file: &str) -> String {
        match self {
            Warning::Malformed(m) => m.clone(),
            Warning::Undocumented {
                directive,
                rule_id,
                line,
            } => {
                format!(
                    "Undocumented exclusion at {file}:{line} — // {directive} {rule_id}\n  Fix: Add a reason — // {directive} {rule_id}: <why>"
                )
            }
        }
    }
}

pub struct DirectiveReader {
    fence: regress::Regex,
    single: regress::Regex,
    block_start: regress::Regex,
    block_end: regress::Regex,
    html_single: regress::Regex,
    html_start: regress::Regex,
    html_end: regress::Regex,
}

impl DirectiveReader {
    pub fn new() -> Self {
        let re = |s: &str| regress::Regex::new(s).expect("re");
        Self {
            fence: re(r"^\s*(`{3,}|~{3,})"),
            single: re(r"^[ \t]*eess-exclude[ \t]+(.+)"),
            block_start: re(r"^[ \t]*eess-exclude-start(?:[ \t]+(.*))?[ \t]*$"),
            block_end: re(r"^[ \t]*eess-exclude-end\b"),
            html_single: re(r"<!--\s*eess-exclude\s+(.+?)\s*-->"),
            html_start: re(r"<!--\s*eess-exclude-start\s+(.+?)\s*-->"),
            html_end: re(r"<!--\s*eess-exclude-end\s*-->"),
        }
    }

    /// `blankInlineCodeSpans`: balanced backtick runs and what they hold, blanked.
    fn blank_inline(line: &str) -> String {
        let b = line.as_bytes();
        let mut runs: Vec<(usize, usize)> = Vec::new();
        let mut i = 0;
        while i < b.len() {
            if b[i] != b'`' {
                i += 1;
                continue;
            }
            let start = i;
            while i < b.len() && b[i] == b'`' {
                i += 1;
            }
            runs.push((start, i - start));
        }
        if runs.len() < 2 {
            return line.to_string();
        }
        let mut blank: Vec<(usize, usize)> = Vec::new();
        let mut open = 0;
        while open < runs.len() {
            let close = (open + 1..runs.len()).find(|j| runs[*j].1 == runs[open].1);
            match close {
                None => open += 1,
                Some(c) => {
                    blank.push((runs[open].0, runs[c].0 + runs[c].1));
                    open = c + 1;
                }
            }
        }
        let mut out = String::with_capacity(line.len());
        let mut at = 0;
        for (from, to) in blank {
            out.push_str(&line[at..from]);
            out.extend(std::iter::repeat_n(' ', to - from));
            at = to;
        }
        out.push_str(&line[at..]);
        out
    }

    /// `maskMarkdownCodeSpans`, a line at a time; `None` for a line blanked whole.
    fn masked<'a>(&self, text: &'a str) -> Vec<Option<std::borrow::Cow<'a, str>>> {
        let mut out = Vec::new();
        let mut fence: Option<(u8, usize)> = None;
        for line in text.split('\n') {
            let marker = self
                .fence
                .find(line)
                .and_then(|m| m.group(1))
                .map(|r| (line.as_bytes()[r.start], r.len()));
            if let Some((ch, len)) = fence {
                out.push(None);
                if marker.is_some_and(|(c, l)| c == ch && l >= len) {
                    fence = None;
                }
                continue;
            }
            if marker.is_some() {
                fence = marker;
                out.push(None);
                continue;
            }
            if line.starts_with("    ") || line.starts_with('\t') {
                out.push(None);
                continue;
            }
            out.push(Some(if line.contains('`') {
                Self::blank_inline(line).into()
            } else {
                line.into()
            }));
        }
        out
    }

    fn ids_and_reason(content: &str) -> (Vec<String>, String) {
        let ids = |part: &str| {
            part.split(',')
                .map(js_trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect()
        };
        match content.find(':') {
            None => (ids(content), String::new()),
            Some(colon) => (
                ids(&content[..colon]),
                js_trim(&content[colon + 1..]).to_string(),
            ),
        }
    }

    /// `parseExclusionComments(text, file)` for a Markdown file.
    pub fn parse(&self, text: &str) -> Directives {
        let mut exclusions = Vec::new();
        let mut undocumented = Vec::new();
        let mut warnings = Vec::new();
        if !text.contains("eess-exclude") {
            return Directives {
                exclusions,
                undocumented,
                warnings,
            };
        }
        let mut open: Vec<Vec<Exclusion>> = Vec::new();
        for (i, line) in self.masked(text).iter().enumerate() {
            let Some(line) = line else { continue };
            let line: &str = line;
            if !line.contains("eess-exclude") {
                continue;
            }
            let line_num = i + 1;
            let body = line.find("//").map(|at| &line[at + 2..]);
            if body.is_some_and(|b| self.block_end.find(b).is_some())
                || self.html_end.find(line).is_some()
            {
                match open.pop() {
                    Some(frame) => {
                        for mut c in frame {
                            c.end_line = Some(line_num);
                            exclusions.push(c);
                        }
                    }
                    None => warnings.push(Warning::Malformed(
                        "eess-exclude-end without matching start".to_string(),
                    )),
                }
                continue;
            }
            let group = |m: regress::Match, s: &str| m.group(1).map(|r| s[r].to_string());
            let start = match body.and_then(|b| self.block_start.find(b).map(|m| group(m, b))) {
                Some(g) => Some(g),
                None => self.html_start.find(line).map(|m| group(m, line)),
            };
            if let Some(content) = start {
                let (ids, reason) = Self::ids_and_reason(&content.unwrap_or_default());
                if ids.is_empty() {
                    warnings.push(Warning::Malformed("eess-exclude-start names no rule id. Fix: write // eess-exclude-start <rule-id>: <why>, or delete the directive and its matching -end.".to_string()));
                } else if reason.is_empty() {
                    undocumented.extend(ids.iter().map(|_| line_num));
                    warnings.extend(ids.iter().map(|id| Warning::Undocumented {
                        directive: "eess-exclude-start",
                        rule_id: id.clone(),
                        line: line_num,
                    }));
                } else {
                    for id in &ids {
                        if open.iter().flatten().any(|c| &c.rule_id == id) {
                            warnings.push(Warning::Malformed(format!("eess-exclude-start for '{id}' is already open — the enclosing block covers this region. Fix: remove this directive, or close the enclosing block first if the nesting was unintended.")));
                        }
                    }
                }
                open.push(
                    ids.into_iter()
                        .map(|rule_id| Exclusion {
                            rule_id,
                            line: line_num,
                            end_line: None,
                            is_block: true,
                        })
                        .collect(),
                );
                continue;
            }
            let single = match body.and_then(|b| self.single.find(b).map(|m| group(m, b))) {
                Some(g) => Some(g),
                None => self.html_single.find(line).map(|m| group(m, line)),
            };
            if let Some(Some(content)) = single {
                if content.is_empty()
                    || content.starts_with("-start")
                    || content.starts_with("-end")
                {
                    continue;
                }
                let (ids, reason) = Self::ids_and_reason(&content);
                if reason.is_empty() {
                    undocumented.extend(ids.iter().map(|_| line_num));
                    warnings.extend(ids.iter().map(|id| Warning::Undocumented {
                        directive: "eess-exclude",
                        rule_id: id.clone(),
                        line: line_num,
                    }));
                }
                exclusions.extend(ids.into_iter().map(|rule_id| Exclusion {
                    rule_id,
                    line: line_num,
                    end_line: None,
                    is_block: false,
                }));
            }
        }
        for frame in &open {
            for c in frame {
                warnings.push(Warning::Malformed(format!(
                    "eess-exclude-start without matching end for rule '{}'",
                    c.rule_id
                )));
            }
        }
        Directives {
            exclusions,
            undocumented,
            warnings,
        }
    }
}

pub fn covers(c: &Exclusion, line: usize) -> bool {
    if c.is_block {
        c.end_line.is_some_and(|end| line >= c.line && line <= end)
    } else {
        line == c.line + 1
    }
}

pub const UNSUPPRESSABLE: &str = "This finding cannot be suppressed: not by .warn(), .asSeverity('warn'), .excluding(), a `// eess-exclude` comment, a baseline, or diff-aware mode. A preset's overrides: { id: 'off' } does remove it, by deleting the rule entirely — that is not a suppression, it is a permanent decision that never expires.";

/// `generateCodeFrame(text, line)`.
pub fn code_frame(text: &str, target: usize) -> String {
    if text.is_empty() {
        return String::new();
    }
    let lines: Vec<&str> = text.split('\n').collect();
    if target < 1 || target > lines.len() {
        return String::new();
    }
    let start = target.saturating_sub(4);
    let end = lines.len().min(target + 3);
    let width = end.to_string().len();
    (start..end)
        .map(|i| {
            format!(
                "  {} {:>width$} | {}",
                if i + 1 == target { '>' } else { ' ' },
                i + 1,
                lines[i]
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}
