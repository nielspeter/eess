//! A loaded document as the rules here read it, and eess-md's field readers over it:
//! `readFields`, `unreadFields`, `resolveField` and `fieldVerdict` (`model/field-*.ts`).
use crate::num::usize_of;
use eess_kernel::words::Words;
use markdown::mdast::Node;
use serde_json::Value;

use crate::fields::{self, Cut, Form, Grammar, Hit, Region, Scan};
use crate::handoff::tree::MdNode;
use crate::model::{self, NotRead, NotesQuery};
use crate::parse::{Tree, with_root};
use crate::prose::{self, Shape};
use crate::re::{Name, Re, Text, collapse, string, trim, units};

/// `checkedMarkdownIn`, with the reason it gives.
pub fn checked_markdown_message(whole: &Node, from: usize, to: usize) -> Option<String> {
    use std::collections::HashMap;
    fn defs<'a>(node: &'a Node, out: &mut HashMap<&'a str, &'a str>) {
        if let Node::Definition(d) = node {
            out.entry(d.identifier.as_str()).or_insert(d.url.as_str());
        }
        for c in node.children().map_or(&[][..], |c| c.as_slice()) {
            defs(c, out);
        }
    }
    fn visit(node: &Node, from: usize, to: usize, urls: &HashMap<&str, &str>) -> Option<String> {
        let line = node.position().map_or(0, |p| p.start.line);
        if line >= from && line <= to {
            if let Node::ListItem(item) = node
                && item.checked.is_some()
            {
                return Some(format!("it holds a task box at line {line}"));
            }
            let url = match node {
                Node::Link(l) => Some(l.url.as_str()),
                Node::LinkReference(r) => urls.get(r.identifier.as_str()).copied(),
                _ => None,
            };
            if url.is_some_and(|u| !crate::links::is_external(u)) {
                return Some(format!(
                    "it holds a link into the repository at line {line}"
                ));
            }
        }
        node.children()
            .and_then(|c| c.iter().find_map(|c| visit(c, from, to, urls)))
    }
    let mut urls = HashMap::new();
    defs(whole, &mut urls);
    visit(whole, from, to, &urls)
}

pub struct D {
    pub rel: String,
    pub file: String,
    pub frozen: bool,
    /// The text, shared with the corpus's document where a corpus made this.
    pub text: std::sync::Arc<str>,
    /// The tree, kept only for the documents a rule reads it from (the proposals).
    pub tree: Option<Tree>,
    /// The model, shared with the corpus that holds the document (finding 4278).
    pub m: std::sync::Arc<model::Document>,
    pub not_read: Option<NotRead>,
    pub prose: fields::Prose,
    pub blocks: Vec<(usize, usize, Shape)>,
}

/// A code block: its first and last line, and its shape.
pub type CodeBlock = (usize, usize, Shape);

/// The lines of a text under both readings of what code is set aside, and its code blocks.
pub fn prose_of<N: MdNode>(text: &str, root: &N) -> (fields::Prose, Vec<CodeBlock>) {
    let lines: Vec<Text> = text
        .split('\n')
        .map(|l| l.encode_utf16().collect())
        .collect();
    let facts = prose::facts(root, &lines);
    let prose = fields::Prose::new(lines.len(), &facts);
    (prose, facts.blocks)
}

impl D {
    pub fn new(
        root: &str,
        rel: &str,
        frozen: bool,
        text: &str,
        tree: Tree,
        not_read: Option<(String, usize)>,
    ) -> D {
        let m = std::sync::Arc::new(with_root!(&tree, |node| model::build_of(node, text)));
        D::with_model(root, rel, frozen, text, tree, not_read, m)
    }

    /// Whether a document's tree is kept (the proposals: a rule reads it).
    pub fn keeps_tree(rel: &str) -> bool {
        rel.starts_with("work/proposals/")
    }

    /// [`D::new`] from what was read of the tree already: the model built from it, and its code
    /// and HTML blocks by line. It keeps no tree: the field readers, its callers', read none
    /// (a held corpus's proposals' trees were 13 of its 30 MB, finding 5180).
    pub fn of_facts(
        root: &str,
        rel: &str,
        frozen: bool,
        text: std::sync::Arc<str>,
        not_read: Option<(String, usize)>,
        m: std::sync::Arc<model::Document>,
        facts: &prose::Facts,
    ) -> D {
        let prose = fields::Prose::new(text.split('\n').count(), facts);
        D::of_parts(
            root,
            rel,
            frozen,
            text,
            None,
            not_read,
            m,
            prose,
            facts.blocks.clone(),
        )
    }

    /// [`D::new`] with the model already built from `tree` (a corpus's own).
    pub fn with_model(
        root: &str,
        rel: &str,
        frozen: bool,
        text: &str,
        tree: Tree,
        not_read: Option<(String, usize)>,
        m: std::sync::Arc<model::Document>,
    ) -> D {
        let (prose, blocks) = with_root!(&tree, |node| prose_of(text, node));
        D::of_parts(
            root,
            rel,
            frozen,
            text.into(),
            Some(tree),
            not_read,
            m,
            prose,
            blocks,
        )
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "every part of a D, named at its two callers"
    )]
    fn of_parts(
        root: &str,
        rel: &str,
        frozen: bool,
        text: std::sync::Arc<str>,
        tree: Option<Tree>,
        not_read: Option<(String, usize)>,
        m: std::sync::Arc<model::Document>,
        prose: fields::Prose,
        blocks: Vec<CodeBlock>,
    ) -> D {
        D {
            rel: rel.to_string(),
            file: format!("{root}/{rel}"),
            frozen,
            text,
            tree: tree.filter(|_| D::keeps_tree(rel)),
            m,
            not_read: not_read.map(|(because, last)| NotRead {
                because,
                last_line: last as u64,
            }),
            prose,
            blocks,
        }
    }
    /// `unclosedFences(text)[0]`
    pub fn first_unclosed(&self) -> Option<usize> {
        self.blocks
            .iter()
            .filter(|b| b.2 == Shape::Unclosed)
            .map(|b| b.0)
            .next()
    }
    pub fn title_fault(&self) -> Option<String> {
        model::title_fault(&self.m, None, self.not_read.as_ref())
    }
    pub fn heading_line(&self) -> usize {
        self.m.sections.first().map_or(1, |s| usize_of(s.line))
    }
    /// `headingNotes(doc, name, { depth })` as (line, kind, heading, depth, note).
    pub fn heading_notes(
        &self,
        name: &str,
        depth: Option<u64>,
    ) -> Vec<(usize, String, String, u64, String)> {
        let q = NotesQuery {
            name: Name::Exact(name.to_string()),
            depth,
            from: None,
            to: None,
        };
        let notes = model::heading_notes(&self.m, &q);
        notes
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|n| {
                        (
                            usize_of(n["line"].as_u64().unwrap_or(0)),
                            n["kind"].as_str().unwrap_or("").to_string(),
                            n["heading"].as_str().unwrap_or("").to_string(),
                            n["depth"].as_u64().unwrap_or(0),
                            n["note"].as_str().unwrap_or("").to_string(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
    pub fn has_section(&self, name: &str, depth: Option<u64>) -> bool {
        self.m
            .sections
            .iter()
            .any(|s| self.m.answers(&s.name, |n| n == name) && depth.is_none_or(|d| s.depth == d))
    }
}

pub const STRUCTURED: [Form; 3] = [Form::Bold, Form::Heading, Form::BoldLine];

#[derive(Clone, Copy, PartialEq)]
pub enum RegionKind {
    Whole,
    Header,
    Section,
}

/// A field as a rule declares it (`FieldOptions`), compiled once.
pub struct FieldSpec {
    pub label: String,
    pub forms: Vec<Form>,
    pub region_kind: RegionKind,
    pub section: Option<String>,
    /// A section region's name and depth, as `regionSections` reads them.
    section_q: Option<(crate::corpus_rule::NameOf, Option<u64>)>,
    region: Region,
    whole: Region,
    cut: Cut,
    /// `split`: the caller's own function, called back on each cut value (`host.rs`).
    split: Option<std::rc::Rc<crate::host::HostCall>>,
    /// The words its causes are said in: the rule's.
    words: Words,
    scan_forms: Scan,
    scan_missing: Scan,
    scan_structured: Scan,
    scan_plain: Scan,
    loose: Vec<Re>,
}

/// `looseLabel(label)`
fn loose_label(label: &str) -> Re {
    let body = fields::label_body(label);
    Re::built(
        &format!(
            r"^\s*(?:>\s*)*(?:(?:[-*+]|\d+[.)])\s+)?(?:\[[ xX]\]\s+)?(?:#{{1,6}}\s+[*_~]{{0,3}}|[*_~]{{1,3}})({body})\s*[*_~]{{0,3}}\s*:(.*)$"
        ),
        "i",
    )
}

/// A field region as `FieldOptions.region` gives it.
pub enum RegionOf {
    Whole,
    Header,
    Section(crate::corpus_rule::NameOf, Option<u64>),
}

#[derive(Clone)]
pub struct Occ {
    pub label: String,
    pub form: Form,
    pub line: usize,
    pub raw: String,
    pub text: String,
    pub value: String,
    /// The values `split` made of the cut value, empty ones left out (`['']` when none is left);
    /// `[value]` without a `split`.
    pub values: Vec<String>,
}

impl Occ {
    /// `valueAt`: the values as a finding quotes them.
    pub fn value_at(&self) -> String {
        self.values.join(", ")
    }
    /// `sameValue`
    pub fn same_value(&self, other: &Occ) -> bool {
        self.values == other.values
    }
    /// `isEmpty`
    pub fn is_empty(&self) -> bool {
        self.values.iter().all(String::is_empty)
    }
}

pub struct UnreadField {
    pub line: usize,
    pub text: String,
    pub label: String,
    pub raw: String,
    pub form: Option<Form>,
}

#[derive(Clone, PartialEq)]
pub enum CauseKind {
    Unreadable,
    Absent,
    Disallowed,
}

#[derive(Clone)]
pub struct Cause {
    pub kind: CauseKind,
    pub element: String,
    pub line: usize,
    pub message: String,
    pub cites: Vec<usize>,
}

pub struct Verdict {
    pub has: bool,
    pub resolved: bool,
    pub occ: Option<Occ>,
    pub causes: Vec<Cause>,
}

pub struct Allowed<'a> {
    pub ok: &'a dyn Fn(&str) -> bool,
    pub says: String,
}

impl FieldSpec {
    /// `{ label, forms, value: longestOf(words), region }`; `section` is a section region's name.
    pub fn new(
        label: &str,
        forms: &[Form],
        words: Option<&[&str]>,
        region_kind: RegionKind,
        section: Option<&str>,
    ) -> Self {
        let labels = vec![label.to_string()];
        let region = |kind: RegionKind| match kind {
            RegionKind::Whole => Region::Whole,
            RegionKind::Header => Region::Header,
            RegionKind::Section => {
                Region::Section(Name::Exact(section.unwrap_or_default().to_string()), None)
            }
        };
        let missing: Vec<Form> = STRUCTURED
            .iter()
            .copied()
            .filter(|f| !forms.contains(f))
            .collect();
        let cut = match words {
            Some(words) => Cut::of(&serde_json::json!({ "kind": "longestOf", "words": words })),
            None => Cut::Clean,
        };
        let loose = vec![loose_label(label)];
        Self {
            label: label.to_string(),
            forms: forms.to_vec(),
            region_kind,
            section: section.map(str::to_string),
            section_q: section
                .filter(|_| region_kind == RegionKind::Section)
                .map(|s| (crate::corpus_rule::NameOf::Exact(s.to_string()), None)),
            region: region(region_kind),
            whole: Region::Whole,
            cut,
            split: None,
            words: Words::default(),
            scan_forms: Scan::new(&labels, forms),
            scan_missing: Scan::new(&labels, &missing),
            scan_structured: Scan::new(&labels, &STRUCTURED),
            scan_plain: Scan::new(&labels, &[Form::Plain]),
            loose,
        }
    }

    /// `FieldOptions` as a rule gives them: `{ label, aliases, forms, value, region }`.
    pub fn general(
        label: &str,
        aliases: &[String],
        forms: &[Form],
        cut: Cut,
        region: RegionOf,
    ) -> Self {
        let mut labels = vec![label.to_string()];
        labels.extend(aliases.iter().cloned());
        let missing: Vec<Form> = STRUCTURED
            .iter()
            .copied()
            .filter(|f| !forms.contains(f))
            .collect();
        let (region_kind, section_q, native) = match region {
            RegionOf::Whole => (RegionKind::Whole, None, Region::Whole),
            RegionOf::Header => (RegionKind::Header, None, Region::Header),
            RegionOf::Section(n, depth) => (
                RegionKind::Section,
                Some((n.clone(), depth)),
                Region::Section(n.name(), depth),
            ),
        };
        Self {
            label: label.to_string(),
            forms: forms.to_vec(),
            region_kind,
            section: section_q.as_ref().map(|(n, _)| n.written()),
            section_q,
            region: native,
            whole: Region::Whole,
            cut,
            split: None,
            words: Words::default(),
            scan_forms: Scan::new(&labels, forms),
            scan_missing: Scan::new(&labels, &missing),
            scan_structured: Scan::new(&labels, &STRUCTURED),
            scan_plain: Scan::new(&labels, &[Form::Plain]),
            loose: labels.iter().map(|l| loose_label(l)).collect(),
        }
    }

    fn lines(&self, g: &Grammar, d: &D, region: &Region, code_blocks: bool) -> Vec<Text> {
        fields::field_lines(g, &d.m, &d.text, &d.prose, region, code_blocks)
    }
    fn hits(
        &self,
        g: &Grammar,
        d: &D,
        scan: &Scan,
        region: &Region,
        code_blocks: bool,
    ) -> Vec<Hit> {
        let lines = self.lines(g, d, region, code_blocks);
        fields::scan(g, &lines, scan)
    }

    /// The field read with the caller's `split`.
    pub fn with_split(mut self, split: Option<std::rc::Rc<crate::host::HostCall>>) -> Self {
        self.split = split;
        self
    }

    /// The field as a rule written in `words` declares it.
    pub fn with_words(mut self, words: &Words) -> Self {
        self.words = words.clone();
        self
    }

    /// The words of the rule that declares the field.
    pub fn words(&self) -> &Words {
        &self.words
    }

    /// `readFields(doc, options, setAside)`: each occurrence's cut value and the values `split`
    /// makes of it. A value the caller's own `value` or `split` has not answered yet stands as read
    /// meanwhile (`HostCall::want`: the rule is read again once it has).
    pub fn read(&self, g: &Grammar, d: &D, code_blocks: bool) -> Vec<Occ> {
        self.hits(g, d, &self.scan_forms, &self.region, code_blocks)
            .into_iter()
            .map(|h| {
                let cut = self.cut.cut_known(g, &h.raw);
                let value = string(cut.as_deref().unwrap_or(&h.raw));
                let values = match (&self.split, cut.is_some()) {
                    (Some(split), true) if !value.is_empty() => {
                        match split.want_as_written(&serde_json::Value::String(value.clone())) {
                            // Not answered yet: the value as read meanwhile.
                            None => vec![value.clone()],
                            Some(serde_json::Value::Array(parts)) => {
                                let kept: Vec<String> = parts
                                    .iter()
                                    .map(|p| match p {
                                        serde_json::Value::String(s) => s.clone(),
                                        other => other.to_string(),
                                    })
                                    .filter(|s| !s.is_empty())
                                    .collect();
                                if kept.is_empty() {
                                    vec![String::new()]
                                } else {
                                    kept
                                }
                            }
                            // An answer of another kind is never the value unsplit for good:
                            // its parts would go unjudged (bug 1122).
                            Some(other) => {
                                crate::host::decline(format!(
                                    "value-not-data: `split` of the field {label} answered {answered} for the value {of} at line {line}. It answers a list of texts, the values the one value holds. An answer of another kind is not read as the value unsplit, since its parts would not be judged: correct the function.",
                                    label = h.label,
                                    answered = crate::host::shown(&other, self.words.language()),
                                    of = serde_json::Value::String(value.clone()),
                                    line = h.line,
                                ));
                                vec![value.clone()]
                            }
                        }
                    }
                    _ => vec![value.clone()],
                };
                Occ {
                    value,
                    values,
                    label: h.label,
                    form: h.form,
                    line: h.line,
                    raw: string(&h.raw),
                    text: string(&h.text),
                }
            })
            .collect()
    }
    pub fn cut(&self, g: &Grammar, raw: &str) -> String {
        string(&self.cut.cut(g, &units(raw)))
    }

    /// `unreadFields(doc, options, setAside)`
    pub fn unread(&self, g: &Grammar, d: &D, code_blocks: bool) -> Vec<UnreadField> {
        let lines = self.lines(g, d, &self.region, code_blocks);
        let read: std::collections::HashSet<usize> = fields::scan(g, &lines, &self.scan_forms)
            .iter()
            .map(|h| h.line)
            .collect();
        let by_missing: std::collections::HashMap<usize, Hit> =
            fields::scan(g, &lines, &self.scan_missing)
                .into_iter()
                .map(|h| (h.line, h))
                .collect();
        let mut out = Vec::new();
        for (i, text) in lines.iter().enumerate() {
            let line = i + 1;
            if read.contains(&line) {
                continue;
            }
            if let Some(hit) = by_missing.get(&line) {
                out.push(UnreadField {
                    line,
                    text: string(&hit.text),
                    label: hit.label.clone(),
                    raw: string(&hit.raw),
                    form: Some(hit.form),
                });
                continue;
            }
            // The loose shape needs a colon and one of `#`, `*`, `_`, `~` on the line.
            if !text.contains(&u16::from(b':')) {
                continue;
            }
            let Some(m) = self.loose.iter().find_map(|re| re.exec(text, 0)) else {
                continue;
            };
            let group = |k: usize| {
                m.groups
                    .get(k)
                    .copied()
                    .flatten()
                    .map_or(String::new(), |(s, e)| string(&text[s..e]))
            };
            out.push(UnreadField {
                line,
                text: string(trim(text)),
                label: collapse(&group(0)),
                raw: group(1),
                form: None,
            });
        }
        out
    }

    /// `fieldVerdict(doc, spec, allowed)`
    pub fn verdict(&self, g: &Grammar, d: &D, allowed: Option<&Allowed>) -> Verdict {
        if let Some(v) = self.missing_region(d) {
            return v;
        }
        let found = self.read(g, d, true);
        let unread: Vec<Cause> = self
            .unread(g, d, true)
            .iter()
            .map(|u| {
                cause(
                    CauseKind::Unreadable,
                    at(d, u.line),
                    u.line,
                    unread_field_message(u),
                )
            })
            .collect();
        match resolve_field(&found) {
            R::Conflict(occurrences) => return self.conflict_verdict(d, &occurrences),
            R::Empty(o) => {
                return one(cause(
                    CauseKind::Unreadable,
                    at(d, o.line),
                    o.line,
                    format!(
                        "{} at line {} has no value this rule can read",
                        o.label, o.line
                    ),
                ));
            }
            R::Value(o, disagreeing) => return value_verdict(d, o, &disagreeing, unread, allowed),
            R::None => {}
        }
        if !unread.is_empty() {
            return Verdict {
                has: false,
                resolved: false,
                occ: None,
                causes: unread,
            };
        }
        if let Some(v) = self.in_code(g, d) {
            return v;
        }
        if let Some(v) = self.outside_region(g, d) {
            return v;
        }
        self.absent(g, d)
    }

    /// A region's section that is not in the document: nothing to read the field from.
    fn missing_region(&self, d: &D) -> Option<Verdict> {
        let (section, depth) = self.section_q.as_ref()?;
        let name = section.name();
        if d.m.sections_matching(&name, *depth).next().is_some() {
            return None;
        }
        let notes = model::heading_notes(
            &d.m,
            &NotesQuery {
                name,
                depth: *depth,
                from: None,
                to: None,
            },
        );
        let notes: Vec<&Value> = notes.as_array().into_iter().flatten().collect();
        Some(one(Cause {
            kind: CauseKind::Absent,
            element: d.rel.clone(),
            line: 1,
            message: format!(
                "no section \"{}\"{} to read {} from (region){}",
                section.written(),
                depth.map_or(String::new(), |k| format!(" at depth {k}")),
                self.label,
                notes
                    .iter()
                    .map(|n| format!("; {}", n["note"].as_str().unwrap_or("")))
                    .collect::<String>()
            ),
            cites: notes
                .iter()
                .map(|n| usize_of(n["line"].as_u64().unwrap_or(0)))
                .collect(),
        }))
    }

    /// The field given more than once, with values that disagree.
    fn conflict_verdict(&self, d: &D, occurrences: &[&Occ]) -> Verdict {
        let lines: Vec<String> = occurrences.iter().map(|o| o.line.to_string()).collect();
        let listed: Vec<String> = occurrences
            .iter()
            .map(|o| format!("line {} '{}'", o.line, o.value_at()))
            .collect();
        let times = if lines.len() == 2 {
            "twice".to_string()
        } else {
            format!("{} times", lines.len())
        };
        one(cause(
            CauseKind::Unreadable,
            format!("{}:{}", d.rel, lines.join(",")),
            occurrences.first().map_or(1, |o| o.line),
            format!(
                "{} is given {times} ({}); keep one",
                self.label,
                listed.join(", ")
            ),
        ))
    }

    /// The field only in code (an indented block, or after a fence that never closes).
    fn in_code(&self, g: &Grammar, d: &D) -> Option<Verdict> {
        let mut in_code: Vec<usize> = self
            .read(g, d, false)
            .iter()
            .map(|o| o.line)
            .chain(self.unread(g, d, false).iter().map(|u| u.line))
            .collect();
        in_code.sort_unstable();
        let line = in_code.first().copied()?;
        let shape = d
            .blocks
            .iter()
            .find(|b| line >= b.0 && line <= b.1)
            .map(|b| b.2);
        let place = if shape == Some(Shape::Indented) {
            "sits in an indented code block (four spaces or a tab); unindent it"
        } else {
            "follows a code fence that never closes; close the fence"
        };
        Some(one(cause(
            CauseKind::Unreadable,
            at(d, line),
            line,
            format!("{} at line {line} {place}", self.label),
        )))
    }

    /// The field outside the region it is read in (a section, or the header).
    fn outside_region(&self, g: &Grammar, d: &D) -> Option<Verdict> {
        if self.region_kind == RegionKind::Whole {
            return None;
        }
        let hits = self.hits(g, d, &self.scan_structured, &self.whole, true);
        let outside = hits.first()?;
        let message = match &self.section {
            Some(section) => format!(
                "{} at line {} is outside the \"{section}\" section (region); move it into the section, or change the region",
                self.label, outside.line
            ),
            None => format!(
                "{} at line {} is outside the header ({}); move it into the header, or drop the region",
                self.label,
                outside.line,
                self.words.option("region", &self.words.text("header"))
            ),
        };
        Some(one(cause(
            CauseKind::Unreadable,
            at(d, outside.line),
            outside.line,
            message,
        )))
    }

    /// No field at all, with a hint: a plain line this rule does not read, or the wrapped labels
    /// the document carries (`labelsOf`).
    fn absent(&self, g: &Grammar, d: &D) -> Verdict {
        let plain_line = if self.forms.contains(&Form::Plain) {
            None
        } else {
            self.hits(g, d, &self.scan_plain, &self.region, true)
                .into_iter()
                .next()
        };
        let hint = match plain_line {
            Some(p) => format!(
                "; line {} has `{}`, a plain line this rule does not read: add 'plain' to forms, or write it as `**{}:** v`",
                p.line,
                string(&p.text),
                self.label
            ),
            None => {
                // `labelsOf`
                let mut carried: Vec<String> = Vec::new();
                for line in d.prose.lines(&d.text, true) {
                    if !line.contains(&u16::from(b':')) {
                        continue;
                    }
                    if let Some(label) = g.wrapped_label_of(&line) {
                        let label = string(trim(&label));
                        if !label.is_empty() && !carried.contains(&label) {
                            carried.push(label);
                        }
                    }
                }
                if carried.is_empty() {
                    "; it carries no wrapped label".to_string()
                } else {
                    format!("; its labels: {}", carried.join(", "))
                }
            }
        };
        let forms: Vec<&str> = self.forms.iter().map(|f| f.name()).collect();
        one(cause(
            CauseKind::Absent,
            d.rel.clone(),
            1,
            format!(
                "no {} field (read as {}){hint}",
                self.label,
                forms.join(", ")
            ),
        ))
    }
}

/// `{rel}:{line}`: a finding's element.
fn at(d: &D, line: usize) -> String {
    format!("{}:{}", d.rel, line)
}

/// A verdict of one cause: the field is not had, nor resolved.
fn one(cause: Cause) -> Verdict {
    Verdict {
        has: false,
        resolved: false,
        occ: None,
        causes: vec![cause],
    }
}

fn cause(kind: CauseKind, element: String, line: usize, message: String) -> Cause {
    Cause {
        kind,
        element,
        line,
        message,
        cites: Vec::new(),
    }
}

/// `resolveField`: two structured occurrences conflict; one structured occurrence wins, the plain
/// ones that disagree with it noted; plain ones alone resolve when they agree.
fn resolve_field(found: &[Occ]) -> R<'_> {
    fn resolved<'a>(o: &'a Occ, disagreeing: Vec<&'a Occ>) -> R<'a> {
        if o.is_empty() {
            R::Empty(o)
        } else {
            R::Value(o, disagreeing)
        }
    }
    let structured: Vec<&Occ> = found
        .iter()
        .filter(|o| STRUCTURED.contains(&o.form))
        .collect();
    let plain: Vec<&Occ> = found
        .iter()
        .filter(|o| !STRUCTURED.contains(&o.form))
        .collect();
    if structured.len() >= 2 {
        R::Conflict(structured)
    } else if let Some(first) = structured.first().copied() {
        resolved(
            first,
            plain
                .iter()
                .copied()
                .filter(|p| !p.same_value(first))
                .collect(),
        )
    } else if let Some(only) = plain.first().copied() {
        if plain.iter().all(|p| p.same_value(only)) {
            resolved(only, Vec::new())
        } else {
            R::Conflict(plain)
        }
    } else {
        R::None
    }
}

/// The field resolved to a value: each plain line that disagrees, then the unread occurrences,
/// then each value the rule does not allow.
fn value_verdict(
    d: &D,
    o: &Occ,
    disagreeing: &[&Occ],
    unread: Vec<Cause>,
    allowed: Option<&Allowed>,
) -> Verdict {
    let mut causes: Vec<Cause> = disagreeing
        .iter()
        .map(|p| {
            cause(
                CauseKind::Unreadable,
                at(d, p.line),
                p.line,
                format!(
                    "prose says {} '{}', but the field at line {} says '{}'",
                    o.label,
                    p.value_at(),
                    o.line,
                    o.value_at()
                ),
            )
        })
        .collect();
    causes.extend(unread);
    let refused: Vec<&String> = match allowed {
        Some(a) => {
            // Each value judged apart: a caller's `normalize` is asked about all in one round.
            let mut apart = crate::host::Apart::begin();
            o.values
                .iter()
                .filter(|v| {
                    apart.next();
                    !(a.ok)(v)
                })
                .collect()
        }
        None => Vec::new(),
    };
    for v in &refused {
        causes.push(cause(
            CauseKind::Disallowed,
            at(d, o.line),
            o.line,
            format!(
                "'{}' ({}, line {}) {}",
                v,
                o.label,
                o.line,
                allowed.map_or("", |a| a.says.as_str())
            ),
        ));
    }
    Verdict {
        has: refused.is_empty(),
        resolved: true,
        occ: Some(o.clone()),
        causes,
    }
}

enum R<'a> {
    Value(&'a Occ, Vec<&'a Occ>),
    Empty(&'a Occ),
    Conflict(Vec<&'a Occ>),
    None,
}

/// `unreadFieldMessage`
pub fn unread_field_message(u: &UnreadField) -> String {
    let quoted = format!("found `{}` at line {}", u.text, u.line);
    match u.form {
        Some(form) => format!(
            "{quoted}, in a form this rule does not read ({}); add '{}' to forms, or rewrite the line",
            form.name(),
            form.name()
        ),
        None => format!(
            "{quoted}, in a shape no form reads; rewrite it as `**{}:** v`, `## {}: v` or `**{}: v**`",
            u.label, u.label, u.label
        ),
    }
}
