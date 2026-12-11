//! The `yaml` package's scalar tags (`schema/core`, `schema/yaml-1.1`, `schema/common`), as far
//! as they decide a key's value (key equality is the package's `===` on resolved values) and the
//! errors resolving raises.
use super::cst::Text;
use super::directives::Version;

/// A resolved scalar value. `Unique` is a value no other is `===` to (a `Date`, a `Buffer`, a
/// merge key's `Symbol`).
#[derive(Clone, Debug)]
pub enum Value {
    Null,
    Bool(bool),
    Num(f64),
    Str(StrVal),
    Unique,
}

/// A string value: a range of the input when it is the source unchanged, else its own units.
#[derive(Clone, Debug)]
pub enum StrVal {
    At(usize, usize),
    Owned(Vec<u16>),
}

impl StrVal {
    pub fn get<'a>(&'a self, text: &'a Text) -> &'a [u16] {
        match self {
            StrVal::At(from, to) => text.slice(*from, *to),
            StrVal::Owned(v) => v,
        }
    }
}

impl Value {
    /// JavaScript's `===`.
    pub fn strict_eq(&self, other: &Value, text: &Text) -> bool {
        match (self, other) {
            (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Num(a), Value::Num(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a.get(text) == b.get(text),
            _ => false,
        }
    }

    /// `Array.prototype.includes`' SameValueZero: `===`, but `NaN` equals `NaN`.
    pub fn same_value_zero(&self, other: &Value, text: &Text) -> bool {
        match (self, other) {
            (Value::Num(a), Value::Num(b)) => a == b || (a.is_nan() && b.is_nan()),
            _ => self.strict_eq(other, text),
        }
    }
}

/// A scalar tag of a schema.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScalarTag {
    Str,
    Null,
    Bool,
    /// YAML 1.1's two boolean tags.
    True11,
    False11,
    IntOct,
    Int,
    IntHex,
    FloatNaN,
    FloatExp,
    Float,
    IntBin11,
    IntOct11,
    Int11,
    IntHex11,
    FloatExp11,
    Float11,
    IntTime,
    FloatTime,
    Timestamp,
    Binary,
    Merge,
}

/// A collection tag a schema or the core schema's known tags hold.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CollTag {
    Map,
    Seq,
    Set,
    Omap,
    Pairs,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Default {
    Yes,
    No,
    Key,
}

const YAML: &str = "tag:yaml.org,2002:";

fn tag_of(t: ScalarTag) -> &'static str {
    match t {
        ScalarTag::Str => "str",
        ScalarTag::Null => "null",
        ScalarTag::Bool | ScalarTag::True11 | ScalarTag::False11 => "bool",
        ScalarTag::IntOct
        | ScalarTag::Int
        | ScalarTag::IntHex
        | ScalarTag::IntBin11
        | ScalarTag::IntOct11
        | ScalarTag::Int11
        | ScalarTag::IntHex11
        | ScalarTag::IntTime => "int",
        ScalarTag::FloatNaN
        | ScalarTag::FloatExp
        | ScalarTag::Float
        | ScalarTag::FloatExp11
        | ScalarTag::Float11
        | ScalarTag::FloatTime => "float",
        ScalarTag::Timestamp => "timestamp",
        ScalarTag::Binary => "binary",
        ScalarTag::Merge => "merge",
    }
}

fn default_of(t: ScalarTag) -> Default {
    match t {
        ScalarTag::Binary => Default::No,
        ScalarTag::Merge => Default::Key,
        _ => Default::Yes,
    }
}

/// The scalar tags of a schema, in its order (`string` has no test).
fn scalar_tags(v: Version) -> &'static [ScalarTag] {
    use ScalarTag::*;
    match v {
        Version::V12 => &[
            Str, Null, Bool, IntOct, Int, IntHex, FloatNaN, FloatExp, Float,
        ],
        Version::V11 => &[
            Str, Null, True11, False11, IntBin11, IntOct11, Int11, IntHex11, FloatNaN, FloatExp11,
            Float11, Binary, Merge, IntTime, FloatTime, Timestamp,
        ],
    }
}

fn has_test(t: ScalarTag) -> bool {
    !matches!(t, ScalarTag::Str | ScalarTag::Binary)
}

fn full_name(short: &str) -> Vec<u16> {
    let mut name: Vec<u16> = YAML.encode_utf16().collect();
    name.extend(short.encode_utf16());
    name
}

pub fn is_str_tag(name: &[u16]) -> bool {
    name == full_name("str").as_slice()
}

/// The core schema's known scalar tags (`coreKnownTags`, used by name only).
fn known_scalar(v: Version, name: &[u16]) -> Option<ScalarTag> {
    if v != Version::V12 {
        return None;
    }
    [ScalarTag::Binary, ScalarTag::Merge, ScalarTag::Timestamp]
        .into_iter()
        .find(|&t| name == full_name(tag_of(t)).as_slice())
}

/// How a named scalar tag resolves (`findScalarTagByName`): the tag, and whether the package
/// reports it unresolved, as an error (`Some(true)`) or a warning (`Some(false)`).
pub fn scalar_tag_by_name(v: Version, value: &[u16], name: &[u16]) -> (ScalarTag, Option<bool>) {
    if name == [u16::from(b'!')] {
        return (ScalarTag::Str, None);
    }
    let mut with_test = Vec::new();
    for &t in scalar_tags(v) {
        if name == full_name(tag_of(t)).as_slice() {
            if default_of(t) != Default::No && has_test(t) {
                with_test.push(t);
            } else {
                return (t, None);
            }
        }
    }
    for t in with_test {
        if test(t, value) {
            return (t, None);
        }
    }
    if let Some(t) = known_scalar(v, name) {
        return (t, None);
    }
    (ScalarTag::Str, Some(is_str_tag(name)))
}

/// `findScalarTagByTest`, for a plain scalar with no tag.
pub fn scalar_tag_by_test(v: Version, value: &[u16], at_key: bool) -> ScalarTag {
    if !may_match_a_test(value) {
        return ScalarTag::Str;
    }
    scalar_tags(v)
        .iter()
        .copied()
        .find(|&t| {
            let default = default_of(t);
            (default == Default::Yes || (at_key && default == Default::Key))
                && has_test(t)
                && test(t, value)
        })
        .unwrap_or(ScalarTag::Str)
}

/// A collection tag by name (`schema.tags.find(t => t.tag === name && t.collection === exp)`,
/// then the known tags): the tag, or what the package reports.
pub enum CollLookup {
    Found(CollTag),
    /// A known tag of the other collection kind (`BAD_COLLECTION_TYPE`, a warning), or no tag
    /// (`TAG_RESOLVE_FAILED`, a warning).
    Warned,
}

pub fn coll_tag_by_name(v: Version, name: &[u16], map: bool) -> CollLookup {
    let in_schema: &[CollTag] = match v {
        Version::V12 => &[CollTag::Map, CollTag::Seq],
        Version::V11 => &[
            CollTag::Map,
            CollTag::Seq,
            CollTag::Omap,
            CollTag::Pairs,
            CollTag::Set,
        ],
    };
    let short = |t: CollTag| match t {
        CollTag::Map => "map",
        CollTag::Seq => "seq",
        CollTag::Set => "set",
        CollTag::Omap => "omap",
        CollTag::Pairs => "pairs",
    };
    let is_map = |t: CollTag| matches!(t, CollTag::Map | CollTag::Set);
    if let Some(&t) = in_schema
        .iter()
        .find(|&&t| is_map(t) == map && name == full_name(short(t)).as_slice())
    {
        return CollLookup::Found(t);
    }
    if v == Version::V12 {
        let known = [CollTag::Omap, CollTag::Pairs, CollTag::Set]
            .into_iter()
            .find(|&t| name == full_name(short(t)).as_slice());
        if let Some(t) = known
            && is_map(t) == map
        {
            return CollLookup::Found(t);
        }
    }
    CollLookup::Warned
}

const fn u(c: u8) -> u16 {
    c as u16
}

fn ascii(value: &[u16]) -> Option<String> {
    value
        .iter()
        .map(|&c| u8::try_from(c).ok().filter(u8::is_ascii).map(char::from))
        .collect()
}

fn digits(s: &str, ok: impl Fn(char) -> bool) -> bool {
    !s.is_empty() && s.chars().all(ok)
}

fn strip_sign(s: &str) -> &str {
    s.strip_prefix(['-', '+']).unwrap_or(s)
}

/// `^[-+]?[0-9][0-9_]*(?::[0-5]?[0-9])+` followed by `tail` (`$` or `\.[0-9_]*$`).
fn sexagesimal(s: &str, float: bool) -> bool {
    let s = strip_sign(s);
    let body = if float {
        match s.split_once('.') {
            Some((b, f)) if f.chars().all(|c| c.is_ascii_digit() || c == '_') => b,
            _ => return false,
        }
    } else {
        s
    };
    let mut parts = body.split(':');
    let Some(first) = parts.next() else {
        return false;
    };
    let mut first_chars = first.chars();
    if !first_chars.next().is_some_and(|c| c.is_ascii_digit())
        || !first_chars.all(|c| c.is_ascii_digit() || c == '_')
    {
        return false;
    }
    let mut n = 0;
    for p in parts {
        n += 1;
        let ok = match p.as_bytes() {
            [d] => d.is_ascii_digit(),
            [a, d] => (b'0'..=b'5').contains(a) && d.is_ascii_digit(),
            _ => false,
        };
        if !ok {
            return false;
        }
    }
    n > 0
}

/// Whether any tag's test can match `value`: every test needs an ASCII value, empty or starting
/// with one of these characters. Most strings are decided here, without building one.
fn may_match_a_test(value: &[u16]) -> bool {
    match value.first() {
        None => true,
        Some(&c) => {
            u8::try_from(c).is_ok_and(|c| c.is_ascii_digit() || b"~nNtTfFyYoOeE+-.<".contains(&c))
                && value.iter().all(|&c| c < 0x80)
        }
    }
}

/// Whether `value` matches the tag's `test` regular expression.
pub fn test(t: ScalarTag, value: &[u16]) -> bool {
    let Some(s) = ascii(value) else {
        // Every test but `string`'s (none) is ASCII-only; a non-ASCII value matches none. The
        // timestamp test allows only digits, separators, `t`/`T`, `Z` and spaces or tabs.
        return false;
    };
    let s = s.as_str();
    let dec = |c: char| c.is_ascii_digit();
    let dec_ = |c: char| c.is_ascii_digit() || c == '_';
    match t {
        ScalarTag::Str | ScalarTag::Binary => false,
        ScalarTag::Null => matches!(s, "" | "~" | "null" | "Null" | "NULL"),
        ScalarTag::Bool => matches!(s, "true" | "True" | "TRUE" | "false" | "False" | "FALSE"),
        ScalarTag::True11 => matches!(
            s,
            "Y" | "y" | "yes" | "Yes" | "YES" | "true" | "True" | "TRUE" | "on" | "On" | "ON"
        ),
        ScalarTag::False11 => matches!(
            s,
            "N" | "n" | "no" | "No" | "NO" | "false" | "False" | "FALSE" | "off" | "Off" | "OFF"
        ),
        ScalarTag::IntOct => s
            .strip_prefix("0o")
            .is_some_and(|d| digits(d, |c| ('0'..='7').contains(&c))),
        ScalarTag::Int => digits(strip_sign(s), dec),
        ScalarTag::IntHex => s
            .strip_prefix("0x")
            .is_some_and(|d| digits(d, |c| c.is_ascii_hexdigit())),
        ScalarTag::FloatNaN => {
            matches!(strip_sign(s), ".inf" | ".Inf" | ".INF")
                || matches!(s, ".nan" | ".NaN" | ".NAN")
        }
        ScalarTag::FloatExp => {
            // ^[-+]?(?:\.[0-9]+|[0-9]+(?:\.[0-9]*)?)[eE][-+]?[0-9]+$
            let Some((mantissa, exp)) = strip_sign(s).split_once(['e', 'E']) else {
                return false;
            };
            let mantissa_ok = match mantissa.split_once('.') {
                Some(("", f)) => digits(f, dec),
                Some((i, f)) => digits(i, dec) && f.chars().all(dec),
                None => digits(mantissa, dec),
            };
            mantissa_ok && digits(strip_sign(exp), dec)
        }
        ScalarTag::Float => {
            // ^[-+]?(?:\.[0-9]+|[0-9]+\.[0-9]*)$
            match strip_sign(s).split_once('.') {
                Some(("", f)) => digits(f, dec),
                Some((i, f)) => digits(i, dec) && f.chars().all(dec),
                None => false,
            }
        }
        ScalarTag::IntBin11 => strip_sign(s)
            .strip_prefix("0b")
            .is_some_and(|d| digits(d, |c| c == '0' || c == '1' || c == '_')),
        ScalarTag::IntOct11 => strip_sign(s)
            .strip_prefix('0')
            .is_some_and(|d| digits(d, |c| ('0'..='7').contains(&c) || c == '_')),
        ScalarTag::Int11 => {
            let d = strip_sign(s);
            d.starts_with(|c: char| c.is_ascii_digit()) && d.chars().all(dec_)
        }
        ScalarTag::IntHex11 => strip_sign(s)
            .strip_prefix("0x")
            .is_some_and(|d| digits(d, |c| c.is_ascii_hexdigit() || c == '_')),
        ScalarTag::FloatExp11 => {
            // ^[-+]?(?:[0-9][0-9_]*)?(?:\.[0-9_]*)?[eE][-+]?[0-9]+$
            let Some((mantissa, exp)) = strip_sign(s).split_once(['e', 'E']) else {
                return false;
            };
            let (int, frac) = match mantissa.split_once('.') {
                Some((i, f)) => (i, Some(f)),
                None => (mantissa, None),
            };
            let int_ok = int.is_empty()
                || (int.starts_with(|c: char| c.is_ascii_digit()) && int.chars().all(dec_));
            let frac_ok = frac.is_none_or(|f| f.chars().all(dec_));
            int_ok && frac_ok && digits(strip_sign(exp), dec)
        }
        ScalarTag::Float11 => {
            // ^[-+]?(?:[0-9][0-9_]*)?\.[0-9_]*$
            match strip_sign(s).split_once('.') {
                Some((i, f)) => {
                    (i.is_empty()
                        || (i.starts_with(|c: char| c.is_ascii_digit()) && i.chars().all(dec_)))
                        && f.chars().all(dec_)
                }
                None => false,
            }
        }
        ScalarTag::IntTime => sexagesimal(s, false),
        ScalarTag::FloatTime => sexagesimal(s, true),
        ScalarTag::Timestamp => is_timestamp(s),
        ScalarTag::Merge => s == "<<",
    }
}

/// The timestamp test: `YYYY-M?M-D?D` with an optional time and zone.
fn is_timestamp(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = 0;
    let run = |i: &mut usize, min: usize, max: usize| -> bool {
        let start = *i;
        while *i < b.len() && *i - start < max && b[*i].is_ascii_digit() {
            *i += 1;
        }
        *i - start >= min
    };
    let lit = |i: &mut usize, c: u8| -> bool {
        if b.get(*i) == Some(&c) {
            *i += 1;
            true
        } else {
            false
        }
    };
    if !(run(&mut i, 4, 4) && lit(&mut i, b'-') && run(&mut i, 1, 2) && lit(&mut i, b'-')) {
        return false;
    }
    // `[0-9]{1,2}` then either the end or a time: greedy, but backtracking cannot help, since a
    // third digit can start neither the time separator nor the end.
    if !run(&mut i, 1, 2) {
        return false;
    }
    if i == b.len() {
        return true;
    }
    // (?:t|T|[ \t]+)
    match b.get(i) {
        Some(b't' | b'T') => i += 1,
        Some(b' ' | b'\t') => {
            while matches!(b.get(i), Some(b' ' | b'\t')) {
                i += 1;
            }
        }
        _ => return false,
    }
    if !(run(&mut i, 1, 2) && lit(&mut i, b':') && run(&mut i, 1, 2) && lit(&mut i, b':')) {
        return false;
    }
    if !run(&mut i, 1, 2) {
        return false;
    }
    if lit(&mut i, b'.') && !run(&mut i, 1, usize::MAX) {
        return false;
    }
    // (?:[ \t]*(Z|[-+][012]?[0-9](?::[0-9]{2})?))?$
    let rest = &b[i..];
    if rest.is_empty() {
        return true;
    }
    let mut j = 0;
    while matches!(rest.get(j), Some(b' ' | b'\t')) {
        j += 1;
    }
    let zone = &rest[j..];
    match zone {
        [b'Z'] => true,
        [b'-' | b'+', tail @ ..] => {
            let (hours, after) = match tail {
                [a, d, after @ ..] if (b'0'..=b'2').contains(a) && d.is_ascii_digit() => {
                    // `[012]?[0-9]` may also have read one digit, if the next is `:` or the end.
                    (true, after)
                }
                [d, after @ ..] if d.is_ascii_digit() => (true, after),
                _ => (false, tail),
            };
            if !hours {
                return false;
            }
            let ok_after = |after: &[u8]| match after {
                [] => true,
                [b':', a, c] => a.is_ascii_digit() && c.is_ascii_digit(),
                _ => false,
            };
            if ok_after(after) {
                return true;
            }
            // Backtrack: one hour digit.
            match tail {
                [d, after @ ..] if d.is_ascii_digit() => ok_after(after),
                _ => false,
            }
        }
        _ => false,
    }
}

/// JavaScript's `parseFloat` on a string the tests admitted (digits, sign, dot, exponent).
fn parse_float(s: &str) -> f64 {
    s.parse::<f64>().unwrap_or(f64::NAN)
}

/// JavaScript's `parseInt(digits, radix)` on digits of that radix (no sign): `NaN` when empty.
fn parse_int(digits: &str, radix: u32) -> f64 {
    if digits.is_empty() {
        return f64::NAN;
    }
    if radix == 10 {
        return parse_float(digits);
    }
    // A power-of-two radix: exact bits, rounded to nearest, ties to even (as V8 does).
    let bits_per = radix.trailing_zeros();
    let mut bits: Vec<bool> = Vec::new();
    for c in digits.chars() {
        let Some(d) = c.to_digit(radix) else {
            break;
        };
        for k in (0..bits_per).rev() {
            bits.push((d >> k) & 1 == 1);
        }
    }
    let Some(first_one) = bits.iter().position(|&b| b) else {
        return 0.0;
    };
    let bits = &bits[first_one..];
    if bits.len() <= 64 {
        let n = bits.iter().fold(0u64, |n, &b| (n << 1) | u64::from(b));
        return n as f64;
    }
    // The top 64 bits with a sticky bit for the rest, then scaled: one rounding, as `n as f64`
    // rounds 64 bits to 53 to nearest, ties to even.
    let top = bits[..64]
        .iter()
        .fold(0u64, |n, &b| (n << 1) | u64::from(b));
    let sticky = bits[64..].iter().any(|&b| b);
    let mut x = (top | u64::from(sticky)) as f64;
    for _ in 64..bits.len() {
        x *= 2.0;
    }
    x
}

/// `Number(p)` on a part of a sexagesimal number (digits, maybe one dot).
fn number(p: &str) -> f64 {
    if p.is_empty() {
        return 0.0;
    }
    parse_float(p)
}

fn parse_sexagesimal(s: &str) -> f64 {
    let sign = s.chars().next();
    let parts = strip_sign(s).replace('_', "");
    let res = parts
        .split(':')
        .fold(0.0, |res: f64, p| res * 60.0 + number(p));
    if sign == Some('-') { -res } else { res }
}

/// The YAML 1.1 `intResolve`.
fn int11(s: &str, offset: usize, radix: u32) -> f64 {
    let sign = s.chars().next();
    let offset = if matches!(sign, Some('-' | '+')) {
        offset + 1
    } else {
        offset
    };
    let digits = s.get(offset..).unwrap_or("").replace('_', "");
    let n = parse_int(&digits, radix);
    if sign == Some('-') { -n } else { n }
}

/// `tag.resolve(value)`: the value, or `Err` where the package's resolve throws.
pub fn resolve(t: ScalarTag, owned: StrVal, text: &Text) -> Result<Value, StrVal> {
    let value = owned.get(text);
    let s = || ascii(value).unwrap_or_default();
    Ok(match t {
        ScalarTag::Str => return Ok(Value::Str(owned)),
        ScalarTag::Null => Value::Null,
        ScalarTag::Bool => {
            Value::Bool(matches!(value.first(), Some(&c) if c == u(b't') || c == u(b'T')))
        }
        ScalarTag::True11 => Value::Bool(true),
        ScalarTag::False11 => Value::Bool(false),
        ScalarTag::IntOct => Value::Num(parse_int(s().get(2..).unwrap_or(""), 8)),
        ScalarTag::Int => {
            let s = s();
            let n = parse_float(&s);
            Value::Num(n)
        }
        ScalarTag::IntHex => Value::Num(parse_int(s().get(2..).unwrap_or(""), 16)),
        ScalarTag::FloatNaN => {
            let s = s();
            let lower = s
                .get(s.len().saturating_sub(3)..)
                .unwrap_or("")
                .to_ascii_lowercase();
            Value::Num(if lower == "nan" {
                f64::NAN
            } else if s.starts_with('-') {
                f64::NEG_INFINITY
            } else {
                f64::INFINITY
            })
        }
        ScalarTag::FloatExp | ScalarTag::Float => Value::Num(parse_float(&s())),
        ScalarTag::FloatExp11 | ScalarTag::Float11 => {
            Value::Num(parse_float(&s().replace('_', "")))
        }
        ScalarTag::IntBin11 => Value::Num(int11(&s(), 2, 2)),
        ScalarTag::IntOct11 => Value::Num(int11(&s(), 1, 8)),
        ScalarTag::Int11 => Value::Num(int11(&s(), 0, 10)),
        ScalarTag::IntHex11 => Value::Num(int11(&s(), 2, 16)),
        ScalarTag::IntTime | ScalarTag::FloatTime => Value::Num(parse_sexagesimal(&s())),
        ScalarTag::Timestamp => {
            if ascii(value).is_some_and(|s| is_timestamp(&s)) {
                Value::Unique
            } else {
                return Err(owned);
            }
        }
        ScalarTag::Binary | ScalarTag::Merge => Value::Unique,
    })
}
