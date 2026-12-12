//! `format.ts` and `ansi.ts`: the terminal report.
use crate::paths;
use crate::rows::Shown;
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

fn truthy(text: &Option<String>) -> Option<&str> {
    text.as_deref().filter(|t| !t.is_empty())
}

/// `formatSingleViolation`, written onto the end of `out` (finding 6184: a report of 100,000
/// findings made each of its pieces a text of its own, then joined them twice). `last` keeps the
/// last `file` and the path it is written as, which the findings of one file share.
fn single(
    out: &mut String,
    v: Shown<'_>,
    (index, total): (usize, usize),
    reason: Option<&str>,
    options: &FormatOptions,
    last: &mut Option<(String, String)>,
) -> Result<(), Thrown> {
    use std::fmt::Write as _;
    let c = options.color;
    // bold(red(`Architecture Violation [i of n]`))
    if c {
        out.push_str("\x1b[1m\x1b[31m");
    }
    let _ = write!(out, "Architecture Violation [{} of {total}]", index + 1);
    if c {
        out.push_str("\x1b[39m\x1b[22m");
    }
    out.push_str("\n\n  ");
    push_wrapped(out, c, 2, 22, "Rule:");
    out.push(' ');
    let [rule_id, because, suggestion, docs] = v.stamps();
    let rule = v.rule();
    match rule_id {
        Some(id) if id != rule => {
            let _ = write!(out, "{id} — {rule}");
        }
        _ => out.push_str(rule),
    }
    out.push_str("\n\n");
    // Each member as the host's object holds it (finding 5735), one it holds written there, in
    // the template's order (finding 5758): `${v.message}`, `String(v.line)`, `${v.element}`.
    let w = options.writer;
    let message = v.text("message", Writing::Template, w)?;
    // `v.file ? … : …`: a `file` the host holds that is falsy (`0n`) is no location (finding 5874).
    if v.file_is_falsy() {
        out.push_str("  ");
        out.push_str(&message);
    } else {
        // `path.relative(cwd, v.file) + ':' + String(v.line)`: a `file` the host holds is read
        // there by the host (finding 5864).
        let relative = match v {
            Shown::Found(found) if found.held("file").is_some() => {
                found.text_of("file", "", Writing::Relative, w)?
            }
            _ => match last {
                Some((file, relative)) if file == v.file() => relative.clone(),
                _ => {
                    let relative = paths::relative(options.base, options.cwd, v.file());
                    *last = Some((v.file().to_string(), relative.clone()));
                    relative
                }
            },
        };
        let line = v.text("line", Writing::String, w)?;
        let element = v.text("element", Writing::Template, w)?;
        out.push_str("  ");
        out.push_str(&message);
        out.push_str("\n  ");
        if c {
            out.push_str("\x1b[36m");
        }
        out.push_str(&relative);
        out.push(':');
        out.push_str(&line);
        if c {
            out.push_str("\x1b[39m");
        }
        out.push(' ');
        push_wrapped(out, c, 2, 22, "—");
        out.push(' ');
        out.push_str(&element);
    }
    if let Some(frame) = v
        .code_frame()
        .filter(|t| !t.is_empty() && options.code_frames)
    {
        out.push_str("\n\n");
        out.push_str(frame);
    }
    // `v.because ?? reason`: an empty `because` is kept, and then prints nothing.
    if let Some(why) = because.or(reason).filter(|t| !t.is_empty()) {
        out.push_str("\n  ");
        push_wrapped(out, c, 2, 22, "Why:");
        out.push(' ');
        out.push_str(why);
    }
    if let Some(fix) = suggestion.filter(|t| !t.is_empty() && !v.remedy_repeats_message()) {
        out.push_str("\n  ");
        push_wrapped(out, c, 2, 22, "Fix:");
        out.push(' ');
        out.push_str(fix);
    }
    if let Some(docs) = docs.filter(|t| !t.is_empty()) {
        out.push_str("\n  ");
        push_wrapped(out, c, 2, 22, "Docs:");
        out.push(' ');
        out.push_str(docs);
    }
    Ok(())
}

/// [`wrap`], written onto the end of `out`.
fn push_wrapped(out: &mut String, on: bool, code: u8, reset: u8, text: &str) {
    use std::fmt::Write as _;
    if on {
        let _ = write!(out, "\x1b[{code}m{text}\x1b[{reset}m");
    } else {
        out.push_str(text);
    }
}

/// `formatViolations`, or what writing a member the host holds threw (finding 5759).
pub fn format_violations(
    violations: &[Violation],
    reason: Option<&str>,
    options: &FormatOptions,
) -> Result<String, Thrown> {
    format_shown(
        violations.iter().map(Shown::Found),
        violations.len(),
        reason,
        options,
    )
}

/// [`format_violations`] of `total` findings, each read where it lies (finding 6184).
pub fn format_shown<'a>(
    shown: impl Iterator<Item = Shown<'a>>,
    total: usize,
    reason: Option<&str>,
    options: &FormatOptions,
) -> Result<String, Thrown> {
    let mut out = String::new();
    let mut last = None;
    for (i, v) in shown.enumerate() {
        if i > 0 {
            out.push_str("\n\n");
        }
        single(&mut out, v, (i, total), reason, options, &mut last)?;
    }
    Ok(out)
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
