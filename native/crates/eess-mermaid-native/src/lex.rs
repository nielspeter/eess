//! The two lexers langium builds for the grammars (chevrotain's `tokenizeInternal`): token types
//! tried in the order of the lexer definition, the first that matches wins unless one of its
//! longer alternatives matches more; on no match, units are dropped until some type matches.
//! Offsets, columns and lengths count UTF-16 units, as JavaScript's do.
use crate::tables::Tables;

#[derive(Clone, Debug)]
pub struct Token {
    pub ty: u32,
    pub image: String,
    /// 1-based, as chevrotain's `startLine`.
    pub line: u32,
}

pub struct Lexed {
    pub tokens: Vec<Token>,
    pub errors: Vec<String>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Grammar {
    Class,
    Er,
}

fn is_space(c: u16) -> bool {
    matches!(c, 9..=13 | 32 | 0xa0 | 0x1680 | 0x2000..=0x200a | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000 | 0xfeff)
}
/// The unit as an ASCII byte, when it is one.
fn ascii(c: u16) -> Option<u8> {
    u8::try_from(c).ok().filter(u8::is_ascii)
}
fn id_start(c: u16) -> bool {
    ascii(c).is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
}
fn id_part(c: u16, dash: bool) -> bool {
    ascii(c).is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_' || (dash && c == b'-'))
}
fn not_eol(c: u16) -> bool {
    c != 10 && c != 13
}
fn starts(t: &[u16], at: usize, s: &str) -> bool {
    let b = s.as_bytes();
    at + b.len() <= t.len()
        && b.iter()
            .enumerate()
            .all(|(i, &c)| t[at + i] == u16::from(c))
}

/// The length a terminal of this name matches at `at`, if it matches.
fn terminal(name: &str, g: Grammar, t: &[u16], at: usize) -> Option<usize> {
    let n = t.len();
    match name {
        "ID" => {
            if !id_start(t[at]) {
                return None;
            }
            let mut e = at + 1;
            while e < n && id_part(t[e], g == Grammar::Er) {
                e += 1;
            }
            Some(e - at)
        }
        "STRING" => {
            if t[at] != u16::from(b'"') {
                return None;
            }
            let mut e = at + 1;
            while e < n && t[e] != u16::from(b'"') {
                e += 1;
            }
            if e < n { Some(e + 1 - at) } else { None }
        }
        "WS" => {
            let mut e = at;
            while e < n && is_space(t[e]) {
                e += 1;
            }
            if e > at { Some(e - at) } else { None }
        }
        "DIRECTIVE" | "SL_COMMENT" => {
            if !starts(t, at, "%%") {
                return None;
            }
            let mut p = at + 2;
            while p < n && (t[p] == 32 || t[p] == 9) {
                p += 1;
            }
            let directive = p < n && t[p] == u16::from(b'@');
            if g == Grammar::Class && directive != (name == "DIRECTIVE") {
                return None;
            }
            let mut e = if name == "DIRECTIVE" { p + 1 } else { at + 2 };
            while e < n && not_eol(t[e]) {
                e += 1;
            }
            Some(e - at)
        }
        "CARDINALITY" => {
            let left = ["|o", "||", "}o", "}|"];
            let mid = ["--", ".."];
            let right = ["o|", "||", "o{", "|{"];
            if left.iter().any(|s| starts(t, at, s))
                && mid.iter().any(|s| starts(t, at + 2, s))
                && right.iter().any(|s| starts(t, at + 4, s))
            {
                Some(6)
            } else {
                None
            }
        }
        _ => unreachable!("terminal {name}"),
    }
}

pub fn lex(tables: &Tables, g: Grammar, text: &[u16]) -> Lexed {
    let n = text.len();
    let mut tokens = Vec::new();
    let mut errors = Vec::new();
    let (mut offset, mut line, mut column) = (0usize, 1u32, 1usize);
    let match_at = |ty: &crate::tables::TokenType, at: usize| -> Option<usize> {
        match &ty.string {
            Some(s) => starts(text, at, s).then_some(s.len()),
            None => terminal(&ty.name, g, text, at),
        }
    };
    while offset < n {
        let mut found: Option<(usize, usize)> = None;
        for (i, ty) in tables.tokens.iter().enumerate() {
            if let Some(len) = match_at(ty, offset) {
                let mut best = (i, len);
                for alt in &ty.longer_alt {
                    #[expect(
                        clippy::expect_used,
                        reason = "the compiled-in tables name only token types they define as a longer alternative"
                    )]
                    let a = tables
                        .tokens
                        .iter()
                        .position(|t| t.idx == *alt)
                        .expect("longer alt");
                    if let Some(l) = match_at(&tables.tokens[a], offset)
                        && l > best.1
                    {
                        best = (a, l);
                        break;
                    }
                }
                found = Some(best);
                break;
            }
        }
        match found {
            Some((i, len)) => {
                let ty = &tables.tokens[i];
                let image = &text[offset..offset + len];
                if ty.group.is_none() {
                    tokens.push(Token {
                        ty: ty.idx,
                        image: String::from_utf16_lossy(image),
                        line,
                    });
                }
                // `/\n|\r\n?/g` over the image
                let (mut count, mut last_end, mut k) = (0u32, 0usize, 0usize);
                while k < len {
                    if image[k] == 10 {
                        count += 1;
                        last_end = k;
                    } else if image[k] == 13 {
                        if k + 1 < len && image[k + 1] == 10 {
                            k += 1;
                        }
                        count += 1;
                        last_end = k;
                    }
                    k += 1;
                }
                if count > 0 {
                    line += count;
                    column = len - last_end;
                } else {
                    column += len;
                }
                offset += len;
            }
            None => {
                let start = offset;
                let mut resync = false;
                while !resync && offset < n {
                    offset += 1;
                    if offset < n {
                        resync = tables
                            .tokens
                            .iter()
                            .any(|ty| match_at(ty, offset).is_some());
                    }
                }
                let ch = String::from_utf16_lossy(&text[start..start + 1]);
                errors.push(format!("lexer:{line}:{column} unexpected character: ->{ch}<- at offset: {start}, skipped {} characters.", offset - start));
                column += offset - start;
            }
        }
    }
    Lexed { tokens, errors }
}
