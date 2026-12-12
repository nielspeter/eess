//! The pattern helpers of eess-ts's `helpers/matchers.ts` that are functions of text alone.

/// `text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')`
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if ".*+?^${}()|[]\\".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// `anyCase(word)`: a pattern that matches the word in any casing, letter by letter. A character
/// class while both case mappings are one character, an alternation when either is not (`ß` upper
/// is `SS`), and a character with no case escaped as it is. `[...word]` walks code points, as
/// `chars()` does.
pub fn any_case(word: &str) -> String {
    word.chars()
        .map(|c| {
            let lower: String = c.to_lowercase().collect();
            let upper: String = c.to_uppercase().collect();
            if lower == upper {
                return escape(&c.to_string());
            }
            // `.length`: UTF-16 units, so a letter outside the BMP is an alternation too.
            if upper.encode_utf16().count() == 1 && lower.encode_utf16().count() == 1 {
                format!("[{}{}]", escape(&upper), escape(&lower))
            } else {
                format!("(?:{}|{})", escape(&upper), escape(&lower))
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::any_case;

    #[test]
    fn a_letter_is_a_class_a_two_letter_mapping_an_alternation_and_syntax_is_escaped() {
        assert_eq!(any_case("a+b"), "[Aa]\\+[Bb]");
        assert_eq!(any_case("ß"), "(?:SS|ß)");
    }
}
