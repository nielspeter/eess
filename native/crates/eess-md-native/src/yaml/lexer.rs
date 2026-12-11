//! The `yaml` package's lexer (`parse/lexer.js`), for a whole input at once (`atEnd` is always
//! true, so the lexer never waits for more input). It yields the token sources the parser reads.
use super::cst::{DOCUMENT, FLOW_END, SCALAR, Src, Text};
use crate::num::{i64_of, usize_of};

/// The lexer's states. With the whole input at hand the lexer never waits for more, so the
/// package's resumable states (`line-start`, `quoted-scalar`, `block-scalar`, `plain-scalar`,
/// returned only by `setNext`) are never reached.
#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Stream,
    BlockStart,
    Doc,
    Flow,
}

const fn u(c: u8) -> u16 {
    c as u16
}

const SP: u16 = u(b' ');
const TAB: u16 = u(b'\t');
const LF: u16 = u(b'\n');
const CR: u16 = u(b'\r');

fn is(ch: Option<u16>, c: u8) -> bool {
    ch == Some(u(c))
}

/// `isEmpty`: end of input, space, newline, carriage return or tab.
fn is_empty(ch: Option<u16>) -> bool {
    matches!(ch, None | Some(SP | LF | CR | TAB))
}

fn is_hex(ch: Option<u16>) -> bool {
    ch.and_then(|c| u8::try_from(c).ok())
        .is_some_and(|c| c.is_ascii_hexdigit())
}

fn is_tag_char(c: u16) -> bool {
    u8::try_from(c).is_ok_and(|c| c.is_ascii_alphanumeric() || b"-#;/?:@&=+$_.!~*'()".contains(&c))
}

fn is_flow_indicator(ch: Option<u16>) -> bool {
    ch.and_then(|c| u8::try_from(c).ok())
        .is_some_and(|c| b",[]{}".contains(&c))
}

/// `isNotAnchorChar`.
fn is_not_anchor_char(ch: Option<u16>) -> bool {
    match ch {
        None => true,
        Some(c) => u8::try_from(c).is_ok_and(|c| b" ,[]{}\n\r\t".contains(&c)),
    }
}

/// The line from the lexer's position: its start and its end (exclusive, before any `\r\n`).
#[derive(Clone, Copy)]
struct Line {
    start: usize,
    end: usize,
}

impl Line {
    fn len(self) -> usize {
        self.end - self.start
    }
}

pub struct Lexer<'a> {
    text: &'a Text,
    block_scalar_indent: i64,
    block_scalar_keep: bool,
    flow_key: bool,
    flow_level: i64,
    indent_next: i64,
    indent_value: i64,
    line_end_pos: Option<i64>,
    pos: i64,
    out: Vec<Src>,
}

/// Every token source of `text`, in order.
pub fn lex(text: &Text) -> Vec<Src> {
    let mut lexer = Lexer {
        text,
        block_scalar_indent: -1,
        block_scalar_keep: false,
        flow_key: false,
        flow_level: 0,
        indent_next: 0,
        indent_value: 0,
        line_end_pos: None,
        pos: 0,
        out: Vec::new(),
    };
    let mut next = State::Stream;
    while lexer.has_chars(1) {
        next = lexer.parse_next(next);
    }
    lexer.out
}

impl Lexer<'_> {
    fn b(&self, i: i64) -> Option<u16> {
        self.text.at(i)
    }

    fn len(&self) -> i64 {
        i64_of(self.text.len())
    }

    fn at_line_end(&self) -> bool {
        let mut i = self.pos;
        let mut ch = self.b(i);
        while matches!(ch, Some(SP | TAB)) {
            i += 1;
            ch = self.b(i);
        }
        if ch.is_none() || is(ch, b'#') || ch == Some(LF) {
            return true;
        }
        if ch == Some(CR) {
            return self.b(i + 1) == Some(LF);
        }
        false
    }

    fn char_at(&self, n: i64) -> Option<u16> {
        self.b(self.pos + n)
    }

    /// `substr(at, 3)` is `---` or `...`.
    fn is_marker(&self, at: i64) -> bool {
        let three = [self.b(at), self.b(at + 1), self.b(at + 2)];
        three == [Some(u(b'-')); 3] || three == [Some(u(b'.')); 3]
    }

    fn continue_scalar(&self, offset: i64) -> i64 {
        let mut ch = self.b(offset);
        if self.indent_next > 0 {
            let mut indent = 0;
            while ch == Some(SP) {
                indent += 1;
                ch = self.b(indent + offset);
            }
            if ch == Some(CR) {
                let next = self.b(indent + offset + 1);
                if next == Some(LF) {
                    return offset + indent + 1;
                }
            }
            return if ch == Some(LF) || indent >= self.indent_next {
                offset + indent
            } else {
                -1
            };
        }
        if (is(ch, b'-') || is(ch, b'.')) && self.is_marker(offset) && is_empty(self.b(offset + 3))
        {
            return -1;
        }
        offset
    }

    fn get_line(&mut self) -> Line {
        let mut end = match self.line_end_pos {
            Some(end) if end == -1 || end >= self.pos => end,
            _ => {
                let end = self.text.index_of(LF, self.pos, self.text.len());
                self.line_end_pos = Some(end);
                end
            }
        };
        let start = usize::try_from(self.pos).unwrap_or(0).min(self.text.len());
        if end == -1 {
            return Line {
                start,
                end: self.text.len(),
            };
        }
        if self.b(end - 1) == Some(CR) {
            end -= 1;
        }
        // `substring(pos, end)` swaps its arguments when `end` is before `pos`.
        let end = usize::try_from(end).unwrap_or(0);
        Line {
            start: start.min(end),
            end: start.max(end),
        }
    }

    fn line_at(&self, line: Line, n: usize) -> Option<u16> {
        if n < line.len() {
            self.text.at(i64_of(line.start + n))
        } else {
            None
        }
    }

    fn has_chars(&self, n: i64) -> bool {
        self.pos + n <= self.len()
    }

    fn parse_next(&mut self, next: State) -> State {
        match next {
            State::Stream => self.parse_stream(),
            State::BlockStart => self.parse_block_start(),
            State::Doc => self.parse_document(),
            State::Flow => self.parse_flow_collection(),
        }
    }

    fn ctl(&mut self, c: u16) {
        self.out.push(Src::Ctl(c));
    }

    fn parse_stream(&mut self) -> State {
        let mut line = self.get_line();
        if self.line_at(line, 0) == Some(super::cst::BOM) {
            self.push_count(1);
            line.start += 1;
            line.end = line.end.max(line.start);
        }
        if is(self.line_at(line, 0), b'%') {
            let mut dir_end = i64_of(line.len());
            let mut cs = self.line_index_of(line, u(b'#'), 0);
            while cs != -1 {
                let ch = self.line_at_i(line, cs - 1);
                if ch == Some(SP) || ch == Some(TAB) {
                    dir_end = cs - 1;
                    break;
                }
                cs = self.line_index_of(line, u(b'#'), cs + 1);
            }
            loop {
                let ch = self.line_at_i(line, dir_end - 1);
                if ch == Some(SP) || ch == Some(TAB) {
                    dir_end -= 1;
                } else {
                    break;
                }
            }
            let n = self.push_count(dir_end) + self.push_spaces(true);
            self.push_count(i64_of(line.len()) - n);
            // The package calls `this.pushNewline()` here without `yield*`, which yields nothing:
            // the newline is read by the next `parseStream`.
            return State::Stream;
        }
        if self.at_line_end() {
            let sp = self.push_spaces(true);
            self.push_count(i64_of(line.len()) - sp);
            self.push_newline();
            return State::Stream;
        }
        self.ctl(DOCUMENT);
        self.parse_line_start()
    }

    fn line_at_i(&self, line: Line, n: i64) -> Option<u16> {
        usize::try_from(n).ok().and_then(|n| self.line_at(line, n))
    }

    fn line_index_of(&self, line: Line, ch: u16, from: i64) -> i64 {
        let found = self
            .text
            .index_of(ch, i64_of(line.start) + from.max(0), line.end);
        if found == -1 {
            -1
        } else {
            found - i64_of(line.start)
        }
    }

    fn parse_line_start(&mut self) -> State {
        let ch = self.char_at(0);
        if (is(ch, b'-') || is(ch, b'.')) && self.is_marker(self.pos) && is_empty(self.char_at(3)) {
            let dashes = is(ch, b'-');
            self.push_count(3);
            self.indent_value = 0;
            self.indent_next = 0;
            return if dashes { State::Doc } else { State::Stream };
        }
        self.indent_value = self.push_spaces(false);
        if self.indent_next > self.indent_value && !is_empty(self.char_at(1)) {
            self.indent_next = self.indent_value;
        }
        self.parse_block_start()
    }

    fn parse_block_start(&mut self) -> State {
        let ch0 = self.char_at(0);
        let ch1 = self.char_at(1);
        if (is(ch0, b'-') || is(ch0, b'?') || is(ch0, b':')) && is_empty(ch1) {
            let n = self.push_count(1) + self.push_spaces(true);
            self.indent_next = self.indent_value + 1;
            self.indent_value += n;
            return State::BlockStart;
        }
        State::Doc
    }

    fn parse_document(&mut self) -> State {
        self.push_spaces(true);
        let line = self.get_line();
        let mut n = self.push_indicators();
        let ch = self.line_at_i(line, n);
        match ch.and_then(|c| u8::try_from(c).ok()) {
            _ if ch.is_none() => {
                self.push_newline();
                self.parse_line_start()
            }
            Some(b'#') => {
                self.push_count(i64_of(line.len()) - n);
                self.push_newline();
                self.parse_line_start()
            }
            Some(b'{' | b'[') => {
                self.push_count(1);
                self.flow_key = false;
                self.flow_level = 1;
                State::Flow
            }
            Some(b'}' | b']') => {
                self.push_count(1);
                State::Doc
            }
            Some(b'*') => {
                self.push_until(is_not_anchor_char);
                State::Doc
            }
            Some(b'"' | b'\'') => self.parse_quoted_scalar(),
            Some(b'|' | b'>') => {
                n += self.parse_block_scalar_header();
                n += self.push_spaces(true);
                self.push_count(i64_of(line.len()) - n);
                self.push_newline();
                self.parse_block_scalar()
            }
            _ => self.parse_plain_scalar(),
        }
    }

    fn parse_flow_collection(&mut self) -> State {
        let mut indent: i64 = -1;
        loop {
            let nl = self.push_newline();
            let mut sp;
            if nl > 0 {
                sp = self.push_spaces(false);
                indent = sp;
                self.indent_value = sp;
            } else {
                sp = 0;
            }
            sp += self.push_spaces(true);
            if nl + sp <= 0 {
                break;
            }
        }
        let line = self.get_line();
        let l0 = self.line_at(line, 0);
        let at_marker =
            indent == 0 && (self.line_starts_with_marker(line)) && is_empty(self.line_at(line, 3));
        if (indent != -1 && indent < self.indent_next && !is(l0, b'#')) || at_marker {
            let at_flow_end_marker = indent == self.indent_next - 1
                && self.flow_level == 1
                && (is(l0, b']') || is(l0, b'}'));
            if !at_flow_end_marker {
                self.flow_level = 0;
                self.ctl(FLOW_END);
                return self.parse_line_start();
            }
        }
        let mut n: i64 = 0;
        while is(self.line_at_i(line, n), b',') {
            n += self.push_count(1);
            n += self.push_spaces(true);
            self.flow_key = false;
        }
        n += self.push_indicators();
        let ch = self.line_at_i(line, n);
        let Some(c) = ch else {
            return State::Flow;
        };
        match u8::try_from(c).unwrap_or(0) {
            b'#' => {
                self.push_count(i64_of(line.len()) - n);
                State::Flow
            }
            b'{' | b'[' => {
                self.push_count(1);
                self.flow_key = false;
                self.flow_level += 1;
                State::Flow
            }
            b'}' | b']' => {
                self.push_count(1);
                self.flow_key = true;
                self.flow_level -= 1;
                if self.flow_level != 0 {
                    State::Flow
                } else {
                    State::Doc
                }
            }
            b'*' => {
                self.push_until(is_not_anchor_char);
                State::Flow
            }
            b'"' | b'\'' => {
                self.flow_key = true;
                self.parse_quoted_scalar()
            }
            b':' => {
                let next = self.char_at(1);
                if self.flow_key || is_empty(next) || is(next, b',') {
                    self.flow_key = false;
                    self.push_count(1);
                    self.push_spaces(true);
                    return State::Flow;
                }
                self.flow_key = false;
                self.parse_plain_scalar()
            }
            _ => {
                self.flow_key = false;
                self.parse_plain_scalar()
            }
        }
    }

    fn line_starts_with_marker(&self, line: Line) -> bool {
        let three = [
            self.line_at(line, 0),
            self.line_at(line, 1),
            self.line_at(line, 2),
        ];
        three == [Some(u(b'-')); 3] || three == [Some(u(b'.')); 3]
    }

    fn parse_quoted_scalar(&mut self) -> State {
        let quote = self.char_at(0).unwrap_or(0);
        let all = self.text.len();
        let mut end = self.text.index_of(quote, self.pos + 1, all);
        if quote == u(b'\'') {
            while end != -1 && self.b(end + 1) == Some(u(b'\'')) {
                end = self.text.index_of(u(b'\''), end + 2, all);
            }
        } else {
            while end != -1 {
                let mut n = 0;
                while self.b(end - 1 - n) == Some(u(b'\\')) {
                    n += 1;
                }
                if n % 2 == 0 {
                    break;
                }
                end = self.text.index_of(u(b'"'), end + 1, all);
            }
        }
        // `qb = buffer.substring(0, end)`: `substring` reads -1 as 0.
        let qb = usize::try_from(end.max(0)).unwrap_or(0);
        let mut nl = self.text.index_of(LF, self.pos, qb);
        if nl != -1 {
            while nl != -1 {
                let cs = self.continue_scalar(nl + 1);
                if cs == -1 {
                    break;
                }
                nl = self.text.index_of(LF, cs, qb);
            }
            if nl != -1 {
                let cr = nl >= 1 && (nl - 1) < i64_of(qb) && self.b(nl - 1) == Some(CR);
                end = nl - if cr { 2 } else { 1 };
            }
        }
        if end == -1 {
            end = self.len();
        }
        self.push_to_index(end + 1, false);
        if self.flow_level != 0 {
            State::Flow
        } else {
            State::Doc
        }
    }

    fn parse_block_scalar_header(&mut self) -> i64 {
        self.block_scalar_indent = -1;
        self.block_scalar_keep = false;
        let mut i = self.pos;
        loop {
            i += 1;
            let ch = self.b(i);
            if is(ch, b'+') {
                self.block_scalar_keep = true;
            } else if let Some(d) = ch.filter(|&c| c > u(b'0') && c <= u(b'9')) {
                self.block_scalar_indent = i64::from(d - u(b'0')) - 1;
            } else if !is(ch, b'-') {
                break;
            }
        }
        self.push_until(|ch| is_empty(ch) || is(ch, b'#'))
    }

    fn parse_block_scalar(&mut self) -> State {
        let mut nl = self.pos - 1;
        let mut indent: i64 = 0;
        let mut i = self.pos;
        loop {
            let ch = self.b(i);
            match ch {
                None => break,
                Some(SP) => indent += 1,
                Some(LF) => {
                    nl = i;
                    indent = 0;
                }
                Some(CR) => {
                    if self.b(i + 1) != Some(LF) {
                        break;
                    }
                }
                Some(_) => break,
            }
            i += 1;
        }
        if indent >= self.indent_next {
            if self.block_scalar_indent == -1 {
                self.indent_next = indent;
            } else {
                self.indent_next = self.block_scalar_indent
                    + if self.indent_next == 0 {
                        1
                    } else {
                        self.indent_next
                    };
            }
            loop {
                let cs = self.continue_scalar(nl + 1);
                if cs == -1 {
                    break;
                }
                nl = self.text.index_of(LF, cs, self.text.len());
                if nl == -1 {
                    break;
                }
            }
            if nl == -1 {
                nl = self.len();
            }
        }
        // Trailing insufficiently indented tabs are invalid.
        let mut i = nl + 1;
        let mut ch = self.b(i);
        while ch == Some(SP) {
            i += 1;
            ch = self.b(i);
        }
        if ch == Some(TAB) {
            while matches!(ch, Some(TAB | SP | CR | LF)) {
                i += 1;
                ch = self.b(i);
            }
            nl = i - 1;
        } else if !self.block_scalar_keep {
            loop {
                let mut i = nl - 1;
                let mut ch = self.b(i);
                if ch == Some(CR) {
                    i -= 1;
                    ch = self.b(i);
                }
                let last_char = i;
                while ch == Some(SP) {
                    i -= 1;
                    ch = self.b(i);
                }
                if ch == Some(LF) && i >= self.pos && i + 1 + indent > last_char {
                    nl = i;
                } else {
                    break;
                }
            }
        }
        self.ctl(SCALAR);
        self.push_to_index(nl + 1, true);
        self.parse_line_start()
    }

    fn parse_plain_scalar(&mut self) -> State {
        let in_flow = self.flow_level > 0;
        let mut end = self.pos - 1;
        let mut i = self.pos - 1;
        loop {
            i += 1;
            let Some(mut ch) = self.b(i) else {
                break;
            };
            if ch == u(b':') {
                let next = self.b(i + 1);
                if is_empty(next) || (in_flow && is_flow_indicator(next)) {
                    break;
                }
                end = i;
            } else if is_empty(Some(ch)) {
                let mut next = self.b(i + 1);
                if ch == CR {
                    if next == Some(LF) {
                        i += 1;
                        ch = LF;
                        next = self.b(i + 1);
                    } else {
                        end = i;
                    }
                }
                if is(next, b'#') || (in_flow && is_flow_indicator(next)) {
                    break;
                }
                if ch == LF {
                    let cs = self.continue_scalar(i + 1);
                    if cs == -1 {
                        break;
                    }
                    i = i.max(cs - 2);
                }
            } else {
                if in_flow && is_flow_indicator(Some(ch)) {
                    break;
                }
                end = i;
            }
        }
        self.ctl(SCALAR);
        self.push_to_index(end + 1, true);
        if in_flow { State::Flow } else { State::Doc }
    }

    /// `pushCount(n)`: yields `substr(pos, n)` and advances by `n`.
    fn push_count(&mut self, n: i64) -> i64 {
        if n > 0 {
            let from = usize::try_from(self.pos).unwrap_or(0);
            let to = from.saturating_add(usize::try_from(n).unwrap_or(0));
            let from = from.min(self.text.len());
            self.out
                .push(Src::Slice(from, to.min(self.text.len()).max(from)));
            self.pos += n;
            return n;
        }
        0
    }

    fn push_to_index(&mut self, i: i64, allow_empty: bool) -> i64 {
        let len = i64_of(self.text.len());
        let from = self.pos.clamp(0, len);
        let to = i.clamp(0, len);
        // `slice(pos, i)`: empty when `i` is not past `pos`.
        if to > from {
            self.out.push(Src::Slice(usize_of(from), usize_of(to)));
            self.pos += to - from;
            return to - from;
        }
        if allow_empty {
            self.out.push(Src::Slice(usize_of(from), usize_of(from)));
        }
        0
    }

    fn push_indicators(&mut self) -> i64 {
        let mut n = 0;
        loop {
            let ch = self.char_at(0);
            if is(ch, b'!') {
                n += self.push_tag();
                n += self.push_spaces(true);
                continue;
            }
            if is(ch, b'&') {
                n += self.push_until(is_not_anchor_char);
                n += self.push_spaces(true);
                continue;
            }
            if is(ch, b'-') || is(ch, b'?') || is(ch, b':') {
                let in_flow = self.flow_level > 0;
                let ch1 = self.char_at(1);
                if is_empty(ch1) || (in_flow && is_flow_indicator(ch1)) {
                    if !in_flow {
                        self.indent_next = self.indent_value + 1;
                    } else if self.flow_key {
                        self.flow_key = false;
                    }
                    n += self.push_count(1);
                    n += self.push_spaces(true);
                    continue;
                }
            }
            break;
        }
        n
    }

    fn push_tag(&mut self) -> i64 {
        if is(self.char_at(1), b'<') {
            let mut i = self.pos + 2;
            let mut ch = self.b(i);
            while !is_empty(ch) && !is(ch, b'>') {
                i += 1;
                ch = self.b(i);
            }
            let to = if is(ch, b'>') { i + 1 } else { i };
            self.push_to_index(to, false)
        } else {
            let mut i = self.pos + 1;
            let mut ch = self.b(i);
            while let Some(c) = ch {
                if is_tag_char(c) {
                    i += 1;
                    ch = self.b(i);
                } else if c == u(b'%') && is_hex(self.b(i + 1)) && is_hex(self.b(i + 2)) {
                    i += 3;
                    ch = self.b(i);
                } else {
                    break;
                }
            }
            self.push_to_index(i, false)
        }
    }

    fn push_newline(&mut self) -> i64 {
        let ch = self.b(self.pos);
        if ch == Some(LF) {
            self.push_count(1)
        } else if ch == Some(CR) && self.char_at(1) == Some(LF) {
            self.push_count(2)
        } else {
            0
        }
    }

    fn push_spaces(&mut self, allow_tabs: bool) -> i64 {
        let mut i = self.pos;
        loop {
            let ch = self.b(i);
            if ch == Some(SP) || (allow_tabs && ch == Some(TAB)) {
                i += 1;
            } else {
                break;
            }
        }
        let n = i - self.pos;
        if n > 0 {
            self.out.push(Src::Slice(usize_of(self.pos), usize_of(i)));
            self.pos = i;
        }
        n
    }

    fn push_until(&mut self, test: impl Fn(Option<u16>) -> bool) -> i64 {
        let mut i = self.pos;
        let mut ch = self.b(i);
        while !test(ch) {
            i += 1;
            ch = self.b(i);
        }
        self.push_to_index(i, false)
    }
}
