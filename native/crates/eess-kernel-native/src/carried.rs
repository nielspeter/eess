//! Half of a surrogate pair alone, carried in a Rust `String` (findings 5400, 5401). JavaScript
//! holds such a text and Rust cannot: where eess's answer quotes one (a finding's text a caller
//! hands over, a baseline's finding quoting a recorded rule), each lone half stands in as a
//! character of Plane 16's private use area, U+10D800 plus its offset from U+D800, and is put back
//! where the text leaves the engine: as `\udXXX` in a JSON text (as `JSON.stringify` writes it, and
//! as the host's `JSON.parse` makes the half again), as its code unit where JavaScript reads one
//! (`units`), and as U+FFFD where Node writes the text out as UTF-8 (a hash's input).
//!
//! A text that already holds such a character could not be told from a stand-in: where one would be
//! carried, it is declined by name ([`request`], [`text_of_units`] give `None` or an error).

use std::borrow::Cow;

const BASE: u32 = 0x10_D800 - 0xD800;

/// Whether `c` is a lone half's stand-in.
pub fn is_stand_in(c: char) -> bool {
    (BASE + 0xD800..=BASE + 0xDFFF).contains(&u32::from(c))
}

/// Whether `text` holds a lone half's stand-in (or the character itself).
pub fn holds_stand_in(text: &str) -> bool {
    text.chars().any(is_stand_in)
}

/// The stand-in of a lone half (`unit` in U+D800..=U+DFFF).
pub fn stand_in(unit: u16) -> Option<char> {
    char::from_u32(BASE + u32::from(unit)).filter(|&c| is_stand_in(c))
}

/// The lone half a stand-in carries.
pub(crate) fn lone_of(c: char) -> Option<u16> {
    if !is_stand_in(c) {
        return None;
    }
    u16::try_from(u32::from(c) - BASE).ok()
}

/// A text of UTF-16 code units, each lone half as its stand-in; `None` where the text holds a
/// stand-in's character itself.
pub fn text_of_units(units: &[u16]) -> Option<String> {
    let mut text = String::with_capacity(units.len());
    for decoded in char::decode_utf16(units.iter().copied()) {
        match decoded {
            Ok(c) if is_stand_in(c) => return None,
            Ok(c) => text.push(c),
            Err(lone) => text.push(stand_in(lone.unpaired_surrogate())?),
        }
    }
    Some(text)
}

/// A carried text's UTF-16 code units, as JavaScript holds it: each stand-in its lone half.
pub fn units(text: &str) -> Vec<u16> {
    let mut out = Vec::with_capacity(text.len());
    for c in text.chars() {
        match lone_of(c) {
            Some(lone) => out.push(lone),
            None => out.extend_from_slice(c.encode_utf16(&mut [0; 2])),
        }
    }
    out
}

/// A carried text as Node writes it out as UTF-8 (`hash.update`, a stream): each lone half U+FFFD.
pub fn node_written(text: &str) -> Cow<'_, str> {
    if !holds_stand_in(text) {
        return Cow::Borrowed(text);
    }
    Cow::Owned(
        text.chars()
            .map(|c| if is_stand_in(c) { '\u{FFFD}' } else { c })
            .collect(),
    )
}

/// A JSON text whose strings hold stand-ins, as `JSON.stringify` writes such strings: each lone
/// half as `\udXXX`. serde_json writes every character past ASCII as itself, inside a string, so a
/// stand-in is found only there.
pub fn json_escaped(json: &str) -> Cow<'_, str> {
    if !holds_stand_in(json) {
        return Cow::Borrowed(json);
    }
    let mut out = String::with_capacity(json.len() + 8);
    for c in json.chars() {
        match lone_of(c) {
            Some(lone) => out.push_str(&format!("\\u{lone:04x}")),
            None => out.push(c),
        }
    }
    Cow::Owned(out)
}

/// A JSON text a host wrote with `JSON.stringify`, its lone halves (`\udXXX` escapes that are not
/// a pair) as stand-ins, which serde_json reads: `Ok(None)` where it holds none (the text as it
/// is), `Err` where it holds one and also a stand-in's character, written or escaped as a pair.
pub fn request(json: &str) -> Result<Option<String>, String> {
    if !json.contains("\\u") {
        return Ok(None);
    }
    let bytes = json.as_bytes();
    let escape = |at: usize| -> Option<u16> {
        if bytes.get(at..at + 2) != Some(b"\\u".as_slice()) {
            return None;
        }
        let hex = bytes.get(at + 2..at + 6)?;
        u16::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()
    };
    let (mut out, mut copied, mut at, mut carried) = (String::new(), 0, 0, false);
    while at < bytes.len() {
        if bytes[at] != b'\\' {
            at += 1;
            continue;
        }
        let Some(unit) = escape(at) else {
            at += 2;
            continue;
        };
        let pair = (0xD800..0xDC00).contains(&unit)
            && escape(at + 6).is_some_and(|low| (0xDC00..0xE000).contains(&low));
        if pair {
            let low = escape(at + 6).unwrap_or_default();
            let c = char::decode_utf16([unit, low]).next().and_then(Result::ok);
            if c.is_some_and(is_stand_in) {
                return Err(held_already());
            }
            at += 12;
            continue;
        }
        if let Some(c) = stand_in(unit) {
            out.push_str(&json[copied..at]);
            out.push(c);
            carried = true;
            copied = at + 6;
        }
        at += 6;
    }
    if !carried {
        return Ok(None);
    }
    if holds_stand_in(json) {
        return Err(held_already());
    }
    out.push_str(&json[copied..]);
    Ok(Some(out))
}

fn held_already() -> String {
    "a request that holds half of a surrogate pair alone and a character of U+10D800 to U+10DFFF, which eess-native uses to carry such a half and so cannot tell from one (finding 5401)".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lone_half_is_carried_and_put_back_as_javascript_has_it() {
        let units = [
            u16::from(b'm'),
            0xD800,
            u16::from(b' '),
            0xD83D,
            0xDE00,
            0xDFFF,
        ];
        let text = text_of_units(&units).unwrap();
        assert_eq!(text.chars().count(), 5);
        assert_eq!(super::units(&text), units);
        assert_eq!(node_written(&text), "m\u{FFFD} 😀\u{FFFD}");
        let json = serde_json::json!({ "message": text }).to_string();
        assert_eq!(json_escaped(&json), r#"{"message":"m\ud800 😀\udfff"}"#);
        // A text that holds a stand-in's character itself is not carried.
        assert_eq!(text_of_units(&[0xDBF6, 0xDC00]), None);
        assert_eq!(node_written("plain"), "plain");
    }

    #[test]
    fn a_request_s_lone_halves_are_read_and_nothing_else_moves() {
        // As `JSON.stringify` writes them: lone halves escaped, a pair as itself; an escaped
        // backslash before a `u` is no escape.
        let given = r#"{"a":"m \ud800","b":"\\ud800","c":"😀","d":"\uD83D\uDE00","e":"x\udfff\""}"#;
        let read = request(given).unwrap().unwrap();
        let value: serde_json::Value = serde_json::from_str(&read).unwrap();
        assert_eq!(units(value["a"].as_str().unwrap()), [109, 32, 0xD800]);
        assert_eq!(value["b"], "\\ud800");
        assert_eq!(value["d"], "😀");
        assert_eq!(units(value["e"].as_str().unwrap()), [120, 0xDFFF, 34]);
        let written = json_escaped(&value.to_string()).into_owned();
        assert!(written.contains(r#""a":"m \ud800""#), "{written}");
        assert!(written.contains(r#""b":"\\ud800""#), "{written}");
        // None to carry: the text as it is.
        assert_eq!(request(r#"{"a":"\u00e9 \\ud800"}"#), Ok(None));
        assert_eq!(request("{}"), Ok(None));
        // A stand-in's character itself beside a lone half, written or as an escaped pair.
        assert!(request("{\"a\":\"\\ud800\u{10D800}\"}").is_err());
        assert!(request(r#"{"a":"\ud800","b":"\uDBF6\uDC00"}"#).is_err());
        // The refusal names what it cannot tell apart, and the record that says why.
        let refused = request(r#"{"a":"\ud800","b":"\uDBF6\uDC00"}"#).unwrap_err();
        assert!(
            refused
                .contains("half of a surrogate pair alone and a character of U+10D800 to U+10DFFF")
                && refused.ends_with("(finding 5401)"),
            "{refused}"
        );
        // A stand-in's character with no lone half is no business of this reader.
        assert_eq!(request("{\"a\":\"\u{10D800}\"}"), Ok(None));
    }
}
