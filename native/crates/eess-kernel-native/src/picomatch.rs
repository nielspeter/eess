//! picomatch 4.0.4's `makeRe` (eess-main's `node_modules/picomatch/lib/parse.js`,
//! `picomatch.js`), ported line for line, with the options eess passes: none but `dot`. It writes
//! the regex source picomatch writes, character for character, for the glob reader's shapes that
//! [`crate::glob`] does not translate itself (finding 5595): an extglob across segments, an extglob
//! left open before more syntax, a brace option of stars alone after a globstar, runs of
//! backslashes, every shape that reader reads otherwise than picomatch (finding 6161), and a glob
//! led by two or more `!`s or by one before such a shape, whole (a negated glob takes none of
//! picomatch's fast paths). A glob picomatch never returns on (one ending in four or more backslashes outside
//! its fast branch) and one longer than picomatch reads are refused by name.
//!
//! JavaScript reads a glob by UTF-16 unit, so a character outside the BMP is two units to picomatch
//! (finding 6174): this port reads each as two units too, each carried as its stand-in
//! ([`crate::carried`]), and [`compile`] writes each as an escape regress reads as that one unit.
//!
//! The names and the order of the branches are picomatch's, so the two can be read side by side.

/// picomatch's regex source for the glob, each half of a character outside the BMP carried as its
/// stand-in ([`crate::carried`]: the source's UTF-16 units are picomatch's), or why this port
/// writes none.
pub fn make_re(input: &str, dot: bool) -> Result<String, String> {
    if input.is_empty() {
        return Err("an empty glob is not a glob".into());
    }
    let by_unit;
    let input = if input.is_ascii() || !input.chars().any(|c| c.len_utf16() == 2) {
        input
    } else {
        by_unit = utf16_units(input)?;
        by_unit.as_str()
    };
    let fast = if input.starts_with(['.', '*']) {
        fastpaths(input, dot)?
    } else {
        None
    };
    let (output, negated) = match fast {
        Some(output) => (output, false),
        None => {
            let state = parse(input, dot, true)?;
            (state.output, state.negated)
        }
    };
    let source = format!("^(?:{output})$");
    Ok(if negated {
        format!("^(?!{source}).*$")
    } else {
        source
    })
}

/// picomatch's source compiled as JavaScript's `RegExp` compiles it (no flags), or `None` where
/// JavaScript throws, and picomatch then matches with `/$^/` (`toRegex`). The workspace's regress
/// refuses what V8 refuses here, a quantified `\b` or `\B` too, which a glob writes as `(\b+`
/// (`eess-native patch 2`, finding 5626). A source holding a half of a character outside the BMP
/// (a stand-in, or an escaped surrogate) is first written as regress reads it unit by unit
/// ([`by_unit`]); the regex is then run on a text's UTF-16 units where it holds such a character.
pub fn compile(source: &str) -> Option<regress::Regex> {
    if (source.is_ascii() && !source.contains("\\u")) || !holds_unit(source) {
        return regress::Regex::new(source).ok();
    }
    regress::Regex::new(&by_unit(source)).ok()
}

/// The glob as JavaScript indexes it: each character outside the BMP as its two UTF-16 units, each
/// carried as its stand-in.
fn utf16_units(input: &str) -> Result<String, String> {
    let mut out = String::with_capacity(input.len() * 2);
    for c in input.chars() {
        if c.len_utf16() == 1 {
            out.push(c);
            continue;
        }
        for &unit in c.encode_utf16(&mut [0; 2]).iter() {
            out.push(
                crate::carried::stand_in(unit)
                    .ok_or("a UTF-16 unit with no stand-in (finding 6174)")?,
            );
        }
    }
    Ok(out)
}

/// The UTF-16 surrogate a stand-in carries.
fn surrogate_of(c: char) -> Option<u16> {
    crate::carried::lone_of(c)
}

/// The surrogate `chars[at..]` escapes as `\uXXXX`, and where the escape ends.
fn escaped_surrogate(chars: &[char], at: usize) -> Option<(u16, usize)> {
    if chars.get(at) != Some(&'\\') || chars.get(at + 1) != Some(&'u') {
        return None;
    }
    let hex: String = chars.get(at + 2..at + 6)?.iter().collect();
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let unit = u16::from_str_radix(&hex, 16).ok()?;
    (0xD800..=0xDFFF).contains(&unit).then_some((unit, at + 6))
}

/// Whether a source holds a UTF-16 surrogate: a stand-in, or one escaped as `\uXXXX`.
fn holds_unit(source: &str) -> bool {
    if crate::carried::holds_stand_in(source) {
        return true;
    }
    let chars: Vec<char> = source.chars().collect();
    (0..chars.len()).any(|i| escaped_surrogate(&chars, i).is_some())
}

/// One item of a class as JavaScript reads it without `u`: a UTF-16 surrogate, a class escape
/// (`\d`, `\w`, `\s` and their complements, never a range's end), or any other atom, as text that
/// reads the same wherever it is put in a class.
enum ClassAtom {
    Unit(u16),
    Set(String),
    Other(String),
}

/// The class atom at `chars[at]` (Annex B's `ClassAtom`), and where it ends.
fn class_atom(chars: &[char], at: usize) -> (ClassAtom, usize) {
    let c = chars[at];
    if let Some(unit) = surrogate_of(c) {
        return (ClassAtom::Unit(unit), at + 1);
    }
    if c != '\\' {
        // A `-` or a `^` is written escaped, so it opens no range and negates nothing where it lands.
        let text = if c == '-' || c == '^' {
            format!("\\{c}")
        } else {
            c.to_string()
        };
        return (ClassAtom::Other(text), at + 1);
    }
    if let Some((unit, end)) = escaped_surrogate(chars, at) {
        return (ClassAtom::Unit(unit), end);
    }
    let Some(&next) = chars.get(at + 1) else {
        return (ClassAtom::Other("\\\\".into()), at + 1);
    };
    if let Some(unit) = surrogate_of(next) {
        return (ClassAtom::Unit(unit), at + 2);
    }
    let hex = |n: usize| {
        chars
            .get(at + 2..at + 2 + n)
            .is_some_and(|h| h.iter().all(char::is_ascii_hexdigit))
    };
    let end = match next {
        'd' | 'D' | 'w' | 'W' | 's' | 'S' => {
            return (ClassAtom::Set(chars[at..at + 2].iter().collect()), at + 2);
        }
        'u' if hex(4) => at + 6,
        'x' if hex(2) => at + 4,
        'c' if chars
            .get(at + 2)
            .is_some_and(|&l| l.is_ascii_alphanumeric() || l == '_') =>
        {
            at + 3
        }
        // Annex B: a `\c` with no control letter is a backslash, then the `c`.
        'c' => return (ClassAtom::Other("\\\\".into()), at + 1),
        '0'..='7' => {
            let most = if next <= '3' { 3 } else { 2 };
            at + 1
                + chars[at + 1..]
                    .iter()
                    .take(most)
                    .take_while(|d| ('0'..='7').contains(d))
                    .count()
        }
        _ => at + 2,
    };
    (ClassAtom::Other(chars[at..end].iter().collect()), end)
}

/// The UTF-16 surrogate written so regress reads it as that one unit: alone in a class, followed
/// by `]` (regress joins a `\uD83D` right before a `\uDE00` into one character, where JavaScript
/// without `u` reads two).
fn unit_text(unit: u16) -> String {
    format!("\\u{unit:04X}")
}

/// The class opened at `chars[open]` as regress reads it unit by unit, into `out`; where it ends.
/// A class holding a surrogate becomes a group: the class without it, or each surrogate (or a range
/// with one at an end) in a class of its own; a negated one, its surrogates refused by a lookahead
/// before the rest of the class.
fn class_by_unit(chars: &[char], open: usize, out: &mut String) -> usize {
    let negated = chars.get(open + 1) == Some(&'^');
    let mut at = open + 1 + usize::from(negated);
    let (mut plain, mut units, mut any_unit) = (String::new(), Vec::new(), false);
    loop {
        match chars.get(at) {
            None => {
                // Never closed: JavaScript throws, and so does regress on the class as written.
                out.extend(&chars[open..]);
                return chars.len();
            }
            Some(']') => break,
            Some(_) => {}
        }
        let (first, end) = class_atom(chars, at);
        at = end;
        let range = chars.get(at) == Some(&'-') && chars.get(at + 1).is_some_and(|&c| c != ']');
        if range && !matches!(first, ClassAtom::Set(_)) {
            let (last, end) = class_atom(chars, at + 1);
            if !matches!(last, ClassAtom::Set(_)) {
                at = end;
                let text = |a: &ClassAtom| match a {
                    ClassAtom::Unit(u) => unit_text(*u),
                    ClassAtom::Set(t) | ClassAtom::Other(t) => t.clone(),
                };
                let written = format!("{}-{}", text(&first), text(&last));
                if matches!(first, ClassAtom::Unit(_)) || matches!(last, ClassAtom::Unit(_)) {
                    any_unit = true;
                    units.push(format!("[{written}]"));
                } else {
                    plain.push_str(&written);
                }
                continue;
            }
        }
        match first {
            ClassAtom::Unit(u) => {
                any_unit = true;
                units.push(format!("[{}]", unit_text(u)));
            }
            ClassAtom::Set(t) | ClassAtom::Other(t) => plain.push_str(&t),
        }
    }
    if !any_unit {
        out.extend(&chars[open..=at]);
        return at + 1;
    }
    let units = units.join("|");
    if negated {
        out.push_str(&format!("(?:(?!{units})[^{plain}])"));
    } else if plain.is_empty() {
        out.push_str(&format!("(?:{units})"));
    } else {
        out.push_str(&format!("(?:[{plain}]|{units})"));
    }
    at + 1
}

/// A source holding UTF-16 surrogates (stand-ins, or escaped as `\uXXXX`) as regress reads it unit
/// by unit, as JavaScript reads it without `u`: each surrogate outside a class as a group of its
/// own (`(?:\uD83D)`), so regress joins no pair into one character, and each class holding one as
/// [`class_by_unit`] writes it. An escaped stand-in is that unit (JavaScript's identity escape).
fn by_unit(source: &str) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut out = String::with_capacity(source.len() + 32);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '[' {
            i = class_by_unit(&chars, i, &mut out);
            continue;
        }
        let unit = if let Some(unit) = surrogate_of(c) {
            i += 1;
            unit
        } else if let Some((unit, end)) = escaped_surrogate(&chars, i) {
            i = end;
            unit
        } else if c == '\\'
            && let Some(unit) = chars.get(i + 1).and_then(|&n| surrogate_of(n))
        {
            i += 2;
            unit
        } else {
            out.push(c);
            if c == '\\'
                && let Some(&n) = chars.get(i + 1)
            {
                out.push(n);
                i += 1;
            }
            i += 1;
            continue;
        };
        out.push_str(&format!("(?:{})", unit_text(unit)));
    }
    out
}

const MAX_LENGTH: usize = 1024 * 64;
const DOT_LITERAL: &str = "\\.";
const PLUS_LITERAL: &str = "\\+";
const SLASH_LITERAL: &str = "\\/";
const ONE_CHAR: &str = "(?=.)";
const QMARK: &str = "[^/]";
const START_ANCHOR: &str = "(?:^|\\/)";
const DOTS_SLASH: &str = "\\.{1,2}(?:\\/|$)";
const NO_DOT: &str = "(?!\\.)";
const NO_DOTS: &str = "(?!(?:^|\\/)\\.{1,2}(?:\\/|$))";
const NO_DOT_SLASH: &str = "(?!\\.{0,1}(?:\\/|$))";
const NO_DOTS_SLASH: &str = "(?!\\.{1,2}(?:\\/|$))";
const QMARK_NO_DOT: &str = "[^.\\/]";
const STAR: &str = "[^/]*?";

fn posix_source(name: &str) -> Option<&'static str> {
    Some(match name {
        "alnum" => "a-zA-Z0-9",
        "alpha" => "a-zA-Z",
        "ascii" => "\\x00-\\x7F",
        "blank" => " \\t",
        "cntrl" => "\\x00-\\x1F\\x7F",
        "digit" => "0-9",
        "graph" => "\\x21-\\x7E",
        "lower" => "a-z",
        "print" => "\\x20-\\x7E ",
        "punct" => "\\-!\"#$%&'()\\*+,./:;<=>?@[\\]^_`{|}~",
        "space" => " \\t\\r\\n\\v\\f",
        "upper" => "A-Z",
        "word" => "A-Za-z0-9_",
        "xdigit" => "A-Fa-f0-9",
        _ => return None,
    })
}

fn replacement(input: &str) -> &str {
    match input {
        "***" => "*",
        "**/**" | "**/**/**" => "**",
        other => other,
    }
}

fn globstar(dot: bool) -> String {
    format!(
        "(?:(?:(?!{START_ANCHOR}{}).)*?)",
        if dot { DOTS_SLASH } else { DOT_LITERAL }
    )
}

/// `utils.escapeRegex`
fn escape_regex(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if "-*+?.^${}(|)[]".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// `utils.hasRegexChars`
fn has_regex_chars(s: &str) -> bool {
    s.chars().any(|c| "-*+?.^${}(|)[]".contains(c))
}

/// JavaScript's line terminators, which `.` does not match.
fn line_terminator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// JavaScript's `String.prototype.trim`.
fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| {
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
    })
}

/// `\w`, as JavaScript reads it without `u`.
fn word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The first `n` characters of `s` (every character of a glob this port reads is one UTF-16 unit).
fn head(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// `s.slice(0, -n)`: JavaScript reads `-0` as `0`, so a slice by an empty token's length is empty.
fn cut(s: &str, n: usize) -> String {
    let len = s.chars().count();
    if n == 0 || n >= len {
        String::new()
    } else {
        head(s, len - n)
    }
}

fn units(s: &str) -> usize {
    s.chars().count()
}

/// `utils.escapeLast`
fn escape_last(input: &str, c: char, last: Option<usize>) -> String {
    let chars: Vec<char> = input.chars().collect();
    let to = last.unwrap_or(chars.len().saturating_sub(1));
    let Some(idx) = (0..=to.min(chars.len().saturating_sub(1)))
        .rev()
        .find(|&i| chars.get(i) == Some(&c))
    else {
        return input.to_string();
    };
    if idx > 0 && chars[idx - 1] == '\\' {
        return escape_last(input, c, Some(idx - 1));
    }
    let mut out: String = chars[..idx].iter().collect();
    out.push('\\');
    out.extend(&chars[idx..]);
    out
}

/// `splitTopLevel`
fn split_top_level(input: &str) -> Vec<String> {
    let (mut parts, mut value) = (Vec::new(), String::new());
    let (mut bracket, mut paren, mut quote, mut escaped) = (0usize, 0usize, false, false);
    for ch in input.chars() {
        if escaped {
            value.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' {
            value.push(ch);
            escaped = true;
            continue;
        }
        if ch == '"' {
            quote = !quote;
            value.push(ch);
            continue;
        }
        if !quote {
            if ch == '[' {
                bracket += 1;
            } else if ch == ']' && bracket > 0 {
                bracket -= 1;
            } else if bracket == 0 {
                if ch == '(' {
                    paren += 1;
                } else if ch == ')' && paren > 0 {
                    paren -= 1;
                } else if ch == '|' && paren == 0 {
                    parts.push(std::mem::take(&mut value));
                    continue;
                }
            }
        }
        value.push(ch);
    }
    parts.push(value);
    parts
}

/// `isPlainBranch`
fn is_plain_branch(branch: &str) -> bool {
    let mut escaped = false;
    for ch in branch.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if "?*+@!()[]{}".contains(ch) {
            return false;
        }
    }
    true
}

/// `normalizeSimpleBranch`
fn normalize_simple_branch(branch: &str) -> Option<String> {
    let mut value = js_trim(branch).to_string();
    // `/^@\([^\\()[\]{}|]+\)$/`
    while let Some(inner) = value.strip_prefix("@(").and_then(|v| v.strip_suffix(')')) {
        if inner.is_empty() || inner.chars().any(|c| "\\()[]{}|".contains(c)) {
            break;
        }
        value = inner.to_string();
    }
    if !is_plain_branch(&value) {
        return None;
    }
    // `value.replace(/\\(.)/g, '$1')`
    let chars: Vec<char> = value.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\\' && chars.get(i + 1).is_some_and(|&c| !line_terminator(c)) {
            out.push(chars[i + 1]);
            i += 2;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    Some(out)
}

/// `hasRepeatedCharPrefixOverlap`
fn has_repeated_char_prefix_overlap(branches: &[String]) -> bool {
    let values: Vec<String> = branches
        .iter()
        .filter_map(|b| normalize_simple_branch(b))
        .filter(|v| !v.is_empty())
        .collect();
    for i in 0..values.len() {
        for j in i + 1..values.len() {
            let (a, b) = (&values[i], &values[j]);
            let Some(c) = a.chars().next() else { continue };
            if a.chars().any(|x| x != c) || b.chars().any(|x| x != c) {
                continue;
            }
            // picomatch then asks `a === b || a.startsWith(b) || b.startsWith(a)`, which two runs of
            // one character always answer yes (finding 5978).
            return true;
        }
    }
    false
}

/// `parseRepeatedExtglob`: the kind, the body and the index of the closing `)`.
fn parse_repeated_extglob(pattern: &[char], require_end: bool) -> Option<(char, String, usize)> {
    if !matches!(pattern.first(), Some('+' | '*')) || pattern.get(1) != Some(&'(') {
        return None;
    }
    let (mut bracket, mut paren, mut quote, mut escaped) = (0usize, 0i64, false, false);
    for i in 1..pattern.len() {
        let ch = pattern[i];
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == '"' {
            quote = !quote;
            continue;
        }
        if quote {
            continue;
        }
        if ch == '[' {
            bracket += 1;
            continue;
        }
        if ch == ']' && bracket > 0 {
            bracket -= 1;
            continue;
        }
        if bracket > 0 {
            continue;
        }
        if ch == '(' {
            paren += 1;
            continue;
        }
        if ch == ')' {
            paren -= 1;
            if paren == 0 {
                if require_end && i != pattern.len() - 1 {
                    return None;
                }
                return Some((pattern[0], pattern[2..i].iter().collect(), i));
            }
        }
    }
    None
}

/// `getStarExtglobSequenceOutput`
fn star_extglob_sequence_output(pattern: &str) -> Option<String> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut index = 0;
    let mut found: Vec<char> = Vec::new();
    while index < chars.len() {
        let (kind, body, end) = parse_repeated_extglob(&chars[index..], false)?;
        if kind != '*' {
            return None;
        }
        let branches = split_top_level(&body);
        if branches.len() != 1 {
            return None;
        }
        let branch = normalize_simple_branch(js_trim(&branches[0]))?;
        let mut it = branch.chars();
        let (Some(c), None) = (it.next(), it.next()) else {
            return None;
        };
        found.push(c);
        index += end + 1;
    }
    let source = match found.as_slice() {
        [] => return None,
        [c] => escape_regex(&c.to_string()),
        many => format!("[{}]", escape_regex(&many.iter().collect::<String>())),
    };
    Some(format!("{source}*"))
}

/// `repeatedExtglobRecursion`
fn repeated_extglob_recursion(pattern: &str) -> usize {
    let mut depth = 0;
    let mut value: Vec<char> = js_trim(pattern).chars().collect();
    while let Some((_, body, _)) = parse_repeated_extglob(&value, true) {
        depth += 1;
        value = js_trim(&body).chars().collect();
    }
    depth
}

/// `analyzeRepeatedExtglob` with the default `maxExtglobRecursion` (0): whether the body is risky,
/// and its safe output.
fn analyze_repeated_extglob(body: &str) -> (bool, Option<String>) {
    let branches: Vec<String> = split_top_level(body)
        .iter()
        .map(|b| js_trim(b).to_string())
        .collect();
    if branches.len() > 1
        && (branches.iter().any(String::is_empty)
            || branches
                .iter()
                .any(|b| b.chars().all(|c| c == '*' || c == '?'))
            || has_repeated_char_prefix_overlap(&branches))
    {
        return (true, None);
    }
    for branch in &branches {
        if let Some(safe) = star_extglob_sequence_output(branch) {
            return (true, Some(safe));
        }
        if repeated_extglob_recursion(branch) > 0 {
            return (true, None);
        }
    }
    (false, None)
}

/// `parse.fastpaths`
fn fastpaths(input: &str, dot: bool) -> Result<Option<String>, String> {
    if units(input) > MAX_LENGTH {
        return Err("a glob longer than picomatch reads".into());
    }
    let input = replacement(input);
    let nodot = if dot { NO_DOTS } else { NO_DOT };
    let slash_dot = if dot { NO_DOTS_SLASH } else { NO_DOT };
    let star = STAR;
    let output = input.strip_prefix("./").unwrap_or(input);
    fn create(s: &str, nodot: &str, slash_dot: &str, star: &str, dot: bool) -> Option<String> {
        let gs = globstar(dot);
        Some(match s {
            "*" => format!("{nodot}{ONE_CHAR}{star}"),
            ".*" => format!("{DOT_LITERAL}{ONE_CHAR}{star}"),
            "*.*" => format!("{nodot}{star}{DOT_LITERAL}{ONE_CHAR}{star}"),
            "*/*" => format!("{nodot}{star}{SLASH_LITERAL}{ONE_CHAR}{slash_dot}{star}"),
            "**" => format!("{nodot}{gs}"),
            "**/*" => format!("(?:{nodot}{gs}{SLASH_LITERAL})?{slash_dot}{ONE_CHAR}{star}"),
            "**/*.*" => format!(
                "(?:{nodot}{gs}{SLASH_LITERAL})?{slash_dot}{star}{DOT_LITERAL}{ONE_CHAR}{star}"
            ),
            "**/.*" => format!("(?:{nodot}{gs}{SLASH_LITERAL})?{DOT_LITERAL}{ONE_CHAR}{star}"),
            _ => {
                // `/^(.*?)\.(\w+)$/`: the last `.`, a word after it, no line break before it.
                let at = s.rfind('.')?;
                let (before, after) = (&s[..at], &s[at + 1..]);
                if after.is_empty()
                    || !after.chars().all(word)
                    || before.chars().any(line_terminator)
                {
                    return None;
                }
                let source = create(before, nodot, slash_dot, star, dot)?;
                format!("{source}{DOT_LITERAL}{after}")
            }
        })
    }
    Ok(create(output, nodot, slash_dot, star, dot).map(|s| format!("{s}{SLASH_LITERAL}?")))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Bos,
    Text,
    Paren,
    Bracket,
    Brace,
    Comma,
    Slash,
    Dot,
    Dots,
    Qmark,
    Plus,
    Star,
    Globstar,
    At,
    Negate,
    MaybeSlash,
}

#[derive(Clone, Debug)]
struct Tok {
    kind: Kind,
    value: String,
    output: Option<String>,
    prev: Option<usize>,
    extglob: bool,
    star: bool,
    posix: bool,
    comma: bool,
    dots: bool,
    output_index: usize,
    tokens_index: usize,
}

impl Tok {
    fn new(kind: Kind, value: impl Into<String>, output: Option<String>) -> Tok {
        Tok {
            kind,
            value: value.into(),
            output,
            prev: None,
            extglob: false,
            star: false,
            posix: false,
            comma: false,
            dots: false,
            output_index: 0,
            tokens_index: 0,
        }
    }
    /// `token.output != null ? token.output : token.value`
    fn out(&self) -> &str {
        self.output.as_deref().unwrap_or(&self.value)
    }
    /// `token.output || token.value`
    fn out_or_value(&self) -> &str {
        match self.output.as_deref() {
            Some(o) if !o.is_empty() => o,
            _ => &self.value,
        }
    }
    /// `token.output += s`, where an output never set reads `undefined`.
    fn add_output(&mut self, s: &str) {
        self.output
            .get_or_insert_with(|| "undefined".to_string())
            .push_str(s);
    }
}

/// An extglob opened and not yet closed.
struct Ext {
    kind: Kind,
    close: String,
    inner: String,
    parens: i64,
    output: String,
    start_index: usize,
    tokens_index: usize,
}

pub(crate) struct State {
    pub output: String,
    pub negated: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Counter {
    Parens,
    Braces,
    Brackets,
}

struct Parser {
    input: Vec<char>,
    len: i64,
    index: i64,
    start: i64,
    dot: bool,
    output: String,
    backtrack: bool,
    negated: bool,
    brackets: i64,
    braces: i64,
    parens: i64,
    quotes: bool,
    arena: Vec<Tok>,
    tokens: Vec<usize>,
    extglobs: Vec<Ext>,
    braces_open: Vec<usize>,
    stack: Vec<Counter>,
    prev: usize,
}

impl Parser {
    fn eos(&self) -> bool {
        self.index == self.len - 1
    }
    fn at(&self, i: i64) -> Option<char> {
        usize::try_from(i)
            .ok()
            .and_then(|i| self.input.get(i).copied())
    }
    fn peek(&self, n: i64) -> Option<char> {
        self.at(self.index + n)
    }
    fn advance(&mut self) -> String {
        self.index += 1;
        self.at(self.index).map(String::from).unwrap_or_default()
    }
    fn remaining(&self) -> String {
        let from = usize::try_from(self.index + 1).unwrap_or(0);
        self.input.iter().skip(from).collect()
    }
    fn increment(&mut self, c: Counter) {
        *self.counter(c) += 1;
        self.stack.push(c);
    }
    fn decrement(&mut self, c: Counter) {
        *self.counter(c) -= 1;
        self.stack.pop();
    }
    fn counter(&mut self, c: Counter) -> &mut i64 {
        match c {
            Counter::Parens => &mut self.parens,
            Counter::Braces => &mut self.braces,
            Counter::Brackets => &mut self.brackets,
        }
    }
    fn prev_tok(&self) -> &Tok {
        &self.arena[self.prev]
    }
    fn prev_mut(&mut self) -> &mut Tok {
        &mut self.arena[self.prev]
    }
    fn kind_of(&self, t: Option<usize>) -> Option<Kind> {
        t.map(|t| self.arena[t].kind)
    }

    /// `push`: the token is added to the arena and returns its index (or the text it merged into).
    fn push(&mut self, mut tok: Tok) -> usize {
        if self.prev_tok().kind == Kind::Globstar {
            let is_brace = self.braces > 0 && matches!(tok.kind, Kind::Comma | Kind::Brace);
            let is_extglob =
                tok.extglob || (!self.extglobs.is_empty() && matches!(tok.kind, Kind::Paren));
            if tok.kind != Kind::Slash && tok.kind != Kind::Paren && !is_brace && !is_extglob {
                let n = units(self.prev_tok().out());
                self.output = cut(&self.output, n);
                let p = self.prev_mut();
                p.kind = Kind::Star;
                p.value = "*".into();
                p.output = Some(STAR.into());
                self.output.push_str(STAR);
            }
        }
        if tok.kind != Kind::Paren
            && let Some(e) = self.extglobs.last_mut()
        {
            e.inner.push_str(&tok.value);
        }
        if !tok.value.is_empty() || tok.output.as_deref().is_some_and(|o| !o.is_empty()) {
            let o = tok.out().to_string();
            self.output.push_str(&o);
        }
        if self.prev_tok().kind == Kind::Text && tok.kind == Kind::Text {
            let p = self.prev;
            let merged = format!("{}{}", self.arena[p].out_or_value(), tok.value);
            self.arena[p].output = Some(merged);
            self.arena[p].value.push_str(&tok.value);
            return p;
        }
        tok.prev = Some(self.prev);
        self.arena.push(tok);
        let i = self.arena.len() - 1;
        self.tokens.push(i);
        self.prev = i;
        i
    }

    fn extglob_open(&mut self, kind: Kind, value: &str) {
        let (open, close) = match value {
            "!" => ("(?:(?!(?:", format!(")){STAR})")),
            "?" => ("(?:", ")?".to_string()),
            "+" => ("(?:", ")+".to_string()),
            // `*`: picomatch's row for `@` is never read, `@(` is pushed as `at` (finding 5978).
            _ => ("(?:", ")*".to_string()),
        };
        let ext = Ext {
            kind,
            close,
            inner: String::new(),
            parens: self.parens,
            output: self.output.clone(),
            start_index: usize::try_from(self.index).unwrap_or(0),
            tokens_index: self.tokens.len(),
        };
        self.increment(Counter::Parens);
        let first = if self.output.is_empty() { ONE_CHAR } else { "" };
        self.push(Tok::new(kind, value, Some(first.into())));
        let paren = self.advance();
        let mut t = Tok::new(Kind::Paren, paren, Some(open.into()));
        t.extglob = true;
        self.push(t);
        self.extglobs.push(ext);
    }

    fn extglob_close(&mut self, ext: &Ext, value: &str) -> Result<(), String> {
        let end = usize::try_from(self.index).unwrap_or(0);
        let literal: String = self.input[ext.start_index..=end].iter().collect();
        let body: String = self.input[ext.start_index + 2..end].iter().collect();
        let (risky, safe) = analyze_repeated_extglob(&body);
        if matches!(ext.kind, Kind::Plus | Kind::Star) && risky {
            let safe_output =
                safe.map(|s| format!("{}{s}", if ext.output.is_empty() { ONE_CHAR } else { "" }));
            let open = self.tokens[ext.tokens_index];
            let open_output = match safe_output {
                Some(s) if !s.is_empty() => s,
                _ => escape_regex(&literal),
            };
            {
                let t = &mut self.arena[open];
                t.kind = Kind::Text;
                t.value = literal;
                t.output = Some(open_output.clone());
            }
            for i in ext.tokens_index + 1..self.tokens.len() {
                let t = self.tokens[i];
                self.arena[t].value = String::new();
                self.arena[t].output = Some(String::new());
            }
            self.output = format!("{}{open_output}", ext.output);
            self.backtrack = true;
            let mut t = Tok::new(Kind::Paren, value, Some(String::new()));
            t.extglob = true;
            self.push(t);
            self.decrement(Counter::Parens);
            return Ok(());
        }
        let mut output = ext.close.clone();
        if ext.kind == Kind::Negate {
            let star = STAR.to_string();
            let mut extglob_star = star.clone();
            if units(&ext.inner) > 1 && ext.inner.contains('/') {
                extglob_star = globstar(self.dot);
            }
            let rest = self.remaining();
            if extglob_star != star
                || self.eos()
                || (!rest.is_empty() && rest.chars().all(|c| c == ')'))
            {
                output = format!(")$)){extglob_star}");
            }
            // `/^\.[^\\/.]+$/`
            let after_dot = rest.strip_prefix('.');
            if ext.inner.contains('*')
                && !rest.is_empty()
                && after_dot.is_some_and(|r| !r.is_empty() && !r.contains(['\\', '/', '.']))
            {
                let expression = parse(&rest, self.dot, false)?.output;
                output = format!("){expression}){extglob_star})");
            }
        }
        let mut t = Tok::new(Kind::Paren, value, Some(output));
        t.extglob = true;
        self.push(t);
        self.decrement(Counter::Parens);
        Ok(())
    }

    fn negate(&mut self) -> bool {
        let mut count = 1;
        while self.peek(1) == Some('!') && (self.peek(2) != Some('(') || self.peek(3) == Some('?'))
        {
            self.advance();
            self.start += 1;
            count += 1;
        }
        if count % 2 == 0 {
            return false;
        }
        self.negated = true;
        self.start += 1;
        true
    }
}

/// `parse(input, options)`: the regex body and whether the glob is negated. `fast` is
/// `opts.fastpaths !== false`.
pub(crate) fn parse(input: &str, dot: bool, fast: bool) -> Result<State, String> {
    let input = replacement(input);
    if units(input) > MAX_LENGTH {
        return Err("a glob longer than picomatch reads".into());
    }
    // `utils.removePrefix`
    let input = input.strip_prefix("./").unwrap_or(input);
    let chars: Vec<char> = input.chars().collect();
    if fast
        && !input.starts_with(['*', '!'])
        && !input.contains(['/', '(', ')', '[', ']', '{', '}', '"'])
    {
        return Ok(State {
            output: format!("^(?:{})$", fast_branch(&chars, dot)),
            negated: false,
        });
    }
    let mut p = Parser::new(chars, dot)?;
    while !p.eos() {
        if p.index > p.len - 1 {
            return Err(
                "a glob ending in four or more backslashes is one picomatch never returns on"
                    .into(),
            );
        }
        let value = p.advance();
        p.step(value)?;
    }
    Ok(p.finish())
}

impl Parser {
    fn new(input: Vec<char>, dot: bool) -> Result<Parser, String> {
        let len = i64::try_from(input.len()).map_err(|_| "a glob longer than picomatch reads")?;
        Ok(Parser {
            input,
            len,
            index: -1,
            start: 0,
            dot,
            output: String::new(),
            backtrack: false,
            negated: false,
            brackets: 0,
            braces: 0,
            parens: 0,
            quotes: false,
            arena: vec![Tok::new(Kind::Bos, "", Some(String::new()))],
            tokens: vec![0],
            extglobs: Vec::new(),
            braces_open: Vec::new(),
            stack: Vec::new(),
            prev: 0,
        })
    }

    /// One character of the tokenizer's loop, in picomatch's order of branches.
    fn step(&mut self, value: String) -> Result<(), String> {
        if value == "\u{0}" {
            return Ok(());
        }
        let value = if value == "\\" {
            match self.escaped(value) {
                Some(v) => v,
                None => return Ok(()),
            }
        } else {
            value
        };
        let prev_value = self.prev_tok().value.as_str();
        if self.brackets > 0 && (value != "]" || prev_value == "[" || prev_value == "[^") {
            self.in_class(value);
            return Ok(());
        }
        if self.quotes && value != "\"" {
            let v = escape_regex(&value);
            self.prev_mut().value.push_str(&v);
            self.output.push_str(&v);
            return Ok(());
        }
        match value.as_str() {
            "\"" => self.quotes = !self.quotes,
            "(" => {
                self.increment(Counter::Parens);
                self.push(Tok::new(Kind::Paren, value, None));
            }
            ")" => self.close_paren(value)?,
            "[" => self.open_bracket(value),
            "]" => self.close_bracket(value),
            "{" => self.open_brace(value),
            "}" => self.close_brace(value),
            "|" => {
                self.push(Tok::new(Kind::Text, value, None));
            }
            "," => self.comma(value),
            "/" => self.slash(value),
            "." => self.dot_char(value),
            "?" => self.qmark(value),
            "!" if self.bang(&value) => {}
            "+" => self.plus(value),
            "@" => self.at_sign(value),
            "*" => self.stars(value)?,
            _ => self.text(value),
        }
        Ok(())
    }

    /// Escaped characters: `None` where the branch is done, else the value read on inside a class.
    fn escaped(&mut self, mut value: String) -> Option<String> {
        let next = self.peek(1);
        if matches!(next, Some('/' | '.' | ';')) {
            return None;
        }
        if next.is_none() {
            value.push('\\');
            self.push(Tok::new(Kind::Text, value, None));
            return None;
        }
        // collapse slashes to reduce potential for exploits
        let run = self.remaining().chars().take_while(|&c| c == '\\').count();
        if run > 2 {
            self.index += i64::try_from(run).unwrap_or(0);
            if run % 2 != 0 {
                value.push('\\');
            }
        }
        let next = self.advance();
        value.push_str(&next);
        if self.brackets == 0 {
            self.push(Tok::new(Kind::Text, value, None));
            return None;
        }
        Some(value)
    }

    /// Inside a regex character class, until its closing bracket.
    fn in_class(&mut self, mut value: String) {
        if value == ":" && self.posix_class() {
            return;
        }
        if (value == "[" && self.peek(1) != Some(':'))
            || (value == "-" && self.peek(1) == Some(']'))
        {
            value = format!("\\{value}");
        }
        if value == "]" && (self.prev_tok().value == "[" || self.prev_tok().value == "[^") {
            value = format!("\\{value}");
        }
        self.prev_mut().value.push_str(&value);
        self.output.push_str(&value);
    }

    /// A `:` in a class: whether it closed a POSIX class (`[[:alpha:]]`) that is now written.
    fn posix_class(&mut self) -> bool {
        let inner: String = self.prev_tok().value.chars().skip(1).collect();
        if !inner.contains('[') {
            return false;
        }
        self.prev_mut().posix = true;
        if !inner.contains(':') {
            return false;
        }
        let pv: Vec<char> = self.prev_tok().value.chars().collect();
        let idx = pv.iter().rposition(|&c| c == '[').unwrap_or(0);
        let pre: String = pv[..idx].iter().collect();
        let rest: String = pv.iter().skip(idx + 2).collect();
        let Some(posix) = posix_source(&rest) else {
            return false;
        };
        self.prev_mut().value = format!("{pre}{posix}");
        self.backtrack = true;
        self.advance();
        let second = self.tokens.iter().position(|&t| t == self.prev) == Some(1);
        if self.arena[0].output.as_deref().is_none_or(str::is_empty) && second {
            self.arena[0].output = Some(ONE_CHAR.into());
        }
        true
    }

    fn close_paren(&mut self, value: String) -> Result<(), String> {
        if self
            .extglobs
            .last()
            .is_some_and(|e| self.parens == e.parens + 1)
            && let Some(ext) = self.extglobs.pop()
        {
            return self.extglob_close(&ext, &value);
        }
        let output = if self.parens != 0 { ")" } else { "\\)" };
        self.push(Tok::new(Kind::Paren, value, Some(output.into())));
        self.decrement(Counter::Parens);
        Ok(())
    }

    fn open_bracket(&mut self, mut value: String) {
        if self.remaining().contains(']') {
            self.increment(Counter::Brackets);
        } else {
            value = format!("\\{value}");
        }
        self.push(Tok::new(Kind::Bracket, value, None));
    }

    fn close_bracket(&mut self, mut value: String) {
        if (self.prev_tok().kind == Kind::Bracket && units(&self.prev_tok().value) == 1)
            || self.brackets == 0
        {
            self.push(Tok::new(Kind::Text, value, Some("\\]".into())));
            return;
        }
        self.decrement(Counter::Brackets);
        let prev_value: String = self.prev_tok().value.chars().skip(1).collect();
        if !self.prev_tok().posix && prev_value.starts_with('^') && !prev_value.contains('/') {
            value = format!("/{value}");
        }
        self.prev_mut().value.push_str(&value);
        self.output.push_str(&value);
        if has_regex_chars(&prev_value) {
            return;
        }
        // Neither said: match the class as written or as a class.
        let escaped = escape_regex(&self.prev_tok().value);
        self.output = cut(&self.output, units(&self.prev_tok().value));
        let v = format!("(?:{escaped}|{})", self.prev_tok().value);
        self.output.push_str(&v);
        self.prev_mut().value = v;
    }

    fn open_brace(&mut self, value: String) {
        self.increment(Counter::Braces);
        let mut open = Tok::new(Kind::Brace, value, Some("(".into()));
        open.output_index = units(&self.output);
        open.tokens_index = self.tokens.len();
        let i = self.push(open);
        self.braces_open.push(i);
    }

    fn close_brace(&mut self, mut value: String) {
        let Some(&brace) = self.braces_open.last() else {
            self.push(Tok::new(Kind::Text, value.clone(), Some(value)));
            return;
        };
        let mut output = ")".to_string();
        if self.arena[brace].dots {
            let all = self.tokens.clone();
            let mut range: Vec<String> = Vec::new();
            for &t in all.iter().rev() {
                self.tokens.pop();
                if self.arena[t].kind == Kind::Brace {
                    break;
                }
                if self.arena[t].kind != Kind::Dots {
                    range.insert(0, self.arena[t].value.clone());
                }
            }
            output = expand_range(range);
            self.backtrack = true;
        }
        if !self.arena[brace].comma && !self.arena[brace].dots {
            let out = head(&self.output, self.arena[brace].output_index);
            let from = self.arena[brace].tokens_index.min(self.tokens.len());
            let toks: Vec<usize> = self.tokens[from..].to_vec();
            self.arena[brace].value = "\\{".into();
            self.arena[brace].output = Some("\\{".into());
            value = "\\}".into();
            output = "\\}".into();
            self.output = out;
            for t in toks {
                let s = self.arena[t].out_or_value().to_string();
                self.output.push_str(&s);
            }
        }
        self.push(Tok::new(Kind::Brace, value, Some(output)));
        self.decrement(Counter::Braces);
        self.braces_open.pop();
    }

    fn comma(&mut self, value: String) {
        let mut output = value.clone();
        if let Some(&brace) = self.braces_open.last()
            && self.stack.last() == Some(&Counter::Braces)
        {
            self.arena[brace].comma = true;
            output = "|".into();
        }
        self.push(Tok::new(Kind::Comma, value, Some(output)));
    }

    fn slash(&mut self, value: String) {
        // A leading `./` is dropped (`state.start` moves past it).
        if self.prev_tok().kind == Kind::Dot && self.index == self.start + 1 {
            self.start = self.index + 1;
            self.output = String::new();
            self.tokens.pop();
            self.prev = 0;
            return;
        }
        self.push(Tok::new(Kind::Slash, value, Some(SLASH_LITERAL.into())));
    }

    fn dot_char(&mut self, value: String) {
        if self.braces > 0 && self.prev_tok().kind == Kind::Dot {
            // picomatch asks `prev.value === '.'`: a `dot` token holds one `.` (finding 5978).
            self.prev_mut().output = Some(DOT_LITERAL.into());
            if let Some(&brace) = self.braces_open.last() {
                self.arena[brace].dots = true;
            }
            let pm = self.prev_mut();
            pm.kind = Kind::Dots;
            pm.add_output(&value);
            pm.value.push_str(&value);
            return;
        }
        let kind = if self.braces + self.parens == 0
            && !matches!(self.prev_tok().kind, Kind::Bos | Kind::Slash)
        {
            Kind::Text
        } else {
            Kind::Dot
        };
        self.push(Tok::new(kind, value, Some(DOT_LITERAL.into())));
    }

    fn qmark(&mut self, value: String) {
        let is_group = self.prev_tok().value == "(";
        if !is_group && self.peek(1) == Some('(') && self.peek(2) != Some('?') {
            self.extglob_open(Kind::Qmark, &value);
            return;
        }
        if self.prev_tok().kind == Kind::Paren {
            let next = self.peek(1);
            let special = next.is_some_and(|c| "!=<:".contains(c));
            let output = if (self.prev_tok().value == "(" && !special)
                || (next == Some('<') && !lookbehind_or_named(&self.remaining()))
            {
                format!("\\{value}")
            } else {
                value.clone()
            };
            self.push(Tok::new(Kind::Text, value, Some(output)));
            return;
        }
        let output = if !self.dot && matches!(self.prev_tok().kind, Kind::Slash | Kind::Bos) {
            QMARK_NO_DOT
        } else {
            QMARK
        };
        self.push(Tok::new(Kind::Qmark, value, Some(output.into())));
    }

    /// A `!`: whether it opened an extglob or negated the glob; otherwise it is text.
    fn bang(&mut self, value: &str) -> bool {
        if self.peek(1) == Some('(')
            && (self.peek(2) != Some('?') || !self.peek(3).is_some_and(|c| "!=<:".contains(c)))
        {
            self.extglob_open(Kind::Negate, value);
            return true;
        }
        if self.index == 0 {
            self.negate();
            return true;
        }
        false
    }

    fn plus(&mut self, value: String) {
        if self.peek(1) == Some('(') && self.peek(2) != Some('?') {
            self.extglob_open(Kind::Plus, &value);
            return;
        }
        if self.prev_tok().value == "(" {
            self.push(Tok::new(Kind::Plus, value, Some(PLUS_LITERAL.into())));
            return;
        }
        if matches!(
            self.prev_tok().kind,
            Kind::Bracket | Kind::Paren | Kind::Brace
        ) || self.parens > 0
        {
            self.push(Tok::new(Kind::Plus, value, None));
            return;
        }
        self.push(Tok::new(Kind::Plus, PLUS_LITERAL, None));
    }

    fn at_sign(&mut self, value: String) {
        if self.peek(1) == Some('(') && self.peek(2) != Some('?') {
            let mut t = Tok::new(Kind::At, value, Some(String::new()));
            t.extglob = true;
            self.push(t);
            return;
        }
        self.push(Tok::new(Kind::Text, value, None));
    }

    /// Plain text, with the run of characters that need no escaping after it.
    fn text(&mut self, mut value: String) {
        if value == "$" || value == "^" {
            value = format!("\\{value}");
        }
        // `REGEX_NON_SPECIAL_CHARS`: `/^[^@![\].,$*+?^{}()|\\/]+/`
        let more: String = self
            .remaining()
            .chars()
            .take_while(|&c| !"@![].,$*+?^{}()|\\/".contains(c))
            .collect();
        if !more.is_empty() {
            self.index += i64::try_from(units(&more)).unwrap_or(0);
            value.push_str(&more);
        }
        self.push(Tok::new(Kind::Text, value, None));
    }

    fn stars(&mut self, value: String) -> Result<(), String> {
        if self.prev_tok().kind == Kind::Globstar || self.prev_tok().star {
            let pm = self.prev_mut();
            pm.kind = Kind::Star;
            pm.star = true;
            pm.value.push_str(&value);
            pm.output = Some(STAR.into());
            self.backtrack = true;
            return Ok(());
        }
        let rest = self.remaining();
        if rest.starts_with('(') && rest.chars().nth(1).is_some_and(|c| c != '?') {
            self.extglob_open(Kind::Star, &value);
            return Ok(());
        }
        if self.prev_tok().kind == Kind::Star {
            return self.second_star(value, rest);
        }
        let token = Tok::new(Kind::Star, value, Some(STAR.into()));
        if self.index == self.start || matches!(self.prev_tok().kind, Kind::Slash | Kind::Dot) {
            let guard = if self.prev_tok().kind == Kind::Dot {
                NO_DOT_SLASH
            } else if self.dot {
                NO_DOTS_SLASH
            } else {
                NO_DOT
            };
            self.output.push_str(guard);
            self.prev_mut().add_output(guard);
            if self.peek(1) != Some('*') {
                self.output.push_str(ONE_CHAR);
                self.prev_mut().add_output(ONE_CHAR);
            }
        }
        self.push(token);
        Ok(())
    }

    /// A star after a star: a globstar where it opens a segment, a brace option or an extglob branch.
    fn second_star(&mut self, value: String, mut rest: String) -> Result<(), String> {
        let Some(prior) = self.prev_tok().prev else {
            return Err("a star with nothing before it".into());
        };
        let prior_kind = self.arena[prior].kind;
        let after_star = matches!(
            self.kind_of(self.arena[prior].prev),
            Some(Kind::Star | Kind::Globstar)
        );
        let is_start = matches!(prior_kind, Kind::Slash | Kind::Bos);
        let is_brace = self.braces > 0 && matches!(prior_kind, Kind::Comma | Kind::Brace);
        let is_extglob = !self.extglobs.is_empty() && prior_kind == Kind::Paren;
        if !is_start && prior_kind != Kind::Paren && !is_brace && !is_extglob {
            self.push(Tok::new(Kind::Star, value, Some(String::new())));
            return Ok(());
        }
        // strip consecutive `/**/`
        while rest.starts_with("/**") {
            if self.at(self.index + 4).is_some_and(|c| c != '/') {
                break;
            }
            rest = rest.chars().skip(3).collect();
            self.index += 3;
        }
        let after_bos = self.kind_of(self.arena[prior].prev) == Some(Kind::Bos);
        let gs = globstar(self.dot);
        if prior_kind == Kind::Bos && self.eos() {
            self.output = gs.clone();
            self.make_globstar(&value, gs);
        } else if prior_kind == Kind::Slash && !after_bos && !after_star && self.eos() {
            self.wrap_prior(prior, &value, format!("{gs}|$)"));
        } else if prior_kind == Kind::Slash && !after_bos && rest.starts_with('/') {
            let end = if rest.chars().nth(1).is_some() {
                "|$"
            } else {
                ""
            };
            self.wrap_prior(
                prior,
                &value,
                format!("{gs}{SLASH_LITERAL}|{SLASH_LITERAL}{end})"),
            );
            self.advance();
            self.push(Tok::new(Kind::Slash, "/", Some(String::new())));
        } else if prior_kind == Kind::Bos && rest.starts_with('/') {
            let output = format!("(?:^|{SLASH_LITERAL}|{gs}{SLASH_LITERAL})");
            self.output = output.clone();
            self.make_globstar(&value, output);
            self.advance();
            self.push(Tok::new(Kind::Slash, "/", Some(String::new())));
        } else {
            // remove single star from output
            self.output = cut(&self.output, units(self.prev_tok().out()));
            self.output.push_str(&gs);
            self.make_globstar(&value, gs);
        }
        Ok(())
    }

    /// The star before this one becomes a globstar written `output`.
    fn make_globstar(&mut self, value: &str, output: String) {
        let pm = self.prev_mut();
        pm.kind = Kind::Globstar;
        pm.value.push_str(value);
        pm.output = Some(output);
    }

    /// A globstar after a separator: the separator opens a group the globstar's `output` closes.
    fn wrap_prior(&mut self, prior: usize, value: &str, output: String) {
        let n = units(self.arena[prior].out()) + units(self.prev_tok().out());
        self.output = cut(&self.output, n);
        let opened = format!("(?:{}", self.arena[prior].out());
        self.arena[prior].output = Some(opened.clone());
        self.output.push_str(&opened);
        self.output.push_str(&output);
        self.make_globstar(value, output);
    }

    /// What is still open is escaped, a trailing star or class may end in a separator, and a
    /// tokenizer that went back rewrites the output from its tokens.
    fn finish(mut self) -> State {
        while self.brackets > 0 {
            self.output = escape_last(&self.output, '[', None);
            self.decrement(Counter::Brackets);
        }
        while self.parens > 0 {
            self.output = escape_last(&self.output, '(', None);
            self.decrement(Counter::Parens);
        }
        while self.braces > 0 {
            self.output = escape_last(&self.output, '{', None);
            self.decrement(Counter::Braces);
        }
        if matches!(self.prev_tok().kind, Kind::Star | Kind::Bracket) {
            self.push(Tok::new(
                Kind::MaybeSlash,
                "",
                Some(format!("{SLASH_LITERAL}?")),
            ));
        }
        if self.backtrack {
            self.output = self
                .tokens
                .iter()
                .map(|&t| self.arena[t].out().to_string())
                .collect();
        }
        State {
            output: self.output,
            negated: self.negated,
        }
    }
}

/// `/<([!=]|\w+>)/.test(remaining)`
fn lookbehind_or_named(rest: &str) -> bool {
    let chars: Vec<char> = rest.chars().collect();
    (0..chars.len()).any(|i| {
        chars[i] == '<'
            && match chars.get(i + 1) {
                Some('!' | '=') => true,
                Some(&c) if word(c) => {
                    let words = chars[i + 1..].iter().take_while(|&&c| word(c)).count();
                    chars.get(i + 1 + words) == Some(&'>')
                }
                _ => false,
            }
    })
}

/// `expandRange` without a caller's `expandRange`: the sorted values as a class, if JavaScript
/// compiles it, else each escaped and joined by `..`.
fn expand_range(mut args: Vec<String>) -> String {
    // JavaScript's default sort compares UTF-16 units; every character here is one, a half of a
    // character outside the BMP carried as its stand-in.
    args.sort_by_cached_key(|a| crate::carried::units(a));
    let value = format!("[{}]", args.join("-"));
    if compile(&value).is_some() {
        value
    } else {
        args.iter()
            .map(|a| escape_regex(a))
            .collect::<Vec<_>>()
            .join("..")
    }
}

/// The fast branch of `parse`: `REGEX_SPECIAL_CHARS_BACKREF` (`/(\\?)((\W)(\3*))/g`) replaced, then
/// the runs of backslashes collapsed.
fn fast_branch(chars: &[char], dot: bool) -> String {
    let qmark_no_dot = if dot { QMARK } else { QMARK_NO_DOT };
    let mut out = String::new();
    let mut backslashes = false;
    let mut i = 0;
    while i < chars.len() {
        // `(\\?)` tries the backslash first, then gives it up if no `\W` follows it.
        let (esc, first_at) = if chars[i] == '\\' && chars.get(i + 1).is_some_and(|&c| !word(c)) {
            (true, i + 1)
        } else if !word(chars[i]) {
            (false, i)
        } else {
            out.push(chars[i]);
            i += 1;
            continue;
        };
        let first = chars[first_at];
        let run = chars[first_at + 1..]
            .iter()
            .take_while(|&&c| c == first)
            .count();
        let end = first_at + 1 + run;
        let m: String = chars[i..end].iter().collect();
        let esc_s = if esc { "\\" } else { "" };
        let rest_len = run;
        let chars_len = run + 1;
        let replaced = if first == '\\' {
            backslashes = true;
            m.clone()
        } else if first == '?' {
            if esc {
                format!("{esc_s}{first}{}", QMARK.repeat(rest_len))
            } else if i == 0 {
                format!("{qmark_no_dot}{}", QMARK.repeat(rest_len))
            } else {
                QMARK.repeat(chars_len)
            }
        } else if first == '.' {
            DOT_LITERAL.repeat(chars_len)
        } else if first == '*' {
            if esc {
                format!("{esc_s}{first}{}", if rest_len > 0 { STAR } else { "" })
            } else {
                STAR.to_string()
            }
        } else if esc {
            m.clone()
        } else {
            format!("\\{m}")
        };
        out.push_str(&replaced);
        i = end;
    }
    if backslashes {
        let chars: Vec<char> = out.chars().collect();
        let mut collapsed = String::new();
        let mut j = 0;
        while j < chars.len() {
            if chars[j] == '\\' {
                let run = chars[j..].iter().take_while(|&&c| c == '\\').count();
                collapsed.push_str(if run % 2 == 0 { "\\\\" } else { "\\" });
                j += run;
            } else {
                collapsed.push(chars[j]);
                j += 1;
            }
        }
        out = collapsed;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::make_re;

    /// The sources picomatch 4.0.4 writes for the shapes the glob reader does not translate itself
    /// (`node -e "…makeRe(g).source"` over eess-main's picomatch, `/` written as V8 keeps it).
    #[test]
    fn the_regex_is_picomatchs_character_for_character() {
        for (glob, dot, source) in [
            (
                "@(a/b|c)/*.md",
                false,
                "^(?:(a\\/b|c)\\/(?!\\.)(?=.)[^/]*?\\.md)$",
            ),
            (
                "!(**/x)",
                false,
                "^(?:(?=.)(?:(?!(?:(?:(?:(?!(?:^|\\/)\\.).)*?)\\/x)$))(?:(?:(?!(?:^|\\/)\\.).)*?))$",
            ),
            ("@(a|b", false, "^(?:\\(a|b)$"),
            ("x/?(a*", false, "^(?:x\\/\\(?:a[^/]*?\\/?)$"),
            (
                "**/{*,b}",
                false,
                "^(?:(?:^|\\/|(?:(?:(?!(?:^|\\/)\\.).)*?)\\/)([^/]*?|b))$",
            ),
            (
                "**/+(a/b|c)/*.md",
                false,
                "^(?:(?:^|\\/|(?:(?:(?!(?:^|\\/)\\.).)*?)\\/)(?:a\\/b|c)+\\/(?!\\.)(?=.)[^/]*?\\.md)$",
            ),
            ("*(a/|b)c", false, "^(?:(?=.)(?:a\\/|b)*c)$"),
        ] {
            assert_eq!(make_re(glob, dot).as_deref(), Ok(source), "{glob}");
        }
    }

    /// JavaScript refuses a quantified word boundary ("Nothing to repeat"), so picomatch matches
    /// nothing with it; the patched regress refuses it as well (finding 5626).
    #[test]
    fn a_quantified_word_boundary_does_not_compile() {
        for (source, compiles) in [
            ("^(?:\\(\\b+)$", false),
            ("^(?:x\\B?)$", false),
            ("^(?:x\\b{2})$", false),
            ("^(?:x\\b{a})$", true),
            ("^(?:[\\b+])$", true),
            ("^(?:\\\\b+)$", true),
            ("^(?:\\b)$", true),
        ] {
            assert_eq!(super::compile(source).is_some(), compiles, "{source}");
        }
    }

    /// Without the `u` flag JavaScript reads `\u{61}` as `u` and a brace, never as a code point
    /// escape: `/[\u{61}]/` holds `u`, `{`, `6`, `1` and `}`, not `a`; `/\u{2}/` is `uu`. The
    /// patched regress reads it so too (`eess-native patch 3`, finding 6179); `a` is `a`.
    #[test]
    fn a_braced_unicode_escape_is_read_as_javascript_reads_it_without_the_u_flag() {
        for (source, text, matched) in [
            ("^(?:[\\u{61}])$", "a", false),
            ("^(?:[\\u{61}])$", "u", true),
            ("^(?:[\\u{61}])$", "{", true),
            ("^(?:[\\u{61}])$", "6", true),
            ("^(?:\\u{2})$", "uu", true),
            ("^(?:\\u{2})$", "\u{2}", false),
            ("^(?:[\\u0061])$", "a", true),
        ] {
            let regex = super::compile(source).unwrap();
            assert_eq!(regex.find(text).is_some(), matched, "{source} on {text}");
        }
        // picomatch 4.0.4 passes the class on: `[\u{61}]` matches `u`, not `a`.
        let glob = crate::glob::Glob::new("[\\u{61}]", false).unwrap();
        assert!(!glob.is_match("a"));
        assert!(glob.is_match("u"));
    }

    /// JavaScript reads a glob by UTF-16 unit (finding 6174): the port carries each half of a
    /// character outside the BMP as its stand-in, so its source is picomatch's unit for unit, and
    /// writes each as regress reads that one unit: alone in a group outside a class, alone in a
    /// class of its own inside one (a negated class refuses it by a lookahead). An escaped pair
    /// (`\uD83D\uDE00`) is two units too.
    #[test]
    fn a_glob_outside_the_bmp_is_read_by_utf16_unit() {
        let source = make_re("x/\u{1F600}", false).unwrap();
        assert_eq!(source, "^(?:x\\/\u{10D83D}\u{10DE00})$");
        for (source, by_unit) in [
            (source.as_str(), "^(?:x\\/(?:\\uD83D)(?:\\uDE00))$"),
            ("\\\u{10D83D}", "(?:\\uD83D)"),
            ("\\uD83D\\uDE00+", "(?:\\uD83D)(?:\\uDE00)+"),
            ("\\\\uD83D", "\\\\uD83D"),
            ("[a\u{10D83D}\u{10DE00}]", "(?:[a]|[\\uD83D]|[\\uDE00])"),
            ("[\u{10D83D}]", "(?:[\\uD83D])"),
            (
                "[^\u{10D83D}\u{10DE00}/]",
                "(?:(?![\\uD83D]|[\\uDE00])[^/])",
            ),
            ("[a-\u{10D83D}\u{10DE00}]", "(?:[a-\\uD83D]|[\\uDE00])"),
            ("[-\u{10D83D}^]", "(?:[\\-\\^]|[\\uD83D])"),
            ("[\\d-\u{10D83D}]", "(?:[\\d\\-]|[\\uD83D])"),
            ("[\\x41-\\uD83D]", "(?:[\\x41-\\uD83D])"),
            ("[a-z]\\[\u{10D83D}", "[a-z]\\[(?:\\uD83D)"),
        ] {
            assert_eq!(super::by_unit(source), by_unit, "{source}");
        }
        // regress reads each unit alone: `[a-😀]` is `a` to `\uD83D`, then `\uDE00`.
        let re = super::compile("^(?:[a-\u{10D83D}\u{10DE00}])$").unwrap();
        for (text, matched) in [("x", true), ("|", true), ("\u{E000}", false)] {
            let units: Vec<u16> = text.encode_utf16().collect();
            assert_eq!(
                re.find_from_ucs2(&units, 0).next().is_some(),
                matched,
                "{text}"
            );
        }
        assert!(super::compile("^(?:[\u{10D83D}\u{10DE00}-a])$").is_none());
        // A negated class of surrogates alone refuses them before any other unit.
        assert_eq!(super::by_unit("[^\u{10D83D}]"), "(?:(?![\\uD83D])[^])");
        let re = super::compile("^(?:[^\u{10D83D}])$").unwrap();
        for (units, matched) in [(&[0x61][..], true), (&[0xD83D], false), (&[0xDE00], true)] {
            assert_eq!(
                re.find_from_ucs2(units, 0).next().is_some(),
                matched,
                "{units:?}"
            );
        }
    }

    /// picomatch never returns on a glob ending in four or more backslashes outside its fast branch:
    /// refused by name, never a loop.
    #[test]
    fn a_glob_picomatch_never_returns_on_is_refused() {
        for glob in ["x/a\\\\\\\\", "x/a\\\\\\\\\\", "[\\\\\\\\"] {
            let error = make_re(glob, false).err().unwrap_or_default();
            assert!(error.contains("never returns"), "{glob}: {error}");
        }
    }
}
