//! `format.ts` and `ansi.ts`: the terminal report.
use crate::paths;
use crate::violation::{MemberWriter, Thrown, Violation, Writing, remedy_repeats_message};

pub struct FormatOptions<'a> {
    /// `options.cwd ?? process.cwd()`: the folder each location is written relative to.
    pub cwd: &'a str,
    /// `process.cwd()`: what `path.relative` reads a relative `cwd` and a relative `file` from.
    pub base: &'a str,
    pub code_frames: bool,
    pub color: bool,
    /// The host that writes a member it holds, each time the report reads one (finding 5758).
    pub writer: Option<&'a dyn MemberWriter>,
}

impl<'a> FormatOptions<'a> {
    /// A run's own report: written from the working folder `cwd`, with code frames.
    pub fn in_folder(cwd: &'a str, color: bool, writer: Option<&'a dyn MemberWriter>) -> Self {
        FormatOptions {
            cwd,
            base: cwd,
            code_frames: true,
            color,
            writer,
        }
    }
}

fn wrap(on: bool, code: u8, reset: u8, text: &str) -> String {
    if on {
        format!("\x1b[{code}m{text}\x1b[{reset}m")
    } else {
        text.to_string()
    }
}

/// `ansi.ts`'s helper of that name (`bold`, `dim`, `red`, `yellow`, `cyan`, `gray`): its SGR codes
/// around the text when colour is on (as a [`crate::Session`] decides it), the text alone when off.
pub fn ansi(helper: &str, on: bool, text: &str) -> Option<String> {
    let (code, reset) = match helper {
        "bold" => (1, 22),
        "dim" => (2, 22),
        "red" => (31, 39),
        "yellow" => (33, 39),
        "cyan" => (36, 39),
        "gray" => (90, 39),
        _ => return None,
    };
    Some(wrap(on, code, reset, text))
}

fn named_rule(v: &Violation) -> String {
    match &v.rule_id {
        Some(id) if *id != v.rule => format!("{id} — {}", v.rule),
        _ => v.rule.clone(),
    }
}

fn truthy(text: &Option<String>) -> Option<&str> {
    text.as_deref().filter(|t| !t.is_empty())
}

fn single(
    v: &Violation,
    index: usize,
    total: usize,
    reason: Option<&str>,
    options: &FormatOptions,
) -> Result<String, Thrown> {
    let c = options.color;
    let (bold, dim) = (|t: &str| wrap(c, 1, 22, t), |t: &str| wrap(c, 2, 22, t));
    let counter = bold(&wrap(
        c,
        31,
        39,
        &format!("Architecture Violation [{} of {total}]", index + 1),
    ));
    let rule_line = format!("  {} {}", dim("Rule:"), named_rule(v));
    // Each member as the host's object holds it (finding 5735), one it holds written there, in
    // the template's order (finding 5758): `${v.message}`, `String(v.line)`, `${v.element}`.
    let w = options.writer;
    let message = v.text_of("message", &v.message, Writing::Template, w)?;
    // `v.file ? … : …`: a `file` the host holds that is falsy (`0n`) is no location (finding 5874).
    let location = if v.file_is_falsy() {
        format!("  {message}")
    } else {
        // `path.relative(cwd, v.file) + ':' + String(v.line)`: a `file` the host holds is read
        // there by the host (finding 5864).
        let relative = match v.held("file") {
            Some(_) => v.text_of("file", "", Writing::Relative, w)?,
            None => paths::relative(options.base, options.cwd, &v.file),
        };
        let line = v.text_of("line", &v.line.to_string(), Writing::String, w)?;
        let at = format!("{relative}:{line}");
        let element = v.text_of("element", &v.element, Writing::Template, w)?;
        format!(
            "  {message}\n  {} {} {element}",
            wrap(c, 36, 39, &at),
            dim("—")
        )
    };
    let mut parts = vec![counter, String::new(), rule_line, String::new(), location];
    if let Some(frame) = truthy(&v.code_frame).filter(|_| options.code_frames) {
        parts.push(format!("\n{frame}"));
    }
    // `v.because ?? reason`: an empty `because` is kept, and then prints nothing.
    if let Some(why) = v.because.as_deref().or(reason).filter(|t| !t.is_empty()) {
        parts.push(format!("  {} {why}", dim("Why:")));
    }
    if let Some(fix) = truthy(&v.suggestion).filter(|_| !remedy_repeats_message(v)) {
        parts.push(format!("  {} {fix}", dim("Fix:")));
    }
    if let Some(docs) = truthy(&v.docs) {
        parts.push(format!("  {} {docs}", dim("Docs:")));
    }
    Ok(parts.join("\n"))
}

/// `formatViolations`, or what writing a member the host holds threw (finding 5759).
pub fn format_violations(
    violations: &[Violation],
    reason: Option<&str>,
    options: &FormatOptions,
) -> Result<String, Thrown> {
    let total = violations.len();
    Ok(violations
        .iter()
        .enumerate()
        .map(|(i, v)| single(v, i, total, reason, options))
        .collect::<Result<Vec<_>, _>>()?
        .join("\n\n"))
}

/// `formatViolationsPlain`: the text an `ArchRuleError` carries as its message.
pub fn format_violations_plain(violations: &[Violation], reason: Option<&str>) -> String {
    plain(violations, reason, None).unwrap_or_default()
}

/// [`format_violations_plain`], each member the host holds written by `writer` where stock's
/// template reads it (`${v.file}`, `String(v.line)`, then `${v.element}`, `${v.message}`: finding
/// 5875), or what writing one threw.
pub fn format_violations_plain_with(
    violations: &[Violation],
    reason: Option<&str>,
    writer: &dyn MemberWriter,
) -> Result<String, Thrown> {
    plain(violations, reason, Some(writer))
}

fn plain(
    violations: &[Violation],
    reason: Option<&str>,
    w: Option<&dyn MemberWriter>,
) -> Result<String, Thrown> {
    if violations.is_empty() {
        return Ok(String::new());
    }
    let n = violations.len();
    let header = format!(
        "Architecture violation{} ({n} found)",
        if n == 1 { "" } else { "s" }
    );
    let reason_line = reason
        .filter(|r| !r.is_empty())
        .map_or(String::new(), |r| format!("\nReason: {r}"));
    let details = violations
        .iter()
        .enumerate()
        .map(|(i, v)| {
            // Without a host, each member as the host wrote it (the text an `ArchRuleError`
            // carries); with one, a member it holds written there, in the template's order.
            let written = |key: &str, own: &str, how: Writing| match w {
                Some(_) => v.text_of(key, own, how, w),
                None => Ok(v.written_text(key).unwrap_or(own).to_string()),
            };
            // `v.file === ''`: a `file` the host holds is a location where a host writes it.
            let no_file = match w {
                Some(_) => v.has_no_file(),
                None => v.file.is_empty(),
            };
            let at = if no_file {
                String::new()
            } else {
                let file = written("file", &v.file, Writing::Template)?;
                let line = match w {
                    Some(_) => v.text_of("line", &v.line.to_string(), Writing::String, w)?,
                    None => v.line_text(),
                };
                format!(" ({file}:{line})")
            };
            let id = v
                .rule_id
                .as_ref()
                .map_or(String::new(), |id| format!("[{id}] "));
            let element = written("element", &v.element, Writing::Template)?;
            let message = written("message", &v.message, Writing::Template)?;
            let mut parts = vec![format!("  [{}/{n}] {id}{element}: {message}{at}", i + 1)];
            if let Some(frame) = truthy(&v.code_frame) {
                parts.push(frame.to_string());
            }
            if let Some(fix) = truthy(&v.suggestion).filter(|_| !remedy_repeats_message(v)) {
                parts.push(format!("  Fix: {fix}"));
            }
            Ok(parts.join("\n"))
        })
        .collect::<Result<Vec<String>, Thrown>>()?;
    Ok(format!("{header}{reason_line}\n\n{}", details.join("\n\n")))
}
