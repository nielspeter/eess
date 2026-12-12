//! `JSON.parse(text)` as Node 24's V8 answers it: the value, or the `SyntaxError` V8 throws, in its
//! words (findings 5292, 5322, 5341). A file eess reads with `JSON.parse` (a baseline) that is not
//! JSON throws that error to the caller, so its message is part of eess's answer.
//!
//! The text is read as V8's `JsonParser` reads it (`src/json/json-parser.cc`): the same order of
//! checks, positions in UTF-16 code units, and the message V8 picks for each way it stops. The value
//! is built as the text is read, as JavaScript holds it: a string as UTF-16 code units (half of a
//! surrogate pair may stand alone), a number as an `f64` (`1e400` is `Infinity`), containers to any
//! depth (V8's parser keeps them on a stack, as this one does). Pinned by Node's own answers over a
//! pool of texts (`tests/json_parse_pool/`) and by stock eess's `withBaseline` of such files.

/// A JavaScript string: UTF-16 code units. A Rust `String` holds one only when every surrogate is
/// in a pair; `JSON.parse` of `"\uD800"` makes one that is not.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum JsString {
    /// Every surrogate in a pair.
    Text(String),
    /// Half of a surrogate pair alone somewhere: its code units.
    Units(Vec<u16>),
}

impl JsString {
    pub fn from_units(units: Vec<u16>) -> Self {
        match String::from_utf16(&units) {
            Ok(text) => Self::Text(text),
            Err(_) => Self::Units(units),
        }
    }

    /// The text, when it is one a Rust string holds.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            Self::Units(_) => None,
        }
    }

    /// As Node writes it out as UTF-8: each surrogate alone is U+FFFD.
    pub fn to_string_lossy(&self) -> String {
        match self {
            Self::Text(text) => text.clone(),
            Self::Units(units) => String::from_utf16_lossy(units),
        }
    }

    /// Its UTF-16 code units, when a surrogate stands alone (`None` for a well-formed text).
    pub fn ill_formed(&self) -> Option<&[u16]> {
        match self {
            Self::Text(_) => None,
            Self::Units(units) => Some(units),
        }
    }

    /// As a Rust string, each half of a surrogate pair alone as its stand-in ([`crate::carried`],
    /// finding 5400); `None` where the text holds a stand-in's character itself.
    pub fn carried(&self) -> Option<String> {
        match self {
            Self::Text(text) => (!crate::carried::holds_stand_in(text)).then(|| text.clone()),
            Self::Units(units) => crate::carried::text_of_units(units),
        }
    }

    /// Its UTF-16 code units, as JavaScript indexes it.
    pub fn units(&self) -> Vec<u16> {
        match self {
            Self::Text(text) => text.encode_utf16().collect(),
            Self::Units(units) => units.clone(),
        }
    }

    /// As it crosses the seam: the text, or `{"units": [<code unit>…]}` where half of a surrogate
    /// pair stands alone, which no JSON text of the seam carries (finding 5360).
    pub fn to_host(&self) -> serde_json::Value {
        match self {
            Self::Text(text) => serde_json::Value::from(text.as_str()),
            Self::Units(units) => serde_json::json!({ "units": units }),
        }
    }

    /// A text a host handed over in the form [`JsString::to_host`] gives; `None` for anything else.
    pub fn from_host(value: &serde_json::Value) -> Option<Self> {
        if let Some(text) = value.as_str() {
            return Some(Self::Text(text.to_string()));
        }
        let units = value.get("units")?.as_array()?;
        units
            .iter()
            .map(|u| u.as_u64().and_then(|u| u16::try_from(u).ok()))
            .collect::<Option<Vec<u16>>>()
            .map(Self::from_units)
    }
}

/// A value `JSON.parse` made. An object holds each key once, with the value it was given last, in
/// the place it was first given (a JavaScript object's own properties, read by name). Dropped
/// without recursion, so no depth of nesting can exhaust the stack.
#[derive(Debug)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Number(f64),
    String(JsString),
    Array(Vec<JsonValue>),
    Object(Vec<(JsString, JsonValue)>),
}

impl JsonValue {
    /// `value[key]` of an object; `None` for a key it does not have and for any other value.
    pub fn get(&self, key: &str) -> Option<&JsonValue> {
        match self {
            Self::Object(members) => members
                .iter()
                .find(|(k, _)| k.as_str() == Some(key))
                .map(|(_, v)| v),
            _ => None,
        }
    }

    /// `typeof value === 'object' && !Array.isArray(value)` for a value that is not `null`.
    pub fn is_object(&self) -> bool {
        matches!(self, Self::Object(_))
    }

    pub fn as_array(&self) -> Option<&[JsonValue]> {
        match self {
            Self::Array(items) => Some(items),
            _ => None,
        }
    }

    /// `typeof value === 'number'`: its value.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Number(n) => Some(*n),
            _ => None,
        }
    }

    /// `typeof value === 'string'`: the string, well-formed or not.
    pub fn as_js_string(&self) -> Option<&JsString> {
        match self {
            Self::String(s) => Some(s),
            _ => None,
        }
    }

    /// A string a Rust string holds.
    pub fn as_str(&self) -> Option<&str> {
        self.as_js_string().and_then(JsString::as_str)
    }

    /// Its children, taken out, so that dropping it drops nothing nested.
    fn take_children(&mut self, into: &mut Vec<JsonValue>) {
        match self {
            Self::Array(items) => into.append(items),
            Self::Object(members) => {
                into.extend(std::mem::take(members).into_iter().map(|(_, v)| v))
            }
            _ => {}
        }
    }
}

impl Drop for JsonValue {
    fn drop(&mut self) {
        let mut pending = Vec::new();
        self.take_children(&mut pending);
        while let Some(mut child) = pending.pop() {
            child.take_children(&mut pending);
        }
    }
}

/// Why a text was not read as JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonError {
    /// `JSON.parse` throws a `SyntaxError` with this message. V8 may quote half of a surrogate pair
    /// of the text in it (a stop just before or inside an emoji), so it is a JavaScript string.
    Syntax(JsString),
}

/// `JSON.parse(text)`.
pub fn json_parse(text: &str) -> Result<JsonValue, JsonError> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut scan = Scan { s: &units, at: 0 };
    scan.document().map_err(|stop| stop.message(&units))
}

/// The messages V8 names with a position (`MessageTemplate::kJsonParse…`), each followed by
/// ` at position <p> (line <l> column <c>)`.
#[derive(Debug, Clone, Copy)]
enum Named {
    PropNameOrRBrace,
    DoubleQuotedPropName,
    ColonAfterPropName,
    CommaOrRBrace,
    CommaOrRBrack,
    NonWhitespaceAfter,
    UnterminatedString,
    BadControlCharacter,
    BadEscapedCharacter,
    BadUnicodeEscape,
    NoNumberAfterMinus,
    UnterminatedFraction,
    ExponentMissingNumber,
}

impl Named {
    fn text(self) -> &'static str {
        match self {
            Self::PropNameOrRBrace => "Expected property name or '}' in JSON",
            Self::DoubleQuotedPropName => "Expected double-quoted property name in JSON",
            Self::ColonAfterPropName => "Expected ':' after property name in JSON",
            Self::CommaOrRBrace => "Expected ',' or '}' after property value in JSON",
            Self::CommaOrRBrack => "Expected ',' or ']' after array element in JSON",
            Self::NonWhitespaceAfter => "Unexpected non-whitespace character after JSON",
            Self::UnterminatedString => "Unterminated string in JSON",
            Self::BadControlCharacter => "Bad control character in string literal in JSON",
            Self::BadEscapedCharacter => "Bad escaped character in JSON",
            Self::BadUnicodeEscape => "Bad Unicode escape in JSON",
            Self::NoNumberAfterMinus => "No number after minus sign in JSON",
            Self::UnterminatedFraction => "Unterminated fractional number in JSON",
            Self::ExponentMissingNumber => "Exponent part is missing a number in JSON",
        }
    }
}

/// Where V8 stopped, and how it reports it (`ReportUnexpectedToken`): a named message, or by the
/// token at the stop when none is named.
struct Stop {
    at: usize,
    named: Option<Named>,
}

/// The token class of the code unit at a stop, for the message V8 looks up by token
/// (`LookUpErrorMessageForJsonToken`): only these three have their own; any other token is reported
/// as "Unexpected token".
enum Token {
    End,
    Number,
    String,
    Other,
}

fn token_at(s: &[u16], at: usize) -> Token {
    match s.get(at) {
        None => Token::End,
        Some(&c) if c == u16::from(b'"') => Token::String,
        Some(&c) if c == u16::from(b'-') || is_digit(Some(c)) => Token::Number,
        Some(_) => Token::Other,
    }
}

fn is_digit(c: Option<u16>) -> bool {
    c.is_some_and(|c| (u16::from(b'0')..=u16::from(b'9')).contains(&c))
}

fn is(c: Option<&u16>, ascii: u8) -> bool {
    c == Some(&u16::from(ascii))
}

/// The sources V8 names whole (`IsSpecialString`): what `String()` of a value that is not JSON gives.
const SPECIAL: [&str; 4] = ["NaN", "Infinity", "undefined", "[object Object]"];

impl Stop {
    fn message(&self, s: &[u16]) -> JsonError {
        let pos = self.at;
        let text = |t: String| JsonError::Syntax(JsString::Text(t));
        if let Some(named) = self.named {
            let (line, column) = line_and_column(s, pos);
            return text(format!(
                "{} at position {pos} (line {line} column {column})",
                named.text()
            ));
        }
        match token_at(s, pos) {
            Token::End => text("Unexpected end of JSON input".to_string()),
            Token::Number | Token::String => {
                let (line, column) = line_and_column(s, pos);
                let what = if matches!(token_at(s, pos), Token::Number) {
                    "number"
                } else {
                    "string"
                };
                text(format!(
                    "Unexpected {what} in JSON at position {pos} (line {line} column {column})"
                ))
            }
            Token::Other => unexpected_token(s, pos),
        }
    }
}

/// "Unexpected token '<c>', …" with the source, or the part of it around the stop when the source is
/// 21 code units or longer (ten on each side), cut by code unit as V8 cuts it: half of a surrogate
/// pair may stand at either end, or be the token.
fn unexpected_token(s: &[u16], pos: usize) -> JsonError {
    let whole = String::from_utf16_lossy(s);
    if SPECIAL.contains(&whole.as_str()) {
        return JsonError::Syntax(JsString::Text(format!("\"{whole}\" is not valid JSON")));
    }
    const CONTEXT: usize = 10;
    let length = s.len();
    let (open, from, to, close) = if length < CONTEXT * 2 + 1 {
        ("\"", 0, length, "\"")
    } else if pos < CONTEXT {
        ("\"", 0, pos + CONTEXT, "\"...")
    } else if pos < length - CONTEXT {
        ("...\"", pos - CONTEXT, pos + CONTEXT, "\"...")
    } else {
        ("...\"", pos - CONTEXT, length, "\"")
    };
    let mut message: Vec<u16> = "Unexpected token '".encode_utf16().collect();
    message.extend_from_slice(&s[pos..=pos]);
    message.extend("', ".encode_utf16().chain(open.encode_utf16()));
    message.extend_from_slice(&s[from..to]);
    message.extend(
        close
            .encode_utf16()
            .chain(" is not valid JSON".encode_utf16()),
    );
    JsonError::Syntax(JsString::from_units(message))
}

/// The line and column of a position (`CalculateFileLocation`): JSON's line breaks are `\r`, `\n`
/// and `\r\n` as one.
fn line_and_column(s: &[u16], pos: usize) -> (usize, usize) {
    let (cr, lf) = (u16::from(b'\r'), u16::from(b'\n'));
    let mut line = 1;
    let mut line_start = 0;
    let mut i = 0;
    while i < pos {
        if s[i] == cr && i + 1 < pos && s[i + 1] == lf {
            i += 1;
        }
        if s[i] == cr || s[i] == lf {
            line += 1;
            line_start = i + 1;
        }
        i += 1;
    }
    (line, 1 + pos - line_start)
}

/// An open object or array, waiting for its next member: what it holds so far.
enum Open {
    /// Its members, where each key is, and the key of the member whose value comes next.
    Object(
        Vec<(JsString, JsonValue)>,
        std::collections::HashMap<JsString, usize>,
        JsString,
    ),
    Array(Vec<JsonValue>),
}

impl Open {
    /// A value read: the next element, or the value of the key read before it. A key given again
    /// keeps its place and takes the later value, as a JavaScript object's property does.
    fn add(&mut self, value: JsonValue) {
        match self {
            Self::Array(items) => items.push(value),
            Self::Object(members, at, key) => {
                let key = std::mem::replace(key, JsString::Text(String::new()));
                match at.get(&key) {
                    Some(&i) => {
                        if let Some(member) = members.get_mut(i) {
                            member.1 = value;
                        }
                    }
                    None => {
                        at.insert(key.clone(), members.len());
                        members.push((key, value));
                    }
                }
            }
        }
    }

    fn close(self) -> JsonValue {
        match self {
            Self::Array(items) => JsonValue::Array(items),
            Self::Object(members, _, _) => JsonValue::Object(members),
        }
    }
}

struct Scan<'a> {
    s: &'a [u16],
    at: usize,
}

impl Scan<'_> {
    fn peek(&self) -> Option<&u16> {
        self.s.get(self.at)
    }

    fn stop<T>(&self, named: Option<Named>) -> Result<T, Stop> {
        Err(Stop { at: self.at, named })
    }

    fn skip_whitespace(&mut self) {
        while self
            .peek()
            .is_some_and(|&c| matches!(c, 0x20 | 0x09 | 0x0a | 0x0d))
        {
            self.at += 1;
        }
    }

    /// The whole text: one value, then only white space (`ParseJson`, `ParseJsonValue`), its
    /// containers kept on a stack as V8 keeps them.
    fn document(&mut self) -> Result<JsonValue, Stop> {
        let mut open: Vec<Open> = Vec::new();
        loop {
            // A value.
            self.skip_whitespace();
            let mut value = match self.peek().copied().map(u32::from).and_then(char::from_u32) {
                Some('"') => {
                    self.at += 1;
                    JsonValue::String(self.string()?)
                }
                Some('-' | '0'..='9') => JsonValue::Number(self.number()?),
                Some('{') => {
                    self.at += 1;
                    self.skip_whitespace();
                    if is(self.peek(), b'}') {
                        self.at += 1;
                        JsonValue::Object(Vec::new())
                    } else {
                        let key = self.property(Named::PropNameOrRBrace)?;
                        open.push(Open::Object(Vec::new(), Default::default(), key));
                        continue;
                    }
                }
                Some('[') => {
                    self.at += 1;
                    self.skip_whitespace();
                    if is(self.peek(), b']') {
                        self.at += 1;
                        JsonValue::Array(Vec::new())
                    } else {
                        open.push(Open::Array(Vec::new()));
                        continue;
                    }
                }
                Some('t') => self.literal("true", JsonValue::Bool(true))?,
                Some('f') => self.literal("false", JsonValue::Bool(false))?,
                Some('n') => self.literal("null", JsonValue::Null)?,
                _ => return self.stop(None),
            };
            // What follows a value: the next member, a container closed, or the end.
            loop {
                self.skip_whitespace();
                let Some(top) = open.last_mut() else {
                    return match self.peek() {
                        None => Ok(value),
                        Some(_) => self.stop(Some(Named::NonWhitespaceAfter)),
                    };
                };
                top.add(value);
                match top {
                    Open::Object(_, _, key) => {
                        if is(self.peek(), b',') {
                            self.at += 1;
                            self.skip_whitespace();
                            *key = self.property(Named::DoubleQuotedPropName)?;
                            break;
                        }
                        if !is(self.peek(), b'}') {
                            return self.stop(Some(Named::CommaOrRBrace));
                        }
                    }
                    Open::Array(_) => {
                        if is(self.peek(), b',') {
                            self.at += 1;
                            break;
                        }
                        if !is(self.peek(), b']') {
                            return self.stop(Some(Named::CommaOrRBrack));
                        }
                    }
                }
                self.at += 1;
                value = match open.pop() {
                    Some(closed) => closed.close(),
                    None => return self.stop(None),
                };
            }
        }
    }

    /// A property's name and its colon, white space before the name already skipped; `named` is
    /// what a missing name is reported as (the first property, or one after a comma).
    fn property(&mut self, named: Named) -> Result<JsString, Stop> {
        if !is(self.peek(), b'"') {
            return self.stop(Some(named));
        }
        self.at += 1;
        let key = self.string()?;
        self.skip_whitespace();
        if !is(self.peek(), b':') {
            return self.stop(Some(Named::ColonAfterPropName));
        }
        self.at += 1;
        Ok(key)
    }

    /// A string's text and its closing quote, the opening quote passed (`ScanJsonString`): its code
    /// units, each escape decoded (`\uD800` alone is half of a surrogate pair, as V8 keeps it).
    fn string(&mut self) -> Result<JsString, Stop> {
        let mut units: Vec<u16> = Vec::new();
        loop {
            let Some(&c) = self.peek() else {
                return self.stop(Some(Named::UnterminatedString));
            };
            if c == u16::from(b'"') {
                self.at += 1;
                return Ok(JsString::from_units(units));
            }
            if c < 0x20 {
                return self.stop(Some(Named::BadControlCharacter));
            }
            self.at += 1;
            if c != u16::from(b'\\') {
                units.push(c);
                continue;
            }
            match self.peek().copied() {
                // The text ends after the backslash, or a character past Latin-1 follows it:
                // reported by the token there.
                None => return self.stop(None),
                Some(e) if e > 0xff => return self.stop(None),
                Some(e) => {
                    let escaped = match u8::try_from(e).unwrap_or(0) {
                        b'"' => u16::from(b'"'),
                        b'\\' => u16::from(b'\\'),
                        b'/' => u16::from(b'/'),
                        b'b' => 0x08,
                        b'f' => 0x0c,
                        b'n' => 0x0a,
                        b'r' => 0x0d,
                        b't' => 0x09,
                        b'u' => {
                            let mut unit: u16 = 0;
                            for _ in 0..4 {
                                self.at += 1;
                                let digit = self
                                    .peek()
                                    .and_then(|&h| char::from_u32(u32::from(h)))
                                    .and_then(|h| h.to_digit(16))
                                    .and_then(|d| u16::try_from(d).ok());
                                let Some(digit) = digit else {
                                    return self.stop(Some(Named::BadUnicodeEscape));
                                };
                                unit = unit * 16 + digit;
                            }
                            unit
                        }
                        _ => return self.stop(Some(Named::BadEscapedCharacter)),
                    };
                    units.push(escaped);
                    self.at += 1;
                }
            }
        }
    }

    /// A number (`ParseJsonNumber`): a leading zero takes no digit after it, a fraction and an
    /// exponent each need one. Its value is the nearest `f64`, as V8's `StringToDouble` rounds it:
    /// past the largest, `Infinity`.
    fn number(&mut self) -> Result<f64, Stop> {
        let start = self.at;
        if is(self.peek(), b'-') {
            self.at += 1;
        }
        if is(self.peek(), b'0') {
            self.at += 1;
            if is_digit(self.peek().copied()) {
                return self.stop(None);
            }
        } else if is_digit(self.peek().copied()) {
            self.digits();
        } else {
            return self.stop(Some(Named::NoNumberAfterMinus));
        }
        if is(self.peek(), b'.') {
            self.at += 1;
            if !is_digit(self.peek().copied()) {
                return self.stop(Some(Named::UnterminatedFraction));
            }
            self.digits();
        }
        if is(self.peek(), b'e') || is(self.peek(), b'E') {
            self.at += 1;
            if is(self.peek(), b'+') || is(self.peek(), b'-') {
                self.at += 1;
            }
            if !is_digit(self.peek().copied()) {
                return self.stop(Some(Named::ExponentMissingNumber));
            }
            self.digits();
        }
        // ASCII digits, signs, a point and an exponent: the grammar Rust's `f64` reads, rounded to
        // nearest as V8 rounds.
        let text = String::from_utf16_lossy(&self.s[start..self.at]);
        #[expect(
            clippy::expect_used,
            reason = "the text was just read as JSON's number grammar, which Rust's f64 reads whole"
        )]
        Ok(text.parse::<f64>().expect("a JSON number"))
    }

    fn digits(&mut self) {
        while is_digit(self.peek().copied()) {
            self.at += 1;
        }
    }

    /// `true`, `false` or `null`, its first letter seen (`ScanLiteral`): stopped at the first letter
    /// that differs, or at the end when the text ends inside it.
    fn literal(&mut self, word: &str, value: JsonValue) -> Result<JsonValue, Stop> {
        for expected in word.encode_utf16().skip(1) {
            self.at += 1;
            match self.peek() {
                None => return self.stop(None),
                Some(&c) if c != expected => return self.stop(None),
                Some(_) => {}
            }
        }
        self.at += 1;
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn syntax(t: &str) -> String {
        match json_parse(t) {
            Err(JsonError::Syntax(JsString::Text(m))) => m,
            other => panic!("{t:?}: {other:?}"),
        }
    }

    /// The three texts finding 5292 names, with Node 24's messages (`node -e 'JSON.parse(…)'`); the
    /// pool of Node's answers is `tests/json_parse.rs`.
    #[test]
    fn an_empty_text_a_truncated_object_and_a_stray_character() {
        assert_eq!(syntax(""), "Unexpected end of JSON input");
        assert_eq!(
            syntax("{"),
            "Expected property name or '}' in JSON at position 1 (line 1 column 2)"
        );
        assert_eq!(syntax("x"), "Unexpected token 'x', \"x\" is not valid JSON");
        let value =
            json_parse(" {\"a\": [1, 2.5e3, null], \"a\": true, \"b\": \"\\u00e9\"} ").unwrap();
        assert!(matches!(value.get("a"), Some(JsonValue::Bool(true))));
        assert_eq!(value.get("b").and_then(JsonValue::as_str), Some("é"));
    }

    /// What serde_json could not hold (finding 5341): half of a surrogate pair alone, a number past
    /// `f64`, nesting far deeper than 128 (read and dropped without exhausting the stack), and a
    /// message quoting half of an emoji (`node -e`: each as Node 24 answers it).
    #[test]
    fn what_v8_reads_and_serde_json_could_not_hold() {
        let value = json_parse("[\"\\uD800\", 1e400, -1e400, -0]").unwrap();
        let items = value.as_array().unwrap();
        assert_eq!(
            items[0].as_js_string(),
            Some(&JsString::Units(vec![0xd800]))
        );
        assert_eq!(items[1].as_f64(), Some(f64::INFINITY));
        assert_eq!(items[2].as_f64(), Some(f64::NEG_INFINITY));
        assert!(
            items[3]
                .as_f64()
                .is_some_and(|z| z == 0.0 && z.is_sign_negative())
        );
        let depth = 1_000_000;
        let deep = format!("{}{}", "[".repeat(depth), "]".repeat(depth));
        assert!(json_parse(&deep).is_ok());
        let deep = format!("{}1{}", "{\"a\":".repeat(depth), "}".repeat(depth));
        assert!(json_parse(&deep).is_ok());
        // `x😀`: the stop is at the `x`, the source quoted whole; `😀` alone: the token is its first
        // half.
        assert_eq!(
            json_parse("\u{1F600}").err(),
            Some(JsonError::Syntax(JsString::Units(
                "Unexpected token '\u{FFFD}', \"\u{1F600}\" is not valid JSON"
                    .encode_utf16()
                    .map(|u| if u == 0xfffd { 0xd83d } else { u })
                    .collect()
            )))
        );
    }

    /// A text as a Rust string with each half of a surrogate pair alone as its stand-in (finding
    /// 5400): a well-formed text as it is, one that holds a stand-in's character itself `None`
    /// (it could not be told from one), and a lone half as its stand-in.
    #[test]
    fn a_text_is_carried_unless_it_holds_a_stand_ins_character() {
        assert_eq!(
            JsString::Text("plain".into()).carried(),
            Some("plain".into())
        );
        assert_eq!(JsString::Text("a\u{10D800}".into()).carried(), None);
        assert_eq!(
            JsString::Units(vec![0x61, 0xd800]).carried(),
            Some("a\u{10D800}".into())
        );
    }
}
