//! eess-md's reading of an HTML node: its start tags with their attributes, and its end tags.
//! Text is held as UTF-16 units, as the code this follows indexes it.

pub struct Attribute {
    pub name: Vec<u16>,
    pub value: Vec<u16>,
}
pub struct StartTag {
    pub name: Vec<u16>,
    pub attributes: Vec<Attribute>,
}
#[derive(Default)]
pub struct Read {
    pub starts: Vec<StartTag>,
    pub ends: Vec<Vec<u16>>,
}

const fn u(c: char) -> u16 {
    c as u16
}
fn at(text: &[u16], i: usize) -> Option<u16> {
    text.get(i).copied()
}
fn is_space(c: Option<u16>) -> bool {
    matches!(c, Some(0x20 | 0x09 | 0x0a | 0x0d | 0x0c))
}
fn is_alpha(c: Option<u16>) -> bool {
    c.is_some_and(|c| (u('a')..=u('z')).contains(&c) || (u('A')..=u('Z')).contains(&c))
}
fn is_digit(c: u16) -> bool {
    (u('0')..=u('9')).contains(&c)
}
fn is_hex(c: u16) -> bool {
    is_digit(c) || (u('a')..=u('f')).contains(&c) || (u('A')..=u('F')).contains(&c)
}
fn starts_with(text: &[u16], at: usize, what: &str) -> bool {
    let what: Vec<u16> = what.encode_utf16().collect();
    text.len() >= at + what.len() && text[at..at + what.len()] == what[..]
}
fn index_of(text: &[u16], what: u16, from: usize) -> Option<usize> {
    (from..text.len()).find(|&i| text[i] == what)
}
fn lower(c: u16) -> u16 {
    if (u('A')..=u('Z')).contains(&c) {
        c + 32
    } else {
        c
    }
}

/// `&name;`, `&#12;` or `&#x1f;` at `at`: how long it is, and for a named one, its name.
/// The window is 40 units, as the pattern this follows is given.
pub fn reference_length(text: &[u16], at: usize) -> Option<(usize, Option<String>)> {
    let end = text.len().min(at + 40);
    if text.get(at) != Some(&u('&')) {
        return None;
    }
    let mut i = at + 1;
    if text.get(i) == Some(&u('#')) {
        i += 1;
        let hex = matches!(text.get(i), Some(&c) if c == u('x') || c == u('X'));
        if hex {
            i += 1;
        }
        let from = i;
        while i < end
            && if hex {
                is_hex(text[i])
            } else {
                is_digit(text[i])
            }
        {
            i += 1;
        }
        let count = i - from;
        let limit = if hex { 6 } else { 7 };
        return (count >= 1 && count <= limit && i < end && text[i] == u(';'))
            .then_some((i + 1 - at, None));
    }
    let from = i;
    if !is_alpha(text.get(i).copied()) {
        return None;
    }
    while i < end && (is_alpha(Some(text[i])) || is_digit(text[i])) {
        i += 1;
    }
    let count = i - from;
    if !(2..=32).contains(&count) || i >= end || text[i] != u(';') {
        return None;
    }
    Some((i + 1 - at, Some(String::from_utf16_lossy(&text[from..i]))))
}

fn decode_named(name: &str) -> Option<&'static str> {
    let wanted = format!("&{name};");
    entities::ENTITIES
        .iter()
        .find(|e| e.entity == wanted)
        .map(|e| e.characters)
}

fn decode_references(text: &[u16]) -> Vec<u16> {
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        if text[i] == u('&')
            && let Some((length, name)) = reference_length(text, i)
        {
            let decoded: Option<String> = match name {
                Some(name) => decode_named(&name).map(str::to_string),
                None => {
                    let body = String::from_utf16_lossy(&text[i + 2..i + length - 1]);
                    let code = if let Some(hex) = body.strip_prefix(['x', 'X']) {
                        u32::from_str_radix(hex, 16)
                    } else {
                        body.parse::<u32>()
                    }
                    .unwrap_or(0);
                    let safe = if code == 0 || code > 0x10ffff || (0xd800..=0xdfff).contains(&code)
                    {
                        0xfffd
                    } else {
                        code
                    };
                    Some(char::from_u32(safe).unwrap_or('\u{fffd}').to_string())
                }
            };
            if let Some(decoded) = decoded {
                out.extend(decoded.encode_utf16());
                i += length;
                continue;
            }
        }
        out.push(text[i]);
        i += 1;
    }
    out
}

/// Where a comment, or anything the tokenizer reads as one, ends.
pub fn comment_end(text: &[u16], at_: usize) -> Option<usize> {
    if at(text, at_) != Some(u('<')) {
        return None;
    }
    if starts_with(text, at_, "<!--") {
        if starts_with(text, at_, "<!-->") {
            return Some(at_ + 5);
        }
        if starts_with(text, at_, "<!--->") {
            return Some(at_ + 6);
        }
        for k in at_ + 4..text.len() {
            if starts_with(text, k, "-->") {
                return Some(k + 3);
            }
            if starts_with(text, k, "--!>") {
                return Some(k + 4);
            }
        }
        return Some(text.len());
    }
    let next = at(text, at_ + 1)?;
    let bogus =
        next == u('!') || next == u('?') || (next == u('/') && !is_alpha(at(text, at_ + 2)));
    if !bogus {
        return None;
    }
    Some(index_of(text, u('>'), at_ + 2).map_or(text.len(), |close| close + 1))
}

/// JavaScript's `\s`.
pub fn js_space(c: u16) -> bool {
    matches!(c, 0x09..=0x0d | 0x20 | 0xa0 | 0x1680 | 0x2000..=0x200a | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000 | 0xfeff)
}

pub fn is_only_comment(value: &[u16]) -> bool {
    let mut rest = value;
    let mut any = false;
    loop {
        while rest.first().is_some_and(|c| js_space(*c)) {
            rest = &rest[1..];
        }
        if rest.is_empty() {
            return any;
        }
        let Some(cut) = comment_end(rest, 0) else {
            return false;
        };
        rest = &rest[cut.min(rest.len())..];
        any = true;
    }
}

/// One attribute from `*i`: its name (lowered) and its raw value (none when it has no `=`);
/// `None` for a quoted value that never closes, which leaves `*i` at the end of the node.
fn read_attribute(value: &[u16], i: &mut usize) -> Option<(Vec<u16>, Vec<u16>)> {
    let n = value.len();
    let mut attr = Vec::new();
    if value[*i] == u('=') {
        attr.push(value[*i]);
        *i += 1;
    }
    while *i < n
        && !is_space(Some(value[*i]))
        && value[*i] != u('/')
        && value[*i] != u('>')
        && value[*i] != u('=')
    {
        attr.push(lower(value[*i]));
        *i += 1;
    }
    let mut raw: Vec<u16> = Vec::new();
    let before = *i;
    while *i < n && is_space(Some(value[*i])) {
        *i += 1;
    }
    if at(value, *i) != Some(u('=')) {
        *i = before;
        return Some((attr, raw));
    }
    *i += 1;
    while *i < n && is_space(Some(value[*i])) {
        *i += 1;
    }
    let q = at(value, *i);
    if q == Some(u('"')) || q == Some(u('\'')) {
        *i += 1;
        let Some(close) = index_of(value, q.unwrap_or(0), *i) else {
            *i = n;
            return None;
        };
        raw = value[*i..close].to_vec();
        *i = close + 1;
    } else {
        while *i < n && !is_space(Some(value[*i])) && value[*i] != u('>') {
            raw.push(value[*i]);
            *i += 1;
        }
    }
    Some((attr, raw))
}

/// A tag's attributes up to its `>` (the first of each name kept), and whether the `>` came.
fn read_attributes(value: &[u16], i: &mut usize) -> (Vec<Attribute>, bool) {
    let n = value.len();
    let mut attributes: Vec<Attribute> = Vec::new();
    while *i < n {
        while *i < n && is_space(Some(value[*i])) {
            *i += 1;
        }
        if *i >= n {
            break;
        }
        let c = value[*i];
        if c == u('>') {
            *i += 1;
            return (attributes, true);
        }
        if c == u('/') {
            *i += 1;
            continue;
        }
        let Some((attr, raw)) = read_attribute(value, i) else {
            break;
        };
        if !attributes.iter().any(|a| a.name == attr) {
            attributes.push(Attribute {
                name: attr,
                value: decode_references(&raw),
            });
        }
    }
    (attributes, false)
}

/// The tags of one HTML node, read as the tokenizer this follows reads them.
pub fn tokenize(value: &[u16]) -> Read {
    let mut read = Read::default();
    let n = value.len();
    let mut i = 0;
    while i < n {
        if value[i] != u('<') {
            i += 1;
            continue;
        }
        if let Some(cut) = comment_end(value, i) {
            i = cut.max(i + 1);
            continue;
        }
        let is_end = at(value, i + 1) == Some(u('/'));
        let name_at = if is_end { i + 2 } else { i + 1 };
        if !is_alpha(at(value, name_at)) {
            i += 1;
            continue;
        }
        i = name_at;
        let mut name = Vec::new();
        while i < n && !is_space(Some(value[i])) && value[i] != u('/') && value[i] != u('>') {
            name.push(lower(value[i]));
            i += 1;
        }
        let (attributes, finished) = read_attributes(value, &mut i);
        if finished {
            if is_end {
                read.ends.push(name);
            } else {
                read.starts.push(StartTag { name, attributes });
            }
        }
    }
    read
}

impl StartTag {
    pub fn attribute(&self, name: &str) -> Option<&Attribute> {
        let wanted: Vec<u16> = name.encode_utf16().collect();
        self.attributes.iter().find(|a| a.name == wanted)
    }
    pub fn is(&self, name: &str) -> bool {
        self.name == name.encode_utf16().collect::<Vec<u16>>()
    }
}
