//! JavaScript's own behaviours the kernel's text depends on.

/// What `String.prototype.trim` and the regex class `\s` call white space.
pub fn is_space(c: char) -> bool {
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

/// `text.trim()`
pub fn trim(text: &str) -> &str {
    text.trim_matches(is_space)
}

/// `text.trimEnd()`
pub fn trim_end(text: &str) -> &str {
    text.trim_end_matches(is_space)
}

/// `text.replace(/\s+/g, ' ')`
pub fn collapse_spaces(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_space = false;
    for c in text.chars() {
        if is_space(c) {
            if !in_space {
                out.push(' ');
            }
            in_space = true;
        } else {
            out.push(c);
            in_space = false;
        }
    }
    out
}

/// `text.length`: UTF-16 code units.
pub fn length(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

/// `String(number)` (`Number::toString`, ECMA-262 6.1.6.1.20) for the numbers a report carries (a
/// count, a measurement): the shortest digits that read back as the number, written out from 1e-6
/// to below 1e21 and with an exponent outside that range.
pub fn number(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_string();
    }
    if value.is_infinite() {
        return if value.is_sign_negative() {
            "-Infinity"
        } else {
            "Infinity"
        }
        .to_string();
    }
    if value == 0.0 {
        return "0".to_string();
    }
    // `{:e}` writes the shortest digits that read back as the number: `d.ddde<exponent>`.
    let shortest = format!("{:e}", value.abs());
    let (mantissa, exponent) = shortest.split_once('e').unwrap_or((&shortest, "0"));
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    // The decimal point's place after the first digit is the exponent; JavaScript's `n` is one more.
    let Ok(n) = exponent.parse::<i64>().map(|e| e + 1) else {
        return format!("{value}");
    };
    // Not zero (answered above), so the sign is the number's.
    let sign = if value.is_sign_negative() { "-" } else { "" };
    let k = digits.chars().count();
    let point = usize::try_from(n).ok();
    let laid_out = match point {
        Some(n) if n <= 21 && k <= n => format!("{digits}{}", "0".repeat(n - k)),
        Some(n) if (1..=21).contains(&n) => {
            let (whole, fraction) = digits.split_at_checked(n).unwrap_or((&digits, ""));
            format!("{whole}.{fraction}")
        }
        _ if n > -6 && n <= 0 => {
            let zeros = usize::try_from(-n).unwrap_or(0);
            format!("0.{}{digits}", "0".repeat(zeros))
        }
        _ => {
            let (first, rest) = digits.split_at_checked(1).unwrap_or((&digits, ""));
            let fraction = if rest.is_empty() {
                String::new()
            } else {
                format!(".{rest}")
            };
            let e = n - 1;
            format!("{first}{fraction}e{}{e}", if e >= 0 { "+" } else { "" })
        }
    };
    format!("{sign}{laid_out}")
}

/// A number as `JSON.stringify` writes it: an integer has no fraction. (A fraction serde_json
/// writes as Rust's shortest form, which agrees with JavaScript's but from 1e-6 to below 1e-5,
/// and an integer of 2^63 or more as its exponent form: finding 5043.)
pub fn json_number(value: f64) -> serde_json::Value {
    // An integer is written with every digit (`{:.0}`), and is an `i64` when it fits one.
    if value.is_finite()
        && value.fract() == 0.0
        && let Ok(integer) = format!("{value:.0}").parse::<i64>()
    {
        return serde_json::Value::from(integer);
    }
    serde_json::Number::from_f64(value).map_or(serde_json::Value::Null, serde_json::Value::Number)
}

/// `JSON.stringify(value, null, 2)`
pub fn json_pretty(value: &serde_json::Value) -> String {
    #[expect(
        clippy::expect_used,
        reason = "a serde_json Value has string keys only, so writing it to a String cannot fail"
    )]
    serde_json::to_string_pretty(value).expect("json")
}

/// [`json_pretty`] of a value written as it is serialised (`JSON.stringify(value, null, 2)`), its
/// keys text only: what `serde_json` writes of a `Value` the same.
pub fn json_pretty_of(value: &impl serde::Serialize) -> String {
    let mut out = Vec::new();
    #[expect(
        clippy::expect_used,
        reason = "a value whose keys are text only, written into a Vec, cannot fail"
    )]
    serde_json::to_writer_pretty(&mut out, value).expect("json");
    String::from_utf8(out).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

/// `a < b ? -1 : a > b ? 1 : 0` on JavaScript strings: by UTF-16 code unit, not by code point.
pub fn compare(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// What `.` does not match without the `s` flag.
pub fn is_line_terminator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// `fs.readFileSync(path, 'utf8')`: invalid sequences become U+FFFD, a byte order mark stays.
pub fn read_utf8(path: &str) -> std::io::Result<String> {
    let bytes = std::fs::read(path)?;
    Ok(match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
    })
}

/// libuv's name and description of an error number (`uv_err_name`, `uv_strerror`), as Node's `fs`
/// reports an error, for those a walk, a read or a write meets; `None` for any other (finding 5004:
/// Node names them too).
pub fn uv(errno: i32) -> Option<(&'static str, &'static str)> {
    #[cfg(target_os = "macos")]
    const LOOP: i32 = 62;
    #[cfg(not(target_os = "macos"))]
    const LOOP: i32 = 40;
    #[cfg(target_os = "macos")]
    const NAME_TOO_LONG: i32 = 63;
    #[cfg(not(target_os = "macos"))]
    const NAME_TOO_LONG: i32 = 36;
    Some(match errno {
        1 => ("EPERM", "operation not permitted"),
        2 => ("ENOENT", "no such file or directory"),
        5 => ("EIO", "i/o error"),
        13 => ("EACCES", "permission denied"),
        20 => ("ENOTDIR", "not a directory"),
        21 => ("EISDIR", "illegal operation on a directory"),
        24 => ("EMFILE", "too many open files"),
        28 => ("ENOSPC", "no space left on device"),
        30 => ("EROFS", "read-only file system"),
        n if n == LOOP => ("ELOOP", "too many symbolic links encountered"),
        n if n == NAME_TOO_LONG => ("ENAMETOOLONG", "name too long"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `String(n)` and `JSON.stringify(n)` as Node 24 answers them (finding 5043): an exponent
    /// below 1e-6 and from 1e21, written with its sign, every digit of an integer below 1e21.
    #[test]
    fn a_number_is_written_as_javascript_writes_it() {
        for (value, text) in [
            (1e-7, "1e-7"),
            (0.000_001, "0.000001"),
            (0.000_005, "0.000005"),
            (1e21, "1e+21"),
            (1.5e300, "1.5e+300"),
            (-2.5e-9, "-2.5e-9"),
            (9.5e15, "9500000000000000"),
            (1e16, "10000000000000000"),
            (123_456_789_012_345_680_000.0, "123456789012345680000"),
            (-0.0, "0"),
            (2.5, "2.5"),
            (-12.0, "-12"),
            (0.1, "0.1"),
            (f64::NAN, "NaN"),
            (f64::NEG_INFINITY, "-Infinity"),
        ] {
            assert_eq!(number(value), text, "{value:e}");
        }
        for (value, text) in [
            (9.5e15, "9500000000000000"),
            (1e16, "10000000000000000"),
            (-12.0, "-12"),
            (2.5, "2.5"),
        ] {
            assert_eq!(json_number(value).to_string(), text, "{value:e}");
        }
    }

    /// libuv's code and description of each error number the table names, as Node gives them
    /// (`util.getSystemErrorMap()`, Node 24 on Linux).
    #[cfg(target_os = "linux")]
    #[test]
    fn each_error_number_is_named_as_node_names_it() {
        for (errno, code, description) in [
            (1, "EPERM", "operation not permitted"),
            (2, "ENOENT", "no such file or directory"),
            (5, "EIO", "i/o error"),
            (13, "EACCES", "permission denied"),
            (20, "ENOTDIR", "not a directory"),
            (21, "EISDIR", "illegal operation on a directory"),
            (24, "EMFILE", "too many open files"),
            (28, "ENOSPC", "no space left on device"),
            (30, "EROFS", "read-only file system"),
            (36, "ENAMETOOLONG", "name too long"),
            (40, "ELOOP", "too many symbolic links encountered"),
        ] {
            assert_eq!(uv(errno), Some((code, description)), "errno {errno}");
        }
        assert_eq!(uv(23), None, "ENFILE is not in the table");
    }
}

#[cfg(test)]
mod pool {
    use super::*;
    use serde_json::Value;

    fn eess() -> Value {
        let doc: Value = serde_json::from_str(include_str!("../tests/eess_pool/js.json")).unwrap();
        assert_eq!(doc["schema"], "eess-pool-answers/1");
        doc
    }

    /// `String(number)` as Node writes it (`tests/eess_pool/record.mjs`): infinities, zero of each
    /// sign, both edges of the range written out, the smallest and largest numbers.
    #[test]
    fn numbers_are_written_as_javascript_writes_them() {
        for case in eess()["numbers"].as_array().unwrap() {
            let value = match case[0].as_str().unwrap() {
                "-0" => -0.0,
                "Infinity" => f64::INFINITY,
                "-Infinity" => f64::NEG_INFINITY,
                written => written.parse::<f64>().unwrap(),
            };
            assert_eq!(number(value), case[1].as_str().unwrap(), "{case}");
        }
    }

    /// `trim`, `trimEnd` and `replace(/\s+/g, ' ')` over each white space JavaScript names, and
    /// two it does not.
    #[test]
    fn white_space_is_javascript_s() {
        for case in eess()["trim"].as_array().unwrap() {
            let text = case[0].as_str().unwrap();
            assert_eq!(trim(text), case[1].as_str().unwrap(), "trim {case}");
            assert_eq!(trim_end(text), case[2].as_str().unwrap(), "trimEnd {case}");
            assert_eq!(
                collapse_spaces(text),
                case[3].as_str().unwrap(),
                "\\s+ {case}"
            );
        }
    }

    /// What `.` does not match, and what `readFileSync(path, 'utf8')` makes of a byte order mark,
    /// invalid bytes, a sequence cut short and an encoded surrogate.
    #[test]
    fn line_terminators_and_decoding_are_javascript_s() {
        let doc = eess();
        for case in doc["terminators"].as_array().unwrap() {
            let c = case[0].as_str().unwrap().chars().next().unwrap();
            assert_eq!(is_line_terminator(c), case[1] == true, "{case}");
        }
        let decoded = &doc["decoded"];
        assert_eq!(
            read_utf8(decoded["file"].as_str().unwrap()).unwrap(),
            decoded["text"].as_str().unwrap()
        );
    }
}
