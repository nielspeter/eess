//! The glob dialect eess-ts matches paths and import targets with (picomatch's), as far as
//! this repository's rules use it: `**`, `*`, `?`, classes, braces and extglobs within a segment
//! (`!(…)`, `@(…)`, `?(…)`, `+(…)`, `*(…)`), with or without dot files.
use regress::Regex;

pub struct Glob {
    alternatives: Vec<Alternative>,
    /// The glob as written: picomatch's `test` answers yes for a text equal to it before it tries
    /// the regex (`input === glob`), so `x/*` matches the text `x/*`.
    written: String,
    /// A leading `!` (an odd run of them), honoured only by [`Glob::negatable`]: the glob matches
    /// what the rest does not.
    negated: bool,
    /// Whether a text outside the BMP must be read by UTF-16 unit (finding 6162): the port's regex,
    /// and this reader's for a glob holding a `?` or a class (a single character, which may be half
    /// of one outside the BMP) or a character outside the BMP (written as its two units). This
    /// reader's other regexes read characters only in runs (`[^/]*`), and BMP literals, which
    /// answer the same by unit and by character.
    by_unit: bool,
    /// picomatch's regex for the glob as written, built the first time it is asked (finding 6179),
    /// which answers a text holding a line break that this reader's regex matches. picomatch
    /// writes `.` (`(?=.)` after a star, its globstar, `.*$` after a negation) where this reader
    /// writes `[^/]` or nothing, and `.` matches no line break: on such a text this reader matches
    /// all picomatch does, and maybe more, never less (where picomatch has a `[^/]`, this reader
    /// has one too). `None` for a glob the port already reads, one of literal segments and
    /// globstars (read alike), and one with a brace option opening with a star or `?` (read as the
    /// globs it expands to, findings 4955 and 6075).
    line_breaks: Option<LineBreaks>,
}

/// picomatch's regex for a glob this reader translates, for a text holding a line break.
struct LineBreaks {
    dot: bool,
    port: std::sync::OnceLock<Option<Box<Glob>>>,
}

/// Whether the text holds a line break (`\n`, `\r`, U+2028 or U+2029), which JavaScript's `.` does
/// not match.
fn holds_line_break(text: &str) -> bool {
    text.bytes().any(|b| matches!(b, b'\n' | b'\r' | 0xE2))
        && text.contains(['\n', '\r', '\u{2028}', '\u{2029}'])
}

/// Whether a brace that expands has an option opening with a `*` or a `?` (findings 4955 and
/// 6075): this reader reads such a glob as the globs it expands to, on purpose.
fn star_opens_brace_option(glob: &str) -> bool {
    let chars: Vec<char> = glob.chars().collect();
    let expands = brace_expands(&chars);
    // The braces open at each character, innermost last.
    let mut open: Vec<usize> = Vec::new();
    for (i, &c) in chars.iter().enumerate() {
        if c == '{' {
            open.push(i);
        } else if c == '}' {
            open.pop();
        }
        if !matches!(c, '{' | ',') || !open.last().is_some_and(|&o| expands[o]) {
            continue;
        }
        match chars.get(i + 1) {
            Some('?') => return true,
            // A `**` before `/`, `,` or `}` in braces that all expand is a brace's globstar
            // ([`mark_brace_globstars`]), not a star opening the option.
            Some('*') => {
                let globstar = chars.get(i + 2) == Some(&'*')
                    && matches!(chars.get(i + 3), Some('/' | ',' | '}'))
                    && open.iter().all(|&o| expands[o]);
                if !globstar {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

/// One brace alternative of a glob: its regex, or, where the alternative is whole literal segments
/// and globstars, the same answer worked out segment by segment without the regex (finding 4721).
enum Alternative {
    Regex(Regex),
    Segments { parts: Vec<Part>, dot: bool },
}

/// A segment of a glob that [`Alternative::Segments`] answers.
enum Part {
    /// A segment with no glob syntax: the regex matches it as written.
    Literal(String),
    /// A `**` segment: any number of segments that are not dot files (with `dot`, not `.` or `..`),
    /// none holding a line break.
    Globstar,
}

/// A character that makes a segment more than literal text to this reader: glob syntax, a brace
/// or extglob character, an escape, or a brace globstar's marker.
fn not_literal(c: char) -> bool {
    "*?[]\\{}()!@+|,".contains(c)
        || BRACE_GLOBSTAR.starts_with(c)
        || BRACE_GLOBSTAR_AFTER_SLASH.starts_with(c)
}

/// The parts of a brace alternative [`to_regex`] would read as literal segments and globstars, where
/// that is all it holds: at least one literal, no two globstars next to each other, and neither a
/// separated final globstar nor an optional trailing separator. For such a glob the regex is `^`, then
/// for a leading `**` `/?(?:ANY/)*`, for a later one `(?:/ANY)*`, for a literal the literal (after a
/// `/` but where it follows the leading `**`), then `$`: a literal is a whole segment of the text,
/// equal to it, and a globstar any run of segments ANY matches (a segment not opening with a dot
/// file's `.`, with `dot` not `.` or `..`, holding no line break; an empty one included, which also
/// covers the leading `/?`).
fn literal_parts(glob: &str, separated_tail: bool, trailing_separator: bool) -> Option<Vec<Part>> {
    if separated_tail || trailing_separator {
        return None;
    }
    let mut parts = Vec::new();
    for part in glob.split('/') {
        if part == "**" {
            if matches!(parts.last(), Some(Part::Globstar)) {
                return None;
            }
            parts.push(Part::Globstar);
        } else if part.is_empty() || part.chars().any(not_literal) {
            return None;
        } else {
            parts.push(Part::Literal(part.to_string()));
        }
    }
    parts
        .iter()
        .any(|p| matches!(p, Part::Literal(_)))
        .then_some(parts)
}

/// Whether a globstar's segment pattern (`to_regex`'s `any`) matches a whole segment.
fn globstar_segment(segment: &str, dot: bool) -> bool {
    let guarded = if dot {
        segment == "." || segment == ".."
    } else {
        segment.starts_with('.')
    };
    !guarded && !segment.contains(['\n', '\r', '\u{2028}', '\u{2029}'])
}

/// Whether any of `alternatives` matches `text` read by UTF-16 unit, as JavaScript reads it without
/// the `u` flag (finding 6162): a regex on the text's units, a segment-wise answer as it is (it
/// compares whole segments and their first character, the same either way).
#[cold]
#[inline(never)]
fn any_by_utf16_unit(alternatives: &[Alternative], text: &str) -> bool {
    let units: Vec<u16> = text.encode_utf16().collect();
    alternatives.iter().any(|a| match a {
        Alternative::Regex(regex) => {
            #[cfg(test)]
            REGEX_RUNS.with(|runs| runs.set(runs.get() + 1));
            regex.find_from_ucs2(&units, 0).next().is_some()
        }
        Alternative::Segments { .. } => a.is_match(text),
    })
}

#[cfg(test)]
thread_local! {
    /// How many times a glob ran a regex on this thread (finding 4721).
    static REGEX_RUNS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl Alternative {
    fn is_match(&self, text: &str) -> bool {
        match self {
            Alternative::Regex(regex) => {
                #[cfg(test)]
                REGEX_RUNS.with(|runs| runs.set(runs.get() + 1));
                regex.find(text).is_some()
            }
            Alternative::Segments { parts, dot } => {
                let segments: Vec<&str> = text.split('/').collect();
                // `from[s]`: the parts after this one match `segments[s..]`.
                let mut from = vec![false; segments.len() + 1];
                from[segments.len()] = true;
                let mut here = vec![false; segments.len() + 1];
                for part in parts.iter().rev() {
                    match part {
                        Part::Literal(literal) => {
                            here[segments.len()] = false;
                            for (s, segment) in segments.iter().enumerate() {
                                here[s] = *segment == literal.as_str() && from[s + 1];
                            }
                        }
                        Part::Globstar => {
                            here[segments.len()] = from[segments.len()];
                            for (s, segment) in segments.iter().enumerate().rev() {
                                here[s] =
                                    from[s] || (here[s + 1] && globstar_segment(segment, *dot));
                            }
                        }
                    }
                    std::mem::swap(&mut from, &mut here);
                }
                from[0]
            }
        }
    }
}

/// The pattern without its leading `!`s, and whether an odd number of them was written. A `!(` opens
/// an extglob and is not a negation.
pub fn negation(pattern: &str) -> (&str, bool) {
    let mut rest = pattern;
    let mut negated = false;
    while rest.starts_with('!') && !rest.starts_with("!(") {
        rest = &rest[1..];
        negated = !negated;
    }
    (rest, negated)
}

/// `a/{b,c}/d` -> `a/b/d`, `a/c/d`. A brace with no comma is left as it is written. An escaped one
/// is read as a brace.
pub fn expand(pattern: &str) -> Vec<String> {
    let bytes = pattern.as_bytes();
    let mut depth = 0usize;
    let mut open = None;
    for (i, &b) in bytes.iter().enumerate() {
        match b {
            b'{' => {
                if depth == 0 {
                    open = Some(i);
                }
                depth += 1;
            }
            b'}' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    #[expect(
                        clippy::expect_used,
                        reason = "depth only rises past 0 where `open` is set"
                    )]
                    let start = open.expect("open brace");
                    let inner = &pattern[start + 1..i];
                    let mut options = Vec::new();
                    let (mut level, mut from) = (0usize, 0usize);
                    for (j, c) in inner.bytes().enumerate() {
                        match c {
                            b'{' => level += 1,
                            b'}' => level -= 1,
                            b',' if level == 0 => {
                                options.push(&inner[from..j]);
                                from = j + 1;
                            }
                            _ => {}
                        }
                    }
                    options.push(&inner[from..]);
                    if options.len() < 2 {
                        continue;
                    }
                    let mut out = Vec::new();
                    for option in options {
                        let candidate =
                            format!("{}{}{}", &pattern[..start], option, &pattern[i + 1..]);
                        out.extend(expand(&candidate));
                    }
                    return out;
                }
            }
            _ => {}
        }
    }
    vec![pattern.to_string()]
}

/// A `**` picomatch reads inside a brace as its globstar run rather than as globstar segments
/// (`globstar(opts)` with the separators around it literal): one right after the `{` or a `,`
/// ([`BRACE_GLOBSTAR`]), and one after a `/` that ends its option ([`BRACE_GLOBSTAR_AFTER_SLASH`],
/// which keeps the dot-file guard picomatch puts after a separator). Two private-use characters
/// stand for them through the brace expansion, each a segment of its own (finding 3201).
const BRACE_GLOBSTAR: &str = "\u{E000}";

/// A marker's one character.
fn first_char(marker: &str) -> char {
    marker.chars().next().unwrap_or_default()
}
const BRACE_GLOBSTAR_AFTER_SLASH: &str = "\u{E001}";

/// Per character of a glob, whether a `{` there opens a brace with a comma at its own level (one
/// that expands).
fn brace_expands(chars: &[char]) -> Vec<bool> {
    let mut expands = vec![false; chars.len()];
    let mut open: Vec<usize> = Vec::new();
    for (i, &c) in chars.iter().enumerate() {
        match c {
            '{' => open.push(i),
            '}' => {
                open.pop();
            }
            ',' => {
                if let Some(&o) = open.last() {
                    expands[o] = true;
                }
            }
            _ => {}
        }
    }
    expands
}

/// The glob with each `**` that picomatch reads as a run inside a brace replaced by its marker:
/// only in a brace that expands (one with a `,` at its own level, in braces that all expand), and
/// only a `**` followed by `/`, `,` or `}` (picomatch turns one followed by text into a star).
/// A `**` after a `/` and before another `/` is a globstar segment in a brace as outside one.
///
/// Any other `*` or `?` that opens a brace option is left as it is, so each option is read as the
/// glob it expands to: `**/{*.spec,*.test}.ts` does not match `src/.x.spec.ts`, as `**/*.spec.ts`
/// does not. picomatch 4.0.4 gives such a star or `?` no dot-file guard (and a star no `(?=.)`), so
/// there `{*a,b}` matches `.a` and `x/{*,b}` matches `x/`: a stock bug the native release fixes, an
/// intended difference (finding 4955, the owner's decision in finding 6075).
fn mark_brace_globstars(pattern: &str) -> String {
    let chars: Vec<char> = pattern.chars().collect();
    let expands = brace_expands(&chars);
    let mut out = String::new();
    let mut open: Vec<usize> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '{' => open.push(i),
            '}' => {
                open.pop();
            }
            _ => {}
        }
        let inside = !open.is_empty() && open.iter().all(|&o| expands[o]);
        let star_pair = c == '*'
            && chars.get(i + 1) == Some(&'*')
            && (i == 0 || chars[i - 1] != '*')
            && chars.get(i + 2) != Some(&'*');
        if inside && star_pair {
            let before = if i == 0 { None } else { Some(chars[i - 1]) };
            let after = chars.get(i + 2).copied();
            let marker = match (before, after) {
                (Some('{' | ','), Some('/' | ',' | '}')) => Some(BRACE_GLOBSTAR),
                (Some('/'), Some(',' | '}')) => Some(BRACE_GLOBSTAR_AFTER_SLASH),
                _ => None,
            };
            if let Some(marker) = marker {
                out.push_str(marker);
                i += 2;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// Whether `chars[i]` opens an extglob, as picomatch reads one: `!(`, `@(`, `?(`, `+(` or `*(`,
/// not followed by `?` (a regex group such as `(?:`).
fn opens_extglob(chars: &[char], i: usize) -> bool {
    matches!(chars.get(i), Some('!' | '@' | '?' | '+' | '*'))
        && chars.get(i + 1) == Some(&'(')
        && chars.get(i + 2) != Some(&'?')
}

/// The index of the `)` closing the extglob opened at `i`, past classes and escapes.
fn extglob_end(chars: &[char], i: usize) -> Option<usize> {
    let (mut depth, mut j) = (0usize, i + 1);
    while j < chars.len() {
        match chars[j] {
            '\\' => j += 1,
            '[' => {
                while j < chars.len() && chars[j] != ']' {
                    j += 1;
                }
            }
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(j);
                }
            }
            _ => {}
        }
        j += 1;
    }
    None
}

/// An extglob body split at its top-level `|`.
fn branches(body: &[char]) -> Vec<&[char]> {
    let (mut out, mut depth, mut from, mut j) = (Vec::new(), 0usize, 0usize, 0usize);
    while j < body.len() {
        match body[j] {
            '\\' => j += 1,
            '[' => {
                while j < body.len() && body[j] != ']' {
                    j += 1;
                }
            }
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            '|' if depth == 0 => {
                out.push(&body[from..j]);
                from = j + 1;
            }
            _ => {}
        }
        j += 1;
    }
    out.push(&body[from..]);
    out
}

/// picomatch's `analyzeRepeatedExtglob`, the part that applies to a segment: a `+(…)` or `*(…)`
/// whose branches could match the same text many ways is read as literal text, not repeated.
fn risky_repeat(parts: &[&[char]]) -> bool {
    parts.len() > 1
        && parts.iter().any(|b| {
            let t: String = b.iter().collect::<String>().trim().to_string();
            t.is_empty() || t.chars().all(|c| c == '*' || c == '?')
        })
}

fn escape_into(c: char, out: &mut String) {
    if "\\^$.|+(){}[]*?".contains(c) {
        out.push('\\');
    }
    push_char(c, out);
}

/// A character of the glob that the regex matches as itself. One outside the BMP is written as
/// its two UTF-16 units, each an atom of its own (regress would join `😀` into one
/// character): the regex reads a text holding one by unit, as JavaScript does (finding 6162), and
/// a text of the BMP holds no surrogate, so there it matches nothing either way.
fn push_char(c: char, out: &mut String) {
    if u32::from(c) > 0xFFFF {
        let mut units = [0u16; 2];
        out.push_str("(?:");
        for unit in c.encode_utf16(&mut units) {
            out.push_str(&format!("(?:\\u{unit:04X})"));
        }
        out.push(')');
    } else {
        out.push(c);
    }
}

/// The class opened at `chars[open]`, into `out`; the index of its `]` (or `to`, left open).
fn class(chars: &[char], open: usize, to: usize, out: &mut String) -> usize {
    let mut class = String::from("[");
    let mut i = open + 1;
    while i < to {
        class.push(chars[i]);
        if chars[i] == ']' {
            break;
        }
        i += 1;
    }
    // picomatch reads a closed class with no regex character in it (`[slug]`) as itself or as the
    // class, whichever matches: `(?:\[slug\]|[slug])`, so a folder named `[slug]` is found by its own
    // name (picomatch 4's parse, `utils.hasRegexChars`).
    let inner = &chars[open + 1..i.min(to)];
    let closed = i < to && i > open + 1;
    if closed && !inner.iter().any(|c| "-*+?.^${}(|)[]\\".contains(*c)) {
        out.push_str("(?:\\[");
        out.extend(inner.iter());
        out.push_str("\\]|");
        out.push_str(&class);
        out.push(')');
    } else {
        out.push_str(&class);
    }
    i
}

/// An extglob left open (finding 4956), whose rest [`refuse_open_extglob_before_syntax`] has made
/// plain text: picomatch escapes the last `(` of its output, the one this opener wrote. `@(` wrote a
/// bare `(` (the `@` writes nothing): a literal `(`. `?(`, `*(` and `+(` wrote `(?:`: an optional
/// literal `(` and a `:`. `!(` wrote `(?:(?!(?:`, groups never closed: the regex does not compile,
/// and picomatch matches nothing.
fn open_extglob(kind: char, out: &mut String) {
    match kind {
        '@' => out.push_str("\\("),
        '!' => out.push_str("(?!)"),
        _ => out.push_str("\\(?:"),
    }
}

/// The characters `chars[from..to]` of one segment. `last` says whether the segment ends the glob,
/// which decides how a `!(…)` is closed (picomatch's `extglobClose`). Every caller reads to the end of
/// `chars` (`to` is `chars.len()`), so an extglob's `)` is always before `to`.
fn body(chars: &[char], from: usize, to: usize, last: bool, out: &mut String) {
    let mut i = from;
    while i < to {
        if opens_extglob(chars, i)
            && let Some(end) = extglob_end(chars, i)
        {
            let kind = chars[i];
            let inner = &chars[i + 2..end];
            let parts = branches(inner);
            if matches!(kind, '+' | '*')
                && (risky_repeat(&parts)
                    || parts
                        .iter()
                        .any(|b| (0..b.len()).any(|k| opens_extglob(b, k))))
            {
                for &c in &chars[i..=end] {
                    escape_into(c, out);
                }
                i = end + 1;
                continue;
            }
            let mut alternatives = String::new();
            for (n, part) in parts.iter().enumerate() {
                if n > 0 {
                    alternatives.push('|');
                }
                body(part, 0, part.len(), false, &mut alternatives);
            }
            match kind {
                '@' => out.push_str(&format!("(?:{alternatives})")),
                '?' => out.push_str(&format!("(?:{alternatives})?")),
                '+' => out.push_str(&format!("(?:{alternatives})+")),
                '*' => out.push_str(&format!("(?:{alternatives})*")),
                _ => {
                    // `!(…)`: anything in the segment except what the body matches. At the end of
                    // the glob the body is anchored there; before a plain extension (`.ts`) and
                    // with a `*` inside, the extension is part of what is refused.
                    let rest: String = chars[end + 1..to].iter().collect();
                    let at_end = last && rest.chars().all(|c| c == ')');
                    let before_extension = last
                        && inner.contains(&'*')
                        && rest.starts_with('.')
                        && rest.len() > 1
                        && !rest[1..].contains(['\\', '/', '.']);
                    if before_extension {
                        let mut extension = String::new();
                        body(chars, end + 1, to, last, &mut extension);
                        out.push_str(&format!("(?:(?!(?:{alternatives}){extension})[^/]*?)"));
                    } else if at_end {
                        out.push_str(&format!("(?:(?!(?:{alternatives})$)[^/]*?)"));
                    } else {
                        out.push_str(&format!("(?:(?!(?:{alternatives}))[^/]*?)"));
                    }
                }
            }
            i = end + 1;
            continue;
        }
        if opens_extglob(chars, i) {
            open_extglob(chars[i], out);
            i += 2;
            continue;
        }
        let c = chars[i];
        match c {
            '*' => out.push_str("[^/]*"),
            '?' => out.push_str("[^/]"),
            '[' => i = class(chars, i, to, out),
            '\\' => {
                if i + 1 < to {
                    // An escaped character outside the BMP is itself (JavaScript's identity escape).
                    if u32::from(chars[i + 1]) <= 0xFFFF {
                        out.push('\\');
                    }
                    push_char(chars[i + 1], out);
                    i += 1;
                }
            }
            other => {
                if "\\^$.|+(){}".contains(other) {
                    out.push('\\');
                }
                push_char(other, out);
            }
        }
        i += 1;
    }
}

/// picomatch's globstar where it is not a whole segment of its own (`globstar(opts)`): any run of
/// characters, separators included, with no segment that is a dot file (or, with `dot`, `.` or `..`).
/// `.` stops at a line break, as JavaScript's does.
fn globstar_run(dot: bool) -> &'static str {
    if dot {
        "(?:(?!(?:^|/)\\.{1,2}(?:/|$)).)*?"
    } else {
        "(?:(?!(?:^|/)\\.).)*?"
    }
}

/// What picomatch puts before a star that opens a segment: no dot file (with `dot`, no `.` or `..`).
fn no_dot(dot: bool) -> &'static str {
    if dot {
        "(?!\\.{1,2}(?:/|$))"
    } else {
        "(?!\\.)"
    }
}

/// What this reader writes for picomatch's `(?=.)` (one character follows): the same for a glob
/// with a brace option opening with a star or `?` (findings 4955 and 6075, read as before), else
/// `(?=[^])` (any character), which a line break passes too. On a text without one the two are
/// the same; on a text with one this reader then matches all picomatch does, and its match is
/// picomatch's regex's to answer ([`Glob::line_breaks`], finding 6179).
const ONE_CHAR: &str = "(?=.)";
const ONE_CHAR_OR_LINE_BREAK: &str = "(?=[^])";

fn segment(text: &str, dot: bool, first: bool, last: bool, one_char: &str, out: &mut String) {
    // A lone `*` is picomatch's `(?!\.)(?=.)[^/]*?`: it may be empty as long as a character follows,
    // a separator included, so `*/a.ts` matches `/a.ts` and `x/*` matches `x//` (finding 3200).
    if text == "*" {
        out.push_str(no_dot(dot));
        out.push_str(one_char);
        out.push_str("[^/]*?");
        return;
    }
    // A globstar inside a brace (`{**/x,y}`, `{b/**,c}`), marked by [`mark_brace_globstars`].
    if text == BRACE_GLOBSTAR {
        out.push_str(globstar_run(dot));
        return;
    }
    if text == BRACE_GLOBSTAR_AFTER_SLASH {
        out.push_str(no_dot(dot));
        out.push_str(globstar_run(dot));
        return;
    }
    let chars: Vec<char> = text.chars().collect();
    if opens_extglob(&chars, 0) {
        // picomatch puts no dot-file guard before an extglob, and at the start of the glob it asks
        // for one character (`(?=.)`; not before `@(`, which only a text opening with a line break
        // tells apart, [`ONE_CHAR_OR_LINE_BREAK`]).
        if first {
            out.push_str(one_char);
        }
    } else if text.starts_with('*') {
        // With `dot`, picomatch still refuses a `.` or `..` segment for a star that opens one.
        out.push_str(no_dot(dot));
    } else if !dot && text.starts_with('?') {
        out.push_str("(?!\\.)");
    }
    body(&chars, 0, chars.len(), last, out);
}

/// Whether the separator before a final `/**` must be there. picomatch makes it optional (`a/**`
/// matches `a`) unless the token before it is a star: `a/*/**`, `a/b*/**` and `a/***/**` do not
/// match `a/b` (finding 2900). A `**` segment before it is a globstar picomatch folds into the
/// final one; a star escaped, in a class or inside a brace or an extglob is not the token before.
/// Read on the glob as written, before braces are expanded: `a/{b,c*}/**` ends in a brace.
pub(crate) fn final_globstar_needs_separator(pattern: &str) -> bool {
    let Some(head) = pattern.strip_suffix("/**") else {
        return false;
    };
    let last = head.rsplit('/').next().unwrap_or(head);
    let Some(before_star) = last.strip_suffix('*') else {
        return false;
    };
    let escaped = before_star.chars().rev().take_while(|&c| c == '\\').count() % 2 == 1;
    last != "**" && !escaped && last.rfind('[') <= last.rfind(']')
}

/// Whether picomatch lets a separator end the text (`maybe_slash`): only when the glob as written
/// ends in a star or a class (`x/*`, `x/b*`, `x/[bc]`). A glob ending in a whole `**` segment
/// matches a trailing separator through the globstar itself.
fn may_end_in_separator(pattern: &str) -> bool {
    let last = pattern.rsplit('/').next().unwrap_or(pattern);
    let escaped = |head: &str| head.chars().rev().take_while(|&c| c == '\\').count() % 2 == 1;
    if last == "**" {
        return false;
    }
    if let Some(head) = last.strip_suffix('*') {
        return !escaped(head);
    }
    match last.strip_suffix(']') {
        Some(head) => !escaped(head) && head.contains('['),
        None => false,
    }
}

/// Whether picomatch reads the glob as written with its fast path `.*` or `**/.*` (finding 6161):
/// the glob itself, or after one `./`, and not negated (a glob led by `!` takes no fast path).
fn fast_dot_star(written: &str) -> bool {
    matches!(written, ".*" | "./.*" | "**/.*" | "./**/.*")
}

/// A segment of only `.*` as picomatch writes it: in its fast paths `.*` and `**/.*` with no guard
/// after the dot (`..` and `x/..` match), elsewhere with a guard (neither `.` nor `..` matches)
/// (finding 6161). Any other segment opening with `.*` is [`stars_unlike_picomatch`]'s.
fn dot_star(fast: bool, one_char: &str) -> String {
    if fast {
        format!("\\.{one_char}[^/]*?")
    } else {
        format!("\\.(?!\\.{{0,1}}(?:/|$)){one_char}[^/]*?")
    }
}

fn to_regex(
    glob: &str,
    dot: bool,
    separated_tail: bool,
    trailing_separator: bool,
    fast: bool,
    one_char: &str,
) -> String {
    // One segment a globstar spans. picomatch's globstar is a run of any characters but a line
    // break with no dot-file segment, so it spans an empty segment too: a path from a walk has none,
    // a string literal (`//host/x`) can.
    let any = if !dot {
        "(?!\\.)[^/\\n\\r\\u2028\\u2029]*"
    } else {
        "(?!\\.{1,2}(?:/|$))[^/\\n\\r\\u2028\\u2029]*"
    };
    let parts: Vec<&str> = glob.split('/').collect();
    let mut out = String::from("^");
    // Whether the next plain segment must be preceded by a separator.
    let mut separate = false;
    for (index, part) in parts.iter().enumerate() {
        let last = index + 1 == parts.len();
        if *part == "**" {
            if index == 0 && last {
                out.push_str(&format!("(?:/?{any}(?:/{any})*)?"));
            } else if index == 0 {
                // A leading globstar also covers an absolute path's leading separator.
                out.push_str(&format!("/?(?:{any}/)*"));
                separate = false;
            } else if last && separated_tail {
                out.push_str(&format!("/(?:{any}(?:/{any})*)?"));
            } else {
                out.push_str(&format!("(?:/{any})*"));
                separate = true;
            }
            continue;
        }
        if separate {
            out.push('/');
        }
        if *part == ".*" {
            out.push_str(&dot_star(fast, one_char));
        } else {
            segment(part, dot, index == 0, last, one_char, &mut out);
        }
        separate = true;
    }
    if trailing_separator {
        out.push_str("/?");
    }
    out.push('$');
    out
}

/// An extglob whose parentheses hold a `/` (`!(**/x)`) spans segments, and this reader translates
/// extglobs one segment at a time: such a glob would be matched literally, a wrong answer with no
/// error. It is refused instead, naming the pattern.
fn refuse_extglob_across_segments(pattern: &str) -> Result<(), String> {
    let chars: Vec<char> = pattern.chars().collect();
    for i in 0..chars.len() {
        if opens_extglob(&chars, i)
            && let Some(end) = extglob_end(&chars, i)
            && chars[i + 2..end].contains(&'/')
        {
            return Err(format!(
                "glob {pattern}: an extglob holding '/' is not supported by this reader"
            ));
        }
    }
    Ok(())
}

/// An extglob left open (`@(a`, no `)` after it): picomatch escapes the last `(` it wrote and reads
/// the rest of the glob inside a group it never closes, where a `|` splits the whole regex, a `.`
/// guards a following star, and other syntax depends on the open group. Translated where the rest is
/// plain text (finding 4956), refused otherwise, naming the pattern.
fn refuse_open_extglob_before_syntax(pattern: &str) -> Result<(), String> {
    let chars: Vec<char> = pattern.chars().collect();
    for i in 0..chars.len() {
        if opens_extglob(&chars, i)
            && extglob_end(&chars, i).is_none()
            && chars[i + 2..].iter().any(|c| "\\*?[](){}|!@+".contains(*c))
        {
            return Err(format!(
                "glob {pattern}: an extglob left open before more glob syntax is not supported by this reader"
            ));
        }
    }
    Ok(())
}

/// A run of three or more backslashes: picomatch collapses it (in its fast branch an odd run becomes
/// one backslash, an even run one escaped backslash; elsewhere a run past the first two is read as
/// one or two), where this reader would read each pair (finding 5471). Refused, naming the pattern.
fn refuse_backslash_runs(pattern: &str) -> Result<(), String> {
    if pattern.contains("\\\\\\") {
        return Err(format!(
            "glob {pattern}: a run of three or more backslashes is not supported by this reader"
        ));
    }
    Ok(())
}

/// The first shape in `chars` (a glob, or an extglob's branch where `inside`) this reader reads
/// otherwise than picomatch 4.0.4, read as [`body`] reads it (finding 6161). picomatch passes a `|`
/// or a parenthesis that is no extglob's on to the regex (`*|x` matches `a`, `(|b)` matches `b`),
/// reads a `?` or a `+` after an extglob, or a `+` after a class or a brace, as the regex's
/// quantifier (`@(a)?` and `[a]+` match `a`), and an extglob inside another, holding a brace or a
/// comma, after a star (`*?(a)`), alone in a segment that may match nothing (`x/**/?(a|b)` matches
/// `x`), or a `*(` or a `!(` left open, or one after a backslash, by rules of its own; a class that
/// opens with `]` or `^`, holds a `/`, a `[` or a `\`, or is never closed it reads by rules of its
/// own (`[]a]` holds `]`, `[^a]` never matches `/`, `*/[a/b]` matches `y/[a/b]`); an escaped brace
/// or comma is text to it, where the brace expansion here reads it; and a class holding a character
/// outside the BMP is a class of UTF-16 units to JavaScript.
fn unlike_picomatch(chars: &[char], inside: bool) -> Option<&'static str> {
    let mut i = 0;
    while i < chars.len() {
        if opens_extglob(chars, i) {
            if inside {
                return Some("an extglob inside an extglob");
            }
            // Another left open is [`refuse_open_extglob_before_syntax`]'s: its `(` is text.
            let Some(end) = extglob_end(chars, i) else {
                if matches!(chars[i], '*' | '!') {
                    return Some("a `*(` or a `!(` left open");
                }
                if i > 0 && chars[i - 1] == '\\' {
                    return Some("an extglob left open after a backslash");
                }
                i += 2;
                continue;
            };
            if matches!(chars.get(end + 1), Some('?' | '+')) {
                return Some("an extglob followed by `?` or `+`");
            }
            if matches!(chars[i], '!' | '?' | '*') && i > 0 && chars[i - 1] == '*' {
                return Some("a star before a `!(`, `?(` or `*(`");
            }
            if !inside
                && matches!(chars[i], '?' | '*')
                && (i == 0 || chars[i - 1] == '/')
                && matches!(chars.get(end + 1), None | Some('/'))
            {
                return Some("a segment of only a `?(…)` or `*(…)`");
            }
            if let Some(why) = branches(&chars[i + 2..end])
                .into_iter()
                .find_map(|branch| unlike_picomatch(branch, true))
            {
                return Some(why);
            }
            i = end + 1;
            continue;
        }
        match chars[i] {
            '\\' => {
                if matches!(chars.get(i + 1), Some('{' | '}' | ',')) {
                    return Some("an escaped brace or comma");
                }
                i += 1;
            }
            '{' | '}' | ',' if inside => return Some("a brace or a comma inside an extglob"),
            '}' if plus_quantifies(chars, i) => return Some("a `+` after a class or a brace"),
            '(' | ')' => return Some("a parenthesis outside an extglob"),
            '|' => return Some("a `|` outside an extglob"),
            '[' => {
                if matches!(chars.get(i + 1), Some(']' | '^')) {
                    return Some("a class that opens with `]` or `^`");
                }
                let Some(close) = chars[i + 1..].iter().position(|&c| c == ']') else {
                    return Some("a class never closed");
                };
                let inner = &chars[i + 1..i + 1 + close];
                if inner.iter().any(|&c| matches!(c, '/' | '[' | '\\')) {
                    return Some("a class holding `/`, `[` or a backslash");
                }
                if inner.iter().any(|&c| u32::from(c) > 0xFFFF) {
                    return Some("a class holding a character outside the BMP");
                }
                i += 1 + close;
                if plus_quantifies(chars, i) {
                    return Some("a `+` after a class or a brace");
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// Whether a `+` follows `chars[i]` (a class's `]` or a brace's `}`) and opens no extglob:
/// picomatch writes it as the regex's quantifier (`[a]+` matches `aa`).
fn plus_quantifies(chars: &[char], i: usize) -> bool {
    chars.get(i + 1) == Some(&'+') && chars.get(i + 2) != Some(&'(')
}

/// The braces picomatch reads otherwise than this reader's expansion (finding 6161): a `{` never
/// closed (`{a,b*`) and a brace with an empty option (`{,a}`, `{a,}`, `{}`).
fn braces_unlike_picomatch(chars: &[char]) -> Option<&'static str> {
    // Per open brace: whether its current option is still empty.
    let mut open: Vec<bool> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '\\' => i += 1,
            '{' => {
                if let Some(empty) = open.last_mut() {
                    *empty = false;
                }
                open.push(true);
            }
            ',' if open.last() == Some(&true) => return Some("a brace with an empty option"),
            ',' => {
                if let Some(empty) = open.last_mut() {
                    *empty = true;
                }
            }
            '}' => match open.pop() {
                Some(true) => return Some("a brace with an empty option"),
                Some(false) => {
                    if let Some(empty) = open.last_mut() {
                        *empty = false;
                    }
                }
                None => {}
            },
            _ => {
                if let Some(empty) = open.last_mut() {
                    *empty = false;
                }
            }
        }
        i += 1;
    }
    (!open.is_empty()).then_some("a `{` never closed")
}

/// The stars picomatch reads otherwise than this reader (finding 6161): a run that opens the glob
/// before more text (`**.md` is picomatch's fast branch, a globstar then `.md`), a run against a
/// brace (`x/**{a,b}`), a `**` segment after an empty one (`/**/x` does not match `/x`) or next to
/// another (`**/**`), a segment holding a run of stars beside an extglob (`*(**)`, `@(a)**`), and
/// a segment opening with `.*` or `\.*` but one of only `.*`, which [`dot_star`] writes as picomatch
/// does.
fn stars_unlike_picomatch(glob: &str) -> Option<&'static str> {
    if glob.starts_with("**") && !glob.starts_with("**/") && glob != "**" {
        return Some("a run of stars opening the glob before more text");
    }
    if glob.contains("**{") || glob.contains("}**") {
        return Some("a run of stars against a brace");
    }
    // Three or more stars outside a brace, in a segment of more than them (`x/***..`).
    let mut depth = 0usize;
    let mut run = 0usize;
    for (k, c) in glob.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        run = if c == '*' { run + 1 } else { 0 };
        if run == 3 && depth == 0 {
            let from = glob[..k].rfind('/').map_or(0, |s| s + 1);
            let to = glob[k..].find('/').map_or(glob.len(), |e| k + e);
            if glob[from..to].chars().any(|c| c != '*') {
                return Some("a run of three or more stars beside text");
            }
        }
    }
    let segments: Vec<&str> = glob.split('/').collect();
    if let Some(why) = segments.windows(2).find_map(|pair| match pair {
        ["", "**"] => Some("a globstar after an empty segment"),
        ["**", "**"] => Some("two globstars next to each other"),
        _ => None,
    }) {
        return Some(why);
    }
    segments.iter().find_map(|segment| {
        if (segment.starts_with(".*") && *segment != ".*") || segment.starts_with("\\.*") {
            Some("a segment opening with `.*`")
        } else if *segment != "**" && segment.contains("**") && {
            let chars: Vec<char> = segment.chars().collect();
            (0..chars.len()).any(|k| opens_extglob(&chars, k))
        } {
            Some("a run of stars beside an extglob")
        } else {
            None
        }
    })
}

/// In picomatch's fast branch an even run of backslashes before a character it escapes joins that
/// escape (`\\.` is the regex `\.`, so it matches `.`) (finding 6161).
fn fast_branch_unlike_picomatch(glob: &str, written: &str) -> Option<&'static str> {
    if !picomatch_fast_branch(written) {
        return None;
    }
    let chars: Vec<char> = glob.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\\' {
            let run = chars[i..].iter().take_while(|&&c| c == '\\').count();
            let next = chars.get(i + run);
            if run % 2 == 0 && next.is_some_and(|&c| !c.is_ascii_alphanumeric() && c != '_') {
                return Some("an escaped backslash before a character picomatch escapes");
            }
            i += run;
        } else if "$+^|".contains(chars[i]) && chars.get(i + 1) == Some(&chars[i]) {
            // picomatch escapes only the first of a run of one character (`\$$`).
            return Some("a run of a regex character picomatch escapes once");
        } else {
            i += 1;
        }
    }
    None
}

/// A glob this reader reads otherwise than picomatch ([`unlike_picomatch`],
/// [`stars_unlike_picomatch`], [`braces_unlike_picomatch`], [`fast_branch_unlike_picomatch`],
/// [`syntax_unlike_picomatch`], a `!` after a leading `./`) is refused, naming the shape:
/// picomatch's own regex reads it.
fn refuse_unlike_picomatch(pattern: &str, written: &str) -> Result<(), String> {
    let mut glob = pattern;
    while let Some(rest) = glob.strip_prefix("./") {
        glob = rest;
    }
    let chars: Vec<char> = glob.chars().collect();
    // picomatch reads a `!` after a leading `./` by rules of its own (`./!` matches `a`).
    let after_dot_slash = (glob.len() < pattern.len() && glob.starts_with('!'))
        .then_some("a `!` after a leading `./`");
    let shape = after_dot_slash
        .or_else(|| stars_unlike_picomatch(glob))
        .or_else(|| braces_unlike_picomatch(&chars))
        .or_else(|| fast_branch_unlike_picomatch(glob, written))
        .or_else(|| unlike_picomatch(&chars, false))
        .or_else(|| syntax_unlike_picomatch(glob, &chars));
    match shape {
        Some(shape) => Err(format!(
            "glob {pattern}: {shape} is not read by this reader as picomatch reads it"
        )),
        None => Ok(()),
    }
}

/// The syntax a full sweep of picomatch 4.0.4's parse found this reader reading otherwise (findings
/// 6177 and 6178), each handed to the port:
///
/// - a brace holding `..` (or `.\.`): picomatch's range, `{a..c}` is the class `[a-c]`, where this
///   reader matched the text; read here as any `..` after a `{`;
/// - a `.` before a `*` inside a brace or a parenthesis: there picomatch reads the `.` as a dot
///   token and puts its dot guard after it (`@(a.*)` does not match `a.`);
/// - a private-use character U+E000 or U+E001, this reader's own markers for a brace's globstar
///   ([`BRACE_GLOBSTAR`]): to it the glob would hold a globstar;
/// - a backslash before an ASCII letter or digit: picomatch passes it on to JavaScript's `RegExp`,
///   where it is a regex escape (`\d`, `\W`, `\b`, `\uDE00`, `\x41`, `\1`), read by UTF-16 unit
///   and by Annex B; this reader's regex reads it by character, by regress's rules;
/// - a `"`: picomatch drops it and reads what it quotes as text (`"a"` matches `a`);
/// - a NUL: picomatch skips it (`a\0` matches `a`);
/// - an extglob inside a brace: picomatch reads it in place, where the rest of the brace follows
///   it (`{!(a),b}` does not match `ab`), this reader in each option the brace expands to;
/// - a star opening a segment before an extglob: picomatch asks for one character after the star
///   (`(?=.)`), so `**/*@(|a)` does not match `x/b/`;
/// - a last segment after a globstar that is not the glob's first, holding a parenthesis or a `|`,
///   or of three or more stars: picomatch lets `x/**/S` end at `x` where `S` may match nothing
///   (`x/**/!(a)` matches `x`).
fn syntax_unlike_picomatch(glob: &str, chars: &[char]) -> Option<&'static str> {
    let mut depth = 0usize;
    let mut braces = 0usize;
    let mut brace_seen = false;
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '\u{E000}' | '\u{E001}' => {
                return Some("a private-use character this reader marks a brace's globstar with");
            }
            '"' => return Some("a double quote"),
            '\0' => return Some("a NUL character"),
            '\\' => {
                if chars.get(i + 1).is_some_and(char::is_ascii_alphanumeric) {
                    return Some("an escaped letter or digit (a regex escape)");
                }
                // picomatch drops a backslash before a `.`: `.\.` is two dot tokens.
                if chars.get(i + 1) != Some(&'.') {
                    i += 1;
                }
            }
            '{' => {
                brace_seen = true;
                braces += 1;
                depth += 1;
            }
            '(' => depth += 1,
            '}' => {
                braces = braces.saturating_sub(1);
                depth = depth.saturating_sub(1);
            }
            ')' => depth = depth.saturating_sub(1),
            '!' | '@' | '?' | '*' | '+' if braces > 0 && opens_extglob(chars, i) => {
                return Some("an extglob inside a brace");
            }
            '.' => {
                let next = match chars.get(i + 1) {
                    Some('\\') => chars.get(i + 2),
                    next => next,
                };
                if brace_seen && next == Some(&'.') {
                    return Some("a brace range");
                }
                if depth > 0 && chars.get(i + 1) == Some(&'*') {
                    return Some("a `.` before a `*` inside a brace or a parenthesis");
                }
            }
            _ => {}
        }
        i += 1;
    }
    if glob.split('/').any(|segment| {
        let bytes = segment.as_bytes();
        bytes.first() == Some(&b'*')
            && matches!(bytes.get(1), Some(b'!' | b'@' | b'?' | b'+' | b'*'))
            && bytes.get(2) == Some(&b'(')
            && bytes.get(3) != Some(&b'?')
    }) {
        return Some("a star opening a segment before an extglob");
    }
    let mut last_segments = glob.rsplit('/');
    if let (Some(last), Some("**"), Some(_)) = (
        last_segments.next(),
        last_segments.next(),
        last_segments.next(),
    ) && (last.contains(['(', '|']) || (last.len() > 2 && last.bytes().all(|c| c == b'*')))
    {
        return Some("a last segment after a globstar that may match nothing");
    }
    None
}

/// picomatch's fast branch (`parse`'s "Fast paths"): a glob, its leading `./` removed, that neither
/// starts with `*` or `!` nor holds `/`, a paren, a bracket, a brace or a `"` is translated character
/// by character, where an odd run of backslashes becomes one backslash.
fn picomatch_fast_branch(written: &str) -> bool {
    let glob = written.strip_prefix("./").unwrap_or(written);
    !glob.starts_with(['*', '!']) && !glob.contains(['/', '(', ')', '[', ']', '{', '}', '"'])
}

/// How picomatch reads a glob that ends in a backslash with nothing for it to escape (finding 4956).
enum TrailingBackslash {
    /// An even run, or none: every backslash escapes the next.
    Paired,
    /// A lone one outside the fast branch: a literal backslash (`x/b\` matches `x/b\`).
    Literal,
    /// A lone one in the fast branch: the regex ends in `\` and does not compile, so the glob
    /// matches nothing but its own text (`x\` matches only `x\`).
    Nothing,
}

/// The glob's trailing backslashes as picomatch reads them: none, one or two, a run of three or more
/// being refused before ([`refuse_backslash_runs`]).
fn trailing_backslash(glob: &str, written: &str) -> TrailingBackslash {
    let run = glob.chars().rev().take_while(|&c| c == '\\').count();
    match (run, picomatch_fast_branch(written)) {
        (1, true) => TrailingBackslash::Nothing,
        (1, false) => TrailingBackslash::Literal,
        _ => TrailingBackslash::Paired,
    }
}

/// A glob this reader cannot compile is an error naming the pattern, never a guess.
impl Glob {
    pub fn new(pattern: &str, dot: bool) -> Result<Glob, String> {
        Glob::compile(pattern, dot, pattern)
    }
    /// `pattern` (the glob without a negation) as picomatch reads `written` (the glob as given):
    /// translated here where this reader knows the shape and reads it as picomatch does, else
    /// with picomatch's own regex ([`crate::picomatch::make_re`], findings 5595 and 6161), which
    /// refuses only a glob picomatch itself never returns on, or one longer than it reads, by
    /// name: never a guess.
    fn compile(pattern: &str, dot: bool, written: &str) -> Result<Glob, String> {
        Glob::translate(pattern, dot, written).or_else(|_| Glob::picomatch(pattern, dot))
    }
    /// picomatch's regex for the glob, compiled as JavaScript's `RegExp` compiles it. Where it does
    /// not compile picomatch matches with `/$^/` (`toRegex`): nothing but the glob's own text.
    fn picomatch(pattern: &str, dot: bool) -> Result<Glob, String> {
        let source =
            crate::picomatch::make_re(pattern, dot).map_err(|e| format!("glob {pattern}: {e}"))?;
        Ok(Glob {
            negated: false,
            by_unit: true,
            line_breaks: None,
            written: pattern.to_string(),
            alternatives: crate::picomatch::compile(&source)
                .map(Alternative::Regex)
                .into_iter()
                .collect(),
        })
    }
    /// The glob translated by this reader, or why it does not translate it.
    fn translate(pattern: &str, dot: bool, written: &str) -> Result<Glob, String> {
        refuse_extglob_across_segments(pattern)?;
        refuse_open_extglob_before_syntax(pattern)?;
        refuse_backslash_runs(pattern)?;
        refuse_unlike_picomatch(pattern, written)?;
        // picomatch reads a leading `./` (each of them) as the current folder and drops it before
        // compiling: `./guides/**` matches `guides/a.md` (finding 1004).
        let mut glob = pattern;
        while let Some(rest) = glob.strip_prefix("./") {
            glob = rest;
        }
        let literal_backslash;
        match trailing_backslash(glob, written) {
            TrailingBackslash::Paired => {}
            TrailingBackslash::Nothing => {
                return Ok(Glob {
                    negated: false,
                    by_unit: false,
                    line_breaks: None,
                    written: pattern.to_string(),
                    alternatives: Vec::new(),
                });
            }
            TrailingBackslash::Literal => {
                literal_backslash = format!("{glob}\\");
                glob = &literal_backslash;
            }
        }
        let separated_tail = final_globstar_needs_separator(glob);
        let trailing_separator = may_end_in_separator(glob);
        let expanded = expand(&mark_brace_globstars(glob));
        // A brace's globstar is read as such only as a segment of its own (finding 6161:
        // `b{**,b}` is picomatch's `b` then a globstar run).
        if expanded.iter().any(|g| {
            g.split('/').any(|s| {
                s.chars().count() > 1
                    && s.contains([BRACE_GLOBSTAR, BRACE_GLOBSTAR_AFTER_SLASH].map(first_char))
            })
        }) {
            return Err(format!(
                "glob {pattern}: a brace's globstar beside text is not read by this reader as picomatch reads it"
            ));
        }
        // A segment opening with `.*` that a brace makes (`.{*,b}`, `{a,b}/.*`): picomatch reads
        // the brace in place, the `.*` by neither of [`dot_star`]'s readings.
        if glob.contains('{')
            && expanded
                .iter()
                .any(|g| g.split('/').any(|s| s.starts_with(".*")))
        {
            return Err(format!(
                "glob {pattern}: a brace with a segment opening with `.*` is not read by this reader as picomatch reads it"
            ));
        }
        let decided = glob.contains('{') && star_opens_brace_option(glob);
        let one_char = if decided {
            ONE_CHAR
        } else {
            ONE_CHAR_OR_LINE_BREAK
        };
        let alternatives: Vec<Alternative> = expanded
            .iter()
            .map(
                |g| match literal_parts(g, separated_tail, trailing_separator) {
                    Some(parts) => Ok(Alternative::Segments { parts, dot }),
                    None => Regex::new(&to_regex(
                        g,
                        dot,
                        separated_tail,
                        trailing_separator,
                        fast_dot_star(written),
                        one_char,
                    ))
                    .map(Alternative::Regex)
                    .map_err(|e| format!("glob {pattern}: {e}")),
                },
            )
            .collect::<Result<_, _>>()?;
        // Literal segments and globstars read a line break as picomatch does (a globstar's segment
        // holds none, as its `.` matches none); a regex of this reader's, or a negation (picomatch
        // negates with `.*$`, which a line break fails), may not (finding 6179). `Glob::new` does
        // not negate a glob led by `!`, picomatch would: such a glob keeps this reader's answer (a
        // negated one comes here from `Glob::negatable` without it).
        let line_breaks = (!decided
            && (pattern != written
                || (negation(pattern).0.len() == pattern.len()
                    && alternatives
                        .iter()
                        .any(|a| matches!(a, Alternative::Regex(_))))))
        .then(|| LineBreaks {
            dot,
            port: std::sync::OnceLock::new(),
        });
        Ok(Glob {
            negated: false,
            by_unit: pattern.contains(['?', '[']) || pattern.chars().any(|c| u32::from(c) > 0xFFFF),
            line_breaks,
            written: pattern.to_string(),
            alternatives,
        })
    }
    /// A path glob that may be negated with a leading `!` (the Gherkin and cross-dialect loaders).
    pub fn negatable(pattern: &str, dot: bool) -> Result<Glob, String> {
        let (rest, negated) = negation(pattern);
        if rest.len() == pattern.len() {
            return Glob::compile(pattern, dot, pattern);
        }
        // After two or more `!`s picomatch's parse reads the rest otherwise (`!!*` matches `.a`).
        let translated = if pattern.len() - rest.len() > 1 {
            Err(String::new())
        } else {
            Glob::translate(rest, dot, pattern)
        };
        match translated {
            Ok(glob) => Ok(Glob {
                negated,
                written: pattern.to_string(),
                ..glob
            }),
            // picomatch reads the glob as written, its `!`s with it: a glob led by `!` takes none of
            // its fast paths, so the port is handed the whole glob, and negates it itself.
            Err(_) => Glob::picomatch(pattern, dot),
        }
    }
    /// A glob matched against a string literal's value rather than a path (`withStringArg`):
    /// `picomatch(glob)`, without dot files, which a string's empty segments (`//host/x`) do not
    /// change, and negated by a leading `!` (finding 5655).
    pub fn literal(pattern: &str) -> Result<Glob, String> {
        Glob::negatable(pattern, false)
    }
    /// picomatch's `test`: an empty text never matches, a text equal to the glob as written always
    /// does (negated or not), anything else is the regex's answer.
    pub fn is_match(&self, text: &str) -> bool {
        if text.is_empty() {
            return false;
        }
        if text == self.written {
            return true;
        }
        // picomatch tests with a `RegExp` without the `u` flag, which reads the text by UTF-16 unit:
        // a character outside the BMP (a four-byte one in UTF-8) is two, so `?` does not match `😀`
        // (finding 6162). A text of the BMP reads the same either way, and so does a glob whose
        // regex reads no single character but in a run ([`Glob::by_unit`]).
        let matched = if self.by_unit && !text.is_ascii() && text.bytes().any(|b| b >= 0xF0) {
            any_by_utf16_unit(&self.alternatives, text) != self.negated
        } else {
            self.alternatives.iter().any(|a| a.is_match(text)) != self.negated
        };
        // On a text holding a line break this reader's regex matches all picomatch's does and maybe
        // more ([`Glob::line_breaks`]): a match there is picomatch's regex's to answer.
        if matched && self.line_breaks.is_some() {
            return self.line_break_answer(text);
        }
        matched
    }
    /// The answer for a text this reader's regex matches: picomatch's where the text holds a line
    /// break (its regex for the glob as written, which negates it itself, built the first time it
    /// is asked), else a match.
    #[inline(never)]
    fn line_break_answer(&self, text: &str) -> bool {
        let Some(line_breaks) = &self.line_breaks else {
            return true;
        };
        if !holds_line_break(text) {
            return true;
        }
        match line_breaks.port.get_or_init(|| {
            Glob::picomatch(&self.written, line_breaks.dot)
                .ok()
                .map(Box::new)
        }) {
            Some(port) => port.is_match(text),
            // The port writes a regex for every glob this reader translates but one longer than
            // picomatch reads, which picomatch itself refuses: this reader's answer stands.
            None => true,
        }
    }
}

/// One path glob, or any of several, without dot files (the Markdown gates' selections): eess-md's
/// `picomatch(glob)` and `picomatch([...globs])`, so a leading `!` negates a glob (finding 5627).
pub struct AnyOf {
    alternatives: Vec<Glob>,
}

impl AnyOf {
    pub fn new(pattern: &str) -> Result<Self, String> {
        Ok(Self {
            alternatives: vec![Glob::negatable(pattern, false)?],
        })
    }
    pub fn any(patterns: &[&str]) -> Result<Self, String> {
        Ok(Self {
            alternatives: patterns
                .iter()
                .map(|p| Glob::negatable(p, false))
                .collect::<Result<_, _>>()?,
        })
    }
    /// Several globs written in this program's source (see [`AnyOf::fixed`]).
    pub fn fixed_any(patterns: &[&'static str]) -> Self {
        #[expect(
            clippy::expect_used,
            reason = "globs written in this program's source compile; every gate test runs them"
        )]
        Self::any(patterns).expect("the globs in this program's source compile")
    }
    /// A glob written in this program's source, or built from its constants, not by a user: it
    /// compiles, and every gate test
    /// that runs the rule holding it would fail if it did not.
    pub fn fixed(pattern: &str) -> Self {
        #[expect(
            clippy::expect_used,
            reason = "a glob written in this program's source compiles; every gate test runs it"
        )]
        Self::new(pattern).expect("a glob in this program's source compiles")
    }
    pub fn is_match(&self, path: &str) -> bool {
        self.alternatives.iter().any(|glob| glob.is_match(path))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Alternative, AnyOf, Glob, expand, final_globstar_needs_separator, mark_brace_globstars,
        may_end_in_separator, to_regex,
    };

    /// `withStringArg`'s glob is `picomatch(glob)` over the string's value: a leading `!` negates
    /// it (finding 5655).
    #[test]
    fn a_string_literal_glob_led_by_a_bang_is_negated() {
        let glob = Glob::literal("!/api/users").unwrap();
        assert!(glob.is_match("/api/orders"));
        assert!(!glob.is_match("/api/users"));
    }

    /// A class left open, alone or in an extglob, is an error naming the glob in this reader's own
    /// translation: it stops at the glob's end, never past it. The glob is then read with
    /// picomatch's regex, which escapes the `[` (finding 5595; answers in the pool `mutants.json`).
    #[test]
    fn a_class_left_open_is_an_error_not_a_panic() {
        for pattern in ["x/[ab", "@([ab", "x/@(a|[b)"] {
            let error = Glob::translate(pattern, false, pattern).err().unwrap();
            assert!(error.starts_with(&format!("glob {pattern}: ")), "{error}");
            assert!(Glob::new(pattern, false).is_ok(), "{pattern}");
        }
        assert!(Glob::new("x/[ab", false).unwrap().is_match("x/[ab"));
        assert!(Glob::new("@([ab", false).unwrap().is_match("([ab"));
    }

    /// A star or a `?` that opens a brace option is read as each expanded option reads it, guarded
    /// against a dot file at a segment's start and never matching an empty segment, where picomatch
    /// 4.0.4 guards neither (finding 4955: a stock bug the native release fixes, the owner's decision
    /// in finding 6075).
    #[test]
    fn a_star_that_opens_a_brace_option_is_read_as_its_expansion() {
        for (glob, path, dot, answer) in [
            ("**/{*.spec,*.test}.ts", "src/x.spec.ts", false, true),
            ("**/{*.spec,*.test}.ts", "src/.x.spec.ts", false, false),
            ("**/{*.spec,*.test}.ts", "src/.x.spec.ts", true, true),
            ("{*a,b}", "xa", false, true),
            ("{*a,b}", ".a", false, false),
            ("{?a,b}", ".a", false, false),
            ("{?a,b}", "ca", false, true),
            ("x/{*,b}", "x/", false, false),
            ("x/{*,b}", "x/c", false, true),
            ("**/{*,b}", "a/c", false, true),
            ("**/{*,b}", "a/.c", false, false),
            ("x/**/{b,***}.ts", "x/y/c.ts", false, true),
            ("node:{*,*/*}", "node:fs", false, true),
            ("node:{*,*/*}", "node:fs/promises", false, true),
        ] {
            assert_eq!(
                Glob::new(glob, dot).unwrap().is_match(path),
                answer,
                "{glob} (dot {dot}) on {path}"
            );
            assert_eq!(
                Glob::new(glob, dot).unwrap().is_match(path),
                glob_expanded_matches(glob, path, dot),
                "{glob} reads as its expansion on {path}"
            );
        }
    }

    /// Whether any of the globs `glob`'s braces expand to matches `path`.
    fn glob_expanded_matches(glob: &str, path: &str, dot: bool) -> bool {
        expand(glob)
            .iter()
            .any(|g| Glob::new(g, dot).unwrap().is_match(path))
    }

    /// The shapes whose picomatch reading this reader does not translate are refused by its own
    /// translation, naming the glob and the reason (finding 4956): an extglob left open before more
    /// glob syntax, and a glob ending in three or more backslashes (picomatch 4.0.4 never returns on
    /// `x/a` and four). Their neighbours translate, among them a brace option of stars alone after a
    /// globstar, read as the globs it expands to (finding 4955). Each refused one is read with picomatch's regex instead (finding 5595).
    #[test]
    fn the_picomatch_readings_this_reader_does_not_translate_are_refused_by_name() {
        for (pattern, reason) in [
            ("@(a|b", "an extglob left open before more glob syntax"),
            ("x/?(a*", "an extglob left open before more glob syntax"),
            ("!(a.{b,c}", "an extglob left open before more glob syntax"),
            ("x\\\\\\", "a run of three or more backslashes"),
            ("x/a\\\\\\\\", "a run of three or more backslashes"),
            ("a\\\\\\b", "a run of three or more backslashes"),
        ] {
            let error = Glob::translate(pattern, false, pattern).err().unwrap();
            assert_eq!(
                error,
                format!("glob {pattern}: {reason} is not supported by this reader")
            );
            // picomatch never returns on four backslashes ending `x/a`.
            assert_eq!(
                Glob::new(pattern, false).is_ok(),
                pattern != "x/a\\\\\\\\",
                "{pattern}"
            );
        }
        for pattern in [
            "@(a.ts",
            "x/b?(a/c",
            "x\\",
            "x\\\\",
            "x/b\\",
            "{*,b}",
            "x/{***,b}",
            "**/{**,b}",
            "**/{*.spec,*.test}.ts",
            "**/{*,b}",
            "x/**/{b,***}.ts",
        ] {
            assert!(
                Glob::translate(pattern, false, pattern).is_ok(),
                "{pattern}"
            );
        }
    }

    /// The shapes this reader read otherwise than picomatch are refused by its own translation,
    /// naming the shape, and read with picomatch's regex (finding 6161; their answers are recorded
    /// in the pool `mutants.json`), a class holding a character outside the BMP by UTF-16 unit
    /// (finding 6174; picomatch 4.0.4's answers).
    #[test]
    fn the_shapes_read_otherwise_than_picomatch_are_handed_to_its_port() {
        for (pattern, shape) in [
            ("*|x", "a `|` outside an extglob"),
            ("(|b)", "a parenthesis outside an extglob"),
            ("@(a)?", "an extglob followed by `?` or `+`"),
            ("a*(", "a `*(` or a `!(` left open"),
            ("x/!(a", "a `*(` or a `!(` left open"),
            ("x/\\\\@(", "an extglob left open after a backslash"),
            ("*?(a)", "a star before a `!(`, `?(` or `*(`"),
            ("x/**/?(a|b)", "a segment of only a `?(…)` or `*(…)`"),
            ("[a]+", "a `+` after a class or a brace"),
            ("{a,b}+", "a `+` after a class or a brace"),
            ("{a,b*", "a `{` never closed"),
            ("{,a}", "a brace with an empty option"),
            ("x/***..", "a run of three or more stars beside text"),
            ("x/\\.*", "a segment opening with `.*`"),
            ("x/.*a", "a segment opening with `.*`"),
            ("$$", "a run of a regex character picomatch escapes once"),
            ("@(a|!(b))", "an extglob inside an extglob"),
            ("!({a,b}|b)", "a brace or a comma inside an extglob"),
            ("[]a]", "a class that opens with `]` or `^`"),
            ("[^a]", "a class that opens with `]` or `^`"),
            ("*/[a/b]", "a class holding `/`, `[` or a backslash"),
            ("[\\]a]", "a class holding `/`, `[` or a backslash"),
            ("x/[a", "a class never closed"),
            ("\\{a,b}", "an escaped brace or comma"),
            ("**.md", "a run of stars opening the glob before more text"),
            ("x/**{a,b}", "a run of stars against a brace"),
            ("/**/x", "a globstar after an empty segment"),
            ("**/**", "two globstars next to each other"),
            ("*(**)", "a run of stars beside an extglob"),
            (
                "a\\\\.b",
                "an escaped backslash before a character picomatch escapes",
            ),
        ] {
            assert_eq!(
                Glob::translate(pattern, false, pattern).err(),
                Some(format!(
                    "glob {pattern}: {shape} is not read by this reader as picomatch reads it"
                ))
            );
            assert!(Glob::new(pattern, false).is_ok(), "{pattern}");
        }
        assert_eq!(
            Glob::translate("[\u{1F600}]", false, "[\u{1F600}]").err(),
            Some(
                "glob [\u{1F600}]: a class holding a character outside the BMP is not read by this reader as picomatch reads it"
                    .to_string()
            )
        );
        for (pattern, text, matched) in [
            ("[\u{1F600}]", "\u{1F600}", false),
            ("[\u{1F600}]", "a", false),
            ("[^\u{1F600}]", "a", true),
            ("[^\u{1F600}]", "\u{1F600}", false),
            ("[\\d\u{1F600}]+", "1\u{1F600}", true),
            ("[\\d\u{1F600}]+", "a", false),
            ("[a-\u{1F600}]", "x", true),
            ("[a-\u{1F600}]", "|", true),
            ("[a-\u{1F600}]", "\u{1F600}", false),
            ("[a-\u{1F600}]", "\u{E000}", false),
            ("[\u{1F600}-a]", "a", false),
        ] {
            let glob = Glob::new(pattern, false).unwrap();
            assert_eq!(glob.is_match(text), matched, "{pattern} on {text}");
        }
        assert_eq!(
            Glob::translate("b{**,b}", false, "b{**,b}").err(),
            Some(
                "glob b{**,b}: a brace's globstar beside text is not read by this reader as picomatch reads it"
                    .to_string()
            )
        );
        for pattern in [
            "x/@(a|b).ts",
            "**/[ab]*.md",
            "a\\\\b",
            "x/**/a.md",
            "[!a]",
            "**/.*",
            "x/.*",
        ] {
            assert!(
                Glob::translate(pattern, false, pattern).is_ok(),
                "{pattern}"
            );
        }
        // A segment of only `.*`: picomatch's fast paths `.*` and `**/.*` match `..` and `x/..`,
        // its parse elsewhere neither `.` nor `..`.
        for (pattern, text, matched) in [
            ("**/.*", "x/..", true),
            ("**/.*", "x/.", false),
            ("**/.*", "x/.a", true),
            ("x/.*", "x/..", false),
            ("x/.*", "x/.a", true),
            (".*", "..", true),
            (".*/x", "../x", false),
        ] {
            let glob = Glob::new(pattern, false).unwrap();
            assert_eq!(glob.is_match(text), matched, "{pattern} on {text}");
        }
        // A glob led by `!` takes none of picomatch's fast paths: after two `!`s its parse reads the
        // rest otherwise (`!!*` matches `.a`), and a negated `!(` left open matches nothing (its
        // regex does not compile).
        assert!(Glob::negatable("!!*", false).unwrap().is_match(".a"));
        assert!(!Glob::negatable("!x/!(", false).unwrap().is_match("y"));
        // Negated, `**/.*` is read by the parse: `x/..` is no dot file to it, so the glob matches.
        assert!(Glob::negatable("!**/.*", false).unwrap().is_match("x/.."));
        assert!(!Glob::negatable("!**/.*", false).unwrap().is_match("x/.a"));
    }

    /// picomatch reads a path by UTF-16 unit (finding 6162): `?` does not match `😀`, two of them
    /// do, and a literal one matches itself, in this reader's regex and in the port's alike.
    #[test]
    fn a_path_outside_the_bmp_is_read_by_utf16_unit() {
        for (pattern, text, matched) in [
            ("?", "\u{1F600}", false),
            ("??", "\u{1F600}", true),
            ("x/?", "x/\u{1F600}", false),
            ("?\u{1F600}", "a\u{1F600}", true),
            ("?\u{1F600}", "\u{1F600}\u{1F600}", false),
            ("*\u{1F600}", "a\u{1F600}", true),
            ("\\\u{1F600}?", "\u{1F600}a", true),
            ("x/@(a|\u{1F600})", "x/\u{1F600}", true),
            ("@(a)?", "\u{1F600}", false),
        ] {
            let glob = Glob::new(pattern, false).unwrap();
            assert_eq!(glob.is_match(text), matched, "{pattern} on {text}");
        }
    }

    /// regress joins an escaped surrogate pair into one character where JavaScript reads two UTF-16
    /// units (finding 6162), so this reader hands a glob escaping one to the port, whose regex is
    /// compiled unit by unit (finding 6174; picomatch 4.0.4's answers); an escaped backslash before
    /// `u` escapes nothing after it.
    #[test]
    fn a_glob_escaping_a_surrogate_pair_is_read_by_unit() {
        assert_eq!(
            Glob::translate("x/\\uD83D\\uDE00", false, "x/\\uD83D\\uDE00").err(),
            Some(
                "glob x/\\uD83D\\uDE00: an escaped letter or digit (a regex escape) is not read by this reader as picomatch reads it"
                    .to_string()
            )
        );
        for (pattern, text, matched) in [
            ("x/\\uD83D\\uDE00", "x/\u{1F600}", true),
            ("x/\\uD83D\\uDE00", "x/uD83DuDE00", false),
            ("x/\\uD83D\\uDE00", "x/a", false),
            ("[\\uD83D\\uDE00]", "\u{1F600}", false),
        ] {
            let glob = Glob::new(pattern, false).unwrap();
            assert_eq!(glob.is_match(text), matched, "{pattern} on {text}");
        }
        for pattern in ["x/\\\\uD83D\\uDE00", "x/\\uD83D", "x/\\u0061"] {
            assert!(Glob::new(pattern, false).is_ok(), "{pattern}");
        }
        assert!(Glob::new("x/\\u0061", false).unwrap().is_match("x/a"));
    }

    /// The syntax a full sweep of picomatch 4.0.4's parse found this reader reading otherwise
    /// (findings 6177 and 6178): each refused by name and read by the port, as picomatch 4.0.4
    /// answers.
    #[test]
    fn the_syntax_a_full_sweep_found_is_handed_to_its_port() {
        for (pattern, shape) in [
            ("x/{a..c}", "a brace range"),
            ("{a.\\.c}", "a brace range"),
            (
                "@(a.*)",
                "a `.` before a `*` inside a brace or a parenthesis",
            ),
            (
                "\u{E000}/",
                "a private-use character this reader marks a brace's globstar with",
            ),
            ("x/*\\uDE00", "an escaped letter or digit (a regex escape)"),
            ("x/\\D", "an escaped letter or digit (a regex escape)"),
            ("\"a\"", "a double quote"),
            ("a\0", "a NUL character"),
            (
                "x/**/!(a)",
                "a last segment after a globstar that may match nothing",
            ),
            (
                "x/**/***",
                "a last segment after a globstar that may match nothing",
            ),
            ("**/*@(|a)", "a star opening a segment before an extglob"),
            ("{!(a),b}", "an extglob inside a brace"),
        ] {
            assert_eq!(
                Glob::translate(pattern, false, pattern).err(),
                Some(format!(
                    "glob {pattern}: {shape} is not read by this reader as picomatch reads it"
                ))
            );
        }
        for (pattern, text, matched) in [
            ("x/{a..c}", "x/b", true),
            ("{a..c}", "b", true),
            ("x/{1..3}.md", "x/2.md", true),
            ("x/{c..a}", "x/b", true),
            ("{a,b..c}", "b", true),
            ("{a.\\.c}", "b", true),
            ("\u{E000}/", "x/b/", false),
            ("/\u{E000}", "/x", false),
            ("\u{E001}", "a", false),
            ("x/*\\uDE00", "x/a\u{1F600}", true),
            ("*\\uDE00", "\u{1F600}", true),
            ("x/\\D", "x/\u{1F600}", false),
            ("x/\\d", "x/1", true),
            ("x/**/\\b", "x", true),
            ("\"a\"", "a", true),
            ("x/\"*\"", "x/b", false),
            ("x/\"*\"", "x/*", true),
            ("a\0", "a", false),
            ("x/**/!(a)", "x", true),
            ("x/**/@(a|*)", "x", true),
            ("x/**/***", "x", true),
            ("@(a.*)", "a.", false),
            ("@(a.*)", "a.b", true),
            ("!(.*)", ".", true),
            ("{!(a),b}", "ab", false),
            ("{!(a),b}", "b", true),
            ("x/{a,+(b)}", "x/bb", true),
            ("*/*", "\na/b", true),
            // The reader's own lookahead still asks for a character (`(?=[^])`).
            ("x/*", "x/", false),
            ("x/*", "x//", true),
            ("**/*@(|a)", "x/b/", false),
            ("**/*@(|a)", "x/b", true),
            ("./!", "a", true),
            ("./!a", "b", true),
            ("./!a", "a", false),
            // A text holding a line break is read by picomatch's regex: its `(?=.)` fails there.
            ("*?", "\n", false),
            ("*?", "\na", false),
            ("x/*?", "x/\n", false),
            ("@(a|*)", "\n", true),
            ("@(a|*)", "\u{2028}", true),
            ("**/*[a-c]", "\na", false),
            ("*+(a|b)", "\na", false),
            ("*.md", "\n.md", false),
            ("x/*", "x/\n", false),
        ] {
            let glob = Glob::new(pattern, false).unwrap();
            assert_eq!(glob.is_match(text), matched, "{pattern} on {text}");
        }
        // picomatch's negation is `.*$`, which a line break fails too.
        assert!(!Glob::negatable("!*?", false).unwrap().is_match("\n"));
        assert!(!Glob::negatable("!*?", false).unwrap().is_match("ab"));
        assert!(!Glob::negatable("!a", false).unwrap().is_match("\na"));
        assert!(Glob::negatable("!a", false).unwrap().is_match("b"));
        // A brace option opening with a star keeps the reading of the globs it expands to.
        assert!(!Glob::new("{*,a}", false).unwrap().is_match("\na"));
        assert_eq!(
            Glob::translate("./!a", false, "./!a").err(),
            Some(
                "glob ./!a: a `!` after a leading `./` is not read by this reader as picomatch reads it"
                    .to_string()
            )
        );
        for pattern in ["x/{a,b}", "x/**/{a,b}.md", "x/**/*.md", "a.b", "x\\.y"] {
            assert!(
                Glob::translate(pattern, false, pattern).is_ok(),
                "{pattern}"
            );
        }
    }

    /// What picomatch itself reads the shapes above as (finding 5595): an extglob across segments
    /// (`@(a/b|c)/*.md` matches `a/b/x.md`), an extglob left open before syntax (`@(a|b` is the
    /// regex `\(a|b`, so it matches `b`), a brace option of stars alone after a globstar
    /// (`**/{*,b}` matches `x/y`). Only a glob picomatch never returns on is refused, by name.
    #[test]
    fn every_glob_picomatch_returns_on_compiles() {
        for (pattern, text, matched) in [
            ("@(a/b|c)/*.md", "a/b/x.md", true),
            ("@(a/b|c)/*.md", "c/y.md", true),
            ("@(a/b|c)/*.md", "a/y.md", false),
            ("@(a|b", "b", true),
            ("@(a|b", "(a", true),
            ("**/{*,b}", "x/y", true),
            ("x\\\\\\", "x\\\\\\", true),
            ("x\\\\\\", "x", false),
        ] {
            let glob = Glob::new(pattern, false).unwrap();
            assert_eq!(glob.is_match(text), matched, "{pattern} on {text}");
        }
        let error = Glob::new("x/a\\\\\\\\", false).err().unwrap();
        assert_eq!(
            error,
            "glob x/a\\\\\\\\: a glob ending in four or more backslashes is one picomatch never returns on"
        );
    }

    /// `AnyOf` matches a path any of its globs matches, and only such a path.
    #[test]
    fn any_of_matches_what_one_of_its_globs_matches() {
        let one = AnyOf::new("docs/**").unwrap();
        assert!(one.is_match("docs/a.md"));
        assert!(!one.is_match("src/a.md"));
        let several = AnyOf::any(&["docs/**", "*.md"]).unwrap();
        assert!(several.is_match("docs/x/a.txt"));
        assert!(several.is_match("README.md"));
        assert!(!several.is_match("src/a.ts"));
        assert!(!AnyOf::any(&[]).unwrap().is_match("a"));
        assert!(AnyOf::fixed_any(&["a", "b"]).is_match("b"));
        assert!(!AnyOf::fixed("a").is_match("b"));
    }

    /// The glob as it was before finding 4721: every alternative a regex.
    fn by_regex(pattern: &str, dot: bool) -> Glob {
        let mut glob = pattern;
        while let Some(rest) = glob.strip_prefix("./") {
            glob = rest;
        }
        let (separated_tail, trailing_separator) = (
            final_globstar_needs_separator(glob),
            may_end_in_separator(glob),
        );
        Glob {
            negated: false,
            by_unit: true,
            line_breaks: None,
            written: pattern.to_string(),
            alternatives: expand(&mark_brace_globstars(glob))
                .iter()
                .map(|g| {
                    Alternative::Regex(
                        regress::Regex::new(&to_regex(
                            g,
                            dot,
                            separated_tail,
                            trailing_separator,
                            false,
                            super::ONE_CHAR,
                        ))
                        .unwrap(),
                    )
                })
                .collect(),
        }
    }

    /// Every sequence of `pool`'s items of length 1 to `longest`, joined by `/`.
    fn joined(pool: &[&str], shortest: usize, longest: usize) -> Vec<String> {
        let mut all = vec![String::new()];
        let mut out = Vec::new();
        for length in 1..=longest {
            all = all
                .iter()
                .flat_map(|head| {
                    pool.iter().map(move |item| {
                        if length == 1 {
                            item.to_string()
                        } else {
                            format!("{head}/{item}")
                        }
                    })
                })
                .collect();
            if length >= shortest {
                out.extend(all.iter().cloned());
            }
        }
        out
    }

    /// The path globs rules write most (finding 4721) answer a path without running a regex.
    #[test]
    fn a_path_glob_of_literal_segments_runs_no_regex() {
        for (pattern, path) in [
            ("**/apps/api/src/**", "/home/x/apps/api/src/b/server.ts"),
            ("**/src/server.ts", "/home/x/apps/api/src/server.ts"),
            ("**/src/{a,b}/**", "/home/x/apps/api/src/b/server.ts"),
        ] {
            let glob = Glob::new(pattern, false).unwrap();
            let before = super::REGEX_RUNS.with(std::cell::Cell::get);
            assert!(glob.is_match(path), "{pattern}");
            assert!(!glob.is_match("/home/x/apps/web/lib/a.js"), "{pattern}");
            let runs = super::REGEX_RUNS.with(std::cell::Cell::get) - before;
            assert_eq!(runs, 0, "{pattern}: {runs} regex runs");
        }
    }

    #[test]
    fn a_glob_of_literal_segments_and_globstars_is_answered_without_its_regex() {
        for pattern in [
            "**/apps/api/src/**",
            "**/src/server.ts",
            "src/a.ts",
            "**/src/{a,b}/**",
        ] {
            let glob = Glob::new(pattern, false).unwrap();
            assert!(
                glob.alternatives
                    .iter()
                    .all(|a| matches!(a, Alternative::Segments { .. })),
                "{pattern}"
            );
        }
        for pattern in [
            "**",
            "**/**/a",
            "src/*",
            "**/a/*.ts",
            "a//b",
            "/a/**",
            "**/a/{b,c*}/**",
        ] {
            let glob = Glob::new(pattern, false).unwrap();
            assert!(
                glob.alternatives
                    .iter()
                    .any(|a| matches!(a, Alternative::Regex(_))),
                "{pattern}"
            );
        }
    }

    /// The segment-wise answer is the regex's (finding 4721): every glob of up to four segments drawn
    /// from literals and globstars (braces too), with and without dot files, against every text of up
    /// to three segments drawn from empty segments, dot files, `.`, `..` and line breaks, and of four
    /// and five from fewer.
    #[test]
    fn the_segment_wise_answer_is_the_regexs_for_every_glob_and_text_drawn() {
        let globs: Vec<String> = joined(&["**", "a", ".a", "..", "a.b"], 1, 4)
            .into_iter()
            .chain(
                [
                    "**/{a,.a}/**",
                    "{a,b}/**",
                    "**/x/{a,b/c}",
                    "./**/a",
                    "./a/**",
                ]
                .map(String::from),
            )
            .collect();
        let mut texts = joined(&["", "a", "b", ".a", ".", "..", "a.b", "a\nb", "x"], 1, 3);
        texts.extend(joined(&["", "a", ".a", "..", "a.b"], 4, 5));
        let mut segment_wise = 0;
        for pattern in &globs {
            for dot in [false, true] {
                let glob = Glob::new(pattern, dot).unwrap();
                if glob
                    .alternatives
                    .iter()
                    .all(|a| matches!(a, Alternative::Regex(_)))
                {
                    continue;
                }
                segment_wise += 1;
                let regex = by_regex(pattern, dot);
                for text in &texts {
                    assert_eq!(
                        glob.is_match(text),
                        regex.is_match(text),
                        "glob {pattern:?} dot {dot} text {text:?}"
                    );
                }
            }
        }
        assert!(
            segment_wise > 1000,
            "{segment_wise} globs answered segment-wise"
        );
    }
}
