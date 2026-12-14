//! The files a handle keeps for the calls about their nodes (bug 0703): `getElementName`,
//! `createViolation`, `cyclomaticComplexity`, `linesOfCode` and `buildFingerprint` of a node the
//! caller holds name the node's file by the host's number for its ts-morph file object and the
//! version of its text (`{"$node": {"file", "held": {"realm", "id", "version"}, "kind", "start",
//! "end"}}`). The text crosses once per handle and version (`"text"` beside `"held"`); each reading
//! of it (its walk, the reader's facts, the names of its nodes of a kind, where its offsets and
//! line breaks fall) is made the first time a call reads it and kept beside the text while the
//! handle keeps the file. A file the handle does not keep is named back to the host
//! (`heldMissing`), which sends it again, as eess-ts's `heldProjects` are (finding 5616).
//!
//! What a handle keeps is bounded by weight ([`HeldFiles::trim`]): a file weighs what its readings
//! hold once all are made ([`HeldFile::weight`]), and the files that arrived first go first.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use serde_json::{Value, json};

use eess_kernel::bounded::BoundedMap;

use crate::element_at::NameTable;

/// What a held file's readings hold, in bytes a byte of its text: its text, the walk (which keeps
/// a copy of the text), the reader's facts, a name table for every kind of node in it and the
/// offsets, all made. `examples/held_file_memory.rs` measured 38 over eess's packages' sources and
/// tests (5.97 MB of text: 40.1 held, less 2.2 that reading alone leaves the allocator holding) and
/// 27 over eess-ts's sources (bug 0703); a file is weighed at the larger, rounded up.
pub const WEIGHT_PER_TEXT_BYTE: usize = 40;

/// What a held file's readings hold whatever its size: the tables, maps and their allocations a file
/// of a line holds as well. `examples/held_file_memory.rs` measured 6.8 kB held a file over 20,000
/// files of one line (19 bytes, a 41-byte path), of which the bytes above weigh 2.4 kB: 4.4 kB more,
/// rounded up.
pub const WEIGHT_PER_FILE: usize = 5 << 10;

/// What a file of `path_len` and `text_len` bytes is kept at against a handle's bound.
pub fn weight_of(path_len: usize, text_len: usize) -> usize {
    text_len
        .saturating_add(path_len)
        .saturating_mul(WEIGHT_PER_TEXT_BYTE)
        .saturating_add(WEIGHT_PER_FILE)
}

/// Each node of a walk by its span (bytes) and its kind's number: the first in the walk.
type Places = HashMap<(u32, u32, Option<u16>), usize>;

/// A file's text as the host sent it, and what the functions about its nodes read of it, each
/// reading made the first time it is read and kept while the file is.
pub struct HeldFile {
    pub(super) path: String,
    pub(super) text: String,
    tree: OnceLock<Result<crate::ts_kinds::Tree, String>>,
    places: OnceLock<Places>,
    facts: OnceLock<crate::reader::Facts>,
    names: Mutex<HashMap<String, Arc<NameTable>>>,
    offsets: OnceLock<Offsets>,
    /// Kept by a handle: its offsets are found once and searched. A file sent for one call is
    /// walked from its start for each offset, as before: an index of its whole text costs more
    /// than the few offsets one call reads.
    kept: bool,
    /// How many times a text of the store this file is kept in was parsed for a reading.
    parses: Arc<AtomicUsize>,
}

impl HeldFile {
    /// A file read for one call, kept by no handle: an argument that sends its text with it.
    pub(super) fn sent(path: String, text: String) -> HeldFile {
        HeldFile::new(path, text, None)
    }

    /// A file a handle keeps, its parses counted in `parses` (`None`: a file sent for one call).
    fn new(path: String, text: String, parses: Option<Arc<AtomicUsize>>) -> HeldFile {
        let kept = parses.is_some();
        HeldFile {
            path,
            text,
            tree: OnceLock::new(),
            places: OnceLock::new(),
            facts: OnceLock::new(),
            names: Mutex::default(),
            offsets: OnceLock::new(),
            kept,
            parses: parses.unwrap_or_default(),
        }
    }

    /// What the file is kept at against the handle's bound: what its readings hold once all are
    /// made, so its weight never changes while it is kept.
    pub fn weight(&self) -> usize {
        weight_of(self.path.len(), self.text.len())
    }

    fn parsed(&self) {
        self.parses.fetch_add(1, Ordering::Relaxed);
    }

    /// The file's walk (`ts_kinds`), or why it is not walked.
    pub(super) fn tree(&self) -> Result<&crate::ts_kinds::Tree, String> {
        self.tree
            .get_or_init(|| {
                self.parsed();
                crate::ts_kinds::file_tree(&self.path, &self.text)
                    .map_err(|why| format!("{}: {why}", self.path))
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    /// The first node of the walk with the span (bytes) and the kind's number.
    pub(super) fn place(
        &self,
        tree: &crate::ts_kinds::Tree,
        span: (u32, u32),
        kind: &str,
    ) -> Option<usize> {
        let places = self.places.get_or_init(|| {
            let mut places = HashMap::with_capacity(tree.nodes.len());
            for (i, n) in tree.nodes.iter().enumerate() {
                let number = crate::syntax_kinds::number(n.kind);
                places.entry((n.start, n.end, number)).or_insert(i);
            }
            places
        });
        let number = crate::syntax_kinds::number(kind);
        places.get(&(span.0, span.1, number)).copied()
    }

    /// The reader's facts of the file, read with no matcher.
    pub(super) fn facts(&self) -> &crate::reader::Facts {
        self.facts.get_or_init(|| {
            self.parsed();
            crate::reader::read_held(
                &self.path,
                self.text.clone(),
                &crate::reader::Matchers::none(),
            )
        })
    }

    /// The names of the file's nodes of `kind` ([`crate::element_at::name_table`]).
    pub(super) fn names(&self, kind: &str) -> Arc<NameTable> {
        // A panic is caught at the request, never while the table is held: were it poisoned, what
        // it holds is whole (each change is one insert).
        let mut names = self.names.lock().unwrap_or_else(PoisonError::into_inner);
        let table = names.entry(kind.to_string()).or_insert_with(|| {
            self.parsed();
            Arc::new(crate::element_at::name_table(&self.path, &self.text, kind))
        });
        Arc::clone(table)
    }

    fn offsets(&self) -> &Offsets {
        self.offsets.get_or_init(|| Offsets::of(&self.text))
    }

    /// The byte offset of the UTF-16 offset `at`; `None` past the text's end or inside a character
    /// (between the halves of a surrogate pair).
    pub(super) fn byte(&self, at: u64) -> Option<u32> {
        if self.kept {
            return self.offsets().byte(at);
        }
        let mut units = 0u64;
        for (i, ch) in self.text.char_indices() {
            if units == at {
                return u32::try_from(i).ok();
            }
            units += ch.len_utf16() as u64;
        }
        if units == at {
            return u32::try_from(self.text.len()).ok();
        }
        None
    }

    /// The UTF-16 offset of the byte offset `byte`: 0 past the text's end or inside a character.
    pub(super) fn units(&self, byte: u32) -> u64 {
        if self.kept {
            return self.offsets().units(byte);
        }
        self.text
            .get(..byte as usize)
            .map_or(0, |s| s.encode_utf16().count() as u64)
    }

    /// The line the UTF-16 offset `at` is on, as `lineAt` counts: one more than the line breaks
    /// before it.
    pub(super) fn line_at(&self, at: u64) -> u32 {
        if self.kept {
            return self.offsets().line_at(at);
        }
        let mut units = 0u64;
        let mut line = 1u32;
        for ch in self.text.chars() {
            if units >= at {
                break;
            }
            if ch == '\n' {
                line += 1;
            }
            units += ch.len_utf16() as u64;
        }
        line
    }

    /// `generateCodeFrame(text, line, { contextLines })`, by the line breaks found once where the
    /// file is kept.
    pub(super) fn code_frame(&self, line: u32, context_lines: usize) -> String {
        if !self.kept {
            return eess_kernel::code_frame::generate_code_frame(&self.text, line, context_lines);
        }
        let breaks = &self.offsets().break_bytes;
        eess_kernel::code_frame::generate_code_frame_in(&self.text, breaks, line, context_lines)
    }
}

/// Where a text's UTF-16 offsets (as JavaScript counts) and its bytes meet, and its line breaks:
/// every character of more than one byte, so an offset converts by a search, not a walk from the
/// text's start.
struct Offsets {
    /// Each character of more than one byte: its start and end in UTF-16 units, then in bytes.
    wide: Vec<(u64, u64, u32, u32)>,
    /// Each `\n`: its place in UTF-16 units.
    break_units: Vec<u64>,
    /// Each `\n`: its place in bytes.
    break_bytes: Vec<usize>,
    units: u64,
    bytes: u32,
}

impl Offsets {
    fn of(text: &str) -> Offsets {
        let mut o = Offsets {
            wide: Vec::new(),
            break_units: Vec::new(),
            break_bytes: Vec::new(),
            units: 0,
            bytes: u32::try_from(text.len()).unwrap_or(u32::MAX),
        };
        for (i, ch) in text.char_indices() {
            let units = u64::from(u8::try_from(ch.len_utf16()).unwrap_or(2));
            if ch == '\n' {
                o.break_units.push(o.units);
                o.break_bytes.push(i);
            }
            if !ch.is_ascii() {
                let byte = u32::try_from(i).unwrap_or(u32::MAX);
                let len = u32::from(u8::try_from(ch.len_utf8()).unwrap_or(4));
                o.wide
                    .push((o.units, o.units + units, byte, byte.saturating_add(len)));
            }
            o.units += units;
        }
        o
    }

    /// The byte offset of the UTF-16 offset `at`; `None` past the text's end or inside a character
    /// (between the halves of a surrogate pair).
    fn byte(&self, at: u64) -> Option<u32> {
        if at > self.units {
            return None;
        }
        let i = self.wide.partition_point(|c| c.1 <= at);
        if self.wide.get(i).is_some_and(|c| c.0 < at) {
            return None;
        }
        let (units, byte) = i
            .checked_sub(1)
            .and_then(|p| self.wide.get(p))
            .map_or((0, 0), |c| (c.1, c.3));
        u32::try_from(at - units)
            .ok()
            .and_then(|d| byte.checked_add(d))
    }

    /// The UTF-16 offset of the byte offset `byte`: 0 past the text's end or inside a character,
    /// as a slice of the text up to it reads it.
    fn units(&self, byte: u32) -> u64 {
        if byte > self.bytes {
            return 0;
        }
        let i = self.wide.partition_point(|c| c.3 <= byte);
        if self.wide.get(i).is_some_and(|c| c.2 < byte) {
            return 0;
        }
        let (units, at) = i
            .checked_sub(1)
            .and_then(|p| self.wide.get(p))
            .map_or((0, 0), |c| (c.1, c.3));
        units + u64::from(byte - at)
    }

    /// The line the UTF-16 offset `at` is on: one more than the line breaks before it.
    fn line_at(&self, at: u64) -> u32 {
        let before = self.break_units.partition_point(|&b| b < at);
        u32::try_from(before).map_or(u32::MAX, |b| b.saturating_add(1))
    }
}

/// The files one handle keeps for the calls about their nodes, by the host's realm and number of
/// each, with the version kept, trimmed by weight as a link's projects are (finding 4164). Another
/// version sent replaces the one kept, which the kernel's map trims by a whole walk (bug 0718).
pub struct HeldFiles {
    files: BoundedMap<Versioned>,
    parses: Arc<AtomicUsize>,
}

/// A file kept and the version of its text.
struct Versioned {
    version: u64,
    file: Arc<HeldFile>,
}

impl Default for HeldFiles {
    fn default() -> Self {
        Self {
            files: BoundedMap::new(|v| v.file.weight()),
            parses: Arc::default(),
        }
    }
}

/// A file a node names: its realm and number, and the version of its text.
struct Named {
    realm: String,
    id: u64,
    version: u64,
}

impl Named {
    /// What `{"$node": {"held"}}` names; `None` where the node sends its text with it instead.
    fn of(node: &Value) -> Result<Option<Named>, String> {
        let Some(held) = node.get("held") else {
            return Ok(None);
        };
        let num = |k: &str| {
            held[k]
                .as_u64()
                .ok_or_else(|| format!("a node whose held file has no {k}"))
        };
        Ok(Some(Named {
            realm: held["realm"]
                .as_str()
                .ok_or("a node whose held file has no realm")?
                .to_string(),
            id: num("id")?,
            version: num("version")?,
        }))
    }

    fn file(&self) -> String {
        format!("{}\u{0}{}", self.realm, self.id)
    }
}

impl HeldFiles {
    /// Keeps the file each node of `args` names and sends (`{"$node": {"held", "text"}}`), another
    /// version replacing the one kept; answers `{"realm", "id", "version"}` of each file a node
    /// names that this handle does not keep and the node does not send (`heldMissing`).
    pub fn receive(&mut self, args: &[Value]) -> Result<Vec<Value>, String> {
        let mut missing = Vec::new();
        for node in args.iter().filter_map(|a| a.get("$node")) {
            let Some(named) = Named::of(node)? else {
                continue;
            };
            if let Some(kept) = self.kept(&named) {
                // A version names one path and one text: another under it is the host's defect,
                // refused rather than answered from either.
                let path = node["file"].as_str();
                let text = node["text"].as_str();
                if path.is_some_and(|p| p != kept.path) || text.is_some_and(|t| t != kept.text) {
                    return Err(format!(
                        "a held file sent again under its version with another path or text: {} as {}",
                        kept.path,
                        path.unwrap_or_default()
                    ));
                }
                continue;
            }
            let (Some(path), Some(text)) = (node["file"].as_str(), node["text"].as_str()) else {
                missing.push(
                    json!({ "realm": named.realm, "id": named.id, "version": named.version }),
                );
                continue;
            };
            let parses = Some(Arc::clone(&self.parses));
            let held = HeldFile::new(path.to_string(), text.to_string(), parses);
            let version = named.version;
            self.files.replace(
                named.file(),
                Versioned {
                    version,
                    file: Arc::new(held),
                },
            );
        }
        Ok(missing)
    }

    /// The file `node` names, if this handle keeps it.
    fn get(&self, node: &Value) -> Result<Option<Arc<HeldFile>>, String> {
        Ok(Named::of(node)?.and_then(|named| self.kept(&named).map(Arc::clone)))
    }

    /// The file kept in the version `named` names.
    fn kept(&self, named: &Named) -> Option<&Arc<HeldFile>> {
        self.files
            .get(&named.file())
            .filter(|kept| kept.version == named.version)
            .map(|kept| &kept.file)
    }

    /// Trims what the handle keeps to `cap` of weight ([`HeldFile::weight`]), the files that arrived
    /// first going first, never one that arrived since the last trim. Answers how many went.
    pub fn trim(&mut self, cap: usize) -> usize {
        self.files.trim(cap)
    }

    /// How many files the handle keeps.
    pub fn len(&self) -> usize {
        self.files.len()
    }

    /// Whether the handle keeps no file.
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// How many times a text this handle kept was parsed for a reading: once per reading of a
    /// file's version, however many calls read it.
    pub fn parses(&self) -> usize {
        self.parses.load(Ordering::Relaxed)
    }
}

/// The file a node argument names: the one the handle keeps (`"held"`), else the text it sends.
pub(super) fn file_of(node: &Value, files: Option<&HeldFiles>) -> Result<Arc<HeldFile>, String> {
    if node.get("held").is_some() {
        let kept = match files {
            Some(files) => files.get(node)?,
            None => None,
        };
        let kept = kept.ok_or_else(|| {
            "a node named by a held file, in a call that keeps no files or not that one".to_string()
        })?;
        // The file a node names is the one kept under its version, never one at another path.
        if node["file"].as_str() != Some(kept.path.as_str()) {
            return Err(format!(
                "a node of {} named by the held file of {}",
                node["file"].as_str().unwrap_or_default(),
                kept.path
            ));
        }
        return Ok(kept);
    }
    Ok(Arc::new(HeldFile::sent(
        node["file"]
            .as_str()
            .ok_or("a node with no file")?
            .to_string(),
        node["text"]
            .as_str()
            .ok_or("a node with no text")?
            .to_string(),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bug 0703: the offsets found once answer every offset as the walk from the text's start did,
    /// past the end and between the halves of a surrogate pair included.
    #[test]
    fn the_offsets_found_once_are_the_walks() {
        let texts = [
            "",
            "a",
            "\n",
            "const é = \"😀 a\"\n// ü 🎉\nx\r\n€€\n",
            "😀😀\n\n𝒜b",
            "plain ascii\nonly\n",
        ];
        let mut kept = HeldFiles::default();
        for (id, text) in (1..).zip(texts) {
            kept.receive(&[sent(id, 1, Some(text))]).unwrap();
            let held = kept.get(&sent(id, 1, None)["$node"]).unwrap().unwrap();
            assert!(held.kept);
            let walked = HeldFile::sent(String::new(), text.to_string());
            let units = text.encode_utf16().count() as u64;
            for at in 0..=units + 2 {
                assert_eq!(held.byte(at), walked.byte(at), "{text:?} byte({at})");
                assert_eq!(held.line_at(at), walked.line_at(at), "{text:?} line({at})");
            }
            for byte in 0..=u32::try_from(text.len()).unwrap() + 2 {
                assert_eq!(
                    held.units(byte),
                    walked.units(byte),
                    "{text:?} units({byte})"
                );
            }
            for line in 0..8 {
                assert_eq!(held.code_frame(line, 3), walked.code_frame(line, 3));
            }
        }
    }

    const TEXT: &str = "export class C { m(): void { if (a) { b() } } }\nexport const f = () => 1\nfunction g() { return [1].map((x) => x) }\n";

    /// Bug 0703: a node's name read off its kind's table is the one `element_name` finds by a
    /// parse of its own, for every node of every kind in the file; and a node's place in the walk is
    /// the first of its kind with its span.
    #[test]
    fn a_name_and_a_place_read_once_are_the_ones_read_each_time() {
        let file = HeldFile::sent("/m/a.ts".to_string(), TEXT.to_string());
        let tree = crate::ts_kinds::file_tree("/m/a.ts", TEXT).unwrap();
        for n in &tree.nodes {
            let each = crate::element_at::element_name("/m/a.ts", TEXT, n.kind, n.start, n.end);
            let names = file.names(n.kind);
            let once = crate::element_at::name_in(&names, n.kind, n.start, n.end);
            assert_eq!(once, each, "{} {}..{}", n.kind, n.start, n.end);
            let walked = tree.nodes.iter().position(|m| {
                (m.start, m.end) == (n.start, n.end)
                    && crate::syntax_kinds::number(m.kind) == crate::syntax_kinds::number(n.kind)
            });
            assert_eq!(
                file.place(file.tree().unwrap(), (n.start, n.end), n.kind),
                walked
            );
        }
    }

    fn sent(id: u64, version: u64, text: Option<&str>) -> Value {
        let mut node = json!({ "file": format!("/m/{id}.ts"), "held": { "realm": "r", "id": id, "version": version },
            "kind": "SourceFile", "start": 0, "end": 0 });
        if let Some(text) = text {
            node["text"] = json!(text);
        }
        json!({ "$node": node })
    }

    /// Bug 0703: a file is kept as it was sent, named after without its text; one never sent, or
    /// sent in another version, is named back as missing; a later version replaces the one kept.
    #[test]
    fn a_file_is_kept_by_its_version_and_named_back_where_it_is_not() {
        let mut files = HeldFiles::default();
        assert_eq!(
            files.receive(&[sent(1, 1, Some(TEXT))]).unwrap(),
            Vec::<Value>::new()
        );
        assert_eq!(
            files.receive(&[sent(1, 1, None)]).unwrap(),
            Vec::<Value>::new()
        );
        assert_eq!(
            files
                .receive(&[sent(1, 2, None), sent(2, 1, None), json!(3)])
                .unwrap(),
            vec![
                json!({ "realm": "r", "id": 1, "version": 2 }),
                json!({ "realm": "r", "id": 2, "version": 1 })
            ]
        );
        files.receive(&[sent(1, 2, Some("const a = 1\n"))]).unwrap();
        assert_eq!(files.len(), 1, "the later version replaced the first");
        assert!(files.get(&sent(1, 1, None)["$node"]).unwrap().is_none());
        let kept = files.get(&sent(1, 2, None)["$node"]).unwrap().unwrap();
        assert_eq!(kept.text, "const a = 1\n");
        // A realm of its own: another module's file 1 is another file.
        let other = json!({ "$node": { "file": "/m/1.ts", "held": { "realm": "s", "id": 1, "version": 2 },
            "kind": "SourceFile", "start": 0, "end": 0 } });
        assert_eq!(files.receive(&[other]).unwrap().len(), 1);
        // A version names one path and one text: another under it is refused, never answered.
        let mut moved = sent(1, 2, Some("const a = 1\n"));
        moved["$node"]["file"] = json!("/m/1.tsx");
        assert!(files.receive(&[moved.clone()]).is_err());
        assert!(files.receive(&[sent(1, 2, Some("const b = 2\n"))]).is_err());
        moved["$node"]["text"] = Value::Null;
        assert!(file_of(&moved["$node"], Some(&files)).is_err());
        // A held file named without its number is not a request this reads.
        let unnamed =
            json!({ "$node": { "file": "/m/1.ts", "held": { "realm": "r", "version": 2 } } });
        assert!(files.receive(&[unnamed]).is_err());
    }

    /// Bug 0703: what a handle keeps is trimmed to its bound, the earliest-sent going first and
    /// never the one the last call sent; a file let go is named back, and kept again once resent.
    #[test]
    fn the_bound_lets_the_earliest_files_go() {
        let mut files = HeldFiles::default();
        let weight = |id: u64| weight_of(format!("/m/{id}.ts").len(), TEXT.len());
        let cap = weight(1) + weight(2);
        for id in 1..=2 {
            files.receive(&[sent(id, 1, Some(TEXT))]).unwrap();
            assert_eq!(files.trim(cap), 0);
        }
        files.receive(&[sent(3, 1, Some(TEXT))]).unwrap();
        assert_eq!(files.trim(cap), 1, "the first file goes");
        assert_eq!(files.len(), 2);
        assert_eq!(
            files.receive(&[sent(1, 1, None)]).unwrap().len(),
            1,
            "named back"
        );
        assert!(
            files
                .receive(&[sent(2, 1, None), sent(3, 1, None)])
                .unwrap()
                .is_empty()
        );
        files.receive(&[sent(1, 1, Some(TEXT))]).unwrap();
        assert_eq!(
            files.trim(cap),
            1,
            "the second file goes, never the one just sent"
        );
        assert!(files.receive(&[sent(1, 1, None)]).unwrap().is_empty());
        // A file larger than the bound stays while it is the one just sent, then goes.
        let mut one = HeldFiles::default();
        one.receive(&[sent(1, 1, Some(TEXT))]).unwrap();
        assert_eq!(one.trim(0), 0);
        assert_eq!(one.trim(0), 1);
        assert!(one.is_empty());
    }

    /// Bug 0703: a version replaced since the last trim is weighed again whole: the map did not only
    /// grow, so a walk is made though nothing new is named.
    #[test]
    fn a_replaced_version_is_trimmed_by_a_whole_walk() {
        let mut files = HeldFiles::default();
        let small = "const a = 1\n";
        files.receive(&[sent(1, 1, Some(small))]).unwrap();
        files.receive(&[sent(2, 1, Some(small))]).unwrap();
        let cap = 2 * weight_of("/m/1.ts".len(), small.len());
        assert_eq!(files.trim(cap), 0);
        // File 2's next version is much larger: over the bound, file 1 goes.
        files.receive(&[sent(2, 2, Some(TEXT))]).unwrap();
        assert_eq!(files.trim(cap), 1);
        assert_eq!(files.receive(&[sent(1, 1, None)]).unwrap().len(), 1);
        assert!(files.receive(&[sent(2, 2, None)]).unwrap().is_empty());
    }

    /// Bug 0718: an older version sent after a later one in one call replaces it and arrived with
    /// that call, so the trim after it keeps it; before, it took back its first arrival and could go.
    #[test]
    fn a_version_sent_again_after_a_later_one_is_kept_by_the_next_trim() {
        let mut files = HeldFiles::default();
        files.receive(&[sent(1, 1, Some(TEXT))]).unwrap();
        files.receive(&[sent(2, 1, Some(TEXT))]).unwrap();
        let cap = weight_of("/m/1.ts".len(), TEXT.len());
        assert_eq!(files.trim(cap), 0, "both arrived");
        files
            .receive(&[sent(1, 2, Some("const a = 1\n")), sent(1, 1, Some(TEXT))])
            .unwrap();
        assert_eq!(files.trim(cap), 1, "file 2 goes");
        assert!(files.receive(&[sent(1, 1, None)]).unwrap().is_empty());
        assert_eq!(files.receive(&[sent(2, 1, None)]).unwrap().len(), 1);
    }

    /// Bug 0703: each reading of a file's version is made once for a handle, however many calls
    /// about its nodes read it (a name table of the kind, the walk, the reader's facts: three
    /// parses); a later version is read again.
    #[test]
    fn a_file_is_parsed_once_a_reading_however_many_calls_read_it() {
        let run = eess_kernel::Invocation::at("/");
        let g = "function g() { return [1].map((x) => x) }";
        let start = TEXT.find(g).unwrap();
        let node = |version: u64, text: Option<&str>| {
            let mut v = sent(1, version, text);
            v["$node"]["kind"] = json!("FunctionDeclaration");
            v["$node"]["start"] = json!(start);
            v["$node"]["end"] = json!(start + g.len());
            v
        };
        let value = |called: Result<super::super::Called, String>| match called {
            Ok(super::super::Called::Value(v, _)) => v,
            other => panic!("not a value: {other:?}"),
        };
        let mut files = HeldFiles::default();
        files.receive(&[node(1, Some(TEXT))]).unwrap();
        for _ in 0..3 {
            let ask = |f: &str, rest: &[Value]| {
                let args: Vec<Value> = std::iter::once(node(1, None))
                    .chain(rest.iter().cloned())
                    .collect();
                value(super::super::answer_held(f, &args, &run, Some(&files)))
            };
            assert_eq!(ask("getElementName", &[]), json!("g"));
            assert_eq!(ask("cyclomaticComplexity", &[]), json!(1));
            assert_eq!(ask("linesOfCode", &[]), json!(1));
            assert_eq!(ask("createViolation", &[json!(3)])["element"], json!("g"));
            assert!(ask("buildFingerprint", &[])["nodeCount"].as_u64().unwrap() > 5);
        }
        assert_eq!(files.parses(), 3);
        let renamed = TEXT.replace("function g", "function h");
        files.receive(&[node(2, Some(&renamed))]).unwrap();
        let args = [node(2, None)];
        assert_eq!(
            value(super::super::answer_held(
                "getElementName",
                &args,
                &run,
                Some(&files)
            )),
            json!("h")
        );
        assert_eq!(files.parses(), 4);
        // A held node without the store that keeps it is not answered from any other text.
        assert!(super::super::answer_held("getElementName", &args, &run, None).is_err());
    }
}
