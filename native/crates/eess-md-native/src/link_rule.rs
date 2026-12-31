//! eess-md's `links()` (`builders/links.ts`): the rule builder over a corpus's Markdown links, its
//! predicates (`areInternal`, `areExternal`, `areLabelled`, `areInSection`, `haveLiveTargets`) and
//! conditions (`resolve`, `beLinkedBack`, `notExist`), with what `links()` adds to the kernel's run:
//! the declaration scan of `areLabelled()` and the section-name scan of `areInSection()`
//! (`declaration-findings.ts`, `section-declarations.ts`), and the HTML links it cannot read and
//! the links only one reading of a line-1 `---` block holds, wherever its predicates reach them
//! (`reachedUnread`, `withUnread`). The terminal is `builder.rs`'s.
//!
//! A corpus here is `MdCorpus`: a loaded `corpus()`/`corpusFromText()` parsed once, with the reader
//! eess-md's corpus internals hold (`readCorpusFile`: a text corpus's own map, else the disk), so a
//! link into a file the corpus did not load is read where eess-md reads it.
use crate::num::usize_of;
use eess_kernel::filters::WaiverIndex;
use eess_kernel::notes::Looked;
use eess_kernel::words::Words;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::json;

use crate::builder::{
    self, CorpusWaivers, Ctx, Found, Receipt, Terminal, md_violation, unread_finding,
};
use crate::corpus_load;
use crate::corpus_rule::{Leaf, M, NameOf, Pred, SectionDecl};
use crate::handoff::mentions::Scanned;
use crate::handoff::tree::MdNode;
use crate::lift::Lift;
use crate::links::{self, Block, Doc, DocLinks, Link, Unread};
use crate::model;
use crate::parse::Tree;
use crate::re::{Name, Re, collapse};
use crate::resolve::{self, Internals, Target};

const UNREAD_LINK: &str = "md/unread-link";
const ONE_READING_LINK: &str = "md/link-one-reading-holds";
const FRAGMENT_NOT_JUDGED: &str = "md/fragment-not-judged";

// ---------------------------------------------------------------- the corpus

/// A loaded corpus, parsed once: each document's text, links and section model. Its trees are not
/// held (finding 4278): a rule that reads one has it read again from the text ([`MdCorpus::tree`],
/// [`Doc::root`]), the same parse, so the same tree.
pub struct MdCorpus {
    pub root: String,
    pub docs: Vec<Doc>,
    pub links: Vec<Arc<DocLinks>>,
    pub frozen: Vec<bool>,
    pub models: Vec<Arc<model::Document>>,
    pub files: Arc<[String]>,
    pub roots: Vec<String>,
    /// Why a document's line-1 `---` block was read as Markdown, and the block's last line.
    pub not_read: Vec<Option<model::NotRead>>,
    /// Each document's code blocks and HTML blocks, by line.
    facts: Vec<Arc<crate::prose::Facts>>,
    /// The line of each list item of each document.
    list_items: Vec<Arc<[usize]>>,
    /// The trees read again most recently, for the rules that read one document's tree many times.
    trees: Mutex<Vec<(usize, Arc<Tree>)>>,
    /// Each document's code pointers.
    pointers: Vec<Arc<[crate::pointers::Pointer]>>,
    /// Each document's task boxes, per declaration of marks, shared with its parse.
    boxes: Vec<KeptBoxes>,
    /// What each mention scan found in each document, per scan (finding 4861): a mentions rule is
    /// read again for every round of its caller's answers, and several rules and selects scan the
    /// same corpus with one pattern; a held corpus does not change, so each scan is made once.
    /// Shared by every held corpus alive that holds the same parse (finding 5180).
    scans: Vec<KeptScans>,
    /// What each document's parse weighs, counted while the corpus holds it (finding 4391).
    weights: Vec<Arc<crate::weight::Weight>>,
    /// Each document as the field readers take it, made the first time a rule reads a field.
    ds: std::sync::OnceLock<Vec<crate::docs::D>>,
    grammar: std::sync::OnceLock<crate::fields::Grammar>,
    held: std::sync::OnceLock<Vec<Held>>,
    /// What each document's anchors are made of, read from its tree the first time a fragment on it
    /// is judged: a call that resolves one link (`resolveLink`) is a judgement of its own, and
    /// read the tree again for every link (finding 5946).
    anchor_sources: Vec<std::sync::OnceLock<Arc<resolve::AnchorSource>>>,
    /// Its file index and folders as sets, made the first time a link is resolved (finding 5946).
    file_sets: std::sync::OnceLock<resolve::KeptFileSets>,
    /// Which of its documents hold a waiver, and of which rules, read the first time a rule with an id asks (ADR-028
    /// clause 2).
    waivers: std::sync::OnceLock<WaiverIndex>,
    /// The anchor sets of its documents, kept for every judgement of it (bug 0700).
    anchor_sets: resolve::KeptAnchorSets,
    /// Built of texts (`corpusFromText`, eess-md's `isTextCorpus`): `read` reads them, never the
    /// disk, whatever the root (finding 5596).
    pub text: bool,
    read: Box<crate::ReadFile<'static>>,
    in_roots: Box<crate::PathTest>,
    ignored: Box<crate::PathTest>,
    by_rel: HashMap<String, usize>,
}

/// `f` of each index below `n`, in order, on as many threads as its work asks of the pool the
/// caller runs in or names (`eess_kernel::pool::threads_for`): on the calling thread where that is
/// one. Plain threads, not the pool's: the lazily built parts of a corpus are made inside a
/// `OnceLock`, and a pool thread waiting for its tasks may take up another task that asks for the
/// same part, which would wait on itself.
pub(crate) fn each<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let threads = eess_kernel::pool::threads_for(n).clamp(1, n.max(1));
    if threads == 1 {
        return (0..n).map(f).collect();
    }
    let chunk = n.div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        let f = &f;
        let parts: Vec<_> = (0..n)
            .step_by(chunk)
            .map(|from| scope.spawn(move || (from..n.min(from + chunk)).map(f).collect::<Vec<T>>()))
            .collect();
        parts
            .into_iter()
            .flat_map(|p| p.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    })
}

/// How many trees [`MdCorpus::tree`] keeps: a rule reading one document's sections, each against
/// the tree, reads it once.
const TREES_KEPT: usize = 8;

/// A document's task boxes (`collectTaskItems`), per declaration of marks, read from its tree the
/// first time a `taskItems()` rule or select asks. Boxes are their text's and the marks' alone, so
/// every corpus holding the parse reads them once: an adopter's lanes are corpora of the same
/// documents, and each read every tree again for its boxes.
/// One mention scan of a document: the pattern's source and flags and `keepBackticks`. One scan
/// finds both what a rule reads (`find_with`'s mentions) and what a select refuses (the first empty
/// match): one read of the tree serves both.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scan {
    pub source: String,
    pub flags: String,
    pub keep: bool,
}

/// The engine mutants a scan was made under: a mutant changes what a scan finds
/// (`keep-backticks-ignored`, `code-groups-every`), and a scan outlives the judgement that made it:
/// one held corpus reads what another scanned. None in a build without them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MadeUnder {
    #[cfg(feature = "nonvacuity-mutants")]
    mutants: Vec<crate::mutants::Mutant>,
}

impl MadeUnder {
    fn now() -> MadeUnder {
        MadeUnder {
            #[cfg(feature = "nonvacuity-mutants")]
            mutants: crate::mutants::mutants_on(),
        }
    }
}

/// What the scans of one document's text found, per scan, shared by every held corpus alive that
/// holds its parse: a scan reads the text alone, so they scan it once. Each held corpus of eess's
/// own scanned its 705 documents again, 17 of the 30 MB it held (finding 5180).
pub type KeptScans = Arc<Scans>;

/// The scans of one document's text, each with what it found, and the running text they read,
/// read from its tree for the first and kept for every other pattern (finding 5998).
#[derive(Default)]
pub struct Scans {
    found: Mutex<Vec<(Scan, MadeUnder, Arc<Scanned>)>>,
    phrasing: std::sync::OnceLock<crate::handoff::mentions::Phrasing>,
}

/// Where a parse finds the scans of the held corpora alive that hold it. The parse keeps them
/// weakly, so they go with the last such corpus, as each corpus's own scans did: a parse outlives
/// its corpora (the link keeps it, a loaded corpus holds it), and kept strongly the scans of every
/// pattern any corpus ever asked for stayed with it (the first adopter's `corpus:rules`, 37 MB).
pub type ScansSlot = Arc<Mutex<std::sync::Weak<Scans>>>;

/// The scans the held corpora alive that hold the parse share, made empty when none is alive.
fn scans_of(slot: &ScansSlot) -> KeptScans {
    let mut weak = slot
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    weak.upgrade().unwrap_or_else(|| {
        let scans = KeptScans::default();
        *weak = Arc::downgrade(&scans);
        scans
    })
}

pub type KeptBoxes = Arc<Mutex<Vec<(Vec<(String, String)>, Arc<[crate::tasks::TaskBox]>)>>>;

/// How many document texts this process has parsed ([`Parsed::of`]): what pins bug 0547's claim
/// natively, one parse per distinct text however many corpora hold it (finding 4694).
static PARSES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The document texts this process has parsed so far.
pub fn document_parses() -> u64 {
    PARSES.load(std::sync::atomic::Ordering::Relaxed)
}

/// One document as `parse_once` reads it: its text with the section index, its links, its model,
/// what its front matter refused, and what the field readers and `heldLines` read of its tree. The
/// trees are dropped once these are read from them.
/// A copy is cheap: every part is shared, so every corpus holding the same text holds them once
/// (findings 4278, 4312).
#[derive(Clone)]
pub struct Parsed {
    pub doc: Doc,
    pub links: Arc<DocLinks>,
    pub not_read: Option<(String, usize)>,
    pub model: Arc<model::Document>,
    /// Its code blocks and HTML blocks, by line (`prose::facts`).
    pub facts: Arc<crate::prose::Facts>,
    /// The line of each list item, in tree order.
    pub list_items: Arc<[usize]>,
    /// Its code pointers (`extractPointers`).
    pub pointers: Arc<[crate::pointers::Pointer]>,
    /// What its parts weigh, counted while any copy lives (finding 4391).
    pub weight: Arc<crate::weight::Weight>,
    /// Its task boxes, once a rule asked.
    pub boxes: KeptBoxes,
    /// What each mention scan found in it, while a held corpus that holds it asked.
    pub scans: ScansSlot,
    /// What its anchors are made of, read from its tree before the tree is dropped (bug 0707: read
    /// after, the first fragment link into it parsed the whole document again); `None` where the
    /// tree was gone, read when a link first asks.
    pub anchor: Option<Arc<resolve::AnchorSource>>,
}

impl Parsed {
    pub fn of(text: &str) -> Parsed {
        PARSES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let (tree, readings, not_read) = crate::cmd::corpus::parse_once(text);
        let text: Arc<str> = Arc::from(text);
        match &tree {
            Tree::Typed(node) => {
                let model = model::build(node, &text);
                Parsed::read(text, node, readings, not_read, model)
            }
            Tree::Value(value) => {
                let model = model::build(value, &text);
                Parsed::read(text, value, readings, not_read, model)
            }
        }
    }

    /// The parse of `text`, from its tree (`value`, the reading it picked), its readings, and the
    /// model built from that tree over the same `text`.
    pub fn read<N: MdNode>(
        text: Arc<str>,
        value: &N,
        readings: links::Readings,
        not_read: Option<(String, usize)>,
        model: model::Document,
    ) -> Parsed {
        let mut doc = Doc::shared(String::new(), text, readings);
        let text = Arc::clone(&doc.text);
        let links = Arc::new(links::links_of(&doc));
        let pointers = crate::pointers::pointers_of(&doc);
        let anchor = doc
            .tree()
            .map(|root| Arc::new(resolve::anchor_source_of(root)));
        doc.lighten();
        let lines: Vec<Vec<u16>> = text
            .split('\n')
            .map(|l| l.encode_utf16().collect())
            .collect();
        let facts = crate::prose::facts(value, &lines);
        fn walk<N: MdNode>(n: &N, out: &mut Vec<usize>) {
            if n.kind() == "listItem" {
                out.push(usize_of(n.line()));
            }
            for c in n.kids() {
                walk(c, out);
            }
        }
        let mut list_items = Vec::new();
        walk(value, &mut list_items);
        let list_items: Arc<[usize]> = list_items.into();
        let pointers: Arc<[crate::pointers::Pointer]> = pointers.into();
        use crate::weight;
        let weight = weight::Weight::of(
            weight::of_doc(&doc)
                + weight::of_model(&model)
                + weight::of_links(&links)
                + weight::of_facts(&facts, &list_items, &pointers)
                + anchor.as_ref().map_or(0, |a| a.weight()),
        );
        Parsed {
            doc,
            links,
            not_read,
            model: Arc::new(model),
            facts: Arc::new(facts),
            list_items,
            pointers,
            weight,
            boxes: KeptBoxes::default(),
            scans: ScansSlot::default(),
            anchor,
        }
    }
}

impl MdCorpus {
    /// The corpus, said to be built of texts or not (eess-md's `isTextCorpus`).
    pub fn of_texts(mut self, text: bool) -> Self {
        self.text = text;
        self
    }

    /// `read` is `readCorpusFile`: a repo-relative path's text, `None` where it cannot be read.
    pub fn new(
        c: &corpus_load::Corpus,
        read: Box<crate::ReadFile<'static>>,
    ) -> Result<MdCorpus, String> {
        // Each document is parsed on its own, so the corpus is read on the threads its size asks
        // for (`eess_kernel::pool`).
        let parsed: Vec<Parsed> = eess_kernel::pool::map(&c.documents, |d| Parsed::of(&d.text));
        MdCorpus::from_parsed(c, parsed, read)
    }

    /// The corpus over documents already parsed (`parsed[i]` is `c.documents[i]`'s text, read as
    /// `parse_once` reads it): the indexes.
    pub fn from_parsed(
        c: &corpus_load::Corpus,
        parsed: Vec<Parsed>,
        read: Box<crate::ReadFile<'static>>,
    ) -> Result<MdCorpus, String> {
        if parsed.len() != c.documents.len() {
            return Err("parsed documents that are not the corpus's".into());
        }
        let in_roots = c.in_roots()?;
        let ignored = c.ignored()?;
        let mut docs = Vec::new();
        let mut models = Vec::new();
        let mut not_read = Vec::new();
        let mut links: Vec<Arc<DocLinks>> = Vec::new();
        let mut facts = Vec::new();
        let mut list_items = Vec::new();
        let mut pointers = Vec::new();
        let mut weights = Vec::new();
        let mut boxes = Vec::new();
        let mut scans = Vec::new();
        let mut anchor_sources = Vec::new();
        for (d, p) in c.documents.iter().zip(parsed) {
            let read = std::sync::OnceLock::new();
            if let Some(anchor) = p.anchor {
                let _ = read.set(anchor);
            }
            anchor_sources.push(read);
            weights.push(p.weight);
            boxes.push(p.boxes);
            scans.push(scans_of(&p.scans));
            facts.push(p.facts);
            list_items.push(p.list_items);
            pointers.push(p.pointers);
            let mut doc = p.doc;
            doc.rel.clone_from(&d.rel);
            models.push(p.model);
            not_read.push(p.not_read.map(|(because, last)| model::NotRead {
                because,
                last_line: last as u64,
            }));
            docs.push(doc);
            links.push(p.links);
        }
        if let Some(e) = links.iter().find_map(|l| l.error.clone()) {
            return Err(format!("the link walk fails: {e}"));
        }
        let by_rel = docs
            .iter()
            .enumerate()
            .map(|(i, d)| (d.rel.clone(), i))
            .collect();
        Ok(MdCorpus {
            root: c.root.clone(),
            frozen: c.documents.iter().map(|d| d.frozen).collect(),
            docs,
            links,
            models,
            files: Arc::clone(&c.file_index),
            roots: c.roots.clone(),
            not_read,
            facts,
            list_items,
            trees: Mutex::new(Vec::new()),
            pointers,
            weights,
            scans,
            boxes,
            ds: std::sync::OnceLock::new(),
            grammar: std::sync::OnceLock::new(),
            held: std::sync::OnceLock::new(),
            anchor_sources,
            file_sets: std::sync::OnceLock::new(),
            waivers: std::sync::OnceLock::new(),
            anchor_sets: resolve::KeptAnchorSets::default(),
            text: false,
            read,
            in_roots,
            ignored,
            by_rel,
        })
    }

    /// Document `d`'s parsed tree (the reading eess-md picked): read again from its text, the same
    /// parse `parse_once` made, so the same tree, typed where the adapter's typed steps can
    /// (finding 4622). The last few read are kept.
    pub fn tree(&self, d: usize) -> Arc<Tree> {
        let kept = |trees: &Mutex<Vec<(usize, Arc<Tree>)>>| {
            trees
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .iter()
                .find(|(i, _)| *i == d)
                .map(|(_, t)| Arc::clone(t))
        };
        if let Some(tree) = kept(&self.trees) {
            return tree;
        }
        let tree = Arc::new(crate::cmd::corpus::tree_once(&self.docs[d].text));
        let mut trees = self
            .trees
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if trees.len() >= TREES_KEPT {
            trees.remove(0);
        }
        trees.push((d, Arc::clone(&tree)));
        tree
    }

    /// Document `d`'s task boxes read with `marks` (declared as `declared`): read from its tree
    /// once for every corpus that holds its parse.
    pub fn boxes(
        &self,
        d: usize,
        declared: &[(String, String)],
        marks: &crate::tasks::Marks,
    ) -> Arc<[crate::tasks::TaskBox]> {
        let mut kept = self.boxes[d]
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((_, b)) = kept.iter().find(|(m, _)| m.as_slice() == declared) {
            return Arc::clone(b);
        }
        let text = &self.docs[d].text;
        let units = crate::re::units(text);
        let b: Arc<[crate::tasks::TaskBox]> = match crate::cmd::corpus::tree_once(text) {
            Tree::Typed(node) => crate::tasks::collect(&node, &units, marks),
            Tree::Value(value) => crate::tasks::collect(&value, &units, marks),
        }
        .into();
        kept.push((declared.to_vec(), Arc::clone(&b)));
        b
    }

    /// What `scan` found in each document, in document order: made by `find` the first time, on
    /// every core (each document's tree is read on its own), the same value after. `find` reads
    /// document `d`'s text alone, and its running text (read from its tree once for every pattern):
    /// what it found is shared with every held corpus alive that holds the same parse.
    pub fn scanned(
        &self,
        scan: &Scan,
        find: impl Fn(usize, &crate::handoff::mentions::Phrasing) -> Scanned + Sync,
    ) -> Vec<Arc<Scanned>> {
        // A scan reads the judgement's mutants (`keep-backticks-ignored`, `code-groups-every`).
        let under = MadeUnder::now();
        let kept = |d: usize| {
            self.scans[d]
                .found
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .iter()
                .find(|(k, u, _)| k == scan && *u == under)
                .map(|(_, _, v)| Arc::clone(v))
        };
        let mut out: Vec<Option<Arc<Scanned>>> = (0..self.docs.len()).map(kept).collect();
        let missing: Vec<usize> = (0..out.len()).filter(|&d| out[d].is_none()).collect();
        let made = each(missing.len(), |i| {
            #[cfg(feature = "nonvacuity-mutants")]
            crate::mutants::set_mutants(under.mutants.clone());
            let d = missing[i];
            let phrasing = self.scans[d].phrasing.get_or_init(|| {
                let text = &self.docs[d].text;
                crate::parse::with_root!(&crate::cmd::corpus::tree_once(text), |root| {
                    crate::handoff::mentions::phrasing(root, text)
                })
            });
            Arc::new(find(d, phrasing))
        });
        for (d, v) in missing.into_iter().zip(made) {
            let mut scans = self.scans[d]
                .found
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            // Another corpus holding the same parse may have kept its scan meanwhile: one is kept.
            let v = match scans.iter().find(|(k, u, _)| k == scan && *u == under) {
                Some((_, _, kept)) => Arc::clone(kept),
                None => {
                    scans.push((scan.clone(), under.clone(), Arc::clone(&v)));
                    v
                }
            };
            out[d] = Some(v);
        }
        out.into_iter().flatten().collect()
    }

    /// `extractPointers(doc.text, doc.root)` for document `d`.
    pub fn pointers(&self, d: usize) -> &[crate::pointers::Pointer] {
        &self.pointers[d]
    }

    /// `doc.file`: `join(root, relPath)`.
    pub fn file(&self, d: usize) -> String {
        self.file_of(&self.docs[d].rel)
    }
    /// The files of `documents`, once each: those that hold what a rule examined.
    pub fn files_of(
        &self,
        documents: impl IntoIterator<Item = usize>,
    ) -> std::collections::BTreeSet<String> {
        let once: std::collections::BTreeSet<usize> = documents.into_iter().collect();
        once.into_iter().map(|d| self.file(d)).collect()
    }
    pub fn file_of(&self, rel: &str) -> String {
        if self.root.ends_with('/') {
            format!("{}{rel}", self.root)
        } else {
            format!("{}/{rel}", self.root)
        }
    }

    pub fn resolver<'a>(&'a self, root: &'a Path) -> resolve::Corpus<'a> {
        let sets = self
            .file_sets
            .get_or_init(|| resolve::KeptFileSets::of(&self.files));
        resolve::Corpus::kept(
            root,
            &self.roots,
            &self.files,
            &self.docs,
            sets,
            &self.by_rel,
        )
        .with_internals(Internals {
            read: Box::new(move |p| (self.read)(p)),
            in_roots: Box::new(move |p| (self.in_roots)(p)),
            ignored: Box::new(move |p| (self.ignored)(p)),
        })
        .with_anchor_sources(Box::new(move |rel| self.anchor_source(rel)))
        .with_kept_anchor_sets(&self.anchor_sets)
        .with_stamps(Box::new(move |rel| {
            if self.text {
                Some(resolve::Stamp::Text)
            } else {
                resolve::Stamp::of(&root.join(rel))
            }
        }))
    }

    /// How many of its documents' anchor sources are read (bug 0707: each at load).
    #[cfg(test)]
    pub fn anchor_sources_read(&self) -> usize {
        self.anchor_sources
            .iter()
            .filter(|a| a.get().is_some())
            .count()
    }

    /// What the document `rel` holds of anchors ([`resolve::AnchorSource`]), read once.
    fn anchor_source(&self, rel: &str) -> Option<Arc<resolve::AnchorSource>> {
        let &d = self.by_rel.get(rel)?;
        let kept = self.anchor_sources.get(d)?;
        Some(Arc::clone(kept.get_or_init(|| {
            Arc::new(resolve::anchor_source(&self.docs[d]))
        })))
    }

    /// A finding's file, as the corpus holds its text: the waiver comments are read from it.
    /// A document as the field readers take it (`docs::D`).
    pub fn d(&self, i: usize) -> &crate::docs::D {
        &self.ds.get_or_init(|| {
            each(self.docs.len(), |i| {
                let nr = self.not_read[i]
                    .as_ref()
                    .map(|n| (n.because.clone(), usize_of(n.last_line)));
                let mut d = crate::docs::D::of_facts(
                    &self.root,
                    &self.docs[i].rel,
                    self.frozen[i],
                    Arc::clone(&self.docs[i].text),
                    nr,
                    Arc::clone(&self.models[i]),
                    &self.facts[i],
                );
                d.file = self.file(i);
                d
            })
        })[i]
    }
    /// `heldLines(doc)`: the lines of a document's list items, links and pointers.
    pub fn held(&self, d: usize) -> &Held {
        &self.held.get_or_init(|| {
            (0..self.docs.len())
                .map(|i| Held {
                    list_items: self.list_items[i].to_vec(),
                    links: self.links[i].links.iter().map(|l| l.line).collect(),
                    pointers: self.pointers(i).iter().map(|p| p.line).collect(),
                })
                .collect()
        })[d]
    }
    pub fn grammar(&self) -> &crate::fields::Grammar {
        self.grammar.get_or_init(crate::fields::Grammar::new)
    }

    /// `matchesIgnore`
    pub fn is_ignored(&self, rel: &str) -> bool {
        (self.ignored)(rel)
    }

    /// `readCorpusFile`
    pub fn read_file(&self, rel: &str) -> Option<String> {
        (self.read)(rel)
    }

    /// Which of its documents hold a waiver, and of which rules, each by the path a finding names it by: read once for the
    /// corpus, whose texts do not change.
    pub fn waivers(&self) -> &WaiverIndex {
        self.waivers.get_or_init(|| {
            let documents = self.docs.iter();
            WaiverIndex::of(documents.map(|d| (self.file_of(&d.rel), &*d.text)))
        })
    }

    pub fn text_of_file(&self, file: &str) -> Option<String> {
        let prefix = if self.root.ends_with('/') {
            self.root.clone()
        } else {
            format!("{}/", self.root)
        };
        let rel = file.strip_prefix(&prefix)?;
        match self.by_rel.get(rel) {
            Some(&d) => Some(self.docs[d].text.to_string()),
            None => (self.read)(rel),
        }
    }
}

/// `HeldLines`: where a document's list items, links and code pointers are.
pub struct Held {
    pub list_items: Vec<usize>,
    pub links: Vec<usize>,
    pub pointers: Vec<usize>,
}

// ---------------------------------------------------------------- options

/// `LinkResolveOptions`; `anchorRule` is eess-md's `githubAnchors` (`None`) or a caller's own
/// ([`host_anchor_rule`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResolveOptions {
    pub try_extensions: Vec<String>,
    pub try_index: Option<String>,
    pub root_dir: Option<String>,
    pub resolve_directories: bool,
    pub anchor_rule: Option<resolve::Rule>,
}

/// A caller's `AnchorRule` as a plan names it (`{ name, ids, keepsHtmlAnchor, aliases?,
/// directoryPages? }`, its functions the host's): registered for this judgement.
pub fn host_anchor_rule(v: &serde_json::Value, words: &Words) -> Option<resolve::Rule> {
    let o = v.as_object()?;
    if o.keys().any(|k| {
        ![
            "name",
            "ids",
            "aliases",
            "keepsHtmlAnchor",
            "directoryPages",
        ]
        .contains(&k.as_str())
    }) {
        return None;
    }
    let call = |k: &str| -> Option<std::rc::Rc<crate::host::HostCall>> {
        crate::host::function(o.get(k)?).map(|(id, _)| crate::host::HostCall::registered(id))
    };
    let aliases = match o.get("aliases") {
        None | Some(serde_json::Value::Null) => None,
        Some(_) => Some(call("aliases")?),
    };
    let pages: Vec<&'static str> = match o.get("directoryPages") {
        None | Some(serde_json::Value::Null) => Vec::new(),
        Some(serde_json::Value::Array(a)) => a
            .iter()
            .map(|p| p.as_str().map(interned))
            .collect::<Option<_>>()?,
        Some(_) => return None,
    };
    // Each distinct list kept once, as `ResolveOptions::native` keeps its extensions.
    static PAGES: Mutex<Vec<&'static [&'static str]>> = Mutex::new(Vec::new());
    let mut kept = PAGES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let pages: &'static [&'static str] = match kept.iter().find(|l| **l == pages.as_slice()) {
        Some(l) => l,
        None => {
            let l: &'static [&'static str] = Box::leak(pages.into_boxed_slice());
            kept.push(l);
            l
        }
    };
    resolve::host_rule(resolve::HostRule {
        name: interned(o.get("name")?.as_str()?),
        ids: call("ids")?,
        aliases,
        keeps: call("keepsHtmlAnchor")?,
        pages,
        words: words.clone(),
    })
}

/// The resolver takes its options as `'static` text: each distinct value is kept once.
fn interned(s: &str) -> &'static str {
    static KEPT: Mutex<Option<HashSet<&'static str>>> = Mutex::new(None);
    let mut kept = KEPT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let set = kept.get_or_insert_with(HashSet::new);
    if let Some(k) = set.get(s) {
        return k;
    }
    let k: &'static str = Box::leak(s.to_string().into_boxed_str());
    set.insert(k);
    k
}

impl ResolveOptions {
    pub fn native(&self) -> resolve::Options {
        let exts: Vec<&'static str> = self.try_extensions.iter().map(|e| interned(e)).collect();
        static LISTS: Mutex<Vec<&'static [&'static str]>> = Mutex::new(Vec::new());
        let mut lists = LISTS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let list = match lists.iter().find(|l| **l == exts.as_slice()) {
            Some(l) => *l,
            None => {
                let l: &'static [&'static str] = Box::leak(exts.into_boxed_slice());
                lists.push(l);
                l
            }
        };
        resolve::Options {
            try_extensions: list,
            try_index: self.try_index.as_deref().map(interned),
            root_dir: self.root_dir.as_deref().map(interned),
            resolve_directories: self.resolve_directories,
            rule: self.anchor_rule.unwrap_or(resolve::Rule::GitHub),
        }
    }
}

// ---------------------------------------------------------------- the chain

/// A section name as `areInSection()` takes it: a string exactly, or a pattern.
#[derive(Clone, Debug)]
pub enum SectionName {
    Exact(String),
    Pattern { source: String, flags: String },
}

impl SectionName {
    /// A section name that is a pattern, or the reason this reader cannot compile it.
    pub fn pattern(source: String, flags: String) -> Result<SectionName, String> {
        Re::new(&source, &flags)?;
        Ok(SectionName::Pattern { source, flags })
    }
    fn name(&self) -> Name {
        match self {
            SectionName::Exact(s) => Name::Exact(s.clone()),
            SectionName::Pattern { source, flags } =>
            {
                #[expect(
                    clippy::expect_used,
                    reason = "a SectionName::Pattern is made by SectionName::pattern or from a compiled Pat"
                )]
                Name::Pattern(Re::new(source, flags).expect("a compiled section pattern"))
            }
        }
    }
    /// `String(name)`
    fn written(&self) -> String {
        match self {
            SectionName::Exact(s) => s.clone(),
            SectionName::Pattern { source, flags } => format!("/{source}/{flags}"),
        }
    }
    /// `sectionDeclarationKey`
    fn key(&self) -> String {
        match self {
            SectionName::Exact(s) => format!("s:{s}"),
            SectionName::Pattern { .. } => format!("re:{}", self.written()),
        }
    }
}

#[derive(Clone, Debug)]
pub enum Predicate {
    Internal,
    External,
    Labelled(String),
    InSection(SectionName),
    LiveTargets(ResolveOptions),
    /// `satisfy(p)` with `inDocuments`/`inSections` lifts and hand-written predicates, under the
    /// kernel's `and`/`or`/`not`.
    Lifted(Pred<LiftLeaf>),
    /// `satisfy(p)` with a hand-written predicate, evaluated by the host (`host.rs`) on the link's
    /// view (an unread link's as far as it is known).
    Host(std::rc::Rc<crate::host::HostTest<String>>),
}

/// A link predicate under the kernel's `and`/`or`/`not`: a lift, judged on the link's document
/// and line, or a hand-written predicate, judged by the host on the link's view (an unread link's
/// as far as it is known) when the rule reaches the link (finding 4692).
#[derive(Clone, Debug)]
pub enum LiftLeaf {
    Lift(std::rc::Rc<Lift>),
    Host(std::rc::Rc<crate::host::HostTest<String>>),
}

impl<'a> Leaf<Seen<'a>> for LiftLeaf {
    fn description(&self) -> String {
        match self {
            LiftLeaf::Lift(l) => l.description(),
            LiftLeaf::Host(h) => h.description.clone(),
        }
    }
    fn judge(&self, c: &MdCorpus, seen: &Seen<'a>) -> M {
        match self {
            LiftLeaf::Lift(l) => l.judge(c, seen.0, seen.1),
            LiftLeaf::Host(h) => h.judge(&seen_view(c, *seen).to_string()),
        }
    }
    fn globs(&self) -> Option<crate::corpus_rule::GlobTree> {
        match self {
            LiftLeaf::Lift(l) => l.globs(),
            LiftLeaf::Host(h) => h.globs.clone(),
        }
    }
    fn origin_label(&self) -> Option<String> {
        match self {
            LiftLeaf::Lift(l) => l.origin_label(),
            LiftLeaf::Host(h) => h.origin.clone(),
        }
    }
    fn sections(&self) -> Option<Vec<SectionDecl>> {
        match self {
            LiftLeaf::Lift(l) => l.sections(),
            LiftLeaf::Host(_) => None,
        }
    }
    fn lift(&self) -> Option<&Lift> {
        match self {
            LiftLeaf::Lift(l) => Some(l),
            LiftLeaf::Host(_) => None,
        }
    }
    /// Whether the host says it has `undecided` (finding 5665).
    fn host_undecided(&self) -> bool {
        matches!(self, LiftLeaf::Host(h) if h.undecided)
    }
}

impl Predicate {
    pub fn description(&self) -> String {
        match self {
            Predicate::Internal => "are internal".to_string(),
            Predicate::External => "are external".to_string(),
            Predicate::Labelled(l) => format!("are declared under the label \"{l}\""),
            Predicate::InSection(n) => format!("are in section \"{}\"", n.written()),
            Predicate::LiveTargets(_) => "have live targets (not in a frozen folder)".to_string(),
            Predicate::Lifted(p) => p.description(),
            Predicate::Host(h) => h.description.clone(),
        }
    }
}

#[derive(Clone, Debug)]
pub enum Condition {
    /// A hand-written condition whose `evaluate` is `() => []`, stood in for by its text.
    Empty(String),
    Resolve(ResolveOptions),
    LinkedBack(ResolveOptions),
    NotExist,
    /// A hand-written condition, evaluated by the host (`host.rs`) on the selected links' views.
    Host {
        id: u64,
        description: String,
    },
}

impl Condition {
    pub fn description(&self) -> String {
        match self {
            Condition::Empty(d) => d.clone(),
            Condition::Resolve(_) => "resolve to an existing file".into(),
            Condition::LinkedBack(_) => "be linked back by their targets".into(),
            Condition::NotExist => "not exist".into(),
            Condition::Host { description, .. } => description.clone(),
        }
    }
}

/// `select()`'s links: each with its document.
pub type Selected<'c> = Vec<(usize, &'c Link)>;

/// [`Selected`] links, and the causes of the links a predicate cannot judge.
pub type SelectedOrUndecided<'c> = (Selected<'c>, Vec<crate::corpus_rule::Undecided>);

/// `links(corpus)` and its chain, as written.
#[derive(Clone, Debug, Default)]
pub struct LinkRule {
    pub predicates: Vec<Predicate>,
    pub conditions: Vec<Condition>,
    pub t: Terminal,
    /// `_declarations`: each `areLabelled()` label once.
    labels: Vec<String>,
}

/// `labelPattern(label)`
/// `declarationFindings` for one document's links and one declared `label` (read by `declared`):
/// a near-miss label, a label inside the declaration, an empty declaration, and a label written
/// where it is not read, each reported as (line, element, message, suggestion).
/// A label that nearly spells the declared one: the links under it are not checked.
fn near_misses(
    dl: &DocLinks,
    label: &str,
    element: &dyn Fn(&str, &str) -> String,
    report: &mut dyn FnMut(usize, String, String, String),
) {
    for block in &dl.blocks {
        let Some(found) = links::wrapped_label_of(&block.text) else {
            continue;
        };
        if is_near_miss(&found, label) {
            report(
                block.line,
                element(&found, "near miss"),
                format!(
                    "the label \"{found}\" is not the declared \"{label}\", so the links under it are not checked"
                ),
                format!("write it \"{label}\""),
            );
        }
    }
}

/// The declared label (or a near miss) written where it is not read: with formatting, or not at
/// the start of a block.
fn unread_labels(
    dl: &DocLinks,
    label: &str,
    element: &dyn Fn(&str, &str) -> String,
    report: &mut dyn FnMut(usize, String, String, String),
) {
    for u in &dl.unread_labels {
        if u.label != *label && !is_near_miss(&u.label, label) {
            continue;
        }
        report(
            u.line,
            element(
                &u.label,
                if u.format {
                    "formatting"
                } else {
                    "not at a block start"
                },
            ),
            if u.format {
                format!(
                    "the label \"{}\" is written with formatting eess-md does not read, so the links after it are not read as a declaration",
                    u.label
                )
            } else {
                format!(
                    "the label \"{}\" is not at the start of a paragraph or list item, so the links after it are not read as a declaration",
                    u.label
                )
            },
            if u.format {
                format!("write it **{label}:**")
            } else {
                "start a paragraph or list item with it".to_string()
            },
        );
    }
}

pub(crate) fn label_scan(
    rel: &str,
    dl: &DocLinks,
    label: &str,
    declared: &Re,
    report: &mut dyn FnMut(usize, String, String, String),
) {
    let element = |found: &str, kind: &str| format!("{rel} → label \"{found}\" ({kind})");
    near_misses(dl, label, &element, report);
    let mut selects: HashSet<usize> = HashSet::new();
    let mut encloses: HashSet<usize> = HashSet::new();
    let mut taken: Vec<(usize, String)> = Vec::new();
    for l in &dl.links {
        let path = &l.block_path;
        encloses.extend(path.iter().map(|b| b.line));
        let Some((at, matches)) = deciding_block(path, declared) else {
            continue;
        };
        if matches {
            selects.insert(path[at].line);
            continue;
        }
        let found = links::wrapped_label_of(&path[at].text);
        let outer = path[..at].iter().any(|b| declared.test_str(&b.text));
        if let Some(found) = found
            && outer
            && !is_near_miss(&found, label)
        {
            match taken.iter_mut().find(|t| t.0 == path[at].line) {
                Some(known) => known.1 = found,
                None => taken.push((path[at].line, found)),
            }
        }
    }
    for path in &dl.picked_unread_paths {
        encloses.extend(path.iter().map(|b| b.line));
    }
    for (at, found) in &taken {
        report(
            *at,
            element(found, &format!("inside \"{label}\"")),
            format!(
                "the label \"{found}\" sits inside the \"{label}\" declaration and takes the links under it out of it"
            ),
            format!("drop the label, or move it out of the \"{label}\" list"),
        );
    }
    for block in &dl.blocks {
        if !declared.test_str(&block.text) {
            continue;
        }
        if links::wrapped_label_of(&block.text).as_deref() == Some(label)
            && !selects.contains(&block.line)
            && !encloses.contains(&block.line)
        {
            let alone = links::label_alone(&block.text);
            report(
                block.line,
                element(label, "empty"),
                if alone {
                    format!(
                        "the \"{label}\" label stands alone with no list directly under it, so it declares nothing"
                    )
                } else {
                    format!("the \"{label}\" declaration names no record")
                },
                if alone {
                    "put its list right after it, or its links on its line".to_string()
                } else {
                    "add the links it declares, or remove the label".to_string()
                },
            );
        }
    }
    unread_labels(dl, label, &element, report);
}

pub(crate) fn label_pattern(label: &str) -> Re {
    let mut l = String::new();
    for c in label.chars() {
        if ".*+?^${}()|[]\\".contains(c) {
            l.push('\\');
        }
        l.push(c);
    }
    let prefix = r"^\s*(?:(?:[-*+]|\d+[.)])\s+)?";
    Re::built(
        &format!(r"{prefix}(?:\*\*{l}:\*\*|\*\*{l}\*\*\s*:|__{l}__\s*:|{l}\s*:)\s*"),
        "",
    )
}

/// `isNearMiss`
fn is_near_miss(found: &str, declared: &str) -> bool {
    found != declared && collapse(found).to_lowercase() == collapse(declared).to_lowercase()
}

/// `decidingBlock`: where the innermost labelled block is, and whether it is the declared label.
pub(crate) fn deciding_block(path: &[Arc<Block>], declared: &Re) -> Option<(usize, bool)> {
    for at in (0..path.len()).rev() {
        if declared.test_str(&path[at].text) {
            return Some((at, true));
        }
        if links::wrapped_label_of(&path[at].text).is_some() {
            return Some((at, false));
        }
    }
    None
}

/// A predicate compiled once for a run.
enum Test {
    Internal,
    External,
    Labelled(Re),
    InSection(Name),
    LiveTargets(resolve::Options),
    Lifted(Pred<LiftLeaf>),
    Host(std::rc::Rc<crate::host::HostTest<String>>),
}

/// An element as a host's function reads it: a read link's view, or an unread one's as far as it
/// is known (its document, line, block and section; its URL, text and target unknown).
fn seen_view(c: &MdCorpus, (d, line, link, block_path, section_path): Seen) -> serde_json::Value {
    if let Some(l) = link {
        return crate::queries::link_view(c, d, l);
    }
    let mut m = serde_json::Map::new();
    m.insert("$unread".into(), serde_json::json!("link"));
    m.insert("doc".into(), crate::queries::doc_json(c, d));
    m.insert("line".into(), serde_json::json!(line));
    if let Some(b) = block_path.last() {
        m.insert(
            "block".into(),
            serde_json::json!({ "line": b.line, "text": b.text.as_str() }),
        );
        m.insert(
            "blockPath".into(),
            serde_json::Value::Array(
                block_path
                    .iter()
                    .map(|b| serde_json::json!({ "line": b.line, "text": b.text.as_str() }))
                    .collect(),
            ),
        );
    }
    m.insert(
        "sectionPath".into(),
        serde_json::json!(crate::piece::strs(section_path)),
    );
    serde_json::Value::Object(m)
}

/// A predicate's membership as the link rule reads it: `None` where the predicate read what an
/// unread link cannot say, or cannot judge the link (its causes are reported); an answer the host
/// has not given yet reaches nothing until the rule is read again with it.
fn says(m: M) -> Option<bool> {
    match m {
        M::Yes => Some(true),
        M::No | M::Pending => Some(false),
        M::Unknown(_) | M::Throws => None,
    }
}

/// What a predicate says of an element as far as it is known: `None` where it reads a field an
/// unread link has no value for (`UNKNOWN`).
type Seen<'a> = (
    usize,
    usize,
    Option<&'a Link>,
    &'a [Arc<Block>],
    &'a [crate::piece::Piece],
);

impl LinkRule {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn that(&mut self) {
        self.t.that();
    }
    pub fn should(&mut self) {
        self.t.should();
    }
    /// `addPredicate`, and the declaration `areLabelled()` records.
    pub fn predicate(&mut self, p: Predicate) {
        self.t.record_predicate(&p.description());
        if let Predicate::Labelled(l) = &p
            && !self.labels.contains(l)
        {
            self.labels.push(l.clone());
        }
        self.predicates.push(p);
    }
    pub fn condition(&mut self, c: Condition) {
        self.conditions.push(c);
    }

    /// `describeRule().rule`
    pub fn sentence(&self) -> String {
        let p: Vec<String> = self.predicates.iter().map(Predicate::description).collect();
        let c: Vec<String> = self.conditions.iter().map(Condition::description).collect();
        builder::sentence(&p, &c)
    }

    /// `assertsCardinality()`: every condition is `notExist()`.
    fn asserts_cardinality(&self) -> bool {
        !self.conditions.is_empty()
            && self
                .conditions
                .iter()
                .all(|c| matches!(c, Condition::NotExist))
    }

    /// Whether a predicate of the rule has `undecided`: its selection is then three-valued
    /// (`partition`, finding 5665).
    fn three_valued(&self) -> bool {
        self.predicates.iter().any(|p| match p {
            Predicate::Lifted(p) => p.can_be_undecided::<Seen>(),
            Predicate::Host(h) => h.undecided,
            _ => false,
        })
    }

    fn tests(&self) -> Vec<Test> {
        self.predicates
            .iter()
            .map(|p| match p {
                Predicate::Internal => Test::Internal,
                Predicate::External => Test::External,
                Predicate::Labelled(l) => Test::Labelled(label_pattern(l)),
                Predicate::InSection(n) => Test::InSection(n.name()),
                Predicate::LiveTargets(o) => Test::LiveTargets(o.native()),
                Predicate::Lifted(p) => Test::Lifted(p.clone()),
                Predicate::Host(h) => Test::Host(std::rc::Rc::clone(h)),
            })
            .collect()
    }

    /// Every element the rule's predicates can be handed: its links, its one-reading links and its
    /// unread HTML links.
    fn every_seen<'c>(c: &'c MdCorpus) -> Vec<Seen<'c>> {
        let mut out: Vec<Seen> = Vec::new();
        for (d, dl) in c.links.iter().enumerate() {
            for l in dl.links.iter().chain(&dl.one_reading) {
                out.push((d, l.line, Some(l), &l.block_path, &l.section_path));
            }
            for u in &dl.unread {
                out.push((d, u.line, None, &u.block_path, &u.section_path));
            }
        }
        out
    }

    /// The rule's hand-written predicates, each asked about the elements no earlier predicate
    /// leaves out, as eess-md hands them over (`host.rs`).
    pub fn bind_hosts(&self, c: &MdCorpus, host: Option<&crate::host::Host>) -> Result<(), String> {
        // A hand-written predicate inside a lift or under `and`/`or`/`not` is asked about a link
        // when the rule reaches it (`HostTest::judge_by`).
        if !self
            .predicates
            .iter()
            .any(|p| matches!(p, Predicate::Host(_)))
        {
            return Ok(());
        }
        let _reading = crate::host::reading_of(self.three_valued());
        let root = PathBuf::from(&c.root);
        let r = c.resolver(&root);
        let tests = self.tests();
        let all = Self::every_seen(c);
        for (k, t) in tests.iter().enumerate() {
            let Test::Host(h) = t else { continue };
            let reached: Vec<&Seen> = all
                .iter()
                .filter(|s| {
                    tests[..k]
                        .iter()
                        .all(|e| self.test_seen(c, &r, e, **s) != Some(false))
                })
                .collect();
            let views: Vec<serde_json::Value> = reached.iter().map(|s| seen_view(c, **s)).collect();
            let keys: Vec<String> = views.iter().map(serde_json::Value::to_string).collect();
            h.bind(host, keys, &views).map_err(|e| match e {
                builder::RunError::Unsupported(w) | builder::RunError::Config(w) => w,
            })?;
        }
        Ok(())
    }

    /// The causes of the links a hand-written predicate leaves undecided and no predicate leaves
    /// out (strong Kleene `all`, as `partition` reads it), in order.
    fn undecided_causes(
        &self,
        c: &MdCorpus,
        r: &resolve::Corpus,
    ) -> Vec<crate::corpus_rule::Undecided> {
        let _reading = crate::host::reading_of(self.three_valued());
        let tests = self.tests();
        if !tests
            .iter()
            .any(|t| matches!(t, Test::Host(_) | Test::Lifted(_)))
        {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (d, dl) in c.links.iter().enumerate() {
            for l in &dl.links {
                let seen: Seen = (d, l.line, Some(l), &l.block_path, &l.section_path);
                let mut causes = Vec::new();
                let mut left = false;
                for t in &tests {
                    let m = match t {
                        Test::Host(h) => h.judge(&seen_view(c, seen).to_string()),
                        Test::Lifted(p) => p.judge(c, &seen),
                        other => M::of(self.test_seen(c, r, other, seen) == Some(true)),
                    };
                    match m {
                        M::Yes => {}
                        M::Unknown(u) => causes.extend(u),
                        M::No | M::Throws | M::Pending => left = true,
                    }
                    if left {
                        break;
                    }
                }
                if !left {
                    out.extend(causes);
                }
            }
        }
        out
    }

    /// `membership(test, element)`: `None` where the predicate cannot read what it needs.
    fn test_seen(
        &self,
        c: &MdCorpus,
        r: &resolve::Corpus,
        test: &Test,
        (d, line, link, block_path, section_path): Seen,
    ) -> Option<bool> {
        let frozen_target = |t: &Target| matches!(t, Target::Document { path, .. } if c.by_rel.get(path).is_some_and(|&i| c.frozen[i]));
        Some(match test {
            Test::Lifted(p) => return says(p.judge(c, &(d, line, link, block_path, section_path))),
            Test::Host(h) => {
                let seen = (d, line, link, block_path, section_path);
                return says(h.judge(&seen_view(c, seen).to_string()));
            }
            Test::Internal => !link?.external,
            Test::External => link?.external,
            Test::Labelled(re) => deciding_block(block_path, re).is_some_and(|x| x.1),
            Test::InSection(name) => section_path
                .iter()
                .any(|h| c.models[d].answers(h, |n| name.matches(n))),
            Test::LiveTargets(o) => {
                let l = link?;
                let t = if l.external {
                    Target::External
                } else {
                    r.resolve(&l.url, &c.docs[d].rel, o)
                };
                !frozen_target(&t)
            }
        })
    }

    /// `.violations()`
    pub fn violations(&self, c: &MdCorpus) -> Result<Receipt, String> {
        self.violations_with(c, None)
    }

    /// [`LinkRule::violations`], with the host that evaluates the rule's hand-written functions.
    pub fn violations_with(
        &self,
        c: &MdCorpus,
        host: Option<&crate::host::Host>,
    ) -> Result<Receipt, String> {
        self.bind_hosts(c, host)?;
        let sentence = self.sentence();
        let failed: std::cell::RefCell<Option<String>> = std::cell::RefCell::new(None);
        let collected = self.collect(c, &sentence, host, &failed);
        if let Some(why) = failed.into_inner() {
            return Err(why);
        }
        // The globs of the lifted document predicates are its selector sites.
        let mut sites = Vec::new();
        for p in &self.predicates {
            match p {
                Predicate::Lifted(p) => sites.extend(crate::corpus_rule::stamped_sites(
                    &p.description(),
                    p.globs(),
                    p.leaf().and_then(super::corpus_rule::Leaf::origin_label),
                )),
                Predicate::Host(h) => sites.extend(crate::corpus_rule::stamped_sites(
                    &h.description,
                    h.globs.clone(),
                    h.origin.clone(),
                )),
                _ => {}
            }
        }
        let evidenced = builder::evidenced(
            &self.t,
            &sentence,
            collected,
            self.asserts_cardinality(),
            || crate::corpus_rule::selector_fault(&sites, c),
        );
        builder::violations(
            &self.t,
            &sentence,
            evidenced,
            &mut CorpusWaivers {
                corpus: c,
                id: self.t.id(),
            },
        )
    }

    /// `LinkRuleBuilder.collectViolations()` over `CorpusRuleBuilder`'s over `RuleBuilder`'s.
    /// The lifts among the rule's own predicates (its scopes).
    fn lifts(&self) -> Vec<&Lift> {
        self.predicates
            .iter()
            .filter_map(|p| {
                if let Predicate::Lifted(Pred::Leaf(LiftLeaf::Lift(l))) = p {
                    Some(l.as_ref())
                } else {
                    None
                }
            })
            .filter(|l| l.scope().is_some())
            .collect()
    }

    /// `select()`'s elements: the links every predicate admits (`RuleBuilder.select`) and the causes
    /// of those a predicate cannot judge, which `select()`'s door reads (`queries::door`); or, as
    /// `LinkRuleBuilder.select` refuses first, each unread HTML link and then each one-reading link
    /// the predicates reach, as `(element, reason)`. `Err` with an empty list: a lifted predicate
    /// that cannot judge a document (not taken natively, as in [`LinkRule::violations`]).
    pub fn select<'c>(
        &self,
        c: &'c MdCorpus,
    ) -> Result<SelectedOrUndecided<'c>, Vec<(String, String)>> {
        let _reading = crate::host::reading_of(self.three_valued());
        let root = PathBuf::from(&c.root);
        let r = c.resolver(&root);
        let tests = self.tests();
        let judge = |test: &Test, seen: Seen| self.test_seen(c, &r, test, seen);
        // An unread link is reached as `reachedUnread` asks: `membership([p], 'all', seen)`.
        let selected = |seen: Seen| {
            let _reading = crate::host::reading(crate::host::Reading::Spread { all: true });
            tests.iter().all(|t| judge(t, seen) != Some(false))
        };
        let mut refused = Vec::new();
        for (d, dl) in c.links.iter().enumerate() {
            for u in &dl.unread {
                if selected((d, u.line, None, &u.block_path, &u.section_path)) {
                    refused.push((
                        format!("{}:{}", c.docs[d].rel, u.line),
                        format!(
                            "an HTML link here cannot be read: {}",
                            crate::rules2::unread_where(u)
                        ),
                    ));
                }
            }
        }
        if refused.is_empty() {
            for (d, dl) in c.links.iter().enumerate() {
                for l in &dl.one_reading {
                    if selected((d, l.line, Some(l), &l.block_path, &l.section_path)) {
                        let v = crate::rules2::one_reading_finding(&c.docs[d].rel, &c.file(d), l);
                        refused.push((
                            format!("{}:{}", c.docs[d].rel, l.line),
                            v["message"].as_str().unwrap_or("").to_string(),
                        ));
                    }
                }
            }
        }
        if !refused.is_empty() {
            return Err(refused);
        }
        let filtered: Vec<(usize, &Link)> = c
            .links
            .iter()
            .enumerate()
            .flat_map(|(d, dl)| dl.links.iter().map(move |l| (d, l)))
            .filter(|(d, l)| {
                tests.iter().all(|t| {
                    judge(t, (*d, l.line, Some(l), &l.block_path, &l.section_path)) == Some(true)
                })
            })
            .collect();
        // A link a predicate cannot judge: `refuseUndecided(undecided, 'select()')`.
        Ok((filtered, self.undecided_causes(c, &r)))
    }

    fn collect(
        &self,
        c: &MdCorpus,
        sentence: &str,
        host: Option<&crate::host::Host>,
        failed: &std::cell::RefCell<Option<String>>,
    ) -> Receipt {
        let _reading = crate::host::reading_of(self.three_valued());
        let root = PathBuf::from(&c.root);
        let r = c.resolver(&root);
        let tests = self.tests();
        // `membership(p, element)`: `None` where the predicate cannot read what it needs.
        let judge = |test: &Test, seen: Seen| self.test_seen(c, &r, test, seen);

        // RuleBuilder.collectViolations
        let filtered: Vec<(usize, &Link)> = c
            .links
            .iter()
            .enumerate()
            .flat_map(|(d, dl)| dl.links.iter().map(move |l| (d, l)))
            .filter(|(d, l)| {
                tests.iter().all(|t| {
                    judge(t, (*d, l.line, Some(l), &l.block_path, &l.section_path)) == Some(true)
                })
            })
            .collect();
        let examined = filtered.len();
        // A selection that waits for a hand-written predicate's answers: read again once given.
        if crate::host::pending() {
            return Receipt {
                examined,
                ..Receipt::default()
            };
        }
        let ctx = self.t.context(sentence);
        let all = c.links.iter().map(|document| document.links.len()).sum();
        let looked = Looked::at_part(self.t.named(sentence), examined, Some(all), "links");
        let mut base = Receipt {
            examined,
            files: Some(c.files_of(filtered.iter().map(|(d, _)| *d))),
            looked: vec![looked],
            ..Receipt::default()
        };
        // A link a hand-written predicate cannot judge: its causes (ADR-021).
        let causes = self.undecided_causes(c, &r);
        if filtered.is_empty() {
            // `RuleBuilder.collectViolations` hands back the causes alone, with no diagnosis, where
            // some link was undecided (finding 5714: a lift whose predicate's `undecided` is `null`).
            if causes.is_empty() {
                base.source_empty = c.docs.is_empty();
                // `deadGlobDiagnosis`: `scopeDiagnosis`, which names an `inDocuments`/`inSections` scope.
                if !base.source_empty {
                    base.dead_glob = self.dead_glob(c, &tests, &judge);
                }
            }
        } else if !self.t.asserts_something(self.conditions.len()) && self.t.expect_empty.is_none()
        {
            base.found
                .push(self.t.assertion_less(sentence, self.conditions.len()));
        } else {
            for cond in &self.conditions {
                let found = self.evaluate(c, &r, cond, (&filtered, &ctx), (host, failed));
                base.found.extend(found);
            }
        }

        // RuleBuilder.collectViolations: a link a hand-written predicate cannot judge (its causes,
        // ADR-021) is not selected, and each cause is a finding (`undecidedViolations`).
        if !causes.is_empty() {
            let fresh = crate::corpus_rule::undecided_findings(&causes, &ctx, &base.found);
            base.undecided += fresh.len();
            base.found.extend(fresh);
        }

        // CorpusRuleBuilder.collectViolations: the attribution, then the declaration findings.
        self.attribute_sections(c, &filtered, &mut base.found);
        let declared = self.declaration_findings(c, &ctx);
        base.found.extend(declared);

        // LinkRuleBuilder.collectViolations: the unread HTML links and the one-reading links reached.
        // An unread link is reached as `reachedUnread` asks: `membership([p], 'all', seen)`.
        let selected = |seen: Seen| {
            let _reading = crate::host::reading(crate::host::Reading::Spread { all: true });
            tests.iter().all(|t| judge(t, seen) != Some(false))
        };
        let (causes, fresh) = self.reached_unread(c, &tests, &selected, &base, &ctx);
        if !fresh.is_empty() || !causes.is_empty() {
            base.undecided += causes.len() + fresh.len();
            base.found.extend(causes);
            base.found.extend(fresh);
        }
        base
    }

    /// `scopeDiagnosis` for a selection of nothing: what the scope's own predicates (not the
    /// lifted leaves) admitted before it narrowed.
    fn dead_glob(
        &self,
        c: &MdCorpus,
        tests: &[Test],
        judge: &dyn Fn(&Test, Seen) -> Option<bool>,
    ) -> Option<String> {
        let rest: Vec<&Test> = tests
            .iter()
            .zip(&self.predicates)
            .filter(|(_, p)| !matches!(p, Predicate::Lifted(Pred::Leaf(_))))
            .map(|(t, _)| t)
            .collect();
        let before = || {
            c.links
                .iter()
                .enumerate()
                .map(|(d, dl)| {
                    dl.links
                        .iter()
                        .filter(|l| {
                            rest.iter().all(|t| {
                                judge(t, (d, l.line, Some(l), &l.block_path, &l.section_path))
                                    == Some(true)
                            })
                        })
                        .count()
                })
                .sum()
        };
        crate::corpus_rule::scope_diagnosis(c, &self.lifts(), before, "links", &self.t.words)
    }

    /// One condition on the selected links; `(host, failed)`: the host a hand-written condition
    /// is evaluated by, and where the first failure to evaluate it is kept.
    fn evaluate(
        &self,
        c: &MdCorpus,
        r: &resolve::Corpus,
        cond: &Condition,
        (filtered, ctx): (&[(usize, &Link)], &Ctx),
        (host, failed): (
            Option<&crate::host::Host>,
            &std::cell::RefCell<Option<String>>,
        ),
    ) -> Vec<Found> {
        match cond {
            Condition::Empty(_) => Vec::new(),
            Condition::Host { id, .. } => {
                let views: Vec<serde_json::Value> = filtered
                    .iter()
                    .map(|(d, l)| crate::queries::link_view(c, *d, l))
                    .collect();
                match host.map(|h| h.evaluate(*id, &views, ctx)) {
                    Some(Ok(found)) => found,
                    Some(Err(e)) => {
                        failed.borrow_mut().get_or_insert(e);
                        Vec::new()
                    }
                    None => {
                        failed.borrow_mut().get_or_insert(
                            "a hand-written condition, and no host to evaluate it".into(),
                        );
                        Vec::new()
                    }
                }
            }
            Condition::Resolve(o) => self.resolve_condition(c, r, filtered, &o.native(), ctx),
            Condition::LinkedBack(o) => self.linked_back(c, r, filtered, &o.native(), ctx),
            Condition::NotExist => filtered
                .iter()
                .map(|(d, l)| {
                    let name = format!("{}:{}", c.docs[*d].rel, l.line);
                    md_violation(
                        ctx,
                        &name,
                        &c.file(*d),
                        l.line,
                        &format!("{name} should not exist"),
                        None,
                        None,
                    )
                })
                .collect(),
        }
    }

    /// Under a scope of sections, each finding on a selected link names the section it is under.
    fn attribute_sections(&self, c: &MdCorpus, filtered: &[(usize, &Link)], found: &mut [Found]) {
        let lifts = self.lifts();
        if !lifts.iter().any(|l| l.scope().is_some_and(|s| s.sections)) || found.is_empty() {
            return;
        }
        let at: HashSet<(String, usize)> =
            filtered.iter().map(|(d, l)| (c.file(*d), l.line)).collect();
        for f in found {
            if f.v.bypass_filters || !at.contains(&(f.v.file.clone(), f.v.line as usize)) {
                continue;
            }
            let Some(d) = c.docs.iter().position(|x| c.file_of(&x.rel) == f.v.file) else {
                continue;
            };
            if let Some((name, line)) =
                crate::corpus_rule::attributed(c, &lifts, d, f.v.line as usize)
            {
                f.v.message = format!("{} (under \"{name}\", line {line})", f.v.message);
            }
        }
    }

    /// The declaration findings: each section the predicates name, then the labels.
    fn declaration_findings(&self, c: &MdCorpus, ctx: &Ctx) -> Vec<Found> {
        let lifts = self.lifts();
        let mut decls = Vec::new();
        for p in &self.predicates {
            match p {
                Predicate::InSection(n) => decls.push(SectionDecl {
                    name: name_of_section(n),
                    depth: None,
                }),
                Predicate::Lifted(Pred::Leaf(l)) => {
                    decls.extend(Leaf::<Seen>::sections(l).unwrap_or_default())
                }
                _ => {}
            }
        }
        let decls = crate::corpus_rule::distinct(decls);
        let mut declared = if decls.is_empty() {
            Vec::new()
        } else {
            crate::corpus_rule::section_scan(
                c,
                &decls,
                &crate::corpus_rule::admitted(c, &lifts),
                ctx,
                "the links under it are not checked",
                HashSet::new(),
            )
        };
        declared.extend(self.label_findings(c, ctx));
        declared
    }

    /// The unread HTML links and the one-reading links the selection reaches, and the causes a
    /// hand-written predicate gives for one it reaches but cannot judge (`reachedUnread`'s
    /// `undecided`, reported before them: `withUnread`); an unread link already reported is not
    /// reported again.
    fn reached_unread(
        &self,
        c: &MdCorpus,
        tests: &[Test],
        selected: &dyn Fn(Seen) -> bool,
        base: &Receipt,
        ctx: &Ctx,
    ) -> (Vec<Found>, Vec<Found>) {
        let already: HashSet<String> = base
            .found
            .iter()
            .filter(|f| f.v.rule_id.as_deref() == Some(UNREAD_LINK))
            .map(|f| {
                format!(
                    "{}:{}:{}",
                    f.v.file,
                    f.v.line,
                    f.v.suggestion.as_deref().unwrap_or("")
                )
            })
            .collect();
        let mut fresh: Vec<Found> = Vec::new();
        let mut unread_causes: Vec<crate::corpus_rule::Undecided> = Vec::new();
        let host_causes = |seen: Seen| -> Vec<crate::corpus_rule::Undecided> {
            let _reading = crate::host::reading(crate::host::Reading::Spread { all: true });
            tests
                .iter()
                .filter_map(|t| match t {
                    Test::Host(h) => match h.judge(&seen_view(c, seen).to_string()) {
                        M::Unknown(u) => Some(u),
                        _ => None,
                    },
                    Test::Lifted(p) => match p.judge(c, &seen) {
                        M::Unknown(u) => Some(u),
                        _ => None,
                    },
                    _ => None,
                })
                .flatten()
                .collect()
        };
        for (d, dl) in c.links.iter().enumerate() {
            for u in &dl.unread {
                if !selected((d, u.line, None, &u.block_path, &u.section_path)) {
                    continue;
                }
                unread_causes.extend(host_causes((
                    d,
                    u.line,
                    None,
                    &u.block_path,
                    &u.section_path,
                )));
                if already.contains(&unread_site_key(&c.file(d), u)) {
                    continue;
                }
                let why = if base.examined == 0 {
                    " It is why this rule examined nothing."
                } else {
                    ""
                };
                fresh.push(unread_link_finding(
                    c,
                    d,
                    u,
                    &format!("so its target is not checked.{why}"),
                ));
            }
        }
        let mut seen: HashSet<(usize, usize, String)> = HashSet::new();
        for (d, dl) in c.links.iter().enumerate() {
            for l in &dl.one_reading {
                if !selected((d, l.line, Some(l), &l.block_path, &l.section_path))
                    || !seen.insert((d, l.line, l.url.clone()))
                {
                    continue;
                }
                unread_causes.extend(host_causes((
                    d,
                    l.line,
                    Some(l),
                    &l.block_path,
                    &l.section_path,
                )));
                let v = crate::rules2::one_reading_finding(&c.docs[d].rel, &c.file(d), l);
                fresh.push(unread_finding(
                    ONE_READING_LINK,
                    v["element"].as_str().unwrap_or(""),
                    &c.file(d),
                    l.line,
                    v["message"].as_str().unwrap_or(""),
                    v["suggestion"].as_str().unwrap_or(""),
                ));
            }
        }
        // `withUnread`: with no unread finding and no cause, the receipt as it was; `keyOf` reads
        // none of its findings' members, which a write of a member the host holds would show
        // (finding 5758).
        if fresh.is_empty() && unread_causes.is_empty() {
            return (Vec::new(), fresh);
        }
        let causes = crate::corpus_rule::undecided_findings(&unread_causes, ctx, &base.found);
        (causes, fresh)
    }

    /// `linkResolves(corpus, options)`
    fn resolve_condition(
        &self,
        c: &MdCorpus,
        r: &resolve::Corpus,
        filtered: &[(usize, &Link)],
        o: &resolve::Options,
        ctx: &Ctx,
    ) -> Vec<Found> {
        // An external link resolves to `external`, which reports nothing.
        let items: Vec<resolve::Item> = filtered
            .iter()
            .filter(|(_, l)| !l.external)
            .map(|(d, l)| resolve::Item { doc: *d, link: l })
            .collect();
        let counts: Vec<usize> = c.links.iter().map(|x| x.links.len()).collect();
        let (_, found) = r.evaluate(&c.docs, &counts, &items, o, &self.t.words);
        found
            .into_iter()
            .map(|f| {
                let file = c.docs.get(f.doc).map_or(String::new(), |_| c.file(f.doc));
                if f.rule_id == FRAGMENT_NOT_JUDGED {
                    return unread_finding(FRAGMENT_NOT_JUDGED, &f.element, &file, f.line, &f.message, f.suggestion.as_deref().unwrap_or(""));
                }
                let fix = f.fix.as_ref().map(|x| json!({ "file": file, "start": x.start, "end": x.end, "replacement": x.replacement, "describe": x.describe }));
                // A fragment's remedy, then the rule's own; absent, not empty, when neither names one.
                let suggestion: Vec<&str> = [f.suggestion.as_deref(), ctx.suggestion.as_deref()].into_iter().flatten().collect();
                let ctx = ctx.with_suggestion(if suggestion.is_empty() { None } else { Some(suggestion.join(" ")) });
                md_violation(&ctx, &f.element, &file, f.line, &f.message, Some(&c.docs[f.doc].text), fix)
            })
            .collect()
    }

    /// `linkedBack(corpus, options)`
    fn linked_back(
        &self,
        c: &MdCorpus,
        r: &resolve::Corpus,
        filtered: &[(usize, &Link)],
        o: &resolve::Options,
        ctx: &Ctx,
    ) -> Vec<Found> {
        let target = |d: usize, l: &Link| -> Target {
            if l.external {
                Target::External
            } else {
                r.resolve(&l.url, &c.docs[d].rel, o)
            }
        };
        let index: Vec<HashSet<String>> = c
            .links
            .iter()
            .enumerate()
            .map(|(d, dl)| {
                dl.links
                    .iter()
                    .filter_map(|l| {
                        if let Target::Document { path, .. } = target(d, l) {
                            Some(path)
                        } else {
                            None
                        }
                    })
                    .collect()
            })
            .collect();
        let by_basename = crate::resolve::by_basename(&c.files);
        let mut out = Vec::new();
        let mut reported: HashSet<(usize, usize)> = HashSet::new();
        let mut unread_sites: HashSet<String> = HashSet::new();
        for &(d, l) in filtered {
            let source = &c.docs[d].rel;
            let t = target(d, l);
            if let Target::Document { path, .. } = &t {
                let at = c.by_rel[path.as_str()];
                if index[at].contains(source) {
                    continue;
                }
                if !c.frozen[at] && !c.links[at].unread.is_empty() {
                    for u in &c.links[at].unread {
                        if unread_sites.insert(unread_site_key(&c.file(at), u)) {
                            out.push(unread_link_finding(c, at, u, &format!("so whether {path} links back to the records that declare it cannot be judged.")));
                        }
                    }
                    continue;
                }
            }
            if let Some((_, def_line)) = &l.definition
                && !reported.insert((d, *def_line))
            {
                continue;
            }
            let (named, message, suggestion) =
                linked_back_reason(&t, &l.url, source, &ctx.words, |path| {
                    c.frozen[c.by_rel[path]]
                });
            let line = l.definition.as_ref().map_or(l.line, |def| def.1);
            let message = format!(
                "{message}{}",
                l.definition
                    .as_ref()
                    .map_or(String::new(), |(label, _)| format!(
                        " (the definition of [{label}])"
                    ))
            );
            let fix = if matches!(t, Target::Missing { .. }) {
                r.moved_link_fix(&c.docs[d], l, c.links[d].links.len(), &by_basename, o)
                    .map(|x| json!({ "file": c.file(d), "start": x.start, "end": x.end, "replacement": x.replacement, "describe": x.describe }))
            } else {
                None
            };
            out.push(md_violation(
                &ctx.with_suggestion(Some(suggestion)),
                &format!("{source} → {named}"),
                &c.file(d),
                line,
                &message,
                Some(&c.docs[d].text),
                fix,
            ));
        }
        out
    }

    /// `declarationFindings` (plan 0405): what the declared labels cannot read, over the whole corpus.
    fn label_findings(&self, c: &MdCorpus, ctx: &Ctx) -> Vec<Found> {
        let mut out = Vec::new();
        if self.labels.is_empty() {
            return out;
        }
        for (d, dl) in c.links.iter().enumerate() {
            let mut report = |at: usize, element: String, message: String, suggestion: String| {
                out.push(md_violation(
                    &ctx.with_suggestion(Some(suggestion)),
                    &element,
                    &c.file(d),
                    at,
                    &message,
                    Some(&c.docs[d].text),
                    None,
                ));
            };
            for label in &self.labels {
                label_scan(
                    &c.docs[d].rel,
                    dl,
                    label,
                    &label_pattern(label),
                    &mut report,
                );
            }
        }
        out
    }
}

/// A link section name as a section declaration.
fn name_of_section(n: &SectionName) -> NameOf {
    match n {
        SectionName::Exact(s) => NameOf::Exact(s.clone()),
        SectionName::Pattern { source, flags } =>
        {
            #[expect(
                clippy::expect_used,
                reason = "a SectionName::Pattern is made by SectionName::pattern or from a compiled Pat"
            )]
            NameOf::Pattern(
                crate::corpus_rule::Pat::new(source, flags).expect("a compiled section pattern"),
            )
        }
    }
}

/// `unreadSiteKey`: the site's document, line and remedy.
/// `linkedBack`'s finding on a declaration link whose target does not link back, by where the
/// link goes: what it names, the message and the suggestion. `source`: the declaring record;
/// `url`: the link as written; `frozen`: whether a document is frozen (and cannot answer).
pub(crate) fn linked_back_reason(
    target: &Target,
    url: &str,
    source: &str,
    words: &Words,
    frozen: impl Fn(&str) -> bool,
) -> (String, String, String) {
    match target {
        Target::Document { path, .. } => {
            if frozen(path) {
                (
                    path.clone(),
                    format!("{path} is frozen and cannot answer"),
                    format!(
                        "add .{}() to the rule, passing it the options you pass {}(), or remove {path} from the declaration",
                        words.step("haveLiveTargets"),
                        words.step("beLinkedBack")
                    ),
                )
            } else {
                (
                    path.clone(),
                    format!("{source} declares {path}, and {path} does not link back"),
                    format!(
                        "add a link to {source} in {path}, or remove {path} from the declaration"
                    ),
                )
            }
        }
        Target::NotInCorpus { path, reasons, .. } => {
            if reasons.contains(&"not-markdown") {
                (
                    path.clone(),
                    format!("{path} is not a Markdown record"),
                    "declare a record, not a file".to_string(),
                )
            } else if reasons.contains(&"ignored") {
                (
                    path.clone(),
                    format!("{path} matches the corpus ignore option, so its links are not read"),
                    "correct the link, or stop ignoring the path".to_string(),
                )
            } else {
                (
                    path.clone(),
                    format!("{path} is outside the corpus, so its links are not read"),
                    "add its folder to the corpus roots, or correct the link".to_string(),
                )
            }
        }
        Target::Missing { .. } => (
            url.to_string(),
            format!("{} does not exist", url),
            "correct the link to the record it means — the same fix clears resolve()".to_string(),
        ),
        Target::Directory { path, .. } => (
            path.clone(),
            format!("the link names a directory, {path}, not a record"),
            "link the record's file".to_string(),
        ),
        Target::This { .. } => (
            source.to_string(),
            "the link points at this record".to_string(),
            "remove it; a record does not relate to itself".to_string(),
        ),
        Target::External => (
            url.to_string(),
            format!("the declaration links outside the repository, to {}", url),
            "declare a record in the corpus".to_string(),
        ),
    }
}

pub fn unread_site_key(file: &str, u: &Unread) -> String {
    format!("{file}:{}:{}", u.line, crate::rules2::unread_remedy(u))
}

/// `unreadLinkFinding`
pub fn unread_link_finding(c: &MdCorpus, d: usize, u: &Unread, consequence: &str) -> Found {
    let v = crate::rules2::unread_link_finding(&c.docs[d].rel, &c.file(d), u, consequence);
    unread_finding(
        UNREAD_LINK,
        v["element"].as_str().unwrap_or(""),
        &c.file(d),
        u.line,
        v["message"].as_str().unwrap_or(""),
        v["suggestion"].as_str().unwrap_or(""),
    )
}
