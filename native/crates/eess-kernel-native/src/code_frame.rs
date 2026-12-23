//! `code-frame.ts`: the source around one line, as a report prints it.

/// `generateCodeFrame(sourceText, targetLine, { contextLines })`; `""` when there is no such line.
pub fn generate_code_frame(source: &str, target_line: u32, context_lines: usize) -> String {
    generate_code_frame_in(source, &line_breaks(source), target_line, context_lines)
}

/// The byte offset of each `\n` in `source`: what [`generate_code_frame_in`] reads its lines by.
fn line_breaks(source: &str) -> Vec<usize> {
    source
        .bytes()
        .enumerate()
        .filter_map(|(i, b)| (b == b'\n').then_some(i))
        .collect()
}

/// [`generate_code_frame`] of a text whose line breaks were found once ([`line_breaks`]), for a
/// caller that frames many lines of one text (bug 0703): only the lines framed are read.
pub fn generate_code_frame_in(
    source: &str,
    breaks: &[usize],
    target_line: u32,
    context_lines: usize,
) -> String {
    generate_code_frame_to(source, breaks, (target_line, target_line), context_lines)
}

/// [`generate_code_frame_in`] that shows every line up to `to`, where that lies beyond the context: the `def` of a function
/// whose finding is at its first decorator (bug 0859).
pub fn generate_code_frame_to(
    source: &str,
    breaks: &[usize],
    (target_line, to): (u32, u32),
    context_lines: usize,
) -> String {
    if source.is_empty() {
        return String::new();
    }
    // `source.split('\n')`'s lines: one more than its line breaks.
    let count = breaks.len() + 1;
    let line = |i: usize| {
        let from = i
            .checked_sub(1)
            .and_then(|p| breaks.get(p))
            .map_or(0, |b| b + 1);
        let to = breaks.get(i).copied().unwrap_or(source.len());
        source.get(from..to).unwrap_or_default()
    };
    let target = target_line as usize;
    if target < 1 || target > count {
        return String::new();
    }
    let start = (target - 1).saturating_sub(context_lines);
    let end = (target + context_lines).max(to as usize).min(count);
    let width = end.to_string().len();
    let frame: Vec<String> = (start..end)
        .map(|i| {
            format!(
                "  {} {:>width$} | {}",
                if i + 1 == target { '>' } else { ' ' },
                i + 1,
                line(i)
            )
        })
        .collect();
    frame.join("\n")
}

/// The frame with the default three lines of context; `None` where JavaScript's `''` reads as absent,
/// but for an empty file: eess-ts's `createViolation` writes its `''` (finding 5828).
pub fn code_frame(source: &str, target_line: u32) -> Option<String> {
    if source.is_empty() {
        return Some(String::new());
    }
    let frame = generate_code_frame(source, target_line, 3);
    (!frame.is_empty()).then_some(frame)
}

#[cfg(test)]
mod tests {
    /// eess-ts's `createViolation` frames a finding in an empty file as `''`, which its JSON report
    /// keeps (`codeFrame ?? null`): a frame, not none (finding 5828).
    #[test]
    fn an_empty_file_s_frame_is_empty_not_none() {
        assert_eq!(super::code_frame("", 1), Some(String::new()));
        assert_eq!(super::code_frame("a\n", 9), None);
    }

    /// Bug 0703: a frame read by the text's line breaks found once is the frame `split` reads, for
    /// every line and context of texts with empty lines, a last line with and without its break,
    /// and characters of more than one byte.
    #[test]
    fn a_frame_by_line_breaks_is_the_frame_by_split() {
        fn by_split(source: &str, target_line: u32, context_lines: usize) -> String {
            if source.is_empty() {
                return String::new();
            }
            let lines: Vec<&str> = source.split('\n').collect();
            let target = target_line as usize;
            if target < 1 || target > lines.len() {
                return String::new();
            }
            let start = (target - 1).saturating_sub(context_lines);
            let end = (target + context_lines).min(lines.len());
            let width = end.to_string().len();
            (start..end)
                .map(|i| {
                    let mark = if i + 1 == target { '>' } else { ' ' };
                    format!("  {mark} {:>width$} | {}", i + 1, lines[i])
                })
                .collect::<Vec<_>>()
                .join("\n")
        }
        let texts = [
            "",
            "a",
            "a\n",
            "\n\n",
            "é\n😀 b\n\nc\r\nd",
            "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n",
        ];
        for text in texts {
            for line in 0..15 {
                for context in [0, 1, 3, 20] {
                    assert_eq!(
                        super::generate_code_frame(text, line, context),
                        by_split(text, line, context),
                        "{text:?} line {line} context {context}"
                    );
                }
            }
        }
    }
}
