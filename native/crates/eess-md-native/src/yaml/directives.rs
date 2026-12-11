//! The `yaml` package's directives (`doc/directives.js`): `%YAML` and `%TAG` lines, and the tag
//! names they resolve.

const fn u(c: u8) -> u16 {
    c as u16
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Version {
    V11,
    V12,
}

#[derive(Clone)]
pub struct Directives {
    pub version: Version,
    pub explicit: bool,
    /// `%TAG` handles and prefixes; a handle set again replaces its prefix. The default `!!`
    /// handle is not stored: it applies unless a `%TAG` line sets `!!`.
    tags: Vec<(Vec<u16>, Vec<u16>)>,
    at_next_document: bool,
}

fn default_tags() -> Vec<(Vec<u16>, Vec<u16>)> {
    Vec::new()
}

const DEFAULT_PREFIX: &str = "tag:yaml.org,2002:";

/// A diagnostic from a directive: the offset in the line, and whether it is only a warning.
pub struct DirectiveError {
    pub offset: i64,
    pub warning: bool,
}

/// JavaScript's `String.prototype.trim` whitespace (WhiteSpace and LineTerminator).
pub fn is_js_space(c: u16) -> bool {
    matches!(
        c,
        0x09 | 0x0A | 0x0B | 0x0C | 0x0D | 0x20 | 0xA0 | 0x1680 | 0x2000
            ..=0x200A | 0x2028 | 0x2029 | 0x202F | 0x205F | 0x3000 | 0xFEFF
    )
}

fn js_trim(s: &[u16]) -> &[u16] {
    let start = s.iter().position(|&c| !is_js_space(c)).unwrap_or(s.len());
    let end = s
        .iter()
        .rposition(|&c| !is_js_space(c))
        .map_or(start, |e| e + 1);
    s.get(start..end.max(start)).unwrap_or(&[])
}

fn eq(s: &[u16], ascii: &str) -> bool {
    s.len() == ascii.len() && s.iter().zip(ascii.bytes()).all(|(&a, b)| a == u16::from(b))
}

impl Directives {
    pub fn new() -> Directives {
        Directives {
            version: Version::V12,
            explicit: false,
            tags: default_tags(),
            at_next_document: false,
        }
    }

    /// `atDocument()`: the directives of the document that starts now; the stream's are reset
    /// as the version's spec says.
    pub fn at_document(&mut self) -> Directives {
        let res = Directives {
            version: self.version,
            explicit: self.explicit,
            tags: self.tags.clone(),
            at_next_document: false,
        };
        match self.version {
            Version::V11 => self.at_next_document = true,
            Version::V12 => {
                self.at_next_document = false;
                self.explicit = false;
                self.version = Version::V12;
                self.tags = default_tags();
            }
        }
        res
    }

    /// `add(line, onError)`: reads one directive line; its diagnostics, in order.
    pub fn add(&mut self, line: &[u16]) -> Vec<DirectiveError> {
        let mut errors = Vec::new();
        if self.at_next_document {
            self.explicit = false;
            self.version = Version::V11;
            self.tags = default_tags();
            self.at_next_document = false;
        }
        let trimmed = js_trim(line);
        let mut parts: Vec<&[u16]> = trimmed
            .split(|&c| c == u(b' ') || c == u(b'\t'))
            .filter(|p| !p.is_empty())
            .collect();
        // `''.split(/[ \t]+/)` is `['']`; a trimmed line never starts or ends with a separator.
        if parts.is_empty() {
            parts.push(&[]);
        }
        let name = parts.remove(0);
        if eq(name, "%TAG") {
            if parts.len() != 2 {
                errors.push(DirectiveError {
                    offset: 0,
                    warning: false,
                });
                if parts.len() < 2 {
                    return errors;
                }
            }
            if let (Some(handle), Some(prefix)) = (parts.first(), parts.get(1)) {
                let (handle, prefix) = (handle.to_vec(), prefix.to_vec());
                match self.tags.iter_mut().find(|(h, _)| *h == handle) {
                    Some(entry) => entry.1 = prefix,
                    None => self.tags.push((handle, prefix)),
                }
            }
        } else if eq(name, "%YAML") {
            self.explicit = true;
            if parts.len() != 1 {
                errors.push(DirectiveError {
                    offset: 0,
                    warning: false,
                });
                return errors;
            }
            let version = parts.first().copied().unwrap_or(&[]);
            if eq(version, "1.1") {
                self.version = Version::V11;
            } else if eq(version, "1.2") {
                self.version = Version::V12;
            } else {
                errors.push(DirectiveError {
                    offset: 6,
                    warning: is_version_like(version),
                });
            }
        } else {
            errors.push(DirectiveError {
                offset: 0,
                warning: true,
            });
        }
        errors
    }

    /// `tagName(source, onError)`: the resolved tag name (possibly empty, which the package reads
    /// as no tag), or `None`; and whether it reported an error.
    pub fn tag_name(&self, source: &[u16]) -> (Option<Vec<u16>>, bool) {
        if eq(source, "!") {
            return (Some(source.to_vec()), false);
        }
        if source.first() != Some(&u(b'!')) {
            return (None, true);
        }
        if source.get(1) == Some(&u(b'<')) {
            // `source.slice(2, -1)`.
            let verbatim = source.get(2..source.len().saturating_sub(1)).unwrap_or(&[]);
            if eq(verbatim, "!") || eq(verbatim, "!!") {
                return (None, true);
            }
            let error = source.last() != Some(&u(b'>'));
            return (Some(verbatim.to_vec()), error);
        }
        // `/^(.*!)([^!]*)$/s`: the handle runs to the last `!`.
        let last_bang = source.iter().rposition(|&c| c == u(b'!')).unwrap_or(0);
        let handle = source.get(..=last_bang).unwrap_or(&[]);
        let suffix = source.get(last_bang + 1..).unwrap_or(&[]);
        let mut error = suffix.is_empty();
        let default_prefix: Vec<u16>;
        let prefix = match self.tags.iter().find(|(h, _)| h.as_slice() == handle) {
            Some((_, p)) => Some(p),
            None if eq(handle, "!!") => {
                default_prefix = DEFAULT_PREFIX.encode_utf16().collect();
                Some(&default_prefix)
            }
            None => None,
        };
        if let Some(prefix) = prefix.filter(|p| !p.is_empty()) {
            return match decode_uri_component(suffix) {
                Some(decoded) => {
                    let mut name = prefix.clone();
                    name.extend(decoded);
                    (Some(name), error)
                }
                None => (None, true),
            };
        }
        if eq(handle, "!") {
            return (Some(source.to_vec()), error);
        }
        error = true;
        (None, error)
    }
}

/// `/^\d+\.\d+$/`.
fn is_version_like(v: &[u16]) -> bool {
    let Some(dot) = v.iter().position(|&c| c == u(b'.')) else {
        return false;
    };
    let digits = |s: &[u16]| !s.is_empty() && s.iter().all(|&c| (u(b'0')..=u(b'9')).contains(&c));
    digits(v.get(..dot).unwrap_or(&[])) && digits(v.get(dot + 1..).unwrap_or(&[]))
}

fn hex(c: u16) -> Option<u8> {
    u8::try_from(c)
        .ok()
        .and_then(|c| (c as char).to_digit(16))
        .and_then(|d| u8::try_from(d).ok())
}

/// `decodeURIComponent`, or `None` where it throws a `URIError`.
pub fn decode_uri_component(s: &[u16]) -> Option<Vec<u16>> {
    let mut out = Vec::with_capacity(s.len());
    let mut k = 0;
    let byte_at = |k: usize| -> Option<u8> {
        if s.get(k) != Some(&u(b'%')) {
            return None;
        }
        Some(hex(*s.get(k + 1)?)? * 16 + hex(*s.get(k + 2)?)?)
    };
    while k < s.len() {
        let c = *s.get(k)?;
        if c != u(b'%') {
            out.push(c);
            k += 1;
            continue;
        }
        let b = byte_at(k)?;
        k += 3;
        if b < 0x80 {
            out.push(u16::from(b));
            continue;
        }
        let n = b.leading_ones() as usize;
        if n == 1 || n > 4 {
            return None;
        }
        let mut octets = vec![b];
        for _ in 1..n {
            let b = byte_at(k)?;
            if b & 0xC0 != 0x80 {
                return None;
            }
            octets.push(b);
            k += 3;
        }
        let decoded = std::str::from_utf8(&octets).ok()?;
        out.extend(decoded.encode_utf16());
    }
    Some(out)
}
