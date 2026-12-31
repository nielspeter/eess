//! eess-md's `rows()` (`builders/rows.ts`): the rule builder over the table rows of a corpus's
//! documents (`matchTableRows`), with the lifted scopes `inDocuments`/`inSections` as its
//! predicates and `notExist` (or a stood-in empty condition) as its conditions. A row is
//! `(document, index in its document's matched rows, line)`.
use crate::num::usize_of;
use std::collections::HashMap;
use std::rc::Rc;

use serde_json::{Value, json};

use crate::builder::{Ctx, Found, Receipt, RunError, md_violation};
use crate::corpus_rule::{self, Chain, Cond, Leaf, M, Pred, Run};
use crate::host::{Host, HostTest};
use crate::lift::Lift;
use crate::link_rule::MdCorpus;
use crate::model::RowsQuery;

/// `(document, index, line)`
pub type R = (usize, usize, usize);

#[derive(Clone, Debug)]
pub enum RowLeaf {
    Lift(std::rc::Rc<Lift>),
    /// A hand-written predicate, evaluated by the host (`host.rs`): by `(document, index)`.
    Host(Rc<HostTest<(usize, usize)>>),
}

impl Leaf<R> for RowLeaf {
    fn description(&self) -> String {
        match self {
            RowLeaf::Lift(l) => l.description(),
            RowLeaf::Host(h) => h.description.clone(),
        }
    }
    fn judge(&self, c: &MdCorpus, e: &R) -> M {
        match self {
            RowLeaf::Lift(l) => l.judge(c, e.0, e.2),
            RowLeaf::Host(h) => h.judge_offered(&(e.0, e.1)),
        }
    }
    fn sections(&self) -> Option<Vec<crate::corpus_rule::SectionDecl>> {
        self.lift().and_then(Lift::sections)
    }
    fn globs(&self) -> Option<crate::corpus_rule::GlobTree> {
        if let Self::Host(h) = self {
            return h.globs.clone();
        }
        self.lift().and_then(Lift::globs)
    }
    fn origin_label(&self) -> Option<String> {
        if let Self::Host(h) = self {
            return h.origin.clone();
        }
        self.lift().and_then(Lift::origin_label)
    }
    fn lift(&self) -> Option<&Lift> {
        match self {
            RowLeaf::Lift(l) => Some(l),
            RowLeaf::Host(_) => None,
        }
    }
    /// Whether the host says it has `undecided` (finding 5665).
    fn host_undecided(&self) -> bool {
        matches!(self, RowLeaf::Host(h) if h.undecided)
    }
}

#[derive(Clone, Debug)]
pub enum RowCond {
    /// A hand-written condition whose `evaluate` is `() => []`, stood in for by its text.
    Empty(String),
    NotExist,
    /// A hand-written condition, evaluated by the host over the selection (`host.rs`).
    Host {
        id: u64,
        description: String,
    },
}

impl Cond for RowCond {
    fn description(&self) -> String {
        match self {
            RowCond::Empty(d) => d.clone(),
            RowCond::NotExist => "not exist".into(),
            RowCond::Host { description, .. } => description.clone(),
        }
    }
    fn not_exist(&self) -> bool {
        matches!(self, RowCond::NotExist)
    }
}

/// The rule, and the rows it reads (`RowMatchOptions`).
pub struct RowRule {
    pub chain: Chain<RowLeaf, RowCond>,
    pub query: RowsQuery,
}

/// `rows(corpus, { columns, section? })`'s options, as recorded: `Err` names what this reader does
/// not take.
pub fn query_of(options: &Value) -> Result<RowsQuery, String> {
    let o = options
        .as_object()
        .ok_or("options that are not an object")?;
    if let Some(k) = o
        .iter()
        .find(|(k, v)| !["columns", "section"].contains(&k.as_str()) && !v.is_null())
        .map(|(k, _)| k)
    {
        return Err(format!("the option `{k}`"));
    }
    let pattern = |v: &Value| -> Result<crate::re::Re, String> {
        match (
            v.get("regex").and_then(Value::as_str),
            v.get("flags").and_then(Value::as_str),
        ) {
            (Some(source), Some(flags)) => crate::re::Re::new(source, flags),
            _ => Err("a column that is not a pattern".into()),
        }
    };
    let columns = o
        .get("columns")
        .and_then(Value::as_object)
        .ok_or("no columns")?
        .iter()
        .map(|(role, v)| Ok((role.clone(), pattern(v)?)))
        .collect::<Result<Vec<_>, String>>()?;
    let section = match o.get("section") {
        None | Some(Value::Null) => None,
        Some(Value::String(t)) => Some(crate::re::Name::Exact(t.clone())),
        Some(v) => Some(crate::re::Name::Pattern(pattern(v)?)),
    };
    Ok(RowsQuery {
        section,
        columns,
        first: false,
    })
}

/// Every matched row of every document, in document order, each with its `matchTableRows` value.
pub fn rows_of(c: &MdCorpus, q: &RowsQuery) -> Vec<(R, Value)> {
    let mut out = Vec::new();
    for (d, model) in c.models.iter().enumerate() {
        let rows = crate::model::table_rows(model, q);
        for (i, row) in rows.as_array().into_iter().flatten().enumerate() {
            let line = usize_of(row["line"].as_u64().unwrap_or(0));
            out.push(((d, i, line), row.clone()));
        }
    }
    out
}

/// A row as eess-md's `matchTableRows` makes it (`MdRow`), as data: its cells, `get` as what it
/// answers for each role, its index and line, its document named, and its table: the view a host
/// makes its element from. `None` for a row whose table the model does not hold.
pub fn view(c: &MdCorpus, d: usize, row: &Value) -> Option<Value> {
    let t = row["table"]
        .as_u64()
        .and_then(|i| c.models[d].tables.get(usize_of(i)))?;
    Some(json!({
        "cells": row["cells"], "get": { "$byRole": row["get"] }, "rowIndex": row["rowIndex"],
        "line": row["line"], "doc": crate::queries::doc_json(c, d),
        "table": t.json(),
    }))
}

/// The views of `rows` (each with its key), for a host: `Err` names a row with no table.
fn views(c: &MdCorpus, rows: &[(R, Value)]) -> Result<HashMap<(usize, usize), Value>, RunError> {
    rows.iter()
        .map(|((d, i, _), row)| {
            view(c, *d, row)
                .map(|v| ((*d, *i), v))
                .ok_or(RunError::Unsupported(
                    "a row whose table the model does not hold".into(),
                ))
        })
        .collect()
}

/// Asks the host once per hand-written predicate, in order, about every row no earlier predicate
/// leaves out (`host::reaches`).
pub fn bind_hosts(
    preds: &[Pred<RowLeaf>],
    c: &MdCorpus,
    rows: &[(R, Value)],
    host: Option<&Host>,
) -> Result<(), RunError> {
    // Asked as the selection reads its own predicates (`partition`, finding 5738).
    let _reading = crate::host::reading_of(preds.iter().any(Pred::can_be_undecided::<R>));
    for (k, p) in preds.iter().enumerate() {
        let Some(RowLeaf::Host(h)) = p.leaf() else {
            continue;
        };
        let reaching: Vec<(R, Value)> = rows
            .iter()
            .filter(|(r, _)| crate::host::reaches(c, preds, k, r))
            .cloned()
            .collect();
        let mut by_key = views(c, &reaching)?;
        let keys: Vec<(usize, usize)> = reaching.iter().map(|((d, i, _), _)| (*d, *i)).collect();
        let views: Vec<Value> = keys
            .iter()
            .map(|k| by_key.remove(k).unwrap_or(Value::Null))
            .collect();
        h.bind(host, keys, &views)?;
    }
    // A predicate inside `and`/`or`/`not` is asked about a row when the rule reaches it: each
    // row's view is offered to it.
    let nested: Vec<&HostTest<(usize, usize)>> = preds
        .iter()
        .filter(|p| p.leaf().is_none())
        .flat_map(|p| p.leaves())
        .filter_map(|l| match l {
            RowLeaf::Host(h) => Some(&**h),
            RowLeaf::Lift(_) => None,
        })
        .collect();
    if !nested.is_empty() {
        let offered: HashMap<(usize, usize), String> = views(c, rows)?
            .into_iter()
            .map(|(k, v)| (k, v.to_string()))
            .collect();
        for h in nested {
            h.offer(offered.clone());
        }
    }
    Ok(())
}

pub fn violations(rule: &RowRule, c: &MdCorpus) -> Result<Receipt, RunError> {
    violations_with(rule, c, None)
}

/// [`violations`], with the host that evaluates the rule's hand-written functions.
pub fn violations_with(
    rule: &RowRule,
    c: &MdCorpus,
    host: Option<&Host>,
) -> Result<Receipt, RunError> {
    let rows = rows_of(c, &rule.query);
    bind_hosts(&rule.chain.preds, c, &rows, host)?;
    let elements: Vec<R> = rows.iter().map(|(r, _)| *r).collect();
    let hosted = rule
        .chain
        .conds
        .iter()
        .any(|cond| matches!(cond, RowCond::Host { .. }));
    let by_key = if hosted {
        views(c, &rows)?
    } else {
        HashMap::new()
    };
    let failed: std::cell::RefCell<Option<String>> = std::cell::RefCell::new(None);
    let locate = |&(d, _, line): &R| (d, line);
    let evaluate = |cond: &RowCond, els: &[R], ctx: &Ctx| -> Vec<Found> {
        match cond {
            RowCond::Host { id, .. } => {
                let views: Vec<Value> = els
                    .iter()
                    .map(|(d, i, _)| by_key.get(&(*d, *i)).cloned().unwrap_or(Value::Null))
                    .collect();
                let answer = match host {
                    Some(host) => host.evaluate(*id, &views, ctx),
                    None => Err("a hand-written condition, and no host to evaluate it".into()),
                };
                answer.unwrap_or_else(|e| {
                    failed.replace(Some(e));
                    Vec::new()
                })
            }
            RowCond::Empty(_) => Vec::new(),
            RowCond::NotExist => els
                .iter()
                .map(|&(d, _, line)| {
                    // `atLine(row)`: the row's document and line.
                    let name = format!("{}:{line}", c.docs[d].rel);
                    md_violation(
                        ctx,
                        &name,
                        &c.file(d),
                        line,
                        &format!("{name} should not exist"),
                        None,
                        None,
                    )
                })
                .collect(),
        }
    };
    // The head of the rule names tables by a section and a header: one that has lost its heading is out of the count, and is
    // missed only where the whole is every row there is.
    let tables = c.models.iter().flat_map(|model| &model.tables);
    let run = Run {
        elements,
        noun: "rows",
        unit: None,
        of: Some(tables.map(|table| table.rows.len()).sum()),
        locate: &locate,
        visible: None,
        own_sections: Vec::new(),
        miss_reason: "this rule does not read it",
        extra: None,
    };
    let receipt = corpus_rule::violations(&rule.chain, c, &run, &evaluate)?;
    match failed.into_inner() {
        Some(why) => Err(RunError::Unsupported(why)),
        None => Ok(receipt),
    }
}
