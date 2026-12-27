//! The gate's `extends`, `lanes` and `proposals` rules, and the record-mention target join.
use crate::num::usize_of;
use eess_kernel::words::TYPESCRIPT;
use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde_json::{Value, json};

use crate::docs::D;
use crate::findings::{self as kernel, Ctx, md_violation};
use crate::glob::Glob;
use crate::handoff::tree::MdNode;
use crate::html::Cause;
use crate::links::{self, Doc, DocLinks, Link, Unread};
use crate::mention::{self, KINDS, MENTION_OPTS};
use crate::model::{self, RowsQuery};
use crate::re::{Name, Re, Text, collapse, string, trim_str, units};
use crate::resolve::{self, Target};
use crate::rules::{scope_diagnosis, section_declaration_findings};
use crate::{RuleOut, World, line};

// ---------- extends ----------

pub(crate) fn unread_where(u: &Unread) -> String {
    let attributes: Vec<String> = u
        .attributes
        .clone()
        .unwrap_or_else(|| vec!["href".to_string()]);
    let plural = u.attributes.as_ref().map_or(1, Vec::len) > 1;
    let names = attributes
        .iter()
        .map(|a| format!("`{a}`'s"))
        .collect::<Vec<_>>()
        .join(" and ");
    match u.cause {
        Cause::SplitTag => {
            "its HTML tag is cut by a blank line, which ends the HTML block".to_string()
        }
        Cause::Unterminated => "its HTML tag never closes inside its HTML block".to_string(),
        Cause::UnquotedSlash => format!(
            "the Markdown parser reads its tag as text, because {names} unquoted {} a \"/\"",
            if plural { "values hold" } else { "value holds" }
        ),
        Cause::RefusedTag => "the Markdown parser reads its tag as text".to_string(),
    }
}

pub fn unread_remedy(u: &Unread) -> String {
    let attributes: Vec<String> = u
        .attributes
        .clone()
        .unwrap_or_else(|| vec!["href".to_string()]);
    let plural = u.attributes.as_ref().map_or(1, Vec::len) > 1;
    let names = attributes
        .iter()
        .map(|a| format!("`{a}`'s"))
        .collect::<Vec<_>>()
        .join(" and ");
    match u.cause {
        Cause::SplitTag => {
            "Keep the tag inside one HTML block: remove the blank lines inside it.".to_string()
        }
        Cause::Unterminated => {
            "Close the tag inside the same HTML block: its quote, or its \">\".".to_string()
        }
        Cause::UnquotedSlash => format!(
            "Quote {names} {}: write each in double quotes.",
            if plural { "values" } else { "value" }
        ),
        Cause::RefusedTag => "Write the link in Markdown, `[text](url)`.".to_string(),
    }
}

pub fn unread_link_finding(d_rel: &str, file: &str, u: &Unread, consequence: &str) -> Value {
    json!({
        "rule": "md/unread-link", "bypassFilters": true, "ruleId": "md/unread-link",
        "element": format!("{d_rel}:{}", u.line), "file": file, "line": u.line,
        "message": format!("an HTML link here cannot be read: {}, {consequence}", unread_where(u)),
        "suggestion": unread_remedy(u),
    })
}

pub fn one_reading_finding(d_rel: &str, file: &str, l: &Link) -> Value {
    let markdown = l.only_where == Some("markdown");
    let def = l.definition.as_ref().map_or(String::new(), |(label, at)| {
        format!(" (the definition of [{label}] at line {at})")
    });
    let message = format!(
        "the link to \"{}\"{def} is a link only where the line-1 `---` block is {}: a renderer that drops front matter (GitHub, VitePress) and a reader of the whole document disagree whether it is there, so this rule cannot judge it",
        l.url,
        if markdown {
            "read as Markdown"
        } else {
            "front matter"
        }
    );
    let remedy = if markdown {
        match &l.definition {
            None => {
                "Move the link out of the line-1 `---` block, so both readers agree.".to_string()
            }
            Some((label, at)) => format!(
                "Move the definition of [{label}] (line {at}) out of the line-1 `---` block, so both readers agree."
            ),
        }
    } else {
        match (&l.definition, l.shadowed_at) {
            (Some((label, at)), Some(shadowed)) => {
                format!("Remove one of the two definitions of [{label}], the one in the line-1 `---` block (line {shadowed}) or the one at line {at}, so both readers agree.")
            }
            _ => "Close in the line-1 `---` block what it opens (a fence, a comment, an HTML element), so both readers agree.".to_string(),
        }
    };
    json!({
        "rule": "md/link-one-reading-holds", "bypassFilters": true, "ruleId": "md/link-one-reading-holds",
        "element": format!("{d_rel}:{}", l.line), "file": file, "line": l.line, "message": message, "suggestion": remedy,
    })
}

fn is_near_miss(found: &str, declared: &str) -> bool {
    found != declared && collapse(found).to_lowercase() == collapse(declared).to_lowercase()
}

const EXTENDS: &str = "Extends";

/// `adr/extends-linked-back` over its own corpus (`corpus({ roots: ['adr/**'] })`, which freezes
/// nothing: `corpus()` has no default frozen globs, eess bug 0497): the ADRs, their links, and how
/// a declaration is read.
struct ExtendsRule<'a> {
    root: &'a str,
    files: &'a [String],
    docs: &'a [Doc],
    read: &'a [DocLinks],
    corpus: resolve::Corpus<'a>,
    frozen: Glob,
    by_path: HashMap<&'a str, usize>,
    declared: Re,
}

impl<'a> ExtendsRule<'a> {
    fn new(w: &'a World, roots: &'a [String]) -> ExtendsRule<'a> {
        // The ADRs are one run of the loaded documents: the walk is sorted, and `adr/` is one folder.
        let first = w
            .docs
            .iter()
            .position(|d| crate::in_roots(roots, &d.rel))
            .unwrap_or(0);
        let count = w.docs[first..]
            .iter()
            .take_while(|d| crate::in_roots(roots, &d.rel))
            .count();
        let docs: &[Doc] = &w.docs[first..first + count];
        ExtendsRule {
            root: w.root,
            files: w.files,
            docs,
            read: &w.extracted[first..first + count],
            corpus: resolve::Corpus::new(Path::new(w.root), roots, w.files, docs),
            frozen: Glob::fixed_any(&[]),
            by_path: docs
                .iter()
                .enumerate()
                .map(|(i, d)| (d.rel.as_str(), i))
                .collect(),
            declared: crate::link_rule::label_pattern(EXTENDS),
        }
    }
    fn file_of(&self, rel: &str) -> String {
        format!("{}/{rel}", self.root)
    }
    /// `decidingBlock`: Some(true) where the innermost labelled block is the declared one.
    fn deciding(&self, path: &[std::sync::Arc<links::Block>]) -> Option<(usize, bool)> {
        crate::link_rule::deciding_block(path, &self.declared)
    }
    fn labelled(&self, path: &[std::sync::Arc<links::Block>]) -> bool {
        self.deciding(path).is_some_and(|d| d.1)
    }
    fn target_of(&self, d: usize, l: &Link) -> Target {
        if l.external {
            Target::External
        } else {
            self.corpus
                .resolve(&l.url, &self.docs[d].rel, &MENTION_OPTS)
        }
    }
    fn live_target(&self, t: &Target) -> bool {
        !matches!(t, Target::Document { path, .. } if self.frozen.is_match(path))
    }

    /// The links under the declared label whose target is live, each also an item of the rule.
    fn select(&self, items: &mut Vec<Value>) -> Vec<(usize, &'a Link, Target)> {
        let mut selected = Vec::new();
        for (d, dl) in self.read.iter().enumerate() {
            for l in &dl.links {
                if !self.labelled(&l.block_path) {
                    continue;
                }
                let target = self.target_of(d, l);
                if !self.live_target(&target) {
                    continue;
                }
                items.push(json!({ "file": self.docs[d].rel, "line": l.line, "url": l.url, "text": l.text }));
                selected.push((d, l, target));
            }
        }
        selected
    }

    /// `linkedBack`: each selected link whose target does not link back to its record.
    fn linked_back(&self, ctx: &Ctx, selected: &[(usize, &Link, Target)], base: &mut Vec<Value>) {
        let index: Vec<HashSet<String>> = self
            .read
            .iter()
            .enumerate()
            .map(|(d, dl)| {
                dl.links
                    .iter()
                    .filter_map(|l| match self.target_of(d, l) {
                        Target::Document { path, .. } => Some(path),
                        _ => None,
                    })
                    .collect()
            })
            .collect();
        let by_basename = crate::resolve::by_basename(self.files);
        let mut reported: HashSet<(usize, usize)> = HashSet::new();
        let mut unread_sites: HashSet<String> = HashSet::new();
        for (d, l, target) in selected {
            let source = &self.docs[*d].rel;
            if let Target::Document { path, .. } = target {
                let t = self.by_path[path.as_str()];
                if index[t].contains(source) {
                    continue;
                }
                if !self.frozen.is_match(path) && !self.read[t].unread.is_empty() {
                    for u in &self.read[t].unread {
                        let key = format!("{}:{}:{}", self.file_of(path), u.line, unread_remedy(u));
                        if unread_sites.insert(key) {
                            base.push(unread_link_finding(path, &self.file_of(path), u, &format!("so whether {path} links back to the records that declare it cannot be judged.")));
                        }
                    }
                    continue;
                }
            }
            if let Some((_, def_line)) = &l.definition
                && !reported.insert((*d, *def_line))
            {
                continue;
            }
            let (named, message, suggestion) =
                crate::link_rule::linked_back_reason(target, &l.url, source, &TYPESCRIPT, |path| {
                    self.frozen.is_match(path)
                });
            let at = l.definition.as_ref().map_or(l.line, |def| def.1);
            let message = format!(
                "{message}{}",
                l.definition
                    .as_ref()
                    .map_or(String::new(), |(label, _)| format!(
                        " (the definition of [{label}])"
                    ))
            );
            let mut v = md_violation(
                &ctx.with_suggestion(&suggestion),
                &format!("{source} → {named}"),
                &self.file_of(source),
                at,
                &message,
                Some(&self.docs[*d].text),
            );
            if matches!(target, Target::Missing { .. })
                && let Some(fix) = self.corpus.moved_link_fix(
                    &self.docs[*d],
                    l,
                    self.read[*d].links.len(),
                    &by_basename,
                    &MENTION_OPTS,
                )
            {
                v["fix"] = json!({ "file": self.file_of(source), "start": fix.start, "end": fix.end, "replacement": fix.replacement, "describe": fix.describe });
            }
            base.push(v);
        }
    }

    /// The declaration scan (`declarationFindings`, shared with `links()`'s rules).
    fn declaration_findings(&self, ctx: &Ctx, base: &mut Vec<Value>) {
        for (d, dl) in self.read.iter().enumerate() {
            let doc = &self.docs[d];
            let mut report = |at: usize, element: String, message: String, suggestion: String| {
                base.push(md_violation(
                    &ctx.with_suggestion(&suggestion),
                    &element,
                    &self.file_of(&doc.rel),
                    at,
                    &message,
                    Some(&doc.text),
                ));
            };
            crate::link_rule::label_scan(&doc.rel, dl, EXTENDS, &self.declared, &mut report);
        }
    }

    /// The unread HTML links and the links only one reading holds, where the selection reaches
    /// them; an unread link already reported is not reported again.
    fn reached_unread(&self, base: &[Value], examined: usize) -> Vec<Value> {
        let already: HashSet<String> = base
            .iter()
            .filter(|v| v["ruleId"] == "md/unread-link")
            .map(|v| {
                format!(
                    "{}:{}:{}",
                    v["file"].as_str().unwrap_or(""),
                    v["line"],
                    v["suggestion"].as_str().unwrap_or("")
                )
            })
            .collect();
        let mut unread_found: Vec<Value> = Vec::new();
        for (d, dl) in self.read.iter().enumerate() {
            let rel = &self.docs[d].rel;
            for u in &dl.unread {
                if !self.labelled(&u.block_path)
                    || already.contains(&format!(
                        "{}:{}:{}",
                        self.file_of(rel),
                        u.line,
                        unread_remedy(u)
                    ))
                {
                    continue;
                }
                unread_found.push(unread_link_finding(
                    rel,
                    &self.file_of(rel),
                    u,
                    &format!(
                        "so its target is not checked.{}",
                        if examined == 0 {
                            " It is why this rule examined nothing."
                        } else {
                            ""
                        }
                    ),
                ));
            }
        }
        let mut seen: HashSet<(usize, usize, String)> = HashSet::new();
        for (d, dl) in self.read.iter().enumerate() {
            let rel = &self.docs[d].rel;
            for l in &dl.one_reading {
                if !self.labelled(&l.block_path)
                    || !self.live_target(&self.target_of(d, l))
                    || !seen.insert((d, l.line, l.url.clone()))
                {
                    continue;
                }
                unread_found.push(one_reading_finding(rel, &self.file_of(rel), l));
            }
        }
        unread_found
    }
}

pub fn extends(w: &World) -> RuleOut {
    let ctx = Ctx::new(
        "that are declared under the label \"Extends\" and have live targets (not in a frozen folder) should be linked back by their targets".to_string(),
        crate::rule_ids::corpus::ADR_EXTENDS_LINKED_BACK,
        "an ADR that extends another must be linked back by it, or the extended one reads as complete",
        None,
    );
    let roots = vec!["adr/**".to_string()];
    let rule = ExtendsRule::new(w, &roots);
    let mut items = Vec::new();
    let selected = rule.select(&mut items);
    let examined = selected.len();
    let mut base: Vec<Value> = Vec::new();
    if examined > 0 {
        rule.linked_back(&ctx, &selected, &mut base);
    }
    rule.declaration_findings(&ctx, &mut base);
    let unread_found = rule.reached_unread(&base, examined);
    let explained = !unread_found.is_empty();
    base.extend(unread_found);
    if examined == 0 && !explained {
        base.push(kernel::zero_examined(&ctx));
    }
    let findings = w.filters(base, &ctx);
    w.part("extends", &findings, examined, false);
    w.group("extendsViolations", &findings);
    let summary = line(
        "extends",
        &format!(
            "{examined} ADR Extends link(s) · {}",
            if findings.is_empty() {
                "✓ each answered by the ADR it extends".to_string()
            } else {
                format!("✗ {} finding(s)", findings.len())
            }
        ),
    );
    RuleOut {
        items,
        findings,
        summary,
    }
}

// ---------- lanes ----------

struct Row {
    line: usize,
    get: HashMap<String, String>,
}

/// `matchTableRows(doc, { section, columns })`
fn table_rows(d: &D, section: Option<&str>, columns: &[(&str, &str, &str)]) -> Vec<Row> {
    let q = RowsQuery {
        section: section.map(|s| Name::Pattern(Re::built(s, ""))),
        columns: columns
            .iter()
            .map(|(role, source, flags)| ((*role).to_string(), Re::built(source, flags)))
            .collect(),
        first: false,
    };
    let rows = model::table_rows(&d.m, &q);
    rows.as_array()
        .map(|a| {
            a.iter()
                .map(|r| Row {
                    line: usize_of(r["line"].as_u64().unwrap_or(0)),
                    get: r["get"]
                        .as_object()
                        .map(|o| {
                            o.iter()
                                .map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string()))
                                .collect()
                        })
                        .unwrap_or_default(),
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn lanes(w: &World) -> RuleOut {
    let ctx = Ctx::new(
        "correspondence".to_string(),
        crate::rule_ids::corpus::LANES_MATCH_DIRECTORIES,
        "work/README.md is the map a fresh agent reads first: a lane missing from it is a lane nobody is told about, and a row naming nothing sends a reader to a directory that does not exist",
        None,
    );
    // `laneDirectories(work)`
    let mut dirs: Vec<String> = std::fs::read_dir(Path::new(w.root).join("work"))
        .map(|entries| {
            entries
                .flatten()
                .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    dirs.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    let map = w.ds.iter().find(|d| d.rel == "work/README.md");
    let lane_name = |cell: &str| trim_str(cell.replace('`', "").trim_end_matches('/')).to_string();
    let rows: Vec<(String, usize)> = map.map_or(Vec::new(), |d| {
        table_rows(d, Some("^Lanes$"), &[("lane", "^Lane$", "")])
            .iter()
            .map(|r| (lane_name(&r.get["lane"]), r.line))
            .collect()
    });
    let table_line = rows.first().map_or(1, |r| r.1);
    let mut items: Vec<Value> = rows
        .iter()
        .map(|(name, at)| json!({ "row": name, "line": at }))
        .collect();
    items.extend(dirs.iter().map(|d| json!({ "directory": d })));

    let findings = if rows.is_empty() && !dirs.is_empty() {
        let missing = map.is_none();
        vec![json!({
            "rule": "correspondence", "ruleId": crate::rule_ids::corpus::LANE_TABLE_UNREADABLE, "element": "work/README.md",
            "file": format!("{}/work/README.md", w.root), "line": 1,
            "message": if missing {
                format!("work/README.md is not in the corpus, so none of the {} directories under work/ was checked against the map — the map is the document, and it is gone", dirs.len())
            } else {
                format!("the Lanes table matched no rows: no table under a `## Lanes` heading has a `Lane` column, so none of the {} directories under work/ was checked against the map", dirs.len())
            },
            "suggestion": if missing {
                "restore work/README.md, or — if the map genuinely moved — repoint this rule and `ROOTS` at its new home together."
            } else {
                "restore the `## Lanes` heading and the `Lane` column header — the lane rows themselves may be intact; this rule could not see them to check."
            },
        })]
    } else {
        if rows.is_empty() {
            w.not_ported("lanes: no row and no directory (the kernel's empty-source finding)");
        }
        let finding = |name: &str, at: usize, message: String| json!({ "rule": "correspondence", "ruleId": ctx.id, "element": name, "file": "work/README.md", "line": at, "message": message });
        let mut base = Vec::new();
        for (name, at) in &rows {
            if !dirs.contains(name) {
                base.push(finding(name, *at, format!("Lanes table row \"{name}\" has no matching work/ lane directory\n  remove the row, or create work/{name}/ if the lane is real")));
            }
        }
        for dir in &dirs {
            if !rows.iter().any(|r| &r.0 == dir) {
                base.push(finding(
                    dir,
                    table_line,
                    format!("work/ lane directory \"{dir}\" has no matching Lanes table row\n  add a row for `{dir}/` naming its board and its terminal subfolders, or remove work/{dir}/ if it is not a lane"),
                ));
            }
        }
        w.filters(base, &ctx)
    };
    w.part("lanes", &findings, rows.len(), false);
    w.group("laneViolations", &findings);
    let summary = line(
        "lanes",
        &format!(
            "{} row(s) · {} directories · {}",
            rows.len(),
            dirs.len(),
            if findings.is_empty() {
                "✓ the map lists every lane".to_string()
            } else {
                format!("✗ {} finding(s)", findings.len())
            }
        ),
    );
    RuleOut {
        items,
        findings,
        summary,
    }
}

// ---------- proposals ----------

const LABEL_PREFIX: &str = r"^(?:[-*+]\s+|>\s*)?\s*";

/// `scripts/lib/proposal-ruling.mjs`
struct RulingReader {
    ruling_line: Re,
    ruling_label: Re,
    implements: Re,
    implements_label: Re,
    number: Re,
}

fn line_at(text: &[u16], index: usize) -> usize {
    text[..index.min(text.len())]
        .iter()
        .filter(|c| **c == 0x0a)
        .count()
        + 1
}

fn all_matches(re: &Re, text: &[u16]) -> Vec<crate::re::Found> {
    let mut out = Vec::new();
    let mut at = 0;
    while at <= text.len() {
        let Some(m) = re.exec(text, at) else { break };
        at = if m.end == m.start { m.end + 1 } else { m.end };
        out.push(m);
    }
    out
}

/// A text as `proposal-ruling.mjs` reads it: its prose with closed fences set aside, and the line
/// of its first fence that never closes.
struct Reading {
    stripped: Text,
    unclosed: Option<usize>,
}

fn reading_of_text(text: &str) -> Reading {
    // A block is set aside, or a fence never closes, only where a line holds a fence run: with no
    // run of three backticks or tildes in the text, its reading is the text itself.
    if !text.contains("```") && !text.contains("~~~") {
        return Reading {
            stripped: units(text),
            unclosed: None,
        };
    }
    let tree = crate::cmd::corpus::tree_once(text);
    let (prose, blocks) = crate::parse::with_root!(&tree, |root| crate::docs::prose_of(text, root));
    Reading {
        stripped: join_lines(prose.lines(text, false)),
        unclosed: blocks
            .iter()
            .filter(|b| b.2 == crate::prose::Shape::Unclosed)
            .map(|b| b.0)
            .next(),
    }
}

fn join_lines(lines: impl Iterator<Item = Text>) -> Text {
    let mut out = Text::new();
    for (i, l) in lines.enumerate() {
        if i > 0 {
            out.push(0x0a);
        }
        out.extend_from_slice(&l);
    }
    out
}

fn reading_of(d: &D) -> Reading {
    Reading {
        stripped: join_lines(d.prose.lines(&d.text, false)),
        unclosed: d.first_unclosed(),
    }
}

impl RulingReader {
    fn new() -> Self {
        let alts =
            "Split and sequence|Ship with changes|Rewrite needed|Ship as-is|Docs-only|Reject";
        let implements = format!(
            r"{LABEL_PREFIX}\*\*Implements:\*\*\s*(?:\[proposal (\d+)\b[^\]]*\]\([^)]*\)|proposal\s+(\d+)\b)"
        );
        Self {
            ruling_line: Re::built(&format!(r"{LABEL_PREFIX}\*\*Ruling: ({alts})\*\*\s*$"), "m"),
            ruling_label: Re::built(&format!(r"{LABEL_PREFIX}\*\*Ruling:"), "m"),
            implements: Re::built(&implements, "im"),
            implements_label: Re::built(&format!(r"{LABEL_PREFIX}\*\*Implements:\*\*"), "m"),
            number: Re::fixed(r"(\d+)-[^/]*\.md$", ""),
        }
    }
    /// `operativeRuling(text)`
    fn operative_ruling(&self, r: &Reading) -> Option<String> {
        let last = all_matches(&self.ruling_line, &r.stripped).pop()?;
        if r.unclosed
            .is_some_and(|from| line_at(&r.stripped, last.start) >= from)
        {
            return None;
        }
        last.groups
            .first()
            .copied()
            .flatten()
            .map(|(s, e)| string(&r.stripped[s..e]))
    }
    /// `hasUnparseableRuling(text)`
    fn has_unparseable_ruling(&self, r: &Reading) -> bool {
        self.ruling_label.test(&r.stripped)
            && self
                .operative_ruling(&reading_of_text(&string(&r.stripped)))
                .is_none()
    }
    /// `operativeRulingLine(text)`
    fn operative_ruling_line(&self, r: &Reading) -> usize {
        if let Some(last) = all_matches(&self.ruling_line, &r.stripped).pop() {
            return line_at(&r.stripped, last.start);
        }
        self.ruling_label
            .exec(&r.stripped, 0)
            .map_or(1, |m| line_at(&r.stripped, m.start))
    }
    /// `declaredImplements(text)`
    fn declared_implements(&self, r: &Reading) -> Option<String> {
        let matches = all_matches(&self.implements, &r.stripped);
        let [m] = matches.as_slice() else { return None };
        if r.unclosed
            .is_some_and(|from| line_at(&r.stripped, m.start) >= from)
        {
            return None;
        }
        let (s, e) = m.groups.iter().take(2).find_map(|g| *g)?;
        Some(mention::js_number(&string(&r.stripped[s..e])))
    }
    /// `hasUnparseableImplements(text)`
    fn has_unparseable_implements(&self, r: &Reading) -> bool {
        self.implements_label.test(&r.stripped)
            && self
                .declared_implements(&reading_of_text(&string(&r.stripped)))
                .is_none()
    }
    /// `declaredImplementsLine(text)`
    fn declared_implements_line(&self, r: &Reading) -> usize {
        let m = self
            .implements
            .exec(&r.stripped, 0)
            .or_else(|| self.implements_label.exec(&r.stripped, 0));
        m.map_or(1, |m| line_at(&r.stripped, m.start))
    }
    /// `proposalNumberFromPath(relPath)`
    fn number_from_path(&self, rel: &str) -> Option<String> {
        let t = units(rel);
        let m = self.number.exec(&t, 0)?;
        let (s, e) = m.groups.first().copied().flatten()?;
        Some(mention::js_number(&string(&t[s..e])))
    }
}

fn pad3(n: &str) -> String {
    format!("{n:0>3}")
}

struct Proposal<'a> {
    d: &'a D,
    number: Option<String>,
    ruling: Option<String>,
    ruling_line: usize,
    unparseable: bool,
    state: Option<String>,
    state_line: usize,
}

impl Proposal<'_> {
    /// `Ship as-is` or `Ship with changes`.
    fn accepted(&self) -> bool {
        matches!(
            self.ruling.as_deref(),
            Some("Ship as-is") | Some("Ship with changes")
        )
    }
    /// How a board row names it: its number, else its path.
    fn key(&self) -> String {
        self.number
            .clone()
            .unwrap_or_else(|| format!("#doc-{}", self.d.rel))
    }
    /// `proposal NNN`, or `proposal <path>` when it has no number.
    fn label(&self) -> String {
        format!(
            "proposal {}",
            self.number.as_ref().map_or(self.d.rel.clone(), |n| pad3(n))
        )
    }
}

struct Owner<'a> {
    d: &'a D,
    plan: bool,
    implements: Option<String>,
    at: usize,
    unparseable: bool,
}

fn is_proposal(d: &D) -> bool {
    d.rel.starts_with("work/proposals/") && !d.rel.ends_with("PROPOSALS.md")
}
fn is_plan(d: &D) -> bool {
    d.rel.starts_with("work/plans/")
}
fn is_owner(d: &D) -> bool {
    is_plan(d) || d.rel.starts_with("work/bugs/")
}

/// One finding of the proposals rules.
fn proposal_finding(
    rule: &str,
    id: &str,
    element: &str,
    file: &str,
    at: usize,
    message: String,
    suggestion: String,
) -> Value {
    json!({ "rule": rule, "ruleId": id, "element": element, "file": file, "line": at, "message": Value::String(message), "suggestion": Value::String(suggestion) })
}

/// Each proposal: its number, operative Ruling and State, where they are written.
fn read_proposals<'a>(w: &'a World, reader: &RulingReader) -> Vec<Proposal<'a>> {
    let state_token = Re::fixed(r"^\s*(?:[-*+]\s+)?\*\*State:\*\*\s*([A-Za-z'’-]+)", "m");
    let state_label = Re::fixed(r"^\s*(?:[-*+]\s+)?\*\*State:\*\*", "m");
    w.ds.iter()
        .filter(|d| is_proposal(d))
        .map(|d| {
            let r = reading_of(d);
            let text = units(&d.text);
            let state = state_token
                .exec(&text, 0)
                .and_then(|m| m.groups.first().copied().flatten())
                .map(|(s, e)| string(&text[s..e]));
            let state_line = state_label
                .exec(&text, 0)
                .map_or(1, |m| line_at(&text, m.start));
            Proposal {
                d,
                number: reader.number_from_path(&d.rel),
                ruling: reader.operative_ruling(&r),
                ruling_line: reader.operative_ruling_line(&r),
                unparseable: reader.has_unparseable_ruling(&r),
                state,
                state_line,
            }
        })
        .collect()
}

/// Each plan and bug: the proposal its `Implements:` declares, if any.
fn read_owners<'a>(w: &'a World, reader: &RulingReader) -> Vec<Owner<'a>> {
    w.ds.iter()
        .filter(|d| is_owner(d))
        .map(|d| {
            // No `Implements:` in the text: no declaration, and nothing unparseable.
            if !d.text.contains("**Implements:") && !d.text.to_lowercase().contains("**implements:")
            {
                return Owner {
                    d,
                    plan: is_plan(d),
                    implements: None,
                    at: 1,
                    unparseable: false,
                };
            }
            let r = reading_of(d);
            Owner {
                d,
                plan: is_plan(d),
                implements: reader.declared_implements(&r),
                at: reader.declared_implements_line(&r),
                unparseable: reader.has_unparseable_implements(&r),
            }
        })
        .collect()
}

/// `corpus/accepted-proposal-uncited`: each live accepted proposal no plan implements.
fn uncited_findings(accepted_live: &[&&Proposal], owners: &[Owner]) -> Vec<Value> {
    let plan_keys: HashSet<&str> = owners
        .iter()
        .filter(|o| o.plan)
        .filter_map(|o| o.implements.as_deref())
        .collect();
    let mut plan_findings = Vec::new();
    for p in accepted_live {
        if plan_keys.contains(p.number.as_deref().unwrap_or("")) {
            continue;
        }
        let name = p.number.clone().unwrap_or_else(|| p.d.rel.clone());
        plan_findings.push(proposal_finding(
            "correspondence",
            crate::rule_ids::corpus::ACCEPTED_PROPOSAL_UNCITED,
            &name,
            &p.d.file,
            p.ruling_line,
            format!("accepted proposal \"{name}\" has no matching implementing plan"),
            format!("add \"**Implements:** proposal {name}\" to the plan header that builds it, or file one."),
        ));
    }
    plan_findings
}

/// `corpus/accepted-proposal-denominator-empty`: no live proposal is accepted, though some have
/// a Ruling that parses.
fn denominator_findings(
    w: &World,
    live_proposals: &[&Proposal],
    accepted_live: usize,
) -> Vec<Value> {
    let mut denominator = Vec::new();
    if accepted_live == 0
        && live_proposals
            .iter()
            .any(|p| !p.unparseable && p.ruling.is_some())
    {
        denominator.push(proposal_finding(
            "correspondence",
            crate::rule_ids::corpus::ACCEPTED_PROPOSAL_DENOMINATOR_EMPTY,
            "work/proposals",
            &format!("{}/work/proposals/PROPOSALS.md", w.root),
            1,
            "the accepted-proposal -> plan rule examined 0 proposals, though the lane has reviewed proposals with parseable Rulings".to_string(),
            "a live accepted proposal is what this rule exists to bind — if every accepted proposal is now frozen or promoted out of scope, widen the selector rather than letting it pass on an empty set.".to_string(),
        ));
    }
    denominator
}

/// A live proposal whose `Ruling:` does not parse.
fn unparseable_ruling_findings(live_proposals: &[&Proposal]) -> Vec<Value> {
    live_proposals
        .iter()
        .filter(|p| p.unparseable)
        .map(|p| {
            proposal_finding(
                "proposal-ruling",
                crate::rule_ids::corpus::PROPOSAL_RULING_UNPARSEABLE,
                &p.d.rel,
                &p.d.file,
                p.ruling_line,
                format!("{} has a \"**Ruling:**\" line that does not match the closed vocabulary", p.d.rel),
                "write exactly \"**Ruling: <verdict>**\" with one of Ship as-is / Ship with changes / Split and sequence / Rewrite needed / Docs-only / Reject.".to_string(),
            )
        })
        .collect()
}

/// A live plan or bug whose `Implements:` does not resolve to one proposal number.
fn unparseable_implements_findings(owners: &[Owner]) -> Vec<Value> {
    owners
        .iter()
        .filter(|o| !o.d.frozen && o.unparseable)
        .map(|o| {
            proposal_finding(
                "proposal-ruling",
                crate::rule_ids::corpus::PLAN_IMPLEMENTS_UNPARSEABLE,
                &o.d.rel,
                &o.d.file,
                o.at,
                format!("{} has an \"**Implements:**\" declaration that does not resolve to exactly one proposal number (missing, malformed, or more than one)", o.d.rel),
                "write exactly one \"**Implements:** proposal NNN\" line (bare number or a markdown link) — a plan declares at most one proposal; if it builds two, file two plans.".to_string(),
            )
        })
        .collect()
}

/// A live plan or bug that implements a proposal number no proposal has.
fn dangling_findings(proposals: &[Proposal], owners: &[Owner]) -> Vec<Value> {
    let all_numbers: HashSet<&str> = proposals
        .iter()
        .filter_map(|p| p.number.as_deref())
        .collect();
    owners
        .iter()
        .filter(|o| !o.d.frozen)
        .filter_map(|o| {
            let n = o.implements.as_deref()?;
            (!all_numbers.contains(n)).then(|| {
                proposal_finding(
                    "correspondence",
                    crate::rule_ids::corpus::PLAN_IMPLEMENTS_UNRESOLVED,
                    &o.d.rel,
                    &o.d.file,
                    o.at,
                    format!(
                        "{} declares \"**Implements:** proposal {n}\" but no proposal {n} exists",
                        o.d.rel
                    ),
                    "fix the proposal number, or file the missing proposal.".to_string(),
                )
            })
        })
        .collect()
}

/// A row of the `PROPOSALS.md` board.
struct BoardRow {
    at: usize,
    ruling: String,
    num: Option<String>,
    key: String,
}

/// The proposals by key (a board row names a proposal by its key), and each board row with each
/// proposal it names.
type Pairs<'b, 'p> = (
    HashMap<String, Vec<&'p Proposal<'p>>>,
    Vec<(&'b BoardRow, &'p Proposal<'p>)>,
);

fn board_pairs<'b, 'p>(proposals: &'p [Proposal<'p>], board_rows: &'b [BoardRow]) -> Pairs<'b, 'p> {
    let mut by_key: HashMap<String, Vec<&Proposal>> = HashMap::new();
    for p in proposals {
        by_key.entry(p.key()).or_default().push(p);
    }
    let pairs = board_rows
        .iter()
        .flat_map(|r| {
            by_key
                .get(&r.key)
                .into_iter()
                .flatten()
                .map(move |p| (r, *p))
        })
        .collect();
    (by_key, pairs)
}

/// The board's rows (`## Board`, `Item` and `Ruling`), each also an item of the rule.
fn board_rows(board: Option<&D>, items: &mut Vec<Value>) -> Vec<BoardRow> {
    let lead = Re::fixed(r"^(\d+)\b", "");
    board.map_or(Vec::new(), |d| {
        table_rows(d, Some("^Board$"), &[("item", "^Item$", ""), ("ruling", "^Ruling$", "")])
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let item = units(trim_str(&r.get["item"]));
                let num = lead.exec(&item, 0).and_then(|m| m.groups.first().copied().flatten()).map(|(s, e)| mention::js_number(&string(&item[s..e])));
                items.push(json!({ "boardRow": r.line, "item": r.get["item"], "ruling": r.get["ruling"], "num": num }));
                BoardRow { at: r.line, ruling: r.get["ruling"].clone(), key: num.clone().unwrap_or_else(|| format!("#row-{i}")), num }
            })
            .collect()
    })
}

/// The board against the proposal files: a board that is missing, unreadable or matched to
/// nothing; a row naming no proposal; a proposal with no row; a number two files share; a Ruling
/// the board and the file disagree on.
fn board_findings(
    w: &World,
    board: Option<&D>,
    board_rows: &[BoardRow],
    proposals: &[Proposal],
    by_key: &HashMap<String, Vec<&Proposal>>,
    pairs: &[(&BoardRow, &Proposal)],
) -> Vec<Value> {
    let row_keys: HashSet<&str> = board_rows.iter().map(|r| r.key.as_str()).collect();
    let board_rel = board.map_or("work/proposals/PROPOSALS.md".to_string(), |d| d.rel.clone());
    let board_file = board.map_or(format!("{}/work/proposals/PROPOSALS.md", w.root), |d| {
        d.file.clone()
    });
    let mut board_findings = Vec::new();
    let config = |id: &str, at: usize, message: String, suggestion: &str| {
        proposal_finding(
            "proposal-ruling",
            id,
            &board_rel,
            &board_file,
            at,
            message,
            suggestion.to_string(),
        )
    };
    if board.is_none() {
        board_findings.push(config(
            crate::rule_ids::corpus::PROPOSAL_BOARD_MISSING,
            1,
            "work/proposals/PROPOSALS.md was not found, so the board-vs-file Ruling check examined nothing".to_string(),
            "restore the board, or update the path this check looks for in scripts/check-corpus.mjs - a board this rule cannot find is not a board it passes.",
        ));
    } else if board_rows.is_empty() {
        board_findings.push(config(
            crate::rule_ids::corpus::PROPOSAL_BOARD_UNREADABLE,
            1,
            format!("{board_rel} has no \"## Board\" table with both \"Item\" and \"Ruling\" columns"),
            "restore the board table headers, or update the section/column names this check looks for in scripts/check-corpus.mjs.",
        ));
    } else if pairs.is_empty() {
        board_findings.push(config(
            crate::rule_ids::corpus::PROPOSAL_BOARD_EXAMINED_NOTHING,
            board_rows[0].at,
            format!("{board_rel}'s board table has {} row(s) and this check matched none of them to a proposal", board_rows.len()),
            "each board row Item cell must open with the proposal number (e.g. \"006 - ...\"), and that proposal must exist under work/proposals/.",
        ));
    }
    for r in board_rows.iter().filter(|r| !by_key.contains_key(&r.key)) {
        board_findings.push(proposal_finding(
            "correspondence",
            crate::rule_ids::corpus::PROPOSAL_BOARD_ROW_UNRESOLVED,
            &match &r.num {
                None => format!("row {}", r.at),
                Some(n) => format!("proposal {}", pad3(n)),
            },
            &board_file,
            r.at,
            match &r.num {
                None => "board row does not open with a proposal number, so nothing verifies it".to_string(),
                Some(n) => format!("board row names proposal {}, which does not exist under work/proposals/", pad3(n)),
            },
            "open the Item cell with the proposal number (e.g. \"006 - ...\"), fix the number, or remove the row.".to_string(),
        ));
    }
    for p in proposals
        .iter()
        .filter(|p| !row_keys.contains(p.key().as_str()) && !p.d.rel.contains("__nonvacuity_probe"))
    {
        board_findings.push(proposal_finding(
            "correspondence",
            crate::rule_ids::corpus::PROPOSAL_MISSING_FROM_BOARD,
            &p.label(),
            &p.d.file,
            1,
            format!("{} has no row on the PROPOSALS.md board", p.d.rel),
            format!(
                "add a board row whose Item cell opens with {}.",
                p.number
                    .as_ref()
                    .map_or("the proposal number".to_string(), |n| pad3(n))
            ),
        ));
    }
    for r in board_rows
        .iter()
        .filter(|r| by_key.get(&r.key).is_some_and(|ps| ps.len() > 1))
    {
        let n = pad3(r.num.as_deref().unwrap_or("?"));
        board_findings.push(proposal_finding(
            "correspondence",
            crate::rule_ids::corpus::PROPOSAL_NUMBER_DUPLICATED,
            &format!("proposal {n}"),
            &board_file,
            r.at,
            format!("board row for proposal {n} matches more than one proposal file"),
            "one number, one file - renumber or delete the duplicate under work/proposals/."
                .to_string(),
        ));
    }
    board_findings.extend(ruling_drift_findings(&board_file, pairs));
    board_findings
}

/// A board row whose Ruling cell says otherwise than its proposal's file.
fn ruling_drift_findings(board_file: &str, pairs: &[(&BoardRow, &Proposal)]) -> Vec<Value> {
    let cell = |c: &str| -> Option<String> {
        let v = trim_str(&c.replace(['`', '*', '_'], "")).to_string();
        (!matches!(v.as_str(), "" | "—" | "-" | "–")).then_some(v)
    };
    let mut findings = Vec::new();
    for (r, p) in pairs {
        if p.unparseable {
            continue;
        }
        let on_board = cell(&r.ruling);
        if on_board == p.ruling {
            continue;
        }
        let n = pad3(r.num.as_deref().unwrap_or("?"));
        let said = |v: &Option<String>| {
            v.as_ref()
                .map_or("(none)".to_string(), |v| format!("\"{v}\""))
        };
        findings.push(proposal_finding(
            "correspondence",
            crate::rule_ids::corpus::PROPOSAL_BOARD_RULING_DRIFT,
            &format!("proposal {n}"),
            board_file,
            r.at,
            format!("PROPOSALS.md board says proposal {n}'s Ruling is {} but {} says {}", said(&on_board), p.d.rel, said(&p.ruling)),
            "the file is the source of truth - copy its operative Ruling (the LAST \"**Ruling: <verdict>**\" line in the file) into this board cell.".to_string(),
        ));
    }
    findings
}

/// The `Promoted` obligation, for each live proposal in State `Promoted`: an owner implements
/// it, its Ruling is one that dispatches, and no disposition row is still `Held`.
fn promoted_findings(promoted: &[&&Proposal], owned: &HashSet<&str>) -> Vec<Value> {
    let mut promoted_findings = Vec::new();
    for p in promoted {
        let label = p.label();
        let n = p.number.clone().unwrap_or_else(|| "NNN".to_string());
        if p.number.as_deref().is_none_or(|n| !owned.contains(n)) {
            promoted_findings.push(proposal_finding(
                "correspondence",
                crate::rule_ids::corpus::PROMOTED_PROPOSAL_NAMES_NO_OWNER,
                &label,
                &p.d.file,
                p.state_line,
                format!("{} is State: Promoted but no plan or bug declares \"**Implements:** proposal {n}\"", p.d.rel),
                format!("a terminal token names its successor - add \"**Implements:** proposal {n}\" to the record that owns the work, or set State: Draft."),
            ));
        }
        if let Some(ruling) = p
            .ruling
            .as_deref()
            .filter(|r| matches!(*r, "Rewrite needed" | "Reject"))
        {
            promoted_findings.push(proposal_finding(
                "proposal-ruling",
                crate::rule_ids::corpus::PROMOTED_PROPOSAL_NOT_DISPATCHABLE,
                &label,
                &p.d.file,
                p.state_line,
                format!("{} is State: Promoted but its operative Ruling is \"{ruling}\", which is live work, not a dispatch", p.d.rel),
                "keep it State: Draft while the ruling stands, or use State: Declined if it will not be done. Promotion is for asks that plans or bugs now own.".to_string(),
            ));
        }
        for r in table_rows(p.d, None, &[("disposition", "^disposition$", "i")]) {
            if trim_str(&r.get["disposition"].replace(['`', '*', '_'], "")) != "Held" {
                continue;
            }
            promoted_findings.push(proposal_finding(
                "correspondence",
                crate::rule_ids::corpus::PROMOTED_PROPOSAL_HAS_HELD_ASKS,
                &label,
                &p.d.file,
                r.line,
                format!("{} is State: Promoted but this disposition row is still \"Held\" - a live ask leaving the lane", p.d.rel),
                "dispatch the ask (name its owner and mark it Accepted), Reject it with a reason, or keep the proposal State: Draft until every row is disposed.".to_string(),
            ));
        }
    }
    promoted_findings
}

const CRITERIA: &str = "Acceptance criteria";

/// `corpus/proposal-states-no-acceptance-criteria`, filtered: each live proposal (`live_index`)
/// without a section `Acceptance criteria` at depth 2.
fn criteria_findings(w: &World, live_index: &[usize]) -> Vec<Value> {
    let ctx = Ctx::new(
        "that are live proposals should have section \"Acceptance criteria\" at depth 2"
            .to_string(),
        crate::rule_ids::corpus::PROPOSAL_STATES_NO_ACCEPTANCE_CRITERIA,
        "a capability with no stated break class is unfalsifiable, and this lane requires the section per capability; corpus/proposal-acceptance-criteria-empty reads what is under it.",
        Some(
            "add a \"## Acceptance criteria\" section stating, per capability, the break class — the specific corruption that must produce a violation — and how non-vacuity is kept.",
        ),
    );
    let mut base = Vec::new();
    let mut cited: HashSet<(usize, usize)> = HashSet::new();
    for &i in live_index {
        let d = &w.ds[i];
        if d.has_section(CRITERIA, Some(2)) {
            continue;
        }
        let notes = d.heading_notes(CRITERIA, Some(2));
        base.push(md_violation(
            &ctx,
            &d.rel,
            &d.file,
            1,
            &format!(
                "missing section \"{CRITERIA}\" at depth 2{}",
                notes
                    .iter()
                    .map(|n| format!("; {}", n.4))
                    .collect::<String>()
            ),
            Some(&d.text),
        ));
        cited.extend(notes.iter().map(|n| (i, n.0)));
    }
    if live_index.is_empty() {
        base.push(kernel::zero_examined(&ctx));
    } else {
        base.extend(section_declaration_findings(
            w,
            &ctx,
            live_index,
            CRITERIA,
            Some(2),
            "this rule does not read it",
            &cited,
        ));
    }
    w.filters(base, &ctx)
}

/// `corpus/proposal-acceptance-criteria-empty`, filtered: each such section of a live proposal
/// that holds no content (each also an item of the rule); with how many it examined.
fn criteria_content_findings(
    w: &World,
    live_index: &[usize],
    items: &mut Vec<Value>,
) -> (Vec<Value>, usize) {
    let ctx = Ctx::new(
        "that are named \"Acceptance criteria\" and are at depth 2 and are in documents that are live proposals should hold content".to_string(),
        crate::rule_ids::corpus::PROPOSAL_ACCEPTANCE_CRITERIA_EMPTY,
        "an empty acceptance-criteria section states no break class, so it satisfies the convention in name only",
        Some("state, per capability, the break class and how non-vacuity is kept, under the heading"),
    );
    let mut base = Vec::new();
    let mut content_examined = 0usize;
    for &i in live_index {
        let d = &w.ds[i];
        for s in
            d.m.sections
                .iter()
                .filter(|s| s.name == CRITERIA && s.depth == 2)
        {
            content_examined += 1;
            items.push(json!({ "criteria": d.rel, "line": s.line }));
            let holds = d.tree.as_ref().is_some_and(|tree| {
                crate::parse::with_root!(tree, |root| holds_content(root, s.line, s.end_line))
            });
            if !holds {
                base.push(md_violation(
                    &ctx,
                    &format!("{}:{}", d.rel, s.line),
                    &d.file,
                    usize_of(s.line),
                    &format!("section \"{}\" is empty", s.name),
                    Some(&d.text),
                ));
            }
        }
    }
    base.extend(section_declaration_findings(
        w,
        &ctx,
        live_index,
        CRITERIA,
        None,
        "this rule does not read it",
        &HashSet::new(),
    ));
    if content_examined == 0 {
        let before =
            w.ds.iter()
                .map(|d| {
                    d.m.sections
                        .iter()
                        .filter(|s| s.name == CRITERIA && s.depth == 2)
                        .count()
                })
                .sum();
        match scope_diagnosis(
            "are live proposals",
            live_index.len(),
            w.ds.len(),
            before,
            "sections",
        ) {
            Some(diagnosis) => base.push(kernel::dead_glob(&ctx, &diagnosis)),
            None => base.push(kernel::zero_examined(&ctx)),
        }
    }
    (w.filters(base, &ctx), content_examined)
}

/// `corpus/docs-only-ruling-names-no-owner`: a proposal ruled `Docs-only` that no plan or bug
/// implements.
fn docs_only_findings(docs_only: &[&Proposal], owned: &HashSet<&str>) -> Vec<Value> {
    let mut docs_only_findings = Vec::new();
    for p in docs_only {
        if p.number.as_deref().is_some_and(|n| owned.contains(n)) {
            continue;
        }
        let mut v = proposal_finding(
            "correspondence",
            crate::rule_ids::corpus::DOCS_ONLY_RULING_NAMES_NO_OWNER,
            &p.label(),
            &p.d.file,
            p.ruling_line,
            format!(
                "{} is ruled \"Docs-only\", which names a remedy, but no plan or bug declares \"**Implements:** proposal {}\" to own it",
                p.d.rel,
                p.number.as_deref().unwrap_or("NNN")
            ),
            "file the plan or bug that does the work and declare it there.".to_string(),
        );
        v["because"] = "a ruling that names a remedy and no owner is a remedy nothing tracks — measured on proposal 004, whose documentation went ten days unwritten with every gate green".into();
        docs_only_findings.push(v);
    }
    docs_only_findings
}

/// The gate's `proposals` line: live, accepted, board rows paired of all, promoted,
/// criteria-checked, content-checked and docs-only proposals, and the findings.
fn proposals_summary(
    [
        live,
        accepted,
        paired,
        rows,
        promoted,
        criteria,
        content,
        docs_only,
    ]: [usize; 8],
    count: usize,
) -> String {
    let board_examined_all = paired > 0 && paired == rows;
    line(
        "proposals",
        &format!(
            "{live} total · {accepted} accepted · {paired} of {rows} board row(s) examined · {promoted} promoted · {criteria} criteria-checked · {content} content-checked · {docs_only} docs-only · {}",
            if count == 0 && board_examined_all {
                "✓ every accepted proposal has a plan, every Ruling/Implements parses, board agrees with each file".to_string()
            } else {
                format!("✗ {count} finding(s)")
            }
        ),
    )
}

/// The proposals rules' findings, each rule's apart.
struct ProposalFindings {
    plan: Vec<Value>,
    board: Vec<Value>,
    promoted: Vec<Value>,
    denominator: Vec<Value>,
    criteria: Vec<Value>,
    content: Vec<Value>,
    docs_only: Vec<Value>,
    unparseable_ruling: Vec<Value>,
    unparseable_implements: Vec<Value>,
    dangling: Vec<Value>,
}

impl ProposalFindings {
    fn count(&self) -> usize {
        self.plan.len()
            + self.unparseable_ruling.len()
            + self.unparseable_implements.len()
            + self.dangling.len()
            + self.board.len()
            + self.promoted.len()
            + self.denominator.len()
            + self.criteria.len()
            + self.content.len()
            + self.docs_only.len()
    }
    /// Each rule's receipt member, with what it examined (in the order of `parts`' names).
    fn record(&self, w: &World, examined: [usize; 10]) {
        let parts: [(&'static str, &[Value]); 10] = [
            ("proposal-plan", &self.plan),
            ("board", &self.board),
            ("promoted", &self.promoted),
            ("accepted-denominator", &self.denominator),
            ("criteria", &self.criteria),
            ("criteria-content", &self.content),
            ("docs-only", &self.docs_only),
            ("unparseable-ruling", &self.unparseable_ruling),
            ("unparseable-implements", &self.unparseable_implements),
            ("dangling-implements", &self.dangling),
        ];
        for ((name, findings), examined) in parts.into_iter().zip(examined) {
            w.part(name, findings, examined, false);
        }
    }
    /// The findings in the order the gate lists them.
    fn in_gate_order(self) -> Vec<Value> {
        let mut findings = self.plan;
        findings.extend(self.board);
        findings.extend(self.promoted);
        findings.extend(self.denominator);
        findings.extend(self.criteria);
        findings.extend(self.content);
        findings.extend(self.docs_only);
        findings.extend(self.unparseable_ruling);
        findings.extend(self.unparseable_implements);
        findings.extend(self.dangling);
        findings
    }
}

pub fn proposals(w: &World) -> RuleOut {
    let reader = RulingReader::new();
    let proposals = read_proposals(w, &reader);
    let owners = read_owners(w, &reader);

    let mut items: Vec<Value> = proposals
        .iter()
        .map(|p| {
            json!({ "proposal": p.d.rel, "frozen": p.d.frozen, "number": p.number, "ruling": p.ruling, "rulingLine": p.ruling_line, "unparseable": p.unparseable, "state": p.state, "stateLine": p.state_line })
        })
        .collect();
    items.extend(owners.iter().map(|o| json!({ "owner": o.d.rel, "implements": o.implements, "line": o.at, "unparseable": o.unparseable })));

    let live_proposals: Vec<&Proposal> = proposals.iter().filter(|p| !p.d.frozen).collect();
    let accepted_live: Vec<&&Proposal> = live_proposals.iter().filter(|p| p.accepted()).collect();
    let plan_findings = uncited_findings(&accepted_live, &owners);
    let denominator = denominator_findings(w, &live_proposals, accepted_live.len());
    let unparseable_ruling = unparseable_ruling_findings(&live_proposals);
    let unparseable_implements = unparseable_implements_findings(&owners);
    let dangling = dangling_findings(&proposals, &owners);

    // The board.
    let board =
        w.ds.iter()
            .find(|d| d.rel.ends_with("work/proposals/PROPOSALS.md"));
    let board_rows = board_rows(board, &mut items);
    let (by_key, pairs) = board_pairs(&proposals, &board_rows);
    let board_findings = board_findings(w, board, &board_rows, &proposals, &by_key, &pairs);

    // The `Promoted` obligation.
    let owned: HashSet<&str> = owners
        .iter()
        .filter_map(|o| o.implements.as_deref())
        .collect();
    let promoted: Vec<&&Proposal> = live_proposals
        .iter()
        .filter(|p| p.state.as_deref() == Some("Promoted"))
        .collect();
    let promoted_findings = promoted_findings(&promoted, &owned);

    // corpus/proposal-states-no-acceptance-criteria and corpus/proposal-acceptance-criteria-empty
    let live_index: Vec<usize> = (0..w.ds.len())
        .filter(|i| !w.ds[*i].frozen && is_proposal(&w.ds[*i]))
        .collect();
    let criteria = criteria_findings(w, &live_index);
    let (content, content_examined) = criteria_content_findings(w, &live_index, &mut items);

    // corpus/docs-only-ruling-names-no-owner
    let docs_only: Vec<&Proposal> = proposals
        .iter()
        .filter(|p| p.ruling.as_deref() == Some("Docs-only"))
        .collect();
    let docs_only_findings = docs_only_findings(&docs_only, &owned);

    let found = ProposalFindings {
        plan: plan_findings,
        board: board_findings,
        promoted: promoted_findings,
        denominator,
        criteria,
        content,
        docs_only: docs_only_findings,
        unparseable_ruling,
        unparseable_implements,
        dangling,
    };
    let count = found.count();
    let summary = proposals_summary(
        [
            live_proposals.len(),
            accepted_live.len(),
            pairs.len(),
            board_rows.len(),
            promoted.len(),
            live_index.len(),
            content_examined,
            docs_only.len(),
        ],
        count,
    );
    let live_plans = w.ds.iter().filter(|d| !d.frozen && is_plan(d)).count();
    found.record(
        w,
        [
            accepted_live.len(),
            pairs.len(),
            promoted.len(),
            live_proposals.len(),
            live_index.len(),
            content_examined,
            docs_only.len(),
            live_proposals.len(),
            live_plans,
            live_plans,
        ],
    );
    let findings = found.in_gate_order();
    w.group("proposals", &findings);
    RuleOut {
        items,
        findings,
        summary,
    }
}

/// Whether a block of the document's top level that starts on lines `from` to `to` holds content:
/// anything but a heading, a thematic break or an HTML block of comments alone.
pub fn holds_content<N: MdNode>(root: &N, from: u64, to: u64) -> bool {
    root.kids().iter().any(|n| {
        let at = n.line();
        let kind = n.kind();
        from <= at
            && at <= to
            && kind != "heading"
            && kind != "thematicBreak"
            && !(kind == "html" && is_only_comment(n.value().unwrap_or("")))
    })
}

/// `isOnlyComment`
pub fn is_only_comment(value: &str) -> bool {
    let mut rest = value;
    let mut any = false;
    loop {
        rest = rest.trim_start_matches(crate::html::js_ws);
        if rest.is_empty() {
            return any;
        }
        let Some(cut) = crate::html::comment_end(rest.as_bytes(), 0) else {
            return false;
        };
        rest = rest.get(cut..).unwrap_or("");
        any = true;
    }
}

// ---------- the record-mention target join ----------

const RECORD_TARGET_RULE: &str = crate::rule_ids::corpus::RECORD_MENTION_TARGET;

/// `pointsAt(m)`: whether the mention's link is local or elsewhere, and what it opens (a link
/// into eess's own repository on GitHub is local, at its path).
fn points_at(w: &World, own_url: &Re, m: &mention::Judged) -> (&'static str, String) {
    match &m.target {
        Target::External => {
            let url = units(&m.url);
            match own_url
                .exec(&url, 0)
                .and_then(|f| f.groups.first().copied().flatten())
            {
                Some((s, e)) => {
                    let own = string(&url[s..e]);
                    ("local", resolve::decode_uri_component(&own).unwrap_or(own))
                }
                None => ("elsewhere", m.url.clone()),
            }
        }
        Target::This { .. } => ("local", w.docs[m.doc].rel.clone()),
        Target::Missing { tried } => (
            "local",
            tried.first().cloned().unwrap_or_else(|| m.url.clone()),
        ),
        Target::Document { path, .. }
        | Target::NotInCorpus { path, .. }
        | Target::Directory { path, .. } => ("local", path.clone()),
    }
}

/// The record-mention join: each linked mention judged (`judged`), with where it points, its name
/// and its record key, against the records by key.
struct Join<'a> {
    w: &'a World<'a>,
    judged: &'a [mention::Judged],
    pointed: Vec<(&'static str, String)>,
    names: Vec<String>,
    keys: Vec<String>,
    records: HashMap<&'a str, Vec<&'a str>>,
    by_name: HashMap<String, usize>,
}

impl Join<'_> {
    /// `targetRemedy(name)`
    fn remedy(&self, name: &str) -> String {
        let Some(&i) = self.by_name.get(name) else {
            return "Link it to the record it names.".to_string();
        };
        let m = &self.judged[i];
        let holders = self.records.get(self.keys[i].as_str());
        if let Some(shared) = holders.filter(|h| h.len() > 1) {
            return format!(
                "Two records share this number ({}): give each its own number, then link the one it names.",
                shared.join(" and ")
            );
        }
        let kind = m.kind.as_deref().unwrap_or("").to_lowercase();
        let last = KINDS.iter().find(|k| k.kind == kind).map_or(0, |k| k.last);
        let in_range =
            m.n.as_deref()
                .unwrap_or("")
                .parse::<u64>()
                .unwrap_or(u64::MAX)
                <= last;
        let (source, at) = &self.pointed[i];
        let opens = if *source == "elsewhere" {
            format!("It opens {at}, which is no eess record.")
        } else {
            format!("It opens {at}.")
        };
        let ts = format!(
            "write \"ts-archunit {}\" as text, outside the link, which takes it out of every check",
            m.text
        );
        let Some(target) = holders.and_then(|h| h.first()) else {
            return if in_range {
                format!(
                    "{opens} No eess record has this number: if it is ts-archunit's record, {ts}; if not, correct the number."
                )
            } else {
                format!(
                    "{opens} No eess record has this number, and ts-archunit's numbering never reached it: correct the number, or remove the link."
                )
            };
        };
        let link = format!(
            "[{}]({})",
            m.text,
            mention::href_to(&self.w.docs[m.doc].rel, target)
        );
        format!(
            "{opens} Link it to the record it names: {link}.{} If the link's text quotes the target's title, write the title whole, or move the mention out of the link.",
            if in_range {
                format!(" If it means ts-archunit's record of that number instead, {ts}.")
            } else {
                " ts-archunit's numbering never reached this number, so it is eess's record."
                    .to_string()
            }
        )
    }

    /// The records a local link's key names; none for a link elsewhere.
    fn counterparts(&self, i: usize) -> &[&str] {
        if self.pointed[i].0 == "local" {
            self.records
                .get(self.keys[i].as_str())
                .map_or(&[], Vec::as_slice)
        } else {
            &[]
        }
    }

    fn finding(&self, i: usize, message: String) -> Value {
        json!({ "rule": "correspondence", "ruleId": RECORD_TARGET_RULE, "element": self.names[i], "file": format!("{}/{}", self.w.root, self.w.docs[self.judged[i].doc].rel), "line": self.judged[i].line, "message": Value::String(message) })
    }

    /// `beComplete({ direction: 'left-to-right' })`, then `preserveRelations`, filtered, each with
    /// its remedy; with how many the join examined.
    fn findings(&self, ctx: &Ctx) -> (Vec<Value>, usize) {
        let mut base = Vec::new();
        for (i, name) in self.names.iter().enumerate() {
            if self.counterparts(i).is_empty() {
                base.push(self.finding(
                    i,
                    format!(
                        "linked record mention \"{name}\" has no matching record\n  {}",
                        self.remedy(name)
                    ),
                ));
            }
        }
        for (i, name) in self.names.iter().enumerate() {
            if self.counterparts(i).len() > 1 {
                base.push(self.finding(i, format!("linked record mention \"{name}\" matches multiple records — the correspondence is ambiguous")));
            }
        }
        // `preserveRelations`
        let mut examined = self.judged.len();
        for i in 0..self.judged.len() {
            let targets = self.counterparts(i);
            if targets.is_empty() {
                continue;
            }
            examined += 1;
            if !targets.contains(&self.pointed[i].1.as_str()) {
                base.push(self.finding(i, format!("linked record mention \"{}\" relates to \"{}\" but its record counterpart does not", self.names[i], self.pointed[i].1)));
            }
        }
        if examined == 0 {
            base.push(kernel::unmet_expect_non_empty(ctx));
        }
        let mut findings = Vec::new();
        for mut v in self.w.filters(base, ctx) {
            if v.get("suggestion").is_none() {
                let text = self.remedy(v["element"].as_str().unwrap_or(""));
                v["suggestion"] = text.into();
            }
            v["bypassFilters"] = true.into();
            findings.push(v);
        }
        (findings, examined)
    }
}

/// The gate's `mentions` line.
fn mentions_summary(mentions: &mention::Out, judged: usize, total: usize) -> String {
    line(
        "mentions",
        &format!(
            "{} record mention(s) examined · {} unlinked · {} skipped after ts-archunit · {} fold-era records left out ({} documents, {} as pinned) · {}{}",
            mentions.examined,
            mentions.unlinked,
            mentions.skipped,
            mentions.left_out_records,
            mentions.left_out_documents,
            mentions.left_out_documents - mentions.faults,
            if mentions.join_ran {
                format!(
                    "{judged} link(s) to a record judged by their target, {} title link(s) not judged · ",
                    mentions.title_links
                )
            } else {
                "the record-mention join did not run · ".to_string()
            },
            if total == 0 {
                "✓ every record mention is a link to the record it names".to_string()
            } else {
                format!("✗ {total} finding(s)")
            }
        ),
    )
}

pub fn join(w: &World, mentions: &mention::Out) -> RuleOut {
    let ctx = Ctx::new(
        RECORD_TARGET_RULE.to_string(),
        RECORD_TARGET_RULE,
        "a link that names one record and opens another sends its reader to the wrong place",
        None,
    );
    let own_url = Re::fixed(
        r"^https:\/\/github\.com\/nielspeter\/eess\/(?:blob|tree)\/[^/]+\/([^#?]*)",
        "i",
    );
    // `--sabotage record-mention-join:empty-join[=left|right]`: one side of the join holds nothing.
    // Asked only when the join runs, so a join that refused leaves the sabotage unapplied.
    let emptied = if mentions.join_ran {
        crate::sabotage::empty_join("record-mention-join")
    } else {
        None
    };
    let record_list: &[(String, String)] = if emptied == Some(crate::sabotage::Side::Right) {
        &[]
    } else {
        &mentions.record_list
    };
    let (_, records) = mention::records_by_key(record_list);
    let judged: &[mention::Judged] = if emptied == Some(crate::sabotage::Side::Left) {
        &[]
    } else {
        &mentions.judged
    };
    let names: Vec<String> = judged
        .iter()
        .map(|m| format!("{}:{} \"{}\"", w.docs[m.doc].rel, m.line, m.text))
        .collect();
    let join = Join {
        w,
        judged,
        pointed: judged.iter().map(|m| points_at(w, &own_url, m)).collect(),
        keys: judged
            .iter()
            .map(|m| {
                mention::mention_key(m.kind.as_deref(), m.n.as_deref())
                    .unwrap_or_else(|| "undefined".to_string())
            })
            .collect(),
        by_name: names
            .iter()
            .enumerate()
            .map(|(i, n)| (n.clone(), i))
            .collect(),
        names,
        records,
    };
    // A selection that refused holds no element.
    let shown = if mentions.join_ran { judged.len() } else { 0 };
    let items: Vec<Value> = (0..shown).map(|i| json!({ "name": join.names[i], "key": format!("{}|{}", join.pointed[i].0, join.keys[i]), "at": join.pointed[i].1 })).collect();

    let (findings, join_examined) = if mentions.join_ran {
        join.findings(&ctx)
    } else {
        (
            vec![json!({
                "rule": RECORD_TARGET_RULE, "ruleId": RECORD_TARGET_RULE, "element": "the record-mention join", "file": "", "line": 0,
                "message": format!("the record-mention join did not run: {}", mentions.refusal.as_deref().unwrap_or("")),
                "suggestion": "Clear each md/unread-mention finding, and the join runs again.", "bypassFilters": true,
            })],
            0,
        )
    };
    w.part("join", &findings, join_examined, false);
    w.group("joinFindings", &findings);
    let total = mentions.findings.len() + findings.len();
    let summary = mentions_summary(mentions, judged.len(), total);
    RuleOut {
        items,
        findings,
        summary,
    }
}
