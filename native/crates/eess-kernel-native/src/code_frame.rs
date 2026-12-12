//! `code-frame.ts`: the source around one line, as a report prints it.

/// `generateCodeFrame(sourceText, targetLine, { contextLines })`; `""` when there is no such line.
pub fn generate_code_frame(source: &str, target_line: u32, context_lines: usize) -> String {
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
    let frame: Vec<String> = (start..end)
        .map(|i| {
            format!(
                "  {} {:>width$} | {}",
                if i + 1 == target { '>' } else { ' ' },
                i + 1,
                lines[i]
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
}
