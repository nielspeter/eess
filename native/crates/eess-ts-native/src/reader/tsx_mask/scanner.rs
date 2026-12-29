//! TypeScript's scanner (`createScanner` in `compiler/scanner.ts`, TypeScript 5.9), as far as the
//! TSX parse `maskTsLiterals` reads a file by needs it: where every token starts and ends, which
//! tokens are literals, and the parser's rescans (a regular expression, a template's continuation,
//! JSX text, names and attribute values). Offsets are the text's bytes; TypeScript counts UTF-16
//! code units, which name the same characters.
use oxc_syntax::identifier::{is_identifier_part, is_identifier_start};

/// A `SyntaxKind` of a token, numbered as TypeScript numbers it (the ranges of keywords matter).
pub(super) type Kind = u16;

pub(super) const UNKNOWN: Kind = 0;
pub(super) const EOF: Kind = 1;
pub(super) const CONFLICT_MARKER: Kind = 7;
pub(super) const NON_TEXT_FILE_MARKER: Kind = 8;
pub(super) const NUMERIC: Kind = 9;
pub(super) const BIGINT: Kind = 10;
pub(super) const STRING: Kind = 11;
pub(super) const JSX_TEXT: Kind = 12;
pub(super) const JSX_TEXT_WHITE: Kind = 13;
pub(super) const REGEX: Kind = 14;
pub(super) const NO_SUBSTITUTION_TEMPLATE: Kind = 15;
pub(super) const TEMPLATE_HEAD: Kind = 16;
pub(super) const TEMPLATE_MIDDLE: Kind = 17;
pub(super) const TEMPLATE_TAIL: Kind = 18;
pub(super) const OPEN_BRACE: Kind = 19;
pub(super) const CLOSE_BRACE: Kind = 20;
pub(super) const OPEN_PAREN: Kind = 21;
pub(super) const CLOSE_PAREN: Kind = 22;
pub(super) const OPEN_BRACKET: Kind = 23;
pub(super) const CLOSE_BRACKET: Kind = 24;
pub(super) const DOT: Kind = 25;
pub(super) const DOT_DOT_DOT: Kind = 26;
pub(super) const SEMICOLON: Kind = 27;
pub(super) const COMMA: Kind = 28;
pub(super) const QUESTION_DOT: Kind = 29;
pub(super) const LESS_THAN: Kind = 30;
pub(super) const LESS_THAN_SLASH: Kind = 31;
pub(super) const GREATER_THAN: Kind = 32;
pub(super) const LESS_THAN_EQUALS: Kind = 33;
pub(super) const GREATER_THAN_EQUALS: Kind = 34;
pub(super) const EQUALS_EQUALS: Kind = 35;
pub(super) const EXCLAMATION_EQUALS: Kind = 36;
pub(super) const EQUALS_EQUALS_EQUALS: Kind = 37;
pub(super) const EXCLAMATION_EQUALS_EQUALS: Kind = 38;
pub(super) const ARROW: Kind = 39;
pub(super) const PLUS: Kind = 40;
pub(super) const MINUS: Kind = 41;
pub(super) const ASTERISK: Kind = 42;
pub(super) const ASTERISK_ASTERISK: Kind = 43;
pub(super) const SLASH: Kind = 44;
pub(super) const PERCENT: Kind = 45;
pub(super) const PLUS_PLUS: Kind = 46;
pub(super) const MINUS_MINUS: Kind = 47;
pub(super) const LESS_THAN_LESS_THAN: Kind = 48;
pub(super) const GREATER_THAN_GREATER_THAN: Kind = 49;
pub(super) const GREATER_THAN_GREATER_THAN_GREATER_THAN: Kind = 50;
pub(super) const AMPERSAND: Kind = 51;
pub(super) const BAR: Kind = 52;
pub(super) const CARET: Kind = 53;
pub(super) const EXCLAMATION: Kind = 54;
pub(super) const TILDE: Kind = 55;
pub(super) const AMPERSAND_AMPERSAND: Kind = 56;
pub(super) const BAR_BAR: Kind = 57;
pub(super) const QUESTION: Kind = 58;
pub(super) const COLON: Kind = 59;
pub(super) const AT: Kind = 60;
pub(super) const QUESTION_QUESTION: Kind = 61;
pub(super) const EQUALS: Kind = 64;
pub(super) const ASTERISK_EQUALS: Kind = 67;
pub(super) const SLASH_EQUALS: Kind = 69;
pub(super) const GREATER_THAN_GREATER_THAN_EQUALS: Kind = 72;
pub(super) const GREATER_THAN_GREATER_THAN_GREATER_THAN_EQUALS: Kind = 73;
pub(super) const LAST_ASSIGNMENT: Kind = 79;
pub(super) const IDENTIFIER: Kind = 80;
pub(super) const PRIVATE_IDENTIFIER: Kind = 81;
pub(super) const BREAK: Kind = 83;
pub(super) const CASE: Kind = 84;
pub(super) const CATCH: Kind = 85;
pub(super) const CLASS: Kind = 86;
pub(super) const CONST: Kind = 87;
pub(super) const CONTINUE: Kind = 88;
pub(super) const DEBUGGER: Kind = 89;
pub(super) const DEFAULT: Kind = 90;
pub(super) const DELETE: Kind = 91;
pub(super) const DO: Kind = 92;
pub(super) const ELSE: Kind = 93;
pub(super) const ENUM: Kind = 94;
pub(super) const EXPORT: Kind = 95;
pub(super) const EXTENDS: Kind = 96;
pub(super) const FALSE: Kind = 97;
pub(super) const FINALLY: Kind = 98;
pub(super) const FOR: Kind = 99;
pub(super) const FUNCTION: Kind = 100;
pub(super) const IF: Kind = 101;
pub(super) const IMPORT: Kind = 102;
pub(super) const IN: Kind = 103;
pub(super) const INSTANCE_OF: Kind = 104;
pub(super) const NEW: Kind = 105;
pub(super) const NULL: Kind = 106;
pub(super) const RETURN: Kind = 107;
pub(super) const SUPER: Kind = 108;
pub(super) const SWITCH: Kind = 109;
pub(super) const THIS: Kind = 110;
pub(super) const THROW: Kind = 111;
pub(super) const TRUE: Kind = 112;
pub(super) const TRY: Kind = 113;
pub(super) const TYPE_OF: Kind = 114;
pub(super) const VAR: Kind = 115;
pub(super) const VOID: Kind = 116;
pub(super) const WHILE: Kind = 117;
pub(super) const WITH: Kind = 118;
pub(super) const LAST_RESERVED_WORD: Kind = 118;
pub(super) const IMPLEMENTS: Kind = 119;
pub(super) const INTERFACE: Kind = 120;
pub(super) const LET: Kind = 121;
pub(super) const PRIVATE: Kind = 123;
pub(super) const PROTECTED: Kind = 124;
pub(super) const PUBLIC: Kind = 125;
pub(super) const STATIC: Kind = 126;
pub(super) const YIELD: Kind = 127;
pub(super) const ABSTRACT: Kind = 128;
pub(super) const ACCESSOR: Kind = 129;
pub(super) const AS: Kind = 130;
pub(super) const ASSERTS: Kind = 131;
pub(super) const ASSERT: Kind = 132;
pub(super) const ANY: Kind = 133;
pub(super) const ASYNC: Kind = 134;
pub(super) const AWAIT: Kind = 135;
pub(super) const BOOLEAN: Kind = 136;
pub(super) const CONSTRUCTOR: Kind = 137;
pub(super) const DECLARE: Kind = 138;
pub(super) const GET: Kind = 139;
pub(super) const INFER: Kind = 140;
pub(super) const INTRINSIC: Kind = 141;
pub(super) const IS: Kind = 142;
pub(super) const KEY_OF: Kind = 143;
pub(super) const MODULE: Kind = 144;
pub(super) const NAMESPACE: Kind = 145;
pub(super) const NEVER: Kind = 146;
pub(super) const OUT: Kind = 147;
pub(super) const READONLY: Kind = 148;
pub(super) const REQUIRE: Kind = 149;
pub(super) const NUMBER: Kind = 150;
pub(super) const OBJECT: Kind = 151;
pub(super) const SATISFIES: Kind = 152;
pub(super) const SET: Kind = 153;
pub(super) const STRING_KEYWORD: Kind = 154;
pub(super) const SYMBOL: Kind = 155;
pub(super) const TYPE: Kind = 156;
pub(super) const UNDEFINED: Kind = 157;
pub(super) const UNIQUE: Kind = 158;
pub(super) const UNKNOWN_KEYWORD: Kind = 159;
pub(super) const USING: Kind = 160;
pub(super) const FROM: Kind = 161;
pub(super) const GLOBAL: Kind = 162;
pub(super) const BIGINT_KEYWORD: Kind = 163;
pub(super) const OVERRIDE: Kind = 164;
pub(super) const OF: Kind = 165;
pub(super) const DEFER: Kind = 166;

/// `textToKeywordObj`, from `break` (83) to `defer` (166) in order.
const KEYWORDS: [&str; 84] = [
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "import",
    "in",
    "instanceof",
    "new",
    "null",
    "return",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
    "implements",
    "interface",
    "let",
    "package",
    "private",
    "protected",
    "public",
    "static",
    "yield",
    "abstract",
    "accessor",
    "as",
    "asserts",
    "assert",
    "any",
    "async",
    "await",
    "boolean",
    "constructor",
    "declare",
    "get",
    "infer",
    "intrinsic",
    "is",
    "keyof",
    "module",
    "namespace",
    "never",
    "out",
    "readonly",
    "require",
    "number",
    "object",
    "satisfies",
    "set",
    "string",
    "symbol",
    "type",
    "undefined",
    "unique",
    "unknown",
    "using",
    "from",
    "global",
    "bigint",
    "override",
    "of",
    "defer",
];

/// The text of a token TypeScript expects and finds missing, as written for oxc to read; `None`
/// for an opening bracket (what it opens is not read either) and what has no one text.
pub(super) fn kind_text(kind: Kind) -> Option<String> {
    let text = match kind {
        CLOSE_BRACE => "}",
        CLOSE_PAREN => ")",
        CLOSE_BRACKET => "]",
        DOT => ".",
        SEMICOLON => ";",
        COMMA => ",",
        GREATER_THAN => ">",
        ARROW => "=>",
        QUESTION => "?",
        COLON => ":",
        EQUALS => "=",
        _ if keyword(kind) => {
            let index = usize::from(kind - BREAK);
            return KEYWORDS.get(index).map(|word| format!(" {word} "));
        }
        _ => return None,
    };
    Some(text.to_string())
}

/// `tokenIsIdentifierOrKeyword`.
pub(super) fn identifier_or_keyword(kind: Kind) -> bool {
    kind >= IDENTIFIER
}

/// `isKeyword`.
pub(super) fn keyword(kind: Kind) -> bool {
    (BREAK..=DEFER).contains(&kind)
}

/// Token flags.
const PRECEDING_LINE_BREAK: u8 = 1;
const UNTERMINATED: u8 = 2;

/// `isLineBreak`.
pub(super) fn line_break(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// `isWhiteSpaceSingleLine`.
pub(super) fn white_space(c: char) -> bool {
    matches!(
        c,
        ' ' | '\t' | '\u{b}' | '\u{c}' | '\u{a0}' | '\u{85}' | '\u{1680}' | '\u{2000}'
            ..='\u{200b}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'
    )
}

fn identifier_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '$' || c == '_' || (!c.is_ascii() && is_identifier_start(c))
}

fn identifier_part(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '$' || c == '_' || (!c.is_ascii() && is_identifier_part(c))
}

/// Where a scan stands: what a lookahead restores.
#[derive(Clone, Copy)]
pub(super) struct State {
    pos: usize,
    full_start: usize,
    start: usize,
    token: Kind,
    flags: u8,
}

pub(super) struct Scanner<'t> {
    text: &'t str,
    bytes: &'t [u8],
    pos: usize,
    full_start: usize,
    start: usize,
    token: Kind,
    flags: u8,
    /// Where the scanner reported an error since the parser last took them.
    pub(super) errors: Vec<usize>,
    /// The JSX variant: `</` is one token (a TSX file), not two (a `.json` file).
    pub(super) jsx: bool,
    /// How often `setSkipJsDocLeadingAsterisks(true)` was asked and not taken back: a line's leading
    /// `*` is trivia.
    pub(super) skip_asterisks: u32,
    /// A comment was passed over.
    pub(super) skipped_comment: bool,
}

impl<'t> Scanner<'t> {
    pub(super) fn new(text: &'t str) -> Self {
        Scanner {
            text,
            bytes: text.as_bytes(),
            pos: 0,
            full_start: 0,
            start: 0,
            token: UNKNOWN,
            flags: 0,
            errors: Vec::new(),
            jsx: true,
            skip_asterisks: 0,
            skipped_comment: false,
        }
    }

    pub(super) fn state(&self) -> State {
        State {
            pos: self.pos,
            full_start: self.full_start,
            start: self.start,
            token: self.token,
            flags: self.flags,
        }
    }

    pub(super) fn restore(&mut self, state: State) {
        self.pos = state.pos;
        self.full_start = state.full_start;
        self.start = state.start;
        self.token = state.token;
        self.flags = state.flags;
    }

    /// `getTokenFullStart`: where the scan of the current token began, its leading trivia included.
    pub(super) fn full_start(&self) -> usize {
        self.full_start
    }

    /// `getTokenStart`.
    pub(super) fn start(&self) -> usize {
        self.start
    }

    /// `getTokenEnd`.
    pub(super) fn end(&self) -> usize {
        self.pos
    }

    pub(super) fn text(&self) -> &'t str {
        self.text
    }

    /// The current token's text.
    pub(super) fn token_text(&self) -> &'t str {
        self.text.get(self.start..self.pos).unwrap_or("")
    }

    pub(super) fn preceding_line_break(&self) -> bool {
        self.flags & PRECEDING_LINE_BREAK != 0
    }

    pub(super) fn unterminated(&self) -> bool {
        self.flags & UNTERMINATED != 0
    }

    /// The byte at `at`, or `0` past the end (no character compared against).
    fn byte(&self, at: usize) -> u8 {
        self.bytes.get(at).copied().unwrap_or(0)
    }

    fn char_at(&self, at: usize) -> Option<char> {
        self.text.get(at..).and_then(|rest| rest.chars().next())
    }

    fn error(&mut self, at: usize) {
        self.errors.push(at);
    }

    /// `scan()`.
    pub(super) fn scan(&mut self) -> Kind {
        self.full_start = self.pos;
        self.flags = 0;
        let mut skipped_asterisk = self.skip_asterisks == 0;
        loop {
            self.start = self.pos;
            let Some(c) = self.char_at(self.pos) else {
                self.token = EOF;
                return EOF;
            };
            if self.pos == 0 && self.text.starts_with("#!") {
                self.pos = self.text.find(line_break).unwrap_or(self.text.len());
                continue;
            }
            if c == '\n' || c == '\r' {
                self.flags |= PRECEDING_LINE_BREAK;
                self.pos += 1;
                continue;
            }
            if white_space(c) {
                self.pos += c.len_utf8();
                continue;
            }
            if let Some(token) = self.scan_token(c) {
                if token == ASTERISK && !skipped_asterisk && self.preceding_line_break() {
                    skipped_asterisk = true;
                    continue;
                }
                self.token = token;
                return token;
            }
            self.skipped_comment |= c == '/';
        }
    }

    /// One token at `self.pos` (its first character `c`), or `None` for trivia skipped.
    fn scan_token(&mut self, c: char) -> Option<Kind> {
        if c.is_ascii() {
            return self.scan_ascii(c);
        }
        if c == '\u{fffd}' {
            self.error(self.pos);
            self.pos = self.text.len();
            return Some(NON_TEXT_FILE_MARKER);
        }
        if identifier_start(c) {
            return Some(self.scan_identifier());
        }
        if line_break(c) {
            self.flags |= PRECEDING_LINE_BREAK;
            self.pos += c.len_utf8();
            return None;
        }
        self.error(self.pos);
        self.pos += c.len_utf8();
        Some(UNKNOWN)
    }

    /// Advances over `length` bytes, giving `kind`.
    fn take(&mut self, length: usize, kind: Kind) -> Option<Kind> {
        self.pos += length;
        Some(kind)
    }

    /// The operator at `self.pos`: the longest of `forms` (each its text and kind) that matches.
    fn operator(&mut self, forms: &[(&str, Kind)]) -> Option<Kind> {
        let rest = &self.bytes[self.pos..];
        let (text, kind) = forms
            .iter()
            .find(|(text, _)| rest.starts_with(text.as_bytes()))
            .copied()?;
        self.take(text.len(), kind)
    }

    fn scan_ascii(&mut self, c: char) -> Option<Kind> {
        let next = self.byte(self.pos + 1);
        match c {
            '"' | '\'' => Some(self.scan_string(false)),
            '`' => Some(self.scan_template()),
            '/' if next == b'/' => {
                self.pos = self.text[self.pos..]
                    .find(line_break)
                    .map_or(self.text.len(), |n| self.pos + n);
                None
            }
            '/' if next == b'*' => {
                self.skip_block_comment();
                None
            }
            '0'..='9' => Some(self.scan_number_at()),
            '.' if next.is_ascii_digit() => Some(self.scan_number()),
            '<' | '=' | '>' | '|' if self.conflict_marker(self.pos) => {
                self.error(self.pos);
                self.pos = self.skip_conflict_marker(self.pos);
                None
            }
            '\\' => Some(self.scan_escaped_identifier()),
            '#' => Some(self.scan_hash()),
            c if identifier_start(c) => Some(self.scan_identifier()),
            _ => self.scan_punctuation(c),
        }
    }

    fn scan_punctuation(&mut self, c: char) -> Option<Kind> {
        match c {
            '!' => self.operator(&[
                ("!==", EXCLAMATION_EQUALS_EQUALS),
                ("!=", EXCLAMATION_EQUALS),
                ("!", EXCLAMATION),
            ]),
            '%' => self.operator(&[("%=", 70), ("%", PERCENT)]),
            '&' => self.operator(&[
                ("&&=", 77),
                ("&&", AMPERSAND_AMPERSAND),
                ("&=", 74),
                ("&", AMPERSAND),
            ]),
            '(' => self.take(1, OPEN_PAREN),
            ')' => self.take(1, CLOSE_PAREN),
            '*' => self.operator(&[
                ("*=", ASTERISK_EQUALS),
                ("**=", 68),
                ("**", ASTERISK_ASTERISK),
                ("*", ASTERISK),
            ]),
            '+' => self.operator(&[("++", PLUS_PLUS), ("+=", 65), ("+", PLUS)]),
            ',' => self.take(1, COMMA),
            '-' => self.operator(&[("--", MINUS_MINUS), ("-=", 66), ("-", MINUS)]),
            '.' => self.operator(&[("...", DOT_DOT_DOT), (".", DOT)]),
            '/' => self.operator(&[("/=", SLASH_EQUALS), ("/", SLASH)]),
            ':' => self.take(1, COLON),
            ';' => self.take(1, SEMICOLON),
            '<' => self.scan_less_than(),
            '=' => self.operator(&[
                ("===", EQUALS_EQUALS_EQUALS),
                ("==", EQUALS_EQUALS),
                ("=>", ARROW),
                ("=", EQUALS),
            ]),
            '>' => self.take(1, GREATER_THAN),
            '?' => self.scan_question(),
            '[' => self.take(1, OPEN_BRACKET),
            ']' => self.take(1, CLOSE_BRACKET),
            '^' => self.operator(&[("^=", 79), ("^", CARET)]),
            '{' => self.take(1, OPEN_BRACE),
            '|' => self.operator(&[("||=", 76), ("||", BAR_BAR), ("|=", 75), ("|", BAR)]),
            '}' => self.take(1, CLOSE_BRACE),
            '~' => self.take(1, TILDE),
            '@' => self.take(1, AT),
            _ => {
                self.error(self.pos);
                self.take(1, UNKNOWN)
            }
        }
    }

    fn scan_less_than(&mut self) -> Option<Kind> {
        let (next, third) = (self.byte(self.pos + 1), self.byte(self.pos + 2));
        match next {
            b'<' if third == b'=' => self.take(3, 71),
            b'<' => self.take(2, LESS_THAN_LESS_THAN),
            b'=' => self.take(2, LESS_THAN_EQUALS),
            b'/' if third != b'*' && self.jsx => self.take(2, LESS_THAN_SLASH),
            _ => self.take(1, LESS_THAN),
        }
    }

    fn scan_question(&mut self) -> Option<Kind> {
        let (next, third) = (self.byte(self.pos + 1), self.byte(self.pos + 2));
        match next {
            b'.' if !third.is_ascii_digit() => self.take(2, QUESTION_DOT),
            b'?' if third == b'=' => self.take(3, 78),
            b'?' => self.take(2, QUESTION_QUESTION),
            _ => self.take(1, QUESTION),
        }
    }

    fn skip_block_comment(&mut self) {
        let from = self.pos + 2;
        match self.text[from..].find("*/") {
            Some(n) => {
                if self.text[from..from + n].contains(line_break) {
                    self.flags |= PRECEDING_LINE_BREAK;
                }
                self.pos = from + n + 2;
            }
            None => {
                if self.text[from..].contains(line_break) {
                    self.flags |= PRECEDING_LINE_BREAK;
                }
                self.pos = self.text.len();
                self.error(self.pos);
            }
        }
    }

    /// `isConflictMarkerTrivia`.
    fn conflict_marker(&self, at: usize) -> bool {
        let line_start = at == 0 || self.text[..at].chars().next_back().is_some_and(line_break);
        if !line_start || at + 7 >= self.bytes.len() {
            return false;
        }
        let c = self.bytes[at];
        self.bytes[at..at + 7].iter().all(|&b| b == c) && (c == b'=' || self.bytes[at + 7] == b' ')
    }

    /// `scanConflictMarkerTrivia`.
    fn skip_conflict_marker(&self, mut at: usize) -> usize {
        let c = self.bytes[at];
        if c == b'<' || c == b'>' {
            return self.text[at..]
                .find(line_break)
                .map_or(self.text.len(), |n| at + n);
        }
        while at < self.bytes.len() {
            let b = self.bytes[at];
            if (b == b'=' || b == b'>') && b != c && self.conflict_marker(at) {
                break;
            }
            at += 1;
        }
        at
    }

    /// Past the escape at `self.pos` (a backslash): one character, and a line feed after a carriage
    /// return. What else an escape reads (digits, `{…}`) holds no quote or line break.
    fn skip_escape(&mut self) {
        self.pos += 1;
        if let Some(c) = self.char_at(self.pos) {
            self.pos += c.len_utf8();
            if c == '\r' && self.byte(self.pos) == b'\n' {
                self.pos += 1;
            }
        }
    }

    /// `scanString`: to the closing quote; at a line break (outside a JSX attribute), or the end,
    /// unterminated.
    fn scan_string(&mut self, jsx_attribute: bool) -> Kind {
        let quote = self.bytes[self.pos];
        self.pos += 1;
        loop {
            let Some(c) = self.char_at(self.pos) else {
                self.flags |= UNTERMINATED;
                self.error(self.pos);
                break;
            };
            if c == char::from(quote) {
                self.pos += 1;
                break;
            }
            if c == '\\' && !jsx_attribute {
                self.skip_escape();
                continue;
            }
            if (c == '\n' || c == '\r') && !jsx_attribute {
                self.flags |= UNTERMINATED;
                self.error(self.pos);
                break;
            }
            self.pos += c.len_utf8();
        }
        STRING
    }

    /// `scanTemplateAndSetTokenValue`, at a backtick or (a template's continuation) a `}`.
    fn scan_template(&mut self) -> Kind {
        let backtick = self.bytes[self.pos] == b'`';
        self.pos += 1;
        loop {
            let Some(c) = self.char_at(self.pos) else {
                self.flags |= UNTERMINATED;
                self.error(self.pos);
                return if backtick {
                    NO_SUBSTITUTION_TEMPLATE
                } else {
                    TEMPLATE_TAIL
                };
            };
            match c {
                '`' => {
                    self.pos += 1;
                    return if backtick {
                        NO_SUBSTITUTION_TEMPLATE
                    } else {
                        TEMPLATE_TAIL
                    };
                }
                '$' if self.byte(self.pos + 1) == b'{' => {
                    self.pos += 2;
                    return if backtick {
                        TEMPLATE_HEAD
                    } else {
                        TEMPLATE_MIDDLE
                    };
                }
                '\\' => self.skip_escape(),
                c => self.pos += c.len_utf8(),
            }
        }
    }

    /// A number starting with a digit: `0x`, `0b`, `0o` forms, else [`Scanner::scan_number`].
    fn scan_number_at(&mut self) -> Kind {
        let next = self.byte(self.pos + 1).to_ascii_lowercase();
        if self.byte(self.pos) == b'0' && self.pos + 2 < self.bytes.len() {
            let base = match next {
                b'x' => 16,
                b'b' => 2,
                b'o' => 8,
                _ => 0,
            };
            if base != 0 {
                self.pos += 2;
                self.scan_radix_digits(base);
                return self.big_int_suffix();
            }
        }
        self.scan_number()
    }

    /// The digits of a hexadecimal, binary or octal literal, with separators.
    fn scan_radix_digits(&mut self, base: u32) {
        while let Some(c) = self.char_at(self.pos) {
            if c == '_' || c.is_digit(base) {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    /// `checkBigIntSuffix`.
    fn big_int_suffix(&mut self) -> Kind {
        if self.byte(self.pos) == b'n' {
            self.pos += 1;
            return BIGINT;
        }
        NUMERIC
    }

    /// `scanNumberFragment`: digits and separators.
    fn digits(&mut self) -> usize {
        let from = self.pos;
        while matches!(self.byte(self.pos), b'0'..=b'9' | b'_') {
            self.pos += 1;
        }
        self.pos - from
    }

    /// `scanNumber`.
    fn scan_number(&mut self) -> Kind {
        let mut leading_zero = false;
        if self.byte(self.pos) == b'0' && self.byte(self.pos + 1) != b'_' {
            self.pos += 1;
            let from = self.pos;
            while self.byte(self.pos).is_ascii_digit() {
                self.pos += 1;
            }
            let octal = self.bytes[from..self.pos]
                .iter()
                .all(|b| (b'0'..=b'7').contains(b));
            if !octal {
                leading_zero = true;
            } else if self.pos > from {
                return NUMERIC;
            }
        } else {
            self.digits();
        }
        let mut decimal = false;
        if self.byte(self.pos) == b'.' {
            self.pos += 1;
            self.digits();
            decimal = true;
        }
        let mut scientific = false;
        if matches!(self.byte(self.pos), b'e' | b'E') {
            self.pos += 1;
            scientific = true;
            if matches!(self.byte(self.pos), b'+' | b'-') {
                self.pos += 1;
            }
            if self.digits() == 0 {
                self.error(self.pos);
            }
        }
        if leading_zero {
            return NUMERIC;
        }
        if decimal || scientific {
            self.identifier_after_number();
            return NUMERIC;
        }
        let kind = self.big_int_suffix();
        self.identifier_after_number();
        kind
    }

    /// `checkForIdentifierStartAfterNumericLiteral`: an identifier right after a number is the next
    /// token (an error), but a lone `n` is read into it.
    fn identifier_after_number(&mut self) {
        if !self.char_at(self.pos).is_some_and(identifier_start) {
            return;
        }
        let at = self.pos;
        self.identifier_parts();
        self.error(at);
        if !(self.pos == at + 1 && self.bytes[at] == b'n') {
            self.pos = at;
        }
    }

    /// `\u` and four hexadecimal digits, or `\u{…}`, at `at`: the character and its length.
    fn unicode_escape(&self, at: usize) -> Option<(char, usize)> {
        let rest = self.text.get(at..)?;
        let digits = rest.strip_prefix("\\u")?;
        if let Some(braced) = digits.strip_prefix('{') {
            let close = braced.find('}')?;
            let value = u32::from_str_radix(&braced[..close], 16).ok()?;
            return Some((char::from_u32(value)?, 3 + close + 1));
        }
        let hex = digits.get(..4)?;
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let value = u32::from_str_radix(hex, 16).ok()?;
        Some((char::from_u32(value)?, 6))
    }

    /// `scanIdentifierParts`: the rest of a name, its escapes read.
    fn identifier_parts(&mut self) {
        while let Some(c) = self.char_at(self.pos) {
            if identifier_part(c) {
                self.pos += c.len_utf8();
            } else if c == '\\'
                && let Some((cooked, length)) = self.unicode_escape(self.pos)
                && identifier_part(cooked)
            {
                self.pos += length;
            } else {
                break;
            }
        }
    }

    /// `getIdentifierToken` of the name from `self.start`.
    fn identifier_kind(&self) -> Kind {
        let raw = &self.text[self.start..self.pos];
        let cooked;
        let name = if raw.contains('\\') {
            cooked = self.cook(raw);
            cooked.as_str()
        } else {
            raw
        };
        if (2..=12).contains(&name.len()) && name.starts_with(|c: char| c.is_ascii_lowercase()) {
            for (keyword, kind) in KEYWORDS.iter().zip(BREAK..) {
                if *keyword == name {
                    return kind;
                }
            }
        }
        IDENTIFIER
    }

    /// A name with its escapes read.
    fn cook(&self, raw: &str) -> String {
        let mut out = String::new();
        let mut at = 0;
        while at < raw.len() {
            if let Some((c, length)) = self.unicode_escape(self.start + at) {
                out.push(c);
                at += length;
            } else if let Some(c) = raw[at..].chars().next() {
                out.push(c);
                at += c.len_utf8();
            } else {
                break;
            }
        }
        out
    }

    fn scan_identifier(&mut self) -> Kind {
        self.identifier_parts();
        self.identifier_kind()
    }

    /// A backslash first: an escaped name, or an unknown character.
    fn scan_escaped_identifier(&mut self) -> Kind {
        if let Some((c, length)) = self.unicode_escape(self.pos)
            && identifier_start(c)
        {
            self.pos += length;
            return self.scan_identifier();
        }
        self.error(self.pos);
        self.pos += 1;
        UNKNOWN
    }

    /// `#`: a private name, or `#!` (not at the start) an unknown character.
    fn scan_hash(&mut self) -> Kind {
        if self.pos != 0 && self.byte(self.pos + 1) == b'!' {
            self.error(self.pos);
            self.pos += 1;
            return UNKNOWN;
        }
        if let Some((c, length)) = self.unicode_escape(self.pos + 1)
            && identifier_start(c)
        {
            self.pos += 1 + length;
            self.identifier_parts();
            return PRIVATE_IDENTIFIER;
        }
        self.pos += 1;
        if self.char_at(self.pos).is_some_and(identifier_start) {
            self.identifier_parts();
        } else {
            self.error(self.pos);
        }
        PRIVATE_IDENTIFIER
    }

    /// `reScanGreaterToken`.
    pub(super) fn rescan_greater(&mut self) -> Kind {
        if self.token == GREATER_THAN {
            let kind = match (
                self.byte(self.pos),
                self.byte(self.pos + 1),
                self.byte(self.pos + 2),
            ) {
                (b'>', b'>', b'=') => Some((3, GREATER_THAN_GREATER_THAN_GREATER_THAN_EQUALS)),
                (b'>', b'>', _) => Some((2, GREATER_THAN_GREATER_THAN_GREATER_THAN)),
                (b'>', b'=', _) => Some((2, GREATER_THAN_GREATER_THAN_EQUALS)),
                (b'>', _, _) => Some((1, GREATER_THAN_GREATER_THAN)),
                (b'=', _, _) => Some((1, GREATER_THAN_EQUALS)),
                _ => None,
            };
            if let Some((length, kind)) = kind {
                self.pos += length;
                self.token = kind;
            }
        }
        self.token
    }

    /// `reScanLessThanToken`: `<<` as `<`.
    pub(super) fn rescan_less_than(&mut self) -> Kind {
        if self.token == LESS_THAN_LESS_THAN {
            self.pos = self.start + 1;
            self.token = LESS_THAN;
        }
        self.token
    }

    /// `reScanAsteriskEqualsToken`: `*=` as `=` after a `*`.
    pub(super) fn rescan_asterisk_equals(&mut self) -> Kind {
        self.pos = self.start + 1;
        self.token = EQUALS;
        self.token
    }

    /// `reScanQuestionToken`: `??` as `?`.
    pub(super) fn rescan_question(&mut self) -> Kind {
        self.pos = self.start + 1;
        self.token = QUESTION;
        self.token
    }

    /// `reScanTemplateToken`: from the current token's start (a `}`), a template's continuation.
    pub(super) fn rescan_template(&mut self) -> Kind {
        self.pos = self.start;
        self.token = self.scan_template();
        self.token
    }

    /// `reScanSlashToken`: a `/` or `/=` as a regular expression, to its closing `/` and flags;
    /// unterminated, to before what cannot be in it.
    pub(super) fn rescan_slash(&mut self) -> Kind {
        if self.token != SLASH && self.token != SLASH_EQUALS {
            return self.token;
        }
        let body = self.start + 1;
        self.pos = body;
        let (mut escape, mut class) = (false, false);
        loop {
            let Some(c) = self.char_at(self.pos) else {
                self.flags |= UNTERMINATED;
                break;
            };
            if line_break(c) {
                self.flags |= UNTERMINATED;
                break;
            }
            if escape {
                escape = false;
            } else if c == '/' && !class {
                break;
            } else if c == '[' {
                class = true;
            } else if c == '\\' {
                escape = true;
            } else if c == ']' {
                class = false;
            }
            self.pos += c.len_utf8();
        }
        if self.unterminated() {
            self.error(self.pos);
            self.pos = self.unterminated_regex_end(body, self.pos);
        } else {
            self.pos += 1;
            while let Some(c) = self.char_at(self.pos).filter(|c| identifier_part(*c)) {
                self.pos += c.len_utf8();
            }
        }
        self.token = REGEX;
        REGEX
    }

    /// Where an unterminated regular expression's body from `body` to `end` ends: before a
    /// closing bracket that closes nothing in it, white space and `;` trimmed from its end.
    fn unterminated_regex_end(&self, body: usize, end: usize) -> usize {
        let mut at = body;
        let (mut escape, mut classes, mut quantifier, mut groups) = (false, 0usize, false, 0usize);
        while at < end {
            let b = self.bytes[at];
            if escape {
                escape = false;
            } else if b == b'\\' {
                escape = true;
            } else if b == b'[' {
                classes += 1;
            } else if b == b']' && classes > 0 {
                classes -= 1;
            } else if classes == 0 {
                if b == b'{' {
                    quantifier = true;
                } else if b == b'}' && quantifier {
                    quantifier = false;
                } else if !quantifier {
                    if b == b'(' {
                        groups += 1;
                    } else if b == b')' && groups > 0 {
                        groups -= 1;
                    } else if matches!(b, b')' | b']' | b'}') {
                        break;
                    }
                }
            }
            at += 1;
        }
        while at > body {
            let Some(c) = self.text[..at].chars().next_back() else {
                break;
            };
            if white_space(c) || line_break(c) || c == ';' {
                at -= c.len_utf8();
            } else {
                break;
            }
        }
        at
    }

    /// `reScanJsxToken`: the current token's full start scanned again as a JSX child.
    pub(super) fn rescan_jsx_token(&mut self) -> Kind {
        self.pos = self.full_start;
        self.start = self.full_start;
        self.scan_jsx_token()
    }

    /// `scanJsxToken`: a `<`, `</`, `{`, or JSX text up to one of them (or a conflict marker).
    pub(super) fn scan_jsx_token(&mut self) -> Kind {
        self.full_start = self.pos;
        self.start = self.pos;
        self.token = self.jsx_token();
        self.token
    }

    fn jsx_token(&mut self) -> Kind {
        match self.char_at(self.pos) {
            None => return EOF,
            Some('<') if self.byte(self.pos + 1) == b'/' => {
                self.pos += 2;
                return LESS_THAN_SLASH;
            }
            Some('<') => {
                self.pos += 1;
                return LESS_THAN;
            }
            Some('{') => {
                self.pos += 1;
                return OPEN_BRACE;
            }
            Some(_) => {}
        }
        // `firstNonWhitespace`: 0 none yet, -1 a line break first, else seen.
        let mut first = 0i8;
        while let Some(c) = self.char_at(self.pos) {
            if c == '{' {
                break;
            }
            if c == '<' {
                if self.conflict_marker(self.pos) {
                    self.pos = self.skip_conflict_marker(self.pos);
                    return CONFLICT_MARKER;
                }
                break;
            }
            if line_break(c) && first == 0 {
                first = -1;
            } else if !(white_space(c) || line_break(c)) {
                first = 1;
            }
            self.pos += c.len_utf8();
        }
        if first == -1 {
            JSX_TEXT_WHITE
        } else {
            JSX_TEXT
        }
    }

    /// `scanJsxIdentifier`: a name or keyword read on over `-`.
    pub(super) fn scan_jsx_identifier(&mut self) -> Kind {
        if identifier_or_keyword(self.token) {
            loop {
                if self.byte(self.pos) == b'-' {
                    self.pos += 1;
                    continue;
                }
                let before = self.pos;
                self.identifier_parts();
                if self.pos == before {
                    break;
                }
            }
            self.token = self.identifier_kind();
        }
        self.token
    }

    /// `scanJsxAttributeValue`: a quote right here opens a JSX string (no escapes, over line
    /// breaks); anything else is scanned as usual.
    pub(super) fn scan_jsx_attribute_value(&mut self) -> Kind {
        self.full_start = self.pos;
        match self.byte(self.pos) {
            b'"' | b'\'' => {
                self.start = self.pos;
                self.token = self.scan_string(true);
                self.token
            }
            _ => self.scan(),
        }
    }

    /// `resetTokenState`.
    pub(super) fn reset(&mut self, at: usize) {
        self.pos = at;
        self.full_start = at;
        self.start = at;
        self.token = UNKNOWN;
        self.flags = 0;
    }

    /// The token from `start` to `end`, which another scanner read, as the current one.
    pub(super) fn stand_at(&mut self, token: Kind, start: usize, end: usize) {
        self.reset(start);
        self.pos = end;
        self.token = token;
    }

    /// `skipTrivia(text, at, false, stopAtComments)`: white space, line breaks and (unless
    /// `stop_at_comments`) comments.
    pub(super) fn skip_trivia(&self, mut at: usize, stop_at_comments: bool) -> usize {
        while let Some(c) = self.char_at(at) {
            if white_space(c) || line_break(c) {
                at += c.len_utf8();
            } else if !stop_at_comments && self.text[at..].starts_with("//") {
                at = self.text[at..]
                    .find(line_break)
                    .map_or(self.text.len(), |n| at + n);
            } else if !stop_at_comments && self.text[at..].starts_with("/*") {
                at = self.text[at + 2..]
                    .find("*/")
                    .map_or(self.text.len(), |n| at + 2 + n + 2);
            } else {
                break;
            }
        }
        at
    }
}
