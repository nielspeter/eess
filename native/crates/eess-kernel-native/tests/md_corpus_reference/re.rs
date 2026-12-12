//! COPIED, unchanged, from proto/md-corpus/src/re.rs: what kernel.rs calls of it.
#![expect(
    dead_code,
    reason = "the reference copy is compiled whole; the tests call only part of it"
)]
pub type Text = Vec<u16>;

pub fn units(s: &str) -> Text {
    s.encode_utf16().collect()
}
pub fn string(t: &[u16]) -> String {
    String::from_utf16_lossy(t)
}
/// JavaScript's `\s`, which is also what `trim()` removes.
pub fn js_space(c: u16) -> bool {
    matches!(c, 0x09..=0x0d | 0x20 | 0xa0 | 0x1680 | 0x2000..=0x200a | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000 | 0xfeff)
}
fn js_space_char(c: char) -> bool {
    (c as u32) < 0x10000 && js_space(c as u16)
}
/// `s.replace(/\s+/g, ' ').trim()`
pub fn collapse(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut pending = false;
    for c in s.chars() {
        if js_space_char(c) {
            pending = true;
        } else {
            if pending && !out.is_empty() {
                out.push(' ');
            }
            pending = false;
            out.push(c);
        }
    }
    out
}
