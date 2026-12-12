//! `resolveFieldValue(doc, options)` (`model/field-verdict.ts`, plan 0624): one document's field as
//! `haveField` decides it, the value, absent with `haveField`'s message, or the causes it cannot be
//! read. Not a rule: no waiver applies and nothing is reported. Built on [`FieldSpec::verdict`], the
//! verdict the `haveField` rule judges by, through `fieldOutcome`'s three-way rule.
use crate::docs::{CauseKind, D, FieldSpec};
use crate::fields::{Form, Grammar};

const CALL: &str = "resolveFieldValue";

/// A finding beside a value, or a cause the value cannot be read: eess's `Undecided`.
pub struct Undecided {
    pub file: String,
    pub line: usize,
    pub element: String,
    pub message: String,
}

/// eess-md's `FieldReading`.
pub enum Reading {
    Value {
        values: Vec<String>,
        line: usize,
        label: String,
        form: Form,
        /// Findings beside the decided value (prose that disagrees, a label in a form not read).
        notes: Vec<Undecided>,
    },
    Absent {
        message: String,
    },
    Unreadable {
        causes: Vec<Undecided>,
    },
}

/// What `checkReaderOptions` refuses, as its `ArchConfigError` message; and `fieldOutcome`'s
/// contract break (an unresolved verdict with no cause), which is eess's defect, not the caller's.
#[derive(Debug, PartialEq)]
pub enum Refused {
    Config(String),
    ContractBroken,
}

/// A section region's depth as the options gave it: absent, a number, or not a number.
pub enum Depth<'a> {
    Absent,
    Number(f64),
    /// JavaScript's `String(depth)` of a number JSON cannot hold (`NaN`, `Infinity`).
    Written(&'a str),
    NotANumber,
}

/// `checkReaderOptions` (with `checkRegion`'s depth check): an empty label or alias, no forms, a
/// `oneOf`, or a section depth that is not a heading's level.
pub fn check_reader_options(
    label: &str,
    aliases: &[String],
    forms: &[Form],
    one_of: bool,
    depth: Depth,
) -> Result<(), Refused> {
    let config = |m: String| Err(Refused::Config(m));
    if std::iter::once(label)
        .chain(aliases.iter().map(String::as_str))
        .any(|l| crate::html::js_trim(l).is_empty())
    {
        return config(format!(
            "{CALL}: a label or alias is empty; name the field's label"
        ));
    }
    if forms.is_empty() {
        return config(format!(
            "{CALL}: forms is empty; name the forms the label is written in"
        ));
    }
    if one_of {
        return config(format!(
            "{CALL}: oneOf is not read here; this reader returns the value as haveField reads it, before any oneOf. Drop oneOf from the options (`const {{ oneOf: _, ...spec }} = options`), and judge the value with haveField({{ oneOf }}) or yourself"
        ));
    }
    let bad = |written: String| {
        config(format!(
            "{CALL}: depth must be an integer from 1 to 6 (a heading's level), got {written}"
        ))
    };
    match depth {
        Depth::Absent => Ok(()),
        Depth::NotANumber => config(format!("{CALL}: a section region's depth must be a number")),
        Depth::Written(w) => bad(w.to_string()),
        Depth::Number(n) if n.fract() != 0.0 || !(1.0..=6.0).contains(&n) => bad(js_number(n)),
        Depth::Number(_) => Ok(()),
    }
}

/// A number as JavaScript's `String(n)` writes it, for the numbers a depth can be.
fn js_number(n: f64) -> String {
    if n.is_infinite() {
        return if n > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    if n.abs() < 1e21 {
        return format!("{n}");
    }
    format!("{n:e}").replace('e', "e+")
}

/// `resolveFieldValue(doc, spec)`, the options already checked by [`check_reader_options`].
pub fn resolve_field_value(spec: &FieldSpec, g: &Grammar, d: &D) -> Result<Reading, Refused> {
    let v = spec.verdict(g, d, None);
    let undecided = |c: &crate::docs::Cause| Undecided {
        file: d.file.clone(),
        line: c.line,
        element: c.element.clone(),
        message: c.message.clone(),
    };
    let unreadable: Vec<Undecided> = v
        .causes
        .iter()
        .filter(|c| c.kind == CauseKind::Unreadable)
        .map(undecided)
        .collect();
    if v.resolved
        && let Some(o) = v.occ
    {
        // The values `split` made of the value (one, when there is no `split`), as `haveField`
        // reads them.
        return Ok(Reading::Value {
            values: if o.values.is_empty() {
                vec![o.value]
            } else {
                o.values
            },
            line: o.line,
            label: o.label,
            form: o.form,
            notes: unreadable,
        });
    }
    if !unreadable.is_empty() {
        return Ok(Reading::Unreadable { causes: unreadable });
    }
    v.causes
        .iter()
        .find(|c| c.kind == CauseKind::Absent)
        .map(|c| Reading::Absent {
            message: c.message.clone(),
        })
        .ok_or(Refused::ContractBroken)
}
