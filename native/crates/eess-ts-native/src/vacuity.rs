//! What eess-ts says of a rule whose selector can never match: a port of its
//! `vacuity-diagnosis.ts`, with the parts of `glob-diagnosis.ts`, `glob-evaluator.ts`,
//! `path-universe.ts`, `disk-set.ts` and `identity-root.ts` it reads.
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, OnceLock, Weak};

use serde_json::Value;

use crate::eval::{args, glob_args, name, steps};
use crate::misread::{Misread, Reading, Seen};
use crate::project::Project;
use eess_kernel::budget::{Budget, Exhaustion};
use eess_kernel::glob::negation;
use eess_kernel::glob_syntax::globs_beside_the_braces;
use eess_kernel::path_universe::{PathGlob, name_under};

pub use eess_kernel::violation::UNSUPPRESSABLE;

// ─── The globs a rule declares ───────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    FilePath,
    ParentDir,
    /// An import target or a string literal: never read against the project's paths.
    Other,
}

impl Kind {
    /// A glob at a site of this kind, as the engine reads it there.
    fn compile(self, glob: &str) -> Result<PathGlob, String> {
        match self {
            Kind::FilePath => PathGlob::file(glob),
            Kind::ParentDir => PathGlob::folder(glob),
            Kind::Other => PathGlob::import(glob),
        }
    }
}

pub struct Site {
    pub glob: String,
    pub kind: Kind,
    pub positive: bool,
    /// The predicate that declared it, in the rule's words.
    origin: String,
    /// Read against absolute paths (`GlobBase` `absolute`), where a glob that is not anchored can
    /// never match; a project-relative glob is read against the tsconfig's folder instead.
    absolute: bool,
}

/// A predicate's globs, combined as the predicate combines its parts.
pub enum Tree {
    Node {
        all: bool,
        children: Vec<Tree>,
    },
    Site(Site),
    /// A part that declares no glob: it can be anything, so it is never dead.
    Opaque,
}

fn site(glob: &str, kind: Kind) -> Tree {
    Tree::Site(Site {
        glob: glob.to_string(),
        kind,
        positive: true,
        origin: String::new(),
        absolute: !is_project_relative(glob),
    })
}

/// A site as `builder.globs()` declares it: its text, its `GlobKind` (`file-path`, `parent-dir`, or
/// one that is not a path), its `GlobBase` (absent: `absolute`) and its polarity.
pub fn declared_site(glob: &str, kind: &str, base: Option<&str>, positive: bool) -> Site {
    Site {
        glob: glob.to_string(),
        kind: match kind {
            "file-path" => Kind::FilePath,
            "parent-dir" => Kind::ParentDir,
            _ => Kind::Other,
        },
        positive,
        origin: String::new(),
        absolute: base.is_none_or(|b| b == "absolute"),
    }
}

fn negate(tree: Tree) -> Tree {
    match tree {
        Tree::Node { all, children } => Tree::Node {
            all: !all,
            children: children.into_iter().map(negate).collect(),
        },
        Tree::Site(site) => Tree::Site(Site {
            positive: !site.positive,
            ..site
        }),
        Tree::Opaque => Tree::Opaque,
    }
}

fn inner(value: &Value) -> Option<Tree> {
    if value.get("opaque").is_some() {
        return None;
    }
    // A predicate the caller wrote declares its own globs (`predicate.globs`, the tree eess-ts's
    // `GlobNode` is), which the host sends with it, as stock's gate reads them (finding 5615).
    if value.get("host").is_some() {
        return value
            .get("globs")
            .filter(|g| g.is_object())
            .map(of_declared);
    }
    steps(value)?.first().and_then(of_step)
}

/// A `GlobNode` tree as eess-ts writes it (`{op, children}`, `{glob, kind, base?, polarity?}`, `{opaque}`).
fn of_declared(tree: &Value) -> Tree {
    if let Some(op) = tree.get("op").and_then(Value::as_str) {
        return Tree::Node {
            all: op == "all",
            children: tree
                .get("children")
                .and_then(Value::as_array)
                .map_or(&[][..], Vec::as_slice)
                .iter()
                .map(of_declared)
                .collect(),
        };
    }
    match tree.get("glob").and_then(Value::as_str) {
        Some(glob) => Tree::Site(declared_site(
            glob,
            tree.get("kind").and_then(Value::as_str).unwrap_or_default(),
            tree.get("base").and_then(Value::as_str),
            tree.get("polarity").and_then(Value::as_str) != Some("negative"),
        )),
        None => Tree::Opaque,
    }
}

fn of_step(step: &Value) -> Option<Tree> {
    let a = args(step);
    let one = |kind: Kind| {
        a.first().and_then(Value::as_str).map(|glob| Tree::Node {
            all: false,
            children: vec![site(glob, kind)],
        })
    };
    match name(step) {
        "resideInFile" | "havePathMatching" => one(Kind::FilePath),
        "resideInFolder" => one(Kind::ParentDir),
        "importFrom"
        | "importFromWithOptions"
        | "notImportFrom"
        | "notImportFromWithOptions"
        | "predicateNotImportFrom" => Some(Tree::Node {
            all: false,
            children: glob_args(a)
                .0
                .iter()
                .map(|glob| site(glob, Kind::Other))
                .collect(),
        }),
        "withStringArg" => a.get(1).and_then(Value::as_str).map(|glob| Tree::Node {
            all: false,
            children: vec![site(glob, Kind::Other)],
        }),
        "atPath" => a.first().and_then(Value::as_str).map(|glob| Tree::Node {
            all: false,
            children: vec![
                Tree::Node {
                    all: false,
                    children: vec![site(glob, Kind::FilePath)],
                },
                Tree::Node {
                    all: false,
                    children: vec![site(glob, Kind::ParentDir)],
                },
            ],
        }),
        "not" => a.first().and_then(inner).map(negate),
        "and" | "or" if !a.is_empty() => Some(Tree::Node {
            all: name(step) == "and",
            children: a
                .iter()
                .map(|part| inner(part).unwrap_or(Tree::Opaque))
                .collect(),
        }),
        "satisfy" => a.first().and_then(inner),
        _ => None,
    }
}

fn count(tree: &Tree) -> usize {
    match tree {
        Tree::Node { children, .. } => children.iter().map(count).sum(),
        Tree::Site(_) => 1,
        Tree::Opaque => 0,
    }
}

fn stamp(tree: &mut Tree, description: &str, sites: usize) {
    match tree {
        Tree::Node { children, .. } => children
            .iter_mut()
            .for_each(|child| stamp(child, description, sites)),
        Tree::Site(site) => {
            site.origin = if sites > 1 {
                format!("{description} (\"{}\")", site.glob)
            } else {
                description.to_string()
            }
        }
        Tree::Opaque => {}
    }
}

/// The name a selecting step's globs are given where it carries one: a preset's `originLabel`,
/// which names the option the user wrote (an `atPath` token's `label: "path"`), or the
/// `originLabel` of a predicate the caller wrote (a preset's copy of a token, spread with one),
/// each used as it is, as stock's `declaredGlobsOf` uses it for the gate and `globs()` alike.
pub fn origin_label(step: &Value) -> Option<String> {
    let written = if name(step) == "satisfy" {
        args(step)
            .first()
            .and_then(|v| steps(v))
            .and_then(|c| c.first())
    } else {
        Some(step)
    };
    written
        .filter(|s| name(s) == "atPath")
        .and_then(|s| {
            Some(format!(
                "{}: \"{}\"",
                args(s).get(1)?.as_str()?,
                args(s).first()?.as_str()?
            ))
        })
        .or_else(|| {
            (name(step) == "satisfy")
                .then(|| args(step).first())
                .flatten()
                .filter(|v| v.get("host").is_some())
                .and_then(|v| v.get("originLabel"))
                .and_then(Value::as_str)
                .map(str::to_string)
        })
}

/// The globs one selecting step of a rule declares, each named by the step's own words.
pub fn declared(step: &Value, description: &str) -> Option<Tree> {
    let mut tree = of_step(step)?;
    match origin_label(step) {
        Some(label) => stamp(&mut tree, &label, 1),
        None => {
            let sites = count(&tree);
            stamp(&mut tree, description, sites);
        }
    }
    Some(tree)
}

// ─── How a glob's text is read ───────────────────────────────────────────────

fn has_relative_segment(glob: &str) -> bool {
    glob.starts_with("./")
        || glob.starts_with("../")
        || glob.contains("/./")
        || glob.contains("/../")
}
fn is_anchored(glob: &str) -> bool {
    let bytes = glob.as_bytes();
    glob.starts_with("**/")
        || glob.starts_with('/')
        || (bytes.len() > 2
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && bytes[2] == b'/')
}
fn is_project_relative(glob: &str) -> bool {
    !has_relative_segment(glob) && !is_anchored(glob) && !glob.starts_with("*/")
}

/// What is wrong with a glob's text whatever the project holds (`syntacticFault(glob, kind, base)`).
fn syntactic_fault(site: &Site) -> Option<Fault> {
    if site.glob.starts_with("./") || site.glob.contains("/./") {
        return Some(Fault::DotSegment);
    }
    let path_kind = site.kind != Kind::Other;
    (path_kind && site.absolute && !is_anchored(&site.glob)).then_some(Fault::Unanchored)
}

/// `syntacticFault` of a declared site, whatever its polarity: the fault's name and
/// `FAULT_ADVICE[fault]`.
pub fn syntactic(site: &Site) -> Option<(&'static str, &'static str)> {
    syntactic_fault(site).map(|fault| (fault.name(), fault_advice(fault)))
}

// ─── The project's paths, and what is on disk ────────────────────────────────

/// eess-ts's `discoverIdentityRoot`: the repository or workspace a directory belongs to.
pub(crate) fn identity_root(start: &Path) -> String {
    const MARKERS: [&str; 5] = [
        "pnpm-workspace.yaml",
        "pnpm-workspace.yml",
        "lerna.json",
        "rush.json",
        "nx.json",
    ];
    let mut nearest: Option<&Path> = None;
    for current in start.ancestors() {
        if current.join(".git").exists()
            || MARKERS.iter().any(|marker| current.join(marker).exists())
        {
            return current.to_string_lossy().into_owned();
        }
        let manifest = current.join("package.json");
        if manifest.exists() {
            nearest = nearest.or(Some(current));
            let workspaces = std::fs::read_to_string(&manifest)
                .ok()
                .and_then(|text| serde_json::from_str::<Value>(&text).ok())
                .is_some_and(|json| {
                    json.as_object()
                        .is_some_and(|object| object.contains_key("workspaces"))
                });
            if workspaces {
                return current.to_string_lossy().into_owned();
            }
        }
    }
    nearest.unwrap_or(start).to_string_lossy().into_owned()
}

#[derive(Clone, Copy, PartialEq)]
enum OnDisk {
    HoldsTypeScript,
    NoTypeScript,
    Absent,
    NotDetermined,
}

/// Every path under the repository root, build and vendor directories left out.
#[derive(Default, PartialEq)]
struct Disk {
    determined: bool,
    root: String,
    every_file: Vec<String>,
    dirs: Vec<String>,
    pruned: Vec<String>,
    /// Symbolic links: whether each names a file or a directory is not asked.
    kind_unknown: Vec<String>,
    typescript: HashSet<String>,
    holds_typescript: HashSet<String>,
    prefixes: Vec<String>,
    /// Present only when the walk gave up (`DiskSet.exhaustion`): then nothing else is known.
    exhaustion: Option<Exhaustion>,
}

const PRUNE: [&str; 30] = [
    "node_modules",
    ".git",
    "dist",
    "build",
    "out",
    "coverage",
    ".next",
    ".turbo",
    ".venv",
    "vendor",
    "target",
    ".gradle",
    ".yarn",
    ".cache",
    ".wrangler",
    ".svelte-kit",
    ".nuxt",
    ".output",
    ".parcel-cache",
    ".vite",
    ".astro",
    ".docusaurus",
    ".serverless",
    ".terraform",
    "storybook-static",
    ".pnpm-store",
    ".angular",
    ".expo",
    ".dart_tool",
    ".sst",
];
const ENTRY_BUDGET: i64 = 500_000;

/// Whether the walk of the disk leaves out each folder of this name: what a build writes, and what is installed.
pub(crate) fn is_left_out(name: &str) -> bool {
    PRUNE.contains(&name)
}

fn is_typescript(name: &str) -> bool {
    [".ts", ".tsx", ".mts", ".mtsx", ".cts", ".ctsx"]
        .iter()
        .any(|ending| name.ends_with(ending))
}

impl Disk {
    fn build(config_path: &str) -> Disk {
        Disk::build_within(config_path, ENTRY_BUDGET)
    }
    /// `buildDiskSet(project, budget)`: the walk gives up past `budget` directory entries.
    fn build_within(config_path: &str, budget: i64) -> Disk {
        let config = Path::new(config_path);
        if !config.is_absolute() {
            return Disk::default();
        }
        let root = identity_root(config.parent().unwrap_or(config));
        if !Path::new(&root).exists() || Path::new(&root).parent().is_none() {
            return Disk::default();
        }
        let mut disk = Disk {
            determined: true,
            root: root.clone(),
            ..Disk::default()
        };
        struct Walk<'w> {
            root: &'w str,
            files: Vec<String>,
            /// The entries the walk may still read, counted per top-level directory of the root, so
            /// that a walk that gives up can name what consumed it (`perSubtree`): the kernel's.
            budget: Budget,
        }
        fn walk(dir: &str, disk: &mut Disk, w: &mut Walk<'_>) -> bool {
            let Ok(read) = std::fs::read_dir(dir) else {
                return true;
            };
            let mut entries: Vec<std::fs::DirEntry> = read.flatten().collect();
            // In the order eess-ts reads them: Node's `readdirSync` lists a folder through libuv's
            // `scandir`, sorted by `strcmp` of the names, whatever order the file system keeps
            // (finding 5800); a byte-wise sort of the names is the same order.
            entries.sort_by_key(std::fs::DirEntry::file_name);
            // Counted before the budget is checked, so the subtree that pushed the walk over is
            // the one named.
            let rel = dir
                .strip_prefix(w.root)
                .unwrap_or(dir)
                .trim_start_matches('/');
            let top = if rel.is_empty() {
                "."
            } else {
                rel.split('/').next().unwrap_or(".")
            };
            if !w.budget.spend(top, entries.len() as i64) {
                return false;
            }
            for entry in entries {
                let name = entry.file_name().to_string_lossy().into_owned();
                let full = format!("{}/{name}", dir.trim_end_matches('/'));
                if is_left_out(&name) {
                    disk.pruned.push(full);
                    continue;
                }
                let Ok(kind) = entry.file_type() else {
                    continue;
                };
                if kind.is_dir() {
                    disk.dirs.push(full.clone());
                    if !walk(&full, disk, w) {
                        return false;
                    }
                } else {
                    if kind.is_symlink() {
                        disk.kind_unknown.push(full.clone());
                    }
                    if is_typescript(&name) {
                        w.files.push(full.clone());
                    }
                    disk.every_file.push(full);
                }
            }
            true
        }
        let mut state = Walk {
            root: &root,
            files: Vec::new(),
            budget: Budget::new(budget),
        };
        let finished = walk(&root, &mut disk, &mut state);
        let files = state.files;
        if !finished {
            // The walk gave up: nothing on disk is known, and what it read is said
            // (`exhaustedDiskSet`): largest first, then by the directory's name in code units.
            return Disk {
                exhaustion: Some(state.budget.exhausted(root.clone())),
                ..Disk::default()
            };
        }
        for file in &files {
            let mut dir = Path::new(file).parent();
            while let Some(current) = dir {
                let text = current.to_string_lossy();
                if text.len() < root.len() {
                    break;
                }
                if !disk.holds_typescript.insert(text.into_owned()) {
                    break;
                }
                dir = current.parent();
            }
        }
        disk.typescript = files.into_iter().collect();
        let own = config
            .parent()
            .map(|dir| dir.to_string_lossy().into_owned());
        disk.prefixes = [Some(root), own]
            .into_iter()
            .flatten()
            .map(|r| if r == "/" { r } else { format!("{r}/") })
            .collect();
        disk
    }
    /// Whether the glob holds for a path on disk by the names it reads (findings 6138, 6139): from
    /// each root the walk names paths from, and as it is where it is under neither.
    fn hits(&self, matcher: &PathGlob, candidate: &str) -> bool {
        matcher.holds_named(
            candidate,
            self.name_from(1, candidate),
            self.name_from(0, candidate),
        )
    }
    /// A path's name from a root of the walk: `0` the repository's, `1` the tsconfig's folder.
    fn name_from<'c>(&self, root: usize, candidate: &'c str) -> Option<&'c str> {
        candidate.strip_prefix(self.prefixes.get(root)?.as_str())
    }
    fn matches_pruned(&self, glob: &str, matcher: &PathGlob) -> bool {
        self.pruned.iter().any(|dir| {
            matcher.holds_any(dir, self.name_from(1, dir), self.name_from(0, dir))
                || glob.contains(dir.get(self.root.len() + 1..).unwrap_or_default())
        })
    }
    fn matches_only_files(&self, glob: &str) -> bool {
        if !self.determined {
            return false;
        }
        let (Ok(of_file), Ok(of_folder)) = (PathGlob::file(glob), PathGlob::folder(glob)) else {
            return false;
        };
        let hits = |matcher: &PathGlob, list: &[String]| {
            list.iter().any(|candidate| self.hits(matcher, candidate))
        };
        if self.matches_pruned(glob, &of_folder) || hits(&of_folder, &self.kind_unknown) {
            return false;
        }
        hits(&of_file, &self.every_file) && !hits(&of_folder, &self.dirs)
    }
    /// What is on disk of a glob at a site of `kind`: each folder read as that site reads one.
    fn classify(&self, glob: &str, kind: Kind) -> OnDisk {
        if !self.determined {
            return OnDisk::NotDetermined;
        }
        let of_folder = if kind == Kind::ParentDir {
            PathGlob::folder(glob)
        } else {
            PathGlob::file(glob)
        };
        let (Ok(of_file), Ok(of_folder)) = (PathGlob::file(glob), of_folder) else {
            return OnDisk::NotDetermined;
        };
        let files = self.every_file.iter().map(|file| (&of_file, file));
        let folders = self.dirs.iter().map(|folder| (&of_folder, folder));
        let mut any = false;
        for (matcher, candidate) in files.chain(folders) {
            if self.hits(matcher, candidate) {
                if self.holds_typescript.contains(candidate) || self.typescript.contains(candidate)
                {
                    return OnDisk::HoldsTypeScript;
                }
                any = true;
            }
        }
        if any {
            OnDisk::NoTypeScript
        } else if self.matches_pruned(glob, &of_folder) {
            OnDisk::NotDetermined
        } else {
            OnDisk::Absent
        }
    }
}

/// eess-ts's `DiskSet` of a project, by its tsconfig path: what is on disk under the repository
/// root, for `classify` and `matchesOnlyFiles`. Immutable once walked, so [`DiskSets`] lets two
/// disk sets whose walks came out equal read one (finding 5370).
pub struct DiskSet(Arc<Disk>);

impl DiskSet {
    /// `diskSet(project)`
    pub fn of(config_path: &str) -> DiskSet {
        DiskSet(Arc::new(Disk::build(config_path)))
    }
    /// `buildDiskSet(project, budget)`
    pub fn within(config_path: &str, budget: i64) -> DiskSet {
        DiskSet(Arc::new(Disk::build_within(config_path, budget)))
    }
    /// `classify(glob)`, by eess-ts's name for the answer.
    pub fn classify(&self, glob: &str) -> &'static str {
        self.0.classify(glob, Kind::FilePath).name()
    }
    /// `matchesOnlyFiles(glob)`
    pub fn matches_only_files(&self, glob: &str) -> bool {
        self.0.matches_only_files(glob)
    }
    /// `exhaustion`: `{"root", "budget", "consumers": [{"dir", "entries"}…]}` where the walk gave
    /// up, else `None`.
    pub fn exhaustion(&self) -> Option<serde_json::Value> {
        self.0.exhaustion.as_ref().map(Exhaustion::for_host)
    }
}

/// The disk sets a host holds, one walk per project (finding 5323): eess-ts's `diskSet(project)`
/// walked once per project and answered every glob from that walk while the project lived. A walk
/// is held by the number [`DiskSets::hold`] gave it until the host gives that number back
/// ([`DiskSets::release`], when its disk set is collected: finding 5350), never let go by count,
/// so a project the host still holds is never walked again.
///
/// A walk that comes out equal to the last one held of the same project (by its prefixes: the
/// repository root and the tsconfig's folder) is not kept: the disk set reads that one instead
/// (finding 5370). Each disk set still answers from the disk as it was at its own walk, since a
/// walk is shared only when nothing in it differs; a host that never yields, and so never gives a
/// walk back, then holds one walk of an unchanged project, not one per disk set.
#[derive(Default)]
pub struct DiskSets {
    held: HashMap<u64, DiskSet>,
    /// The last walk held of each project, by its prefixes, while a disk set holds it.
    latest: HashMap<Vec<String>, Weak<Disk>>,
    /// The last number given.
    given: u64,
    walks: usize,
}

impl DiskSets {
    /// Holds `disk`, a project's walk, under a number no walk held now has: the host's name for it.
    pub fn hold(&mut self, disk: DiskSet) -> u64 {
        self.given += 1;
        while self.held.contains_key(&self.given) {
            self.given += 1;
        }
        self.walks += 1;
        let disk = self.shared(disk);
        self.held.insert(self.given, disk);
        self.given
    }

    /// `disk`, or the last walk held of its project when that came out equal to it.
    fn shared(&mut self, disk: DiskSet) -> DiskSet {
        let latest = self.latest.get(&disk.0.prefixes).and_then(Weak::upgrade);
        if let Some(same) = latest.filter(|walked| **walked == *disk.0) {
            return DiskSet(same);
        }
        self.latest
            .insert(disk.0.prefixes.clone(), Arc::downgrade(&disk.0));
        disk
    }

    /// The disk set held as `id`. A number no walk is held by (one the host made up) is walked from
    /// `config_path` now and held by it.
    pub fn of(&mut self, id: u64, config_path: &str) -> &DiskSet {
        if !self.held.contains_key(&id) {
            self.walks += 1;
            let disk = self.shared(DiskSet::of(config_path));
            self.held.insert(id, disk);
        }
        &self.held[&id]
    }

    /// The walk held as `id` let go: its host gave the number back. `None` when none was held by it.
    pub fn release(&mut self, id: u64) -> Option<DiskSet> {
        let gone = self.held.remove(&id)?;
        // The last disk set that read it: no later walk is compared with it.
        if Arc::strong_count(&gone.0) == 1
            && self
                .latest
                .get(&gone.0.prefixes)
                .is_some_and(|latest| std::ptr::eq(latest.as_ptr(), Arc::as_ptr(&gone.0)))
        {
            self.latest.remove(&gone.0.prefixes);
        }
        Some(gone)
    }

    /// How many walks are held now.
    pub fn held(&self) -> usize {
        self.held.len()
    }

    /// How many walks have been held.
    pub fn walks(&self) -> usize {
        self.walks
    }
}

/// How many of the directories that consumed a walk that gave up its finding names
/// (`NAMED_CONSUMERS`).
const NAMED_CONSUMERS: usize = 4;

/// The finding of a disk walk that gave up (`walkExhaustedViolation`): its `rule` and `ruleId` are
/// `eess-ts: disk walk` and its `element` the walk's root, constant per project, so that the
/// kernel's `dedupeConfigFindings` collapses every rule that lost the check into one report.
pub struct WalkExhausted {
    pub root: String,
    pub message: String,
    pub suggestion: String,
    pub because: String,
}

/// What a rule's globs are read against: the loaded project's paths, and the disk under it.
pub struct Ground {
    config_path: String,
    files: Vec<String>,
    dirs: Vec<String>,
    root: String,
    /// Every project's folder: a workspace's rule reads a path from the folder of the project the
    /// file is in, so `root` alone does not name it.
    roots: Vec<String>,
    repo_root: Option<String>,
    /// Whether the project's folders are on the disk: not those of one that a host holds in memory.
    on_disk: bool,
    disk: OnceLock<Disk>,
    /// The entries the disk walk reads before it gives up (`buildDiskSet`'s budget).
    budget: i64,
}

impl Ground {
    pub fn new(project: &Project) -> Ground {
        let files: Vec<String> = project.files.iter().map(|file| file.path.clone()).collect();
        let mut seen: HashSet<&str> = HashSet::new();
        let dirs: Vec<String> = files
            .iter()
            .map(|path| &path[..path.rfind('/').unwrap_or(0)])
            .filter(|dir| seen.insert(dir))
            .map(str::to_string)
            .collect();
        let root = project
            .config_path
            .rfind('/')
            .map_or(String::new(), |i| project.config_path[..i].to_string());
        let repo_root = Path::new(&root)
            .is_absolute()
            .then(|| identity_root(Path::new(&root)));
        Ground {
            config_path: project.config_path.clone(),
            files,
            dirs,
            root,
            roots: project.roots.clone(),
            repo_root,
            on_disk: project.held.as_ref().is_none_or(|held| held.on_disk()),
            disk: OnceLock::new(),
            budget: ENTRY_BUDGET,
        }
    }
    /// The same ground, its disk walked with `budget` (`setDiskWalkBudgetForTests`).
    pub fn with_walk_budget(mut self, budget: i64) -> Ground {
        self.budget = budget;
        self.disk = OnceLock::new();
        self
    }
    fn disk(&self) -> &Disk {
        self.disk
            .get_or_init(|| Disk::build_within(&self.config_path, self.budget))
    }
    /// `walkExhaustedViolation`, for a rule that asserts absence and whose selector the disk would
    /// decide (`hasDiskDecidableGlob`: a glob at a selecting site): when the walk gave up, the
    /// absence was never checked, and the finding names what the walk read (bug 0359). `None` when
    /// the walk finished, or the rule has no glob the disk could decide (it is never walked for).
    /// `named` is the rule as `describeRule()` names it: its id, else its sentence.
    pub fn walk_exhausted(&self, trees: &[Tree], named: &str) -> Option<WalkExhausted> {
        fn has_site(tree: &Tree) -> bool {
            match tree {
                Tree::Node { children, .. } => children.iter().any(has_site),
                Tree::Site(_) => true,
                Tree::Opaque => false,
            }
        }
        if !trees.iter().any(has_site) {
            return None;
        }
        let exhaustion = self.disk().exhaustion.as_ref()?;
        let list = exhaustion.listed(NAMED_CONSUMERS);
        Some(WalkExhausted {
            root: exhaustion.root.clone(),
            message: format!(
                "The filesystem walk that decides this rule gave up after {} directory entries, so the absence it asserts was never actually checked — and every other cardinality rule whose selector the filesystem decides lost the same check, for a reason that has nothing to do with any of their paths. Largest first, what the walk read under {}: {list}. {UNSUPPRESSABLE}",
                exhaustion.budget, exhaustion.root
            ),
            suggestion: "Stop the walk reaching generated output: delete or relocate the directories above that hold build, cache or framework output — that is what exhausts the budget, not the size of your repository. If one of them is code your rules genuinely scope to, this rule cannot be checked here and the gap is real, not a configuration mistake.".to_string(),
            because: format!(
                "A cardinality rule is exempt from the evidence floor because examining zero is what it asserts. That exemption is only sound while the filesystem can say whether the path is really gone. Above the walk's budget it cannot, so the rule is not passing — it is unexamined, and {named} would otherwise have reported nothing at all."
            ),
        })
    }
    /// The first file on disk under the repository that `glob` matches by the names an import's target is read by. The folders
    /// that the walk leaves out are not looked into, whatever `glob` says of them.
    ///
    /// # Errors
    /// The disk could not be read to its end, and why: what was not read is not said to be absent (ADR-016).
    pub fn file_on_disk(&self, glob: &str) -> Result<Option<&str>, String> {
        let holds = self.matcher(glob, Kind::Other);
        let mut files = self.walked()?.every_file.iter().map(String::as_str);
        Ok(files.find(|file| holds(file)))
    }
    /// Whether a folder on disk under the repository is what `glob` names, by the names of [`Ground::file_on_disk`].
    ///
    /// # Errors
    /// Those of [`Ground::file_on_disk`].
    pub fn folder_on_disk(&self, glob: &str) -> Result<bool, String> {
        let holds = self.matcher(glob, Kind::Other);
        Ok(self.walked()?.dirs.iter().any(|folder| holds(folder)))
    }
    /// Every file that the walk of the disk found, in its order; none where it gave up.
    pub fn files_on_disk(&self) -> &[String] {
        self.walked().map_or(&[], |disk| &disk.every_file)
    }
    /// The repository's folder, which the disk is read from; none for a project that is on no disk.
    pub fn repository(&self) -> Option<&str> {
        self.repo_root.as_deref().filter(|_| self.on_disk)
    }
    /// What the walk of the disk read. A project that a host holds in memory has no disk under it, and nothing is there.
    fn walked(&self) -> Result<&Disk, String> {
        static NONE: OnceLock<Disk> = OnceLock::new();
        if !self.on_disk {
            return Ok(NONE.get_or_init(Disk::default));
        }
        let disk = self.disk();
        match &disk.exhaustion {
            Some(exhaustion) => Err(format!(
                "the walk of the disk under {} gave up after {} entries (the largest first: {})",
                exhaustion.root,
                exhaustion.budget,
                exhaustion.listed(NAMED_CONSUMERS)
            )),
            None if disk.determined => Ok(disk),
            None => Err("no folder of a repository was found to look in".to_string()),
        }
    }
    /// What `glob`, at a site of `kind`, misreads among `paths` ([`crate::misread`]). A leading `./` is
    /// taken off an import's glob; any other holds for no path with it, whatever is escaped.
    fn misread_among<'p>(
        &self,
        glob: &str,
        kind: Kind,
        reading: &Reading,
        paths: impl Iterator<Item = &'p String>,
        seen: fn(&'p str) -> Seen,
    ) -> Option<Misread> {
        if kind != Kind::Other && reading.starts_here() {
            return None;
        }
        let listed = paths.map(|path| (path.as_str(), Vec::from_iter(self.names(path))));
        let matcher = |glob: &str| self.matcher(glob, kind);
        crate::misread::among(glob, reading, listed, matcher, seen)
    }
    /// What the glob of an import (eess bug 1118), a slice or a layer (bug 1142) misreads: a path that
    /// exists, that the glob names when a level of it is read as the text it is, and does not match
    /// as written. It is asked of the project's files, and of the one place on disk the glob then
    /// names ([`Ground::look`]). The disk is never walked for it: a walk can give up, and what a
    /// large repository leaves unknown would then decide the rule (ADR-016 clauses 1 and 6).
    pub fn misread_path(&self, glob: &str, reading: &Reading, kind: Kind) -> Option<Misread> {
        self.misread_among(glob, kind, reading, self.files.iter(), |_| Seen::Path)
            .or_else(|| {
                let looked = self.look(reading);
                self.misread_among(glob, kind, reading, looked.iter(), |_| Seen::Place)
            })
    }
    /// The folders whose own path the glob of an import is, where no file has it (bug 1207): each folder,
    /// and the name a finding gives it. `paths` are where the project's imports lead. Asked of the folders
    /// of the project's files and of those, and of the one place on disk that a glob with no pattern in it
    /// names: the disk is never walked for it, as it is not for [`Ground::misread_path`].
    pub fn folders_named(&self, glob: &str, paths: &HashSet<&str>) -> Vec<(String, String)> {
        let holds = self.matcher(glob, Kind::Other);
        let files = || {
            let read = self.files.iter().map(String::as_str);
            read.chain(paths.iter().copied())
        };
        if files().any(&holds) {
            return Vec::new();
        }
        let shown = |folder: &str| {
            let (from_roots, from_repo) = self.names_from_roots(folder);
            from_roots
                .first()
                .copied()
                .or(from_repo)
                .map(str::to_string)
        };
        let mut seen: HashSet<&str> = HashSet::new();
        let mut named: Vec<(String, String)> = Vec::new();
        for path in files() {
            let mut folder = path;
            while let Some((above, _)) = folder.rsplit_once('/') {
                if !seen.insert(above) {
                    break;
                }
                folder = above;
                // One above the repository is no folder of it, whatever the checkout lies under.
                if let Some(name) = shown(folder).filter(|_| holds(folder)) {
                    named.push((folder.to_string(), name));
                }
            }
        }
        if named.is_empty() && self.on_disk {
            let place = glob.replace('\\', "");
            let names = place.split('/').filter(|name| !matches!(*name, "" | "."));
            let place = names.collect::<Vec<&str>>().join("/");
            let places = self.roots.iter().map(|root| format!("{root}/{place}"));
            let there = places.filter(|folder| Path::new(folder).is_dir());
            named.extend(there.map(|folder| (folder, place.clone())));
        }
        named.sort_unstable();
        named
    }
    /// The project's files in `folder`, and those of `paths`.
    pub fn files_in<'s>(
        &'s self,
        folder: &'s str,
        paths: &'s HashSet<&str>,
    ) -> impl Iterator<Item = &'s str> {
        let read = self.files.iter().map(String::as_str);
        read.chain(paths.iter().copied())
            .filter(move |path| crate::eval::under(folder, path).is_some())
    }
    /// What `glob`, at a site of `kind`, misreads of the project's own files or folders: what a
    /// selection can hold, so no disk is asked.
    pub fn misread_in_project(&self, glob: &str, kind: Kind) -> Option<Misread> {
        let reading = Reading::of(glob)?;
        let paths = self.paths_of(kind).iter();
        self.misread_among(glob, kind, &reading, paths, |_| Seen::Path)
    }
    /// What is on disk at the place a glob names when it is read as text, under each project's
    /// folder ([`Reading::place`]): what the folder holds directly, or the place itself where it is a
    /// file or cannot be listed. One folder is listed, so there is no budget and nothing to run out.
    fn look(&self, reading: &Reading) -> Vec<String> {
        let mut looked: Vec<String> = Vec::new();
        for root in &self.roots {
            let Some(place) = reading.place(root, |path| Path::new(path).exists()) else {
                continue;
            };
            match std::fs::read_dir(&place) {
                Ok(entries) => {
                    let names = entries.flatten().map(|entry| entry.file_name());
                    looked.extend(names.map(|name| format!("{place}/{}", name.to_string_lossy())));
                }
                Err(_) => looked.push(place),
            }
        }
        looked
    }
    /// What a dead site's glob misreads, where it matched nothing: said in its dead-glob finding.
    /// Asked of the project's paths, then of the walk of the disk that finding reads. Where the walk
    /// gave up it holds no path: the finding keeps its own words, and a rule of absence is the
    /// walk's own finding ([`Ground::walk_exhausted`]).
    fn misread_at(&self, site: &Site, fault: Fault) -> Option<Misread> {
        if fault != Fault::NoMatch {
            return None;
        }
        self.misread_in_project(&site.glob, site.kind).or_else(|| {
            let reading = Reading::of(&site.glob)?;
            let disk = self.disk();
            let paths = if site.kind == Kind::ParentDir {
                &disk.dirs
            } else {
                &disk.every_file
            };
            let paths = paths.iter();
            self.misread_among(&site.glob, site.kind, &reading, paths, |_| Seen::Path)
        })
    }
    /// A path's name from each project's folder it is under, and from the repository's root.
    pub fn names_from_roots<'p>(&self, path: &'p str) -> (Vec<&'p str>, Option<&'p str>) {
        let named = |root: &String| {
            Some(root)
                .filter(|r| !r.is_empty())
                .and_then(|r| name_under(r, path))
        };
        (
            self.roots.iter().filter_map(named).collect(),
            self.repo_root.as_ref().and_then(named),
        )
    }
    /// A path's names, the one a finding names it by first: from its project's folder, from the
    /// repository's root, and as it is.
    fn names<'p>(&self, path: &'p str) -> impl Iterator<Item = &'p str> + use<'p> {
        self.names_in_the_project(path).chain([path])
    }
    /// A path as a finding names it.
    pub fn named<'p>(&self, path: &'p str) -> &'p str {
        self.names(path).next().unwrap_or(path)
    }
    /// A path's names from each project's folder that it is under, and from the repository's root.
    pub fn names_in_the_project<'p>(
        &self,
        path: &'p str,
    ) -> impl Iterator<Item = &'p str> + use<'p> {
        let (from_roots, from_repo) = self.names_from_roots(path);
        from_roots.into_iter().chain(from_repo)
    }
    /// Whether `glob` matches a path, as the engine reads it at a site of `kind`: an import
    /// target's by the names of a resolved file, a selector's by the names the dead-glob check
    /// reads, from any project's folder. A glob this reader cannot compile matches none.
    pub fn matcher<'g>(&'g self, glob: &str, kind: Kind) -> impl Fn(&str) -> bool + use<'g> {
        let compiled = kind.compile(glob);
        move |path| {
            let Ok(matcher) = &compiled else {
                return false;
            };
            let (from_roots, from_repo) = self.names_from_roots(path);
            let holds = |from_root: Option<&str>| {
                if kind == Kind::Other {
                    let names = Some((path, from_root, from_repo));
                    matcher.target(names, None).is_some()
                } else {
                    matcher.holds_any(path, from_root, from_repo)
                }
            };
            if from_roots.is_empty() {
                holds(None)
            } else {
                from_roots.into_iter().any(|name| holds(Some(name)))
            }
        }
    }
    /// Whether a glob matches one of the project's paths under any of the names it is read by.
    /// A glob this reader cannot compile never gets here: reading the rule (`eval::path_glob`,
    /// `eval::targets`) declines it first. Were one to, it is never judged dead.
    fn matches(&self, site: &Site) -> bool {
        let Ok(matcher) = site.kind.compile(&site.glob) else {
            return true;
        };
        let mut paths = self.paths_of(site.kind).iter();
        paths.any(|path| self.holds(&matcher, path))
    }
    /// The project's own paths that a glob of `kind` is asked of.
    fn paths_of(&self, kind: Kind) -> &[String] {
        if kind == Kind::ParentDir {
            &self.dirs
        } else {
            &self.files
        }
    }
    /// Whether the glob holds for one of the project's paths by the names the diagnosis reads it
    /// by, negated over all of them (finding 6138): as it is, from the project root, and from the
    /// repository's for a glob that reads it.
    fn holds(&self, matcher: &PathGlob, path: &str) -> bool {
        let named = |root: &str| {
            Some(root)
                .filter(|r| !r.is_empty())
                .and_then(|r| name_under(r, path))
        };
        let repo = self.repo_root.as_deref().and_then(named);
        matcher.holds_any(path, named(&self.root), repo)
    }
    /// `isDeadSite(site, universe)`: a positive path site whose text is at fault or that matches
    /// no path of the project under any name it is read by.
    pub fn is_dead_site(&self, site: &Site) -> bool {
        if !site.positive || site.kind == Kind::Other {
            return false;
        }
        syntactic_fault(site).is_some() || !self.matches(site)
    }
    pub fn is_dead(&self, tree: &Tree) -> bool {
        match tree {
            Tree::Node {
                all: true,
                children,
            } => children.iter().any(|child| self.is_dead(child)),
            Tree::Node {
                all: false,
                children,
            } => !children.is_empty() && children.iter().all(|child| self.is_dead(child)),
            Tree::Site(site) => self.is_dead_site(site),
            Tree::Opaque => false,
        }
    }
    fn diagnose(&self, site: &Site) -> (Fault, Option<OnDisk>) {
        if let Some(fault) = syntactic_fault(site) {
            return (fault, None);
        }
        // The paths of the other kind are read by the names the dead-site check reads (finding
        // 6140): a `!` negates over all of them, so `!src/**` over a project whose files are all
        // under `src/` names no file, where stock, reading the absolute names only, said it did.
        let Ok(matcher) = PathGlob::file(&site.glob) else {
            return (Fault::NoMatch, Some(OnDisk::NotDetermined));
        };
        let any = |list: &[String]| list.iter().any(|path| self.holds(&matcher, path));
        if site.kind == Kind::ParentDir
            && (any(&self.files) || self.disk().matches_only_files(&site.glob))
        {
            return (Fault::FileNotFolder, None);
        }
        if site.kind == Kind::FilePath && any(&self.dirs) {
            return (Fault::FileNotFolder, None);
        }
        (
            Fault::NoMatch,
            Some(self.disk().classify(&site.glob, site.kind)),
        )
    }
}

// ─── The diagnosis ───────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq)]
enum Fault {
    DotSegment,
    Unanchored,
    FileNotFolder,
    NoMatch,
}

impl Fault {
    /// `GlobFault`, by eess-ts's name.
    fn name(self) -> &'static str {
        match self {
            Fault::DotSegment => "dot-segment",
            Fault::Unanchored => "unanchored",
            Fault::FileNotFolder => "file-not-folder",
            Fault::NoMatch => "no-match",
        }
    }
}

impl OnDisk {
    /// `OnDisk`, by eess-ts's name.
    fn name(self) -> &'static str {
        match self {
            OnDisk::HoldsTypeScript => "holds-typescript",
            OnDisk::NoTypeScript => "no-typescript",
            OnDisk::Absent => "absent",
            OnDisk::NotDetermined => "not-determined",
        }
    }
}

/// What `diagnose()` says of one dead site: `diagnoseGlob`'s fault and on-disk state, and the
/// advice (`describe` of diagnose.ts).
pub struct SiteDiagnosis {
    pub fault: &'static str,
    pub on_disk: Option<&'static str>,
    pub advice: String,
}

impl Ground {
    /// A dead site as `diagnose()` describes it: the cause the disk names, else the fault's; for a
    /// rule that asserts cardinality, the remedy of its route after it. `None`: a cardinality rule's
    /// site the disk does not contradict, which `diagnose()` skips (its emptiness is what the rule
    /// asserts).
    pub fn diagnosis(&self, site: &Site, cardinal: bool) -> Option<SiteDiagnosis> {
        let (fault, on_disk) = self.diagnose(site);
        let route = route(fault, on_disk);
        if cardinal && route.is_none() {
            return None;
        }
        let seen = on_disk.map_or("", on_disk_advice);
        let cause = if seen.is_empty() {
            fault_advice(fault)
        } else {
            seen
        };
        let advice = match route.filter(|_| cardinal) {
            Some(route) => format!("{cause}. {}", cardinality_remedy(route)),
            None => cause.to_string(),
        };
        Some(SiteDiagnosis {
            fault: fault.name(),
            on_disk: on_disk.map(OnDisk::name),
            advice,
        })
    }
}

#[derive(Clone, Copy)]
enum Route {
    Syntactic,
    NamesAFile,
    ContradictedByDisk,
}

/// `CARDINALITY_REMEDY[route]`
fn cardinality_remedy(route: Route) -> &'static str {
    match route {
        Route::Syntactic => {
            "Correct the selector — this rule has not been enforcing anything. Do not delete it."
        }
        Route::NamesAFile => {
            "Apply whichever of those two fixes you meant — this rule has not been enforcing anything. Do not delete it."
        }
        Route::ContradictedByDisk => {
            "Widen the tsconfig include to cover this path, or correct the selector — do not delete this rule, it is what detected the gap."
        }
    }
}

fn route(fault: Fault, on_disk: Option<OnDisk>) -> Option<Route> {
    match fault {
        Fault::DotSegment | Fault::Unanchored => Some(Route::Syntactic),
        Fault::FileNotFolder => Some(Route::NamesAFile),
        Fault::NoMatch => {
            (on_disk == Some(OnDisk::HoldsTypeScript)).then_some(Route::ContradictedByDisk)
        }
    }
}

fn fault_advice(fault: Fault) -> &'static str {
    match fault {
        Fault::DotSegment => {
            "a \"./\" segment never occurs in an absolute file path — remove it and anchor instead (\"./src/x/**\" -> \"**/src/x/**\")"
        }
        Fault::Unanchored => {
            "these are matched against ABSOLUTE file paths, so a project-relative glob matches nothing — prefix these with \"**/\""
        }
        Fault::FileNotFolder => {
            "this matches a FILE but is used where a directory is read — use resideInFile() for a file, or append \"/**\" to name the files inside a directory"
        }
        Fault::NoMatch => {
            "these are anchored but matched no file. Common causes: the glob names a directory rather than the files inside it (append \"/**\"), a path segment is misspelled, or the directory holds no source files"
        }
    }
}

fn on_disk_advice(on_disk: OnDisk) -> &'static str {
    match on_disk {
        OnDisk::HoldsTypeScript => {
            "this path exists and contains TypeScript, but your tsconfig include/exclude keeps it out of the project"
        }
        OnDisk::NoTypeScript => "this path exists but contains no TypeScript",
        OnDisk::Absent => {
            "no file or directory matching this was found under the project root (build and vendor directories are not searched, so a path inside one is not seen) — a path segment does not match what is on disk, or a literal \"(\", \")\", \"{\", \"}\" or \"!\" in a folder name is being read as pattern syntax rather than a literal character, in which case match that level with \"*\" instead"
        }
        OnDisk::NotDetermined => "",
    }
}

/// One selector glob that can never match, as the report words it.
pub struct Dead {
    pub glob: String,
    pub message: String,
    pub suggestion: String,
}

/// The sites that match nothing, of the trees that are dead themselves or of those that are live.
fn dead_sites<'t>(trees: &'t [Tree], ground: &Ground, of_dead: bool) -> Vec<&'t Site> {
    let mut out = Vec::new();
    for tree in trees.iter().filter(|tree| ground.is_dead(tree) == of_dead) {
        let mut all = Vec::new();
        sites_of(tree, &mut all);
        out.extend(all.into_iter().filter(|site| ground.is_dead_site(site)));
    }
    out
}

/// The sites of a tree.
fn sites_of<'t>(tree: &'t Tree, out: &mut Vec<&'t Site>) {
    match tree {
        Tree::Node { children, .. } => children.iter().for_each(|child| sites_of(child, out)),
        Tree::Site(site) => out.push(site),
        Tree::Opaque => {}
    }
}

/// The globs that the braces of `glob` make and that can match no path of `kind`, whatever the project holds, each with what to
/// do about it: by itself each is a finding for its text ([`syntactic_fault`]), and beside another it was passed over (eess bug
/// 1225). `*/old/**` is one, though in braces it is read from the project's folder: there it finds what is below `src/old`, and
/// not what lies directly in it. None of a glob with a `!`.
pub fn halves_at_fault(glob: &str, kind: Kind) -> Vec<(String, &'static str)> {
    if negation(glob).1 {
        return Vec::new();
    }
    let halves = globs_beside_the_braces(glob).unwrap_or_default();
    let at_fault = halves.into_iter().filter_map(|half| {
        let absolute = !is_project_relative(&half);
        let site = Site {
            glob: half,
            kind,
            positive: true,
            origin: String::new(),
            absolute,
        };
        let advice = fault_advice(syntactic_fault(&site)?);
        Some((site.glob, advice))
    });
    at_fault.collect()
}

/// What is said of a half at fault, of the glob that `of_what` names.
pub fn half_at_fault(of_what: &str, half: &str, advice: &str) -> String {
    format!(
        "This rule's {of_what} holds a glob in its braces that by itself can match nothing in any project: \"{half}\" — {advice}. Correct it, or take it out of the braces. {UNSUPPRESSABLE}"
    )
}

/// [`halves_at_fault`] of the globs of a selection.
pub fn at_fault_in_braces(trees: &[Tree]) -> Vec<Dead> {
    let mut sites = Vec::new();
    trees.iter().for_each(|tree| sites_of(tree, &mut sites));
    let mut found: Vec<Dead> = Vec::new();
    let read = |site: &&Site| site.positive && site.kind != Kind::Other;
    for site in sites.into_iter().filter(read) {
        for (half, advice) in halves_at_fault(&site.glob, site.kind) {
            let message = half_at_fault(&format!("selector {}", site.origin), &half, advice);
            if !found.iter().any(|one| one.message == message) {
                found.push(Dead {
                    glob: site.glob.clone(),
                    suggestion: message.clone(),
                    message,
                });
            }
        }
    }
    found
}

/// The globs of a selection that match nothing beside one that does (`or(…)`), and are written like a
/// folder or a file of the project: the rule judges what the others select, and nothing said that
/// it leaves these out (eess bug 1131). One that is written like nothing the project holds is left
/// alone, as `or(…)` over a folder that is gone always was. Each text once.
pub fn misread_beside_a_live_one(trees: &[Tree], ground: &Ground) -> Vec<Dead> {
    let mut said = HashSet::new();
    dead_sites(trees, ground, false)
        .into_iter()
        .filter_map(|site| {
            let misread = ground.misread_in_project(&site.glob, site.kind)?;
            let (message, suggestion) = misread.finding(
                "A glob of this rule's selection",
                crate::misread::ONE_GLOB_EACH,
            );
            said.insert(site.glob.as_str()).then(|| Dead {
                glob: site.glob.clone(),
                message,
                suggestion,
            })
        })
        .collect()
}

fn finding(
    site: &Site,
    fault: Fault,
    on_disk: Option<OnDisk>,
    cardinal: bool,
    ground: &Ground,
) -> Dead {
    let misread = ground.misread_at(site, fault);
    position_finding(site, fault, on_disk, cardinal, false, misread.as_ref())
}

/// `deadSelectorViolation`'s text for a site of either fault position: a selector, or a discovery
/// glob (plan 0080: both clauses say which).
fn position_finding(
    site: &Site,
    fault: Fault,
    on_disk: Option<OnDisk>,
    cardinal: bool,
    discovery: bool,
    misread: Option<&Misread>,
) -> Dead {
    let seen = on_disk.map_or("", on_disk_advice);
    // A glob that reads the name of a folder that is there as syntax says so, and how to write
    // the name (eess bugs 1118 and 1119), in place of what is said of a path that is not there.
    let misread = misread.map(|m| (m.cause(), m.remedy()));
    let cause = match &misread {
        Some((cause, _)) => cause.as_str(),
        None if seen.is_empty() => fault_advice(fault),
        None => seen,
    };
    let consequence = if cardinal {
        "so the absence it asserts was never actually checked"
    } else if discovery {
        "so it discovers nothing to check and cannot fail"
    } else {
        "so it has no subjects and cannot fail"
    };
    let route = route(fault, on_disk);
    let remedy = match (&misread, cardinal, route) {
        (Some((_, remedy)), _, _) => remedy.as_str(),
        (None, false, _) => "Correct the glob, or remove the rule.",
        (None, true, None) => cardinality_remedy(Route::Syntactic),
        (None, true, Some(route)) => cardinality_remedy(route),
    };
    let scope = if matches!(route, Some(Route::Syntactic)) {
        "can never match anything in any project"
    } else {
        "can never match anything in this project"
    };
    let what = if discovery {
        "discovery glob"
    } else {
        "selector"
    };
    let message = format!(
        "This rule's {what} {} {scope}, {consequence} — {cause}. {remedy} {UNSUPPRESSABLE}",
        site.origin
    );
    Dead {
        glob: site.glob.clone(),
        suggestion: if cardinal {
            format!("{cause}. {remedy}")
        } else {
            message.clone()
        },
        message,
    }
}

/// A crossLayer rule's layer globs (`CrossLayerBuilder.globs()`: each `layer(name, glob)` a
/// discovery site of its own, a project-relative glob read against the tsconfig's folder): those
/// that can never match, for the gate eess-ts runs when the rule's condition does not diagnose its
/// own empty layers (plan 0081).
pub fn dead_layers(layers: &[(String, String)], ground: &Ground) -> Vec<Dead> {
    let trees: Vec<Tree> = layers
        .iter()
        .map(|(name, glob)| {
            Tree::Site(Site {
                glob: glob.clone(),
                kind: Kind::FilePath,
                positive: true,
                origin: format!("layer(\"{name}\", \"{glob}\")"),
                absolute: !is_project_relative(glob),
            })
        })
        .collect();
    dead_sites(&trees, ground, true)
        .into_iter()
        .map(|site| {
            let (fault, on_disk) = ground.diagnose(site);
            let misread = ground.misread_at(site, fault);
            position_finding(site, fault, on_disk, false, true, misread.as_ref())
        })
        .collect()
}

/// For a rule that asserts something of its subjects: the selector globs that can never match.
pub fn dead_selectors(trees: &[Tree], ground: &Ground) -> Vec<Dead> {
    dead_sites(trees, ground, true)
        .into_iter()
        .map(|site| {
            let (fault, on_disk) = ground.diagnose(site);
            finding(site, fault, on_disk, false, ground)
        })
        .collect()
}

/// For a rule that asserts absence and examined nothing: the selector globs whose emptiness is a
/// fault of the glob or contradicted by what is on disk, so the absence was never checked.
pub fn unchecked_absence(trees: &[Tree], ground: &Ground) -> Vec<Dead> {
    // Admission is by glob text, a disjunction over its sites: one text at two sites (a folder
    // and a file) is admitted by either, and then every dead site of it is reported.
    let dead = dead_sites(trees, ground, true);
    let diagnosed: Vec<(&Site, Fault, Option<OnDisk>)> = dead
        .into_iter()
        .map(|site| {
            let (fault, on_disk) = ground.diagnose(site);
            (site, fault, on_disk)
        })
        .collect();
    let admitted: std::collections::HashSet<&str> = diagnosed
        .iter()
        // Or by what the glob misreads: a folder of the name it is written like is there, so
        // the absence was asked of another path (eess bug 1118).
        .filter(|(site, fault, on_disk)| {
            route(*fault, *on_disk).is_some() || ground.misread_at(site, *fault).is_some()
        })
        .map(|(site, _, _)| site.glob.as_str())
        .collect();
    diagnosed
        .iter()
        .filter(|(site, _, _)| admitted.contains(site.glob.as_str()))
        .map(|(site, fault, on_disk)| finding(site, *fault, *on_disk, true, ground))
        .collect()
}

/// Why a smell detector's one `inFolder()` glob, which matched no file of the project, can never
/// match: the cause eess-ts's discovery-glob finding names. `None` unless the glob is anchored and
/// nothing on disk matches it, the one cause this engine words as eess-ts does.
pub fn absent_discovery(glob: &str, ground: &Ground) -> Option<&'static str> {
    let site = Site {
        glob: glob.to_string(),
        kind: Kind::FilePath,
        positive: true,
        origin: String::new(),
        absolute: !is_project_relative(glob),
    };
    match ground.diagnose(&site) {
        (Fault::NoMatch, Some(OnDisk::Absent)) => Some(on_disk_advice(OnDisk::Absent)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use eess_kernel::violation::Violation;
    use serde_json::json;

    /// Each site of `tree`: its glob, whether it is a path, its polarity and its origin.
    fn sites_of(tree: &super::Tree) -> Vec<(String, bool, bool, String)> {
        match tree {
            super::Tree::Node { children, .. } => children.iter().flat_map(sites_of).collect(),
            super::Tree::Site(s) => vec![(
                s.glob.clone(),
                s.kind != super::Kind::Other,
                s.positive,
                s.origin.clone(),
            )],
            super::Tree::Opaque => Vec::new(),
        }
    }

    #[test]
    fn a_predicate_the_caller_wrote_declares_the_globs_the_host_sent_with_it() {
        // Finding 5615: a spread copy of a token (`{ ...or(a, b), originLabel }`) is a predicate the
        // caller wrote, sent with its `globs`; the gate read none of them, so its dead-selector
        // finding was missing. Its sites are read as stock's `declaredGlobsOf` reads them: named by
        // its `originLabel`, else by its description and, where it holds several, the glob.
        let globs = json!({ "op": "any", "children": [
            { "op": "any", "children": [{ "glob": "**/native-*.ts", "kind": "file-path", "base": "absolute" }] },
            { "op": "all", "children": [{ "glob": "**/presets/**", "kind": "parent-dir", "base": "absolute", "polarity": "negative" }, { "opaque": true }] },
        ] });
        let step = |extra: serde_json::Value| {
            let mut host =
                json!({ "host": 0, "description": "d", "predicate": true, "globs": globs });
            if let (Some(h), Some(e)) = (host.as_object_mut(), extra.as_object()) {
                h.extend(e.clone());
            }
            json!({ "name": "satisfy", "args": [host] })
        };
        let labelled = super::declared(&step(json!({ "originLabel": "spread" })), "d").unwrap();
        assert_eq!(
            sites_of(&labelled),
            [
                (
                    "**/native-*.ts".to_string(),
                    true,
                    true,
                    "spread".to_string()
                ),
                (
                    "**/presets/**".to_string(),
                    true,
                    false,
                    "spread".to_string()
                ),
            ]
        );
        let described = super::declared(&step(json!({})), "d").unwrap();
        assert_eq!(
            sites_of(&described)
                .into_iter()
                .map(|s| s.3)
                .collect::<Vec<_>>(),
            ["d (\"**/native-*.ts\")", "d (\"**/presets/**\")"]
        );
        // One that declares none declares nothing.
        assert!(
            super::declared(
                &json!({ "name": "satisfy", "args": [{ "host": 0, "description": "d" }] }),
                "d"
            )
            .is_none()
        );
    }

    /// Bug 0359's fixture (eess-ts's `a-walk-that-gave-up-says-so.test.ts`): `apps/legacy/` holds
    /// TypeScript outside `apps/api`'s tsconfig, and `generated-output/` dominates the walk.
    /// Answers the tsconfig's path.
    fn fixture(repo: &std::path::Path) -> String {
        // A repository of its own: another program may mark the temporary folder (bug 1261).
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        std::fs::create_dir_all(repo.join("apps/api/src")).unwrap();
        std::fs::create_dir_all(repo.join("apps/legacy/src")).unwrap();
        for i in 0..40 {
            let d = repo.join(format!("generated-output/chunk{i}"));
            std::fs::create_dir_all(&d).unwrap();
            for f in 0..10 {
                std::fs::write(d.join(format!("f{f}.txt")), "x\n").unwrap();
            }
        }
        std::fs::write(repo.join("package.json"), r#"{"name":"repo"}"#).unwrap();
        std::fs::write(repo.join("apps/legacy/src/old.ts"), "export const o = 1\n").unwrap();
        std::fs::write(repo.join("apps/api/src/a.ts"), "export const a = 1\n").unwrap();
        let tsconfig = repo.join("apps/api/tsconfig.json");
        std::fs::write(
            &tsconfig,
            r#"{"compilerOptions":{"strict":true},"include":["src"]}"#,
        )
        .unwrap();
        std::fs::canonicalize(tsconfig)
            .unwrap()
            .to_string_lossy()
            .into_owned()
    }

    /// `modules(p).that().resideInFolder('**/apps/legacy/**').should().satisfy(notExist())
    /// .rule({ id }).violations()`, its disk walked with `budget` (`None`: eess-ts's own).
    fn ratchet(tsconfig: &str, id: &str, budget: Option<i64>) -> Vec<Violation> {
        ratchet_of(tsconfig, "**/apps/legacy/**", id, budget)
    }

    /// [`ratchet`] with `resideInFolder(folder)`.
    fn ratchet_of(tsconfig: &str, folder: &str, id: &str, budget: Option<i64>) -> Vec<Violation> {
        let steps = json!([
            { "name": "that", "args": [] },
            { "name": "resideInFolder", "args": [folder] },
            { "name": "should", "args": [] },
            { "name": "satisfy", "args": [{ "chain": [{ "name": "notExist", "from": "@nielspeter/eess-ts", "args": [] }] }] },
        ]);
        modules_rule(tsconfig, steps, id, budget)
    }

    /// `modules(project(tsconfig))` and `steps`, as rule `id`.
    fn modules_rule(
        tsconfig: &str,
        steps: serde_json::Value,
        id: &str,
        budget: Option<i64>,
    ) -> Vec<Violation> {
        let project = json!({ "chain": [{ "name": "project", "from": "@nielspeter/eess-ts", "args": [tsconfig] }] });
        modules_of(&project, steps, id, budget)
    }

    /// `modules(<project>)` and `steps`, as rule `id`.
    fn modules_of(
        project: &serde_json::Value,
        steps: serde_json::Value,
        id: &str,
        budget: Option<i64>,
    ) -> Vec<Violation> {
        judged(project, rule_over(project, &steps, id), budget)
    }

    /// `modules(<project>)` and `steps`, as the engine reads it.
    fn rule_over(
        project: &serde_json::Value,
        steps: &serde_json::Value,
        id: &str,
    ) -> crate::eval::Rule {
        let mut chain =
            vec![json!({ "name": "modules", "from": "@nielspeter/eess-ts", "args": [project] })];
        chain.extend(steps.as_array().unwrap().iter().cloned());
        let plan = json!({ "chain": chain });
        let mut registry = crate::eval::Registry::new(0);
        crate::eval::rule_of(id, &plan, &HashMap::new(), &mut registry).unwrap()
    }

    /// What `rule`, over `project`, finds.
    fn judged(
        project: &serde_json::Value,
        rule: crate::eval::Rule,
        budget: Option<i64>,
    ) -> Vec<Violation> {
        let loaded = crate::loading::load(project, &crate::reader::Matchers::none(), "/").unwrap();
        let world = crate::rest::World::new(&loaded);
        let world = match budget {
            Some(budget) => world.with_walk_budget(budget),
            None => world,
        };
        let mut session = eess_kernel::session::Session::new("/");
        crate::eval::evaluate(&rule, &loaded, &world, &HashMap::new(), &mut session)
            .receipt
            .violations
    }

    /// A dead negated folder glob is told why by the names it is read by (finding 6140):
    /// `resideInFolder('!src/**')` over a project whose files are all under `src/` selects none, and
    /// TypeScript outside the project (`apps/legacy`) contradicts the absence. Stock, matching the
    /// glob against the absolute file names only (never `src/…`), said it matched a file.
    #[test]
    fn a_dead_negated_folder_glob_is_not_said_to_match_a_file() {
        let dir = std::env::temp_dir().join(format!("eess-ts-6140-{}", std::process::id()));
        let tsconfig = fixture(&dir.join("repo"));
        let found = ratchet_of(&tsconfig, "!src/**", "test/6140", None);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(found.len(), 1, "{found:?}");
        let message = &found[0].message;
        assert!(!message.contains("matches a FILE"), "{message}");
        assert!(
            message.contains("this path exists and contains TypeScript"),
            "{message}"
        );
    }

    /// A checkout under a folder named like a glob answers as one elsewhere (finding 6139): the
    /// folders above the repository are no name of its files, so `**/test/**` selects nothing
    /// under `…/test/repo`, as under `…/plain/repo`, where stock's absolute name selected every
    /// module there. `**/repo/**` names the project's own folder (the repository root here), which
    /// eess-ts's tests use, and selects its modules at both.
    #[test]
    fn a_checkout_under_a_folder_named_like_the_glob_answers_as_elsewhere() {
        let dir = std::env::temp_dir().join(format!("eess-ts-6139-{}", std::process::id()));
        let answers = |glob: &str| {
            ["test", "plain"].map(|above| {
                let tsconfig = fixture(&dir.join(above).join("repo"));
                ratchet_of(&tsconfig, glob, "test/6139", None)
                    .iter()
                    .map(|v| {
                        (
                            v.message.clone(),
                            v.file.rsplit('/').next().map(str::to_string),
                        )
                    })
                    .collect::<Vec<_>>()
            })
        };
        let [under_test, plain] = answers("**/test/**");
        let [own_test, own_plain] = answers("**/repo/**");
        // An import target likewise: `b.ts` imports `a.ts`, and `**/test/**` names neither.
        let imports = ["test", "plain"].map(|above| {
            let repo = dir.join(above).join("repo");
            let tsconfig = fixture(&repo);
            let b = repo.join("apps/api/src/b.ts");
            std::fs::write(b, "import { a } from './a'\nexport const b = a\n").unwrap();
            let steps = json!([
                { "name": "should", "args": [] },
                { "name": "notImportFrom", "args": ["**/test/**"] },
            ]);
            modules_rule(&tsconfig, steps, "test/6139-imports", None)
                .iter()
                .map(|v| v.message.clone())
                .collect::<Vec<_>>()
        });
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(plain.is_empty(), "{plain:?}");
        assert_eq!(under_test, plain);
        assert_eq!(own_test, own_plain);
        assert_eq!(own_plain.len(), 1, "{own_plain:?}");
        assert_eq!(imports, [Vec::<String>::new(), Vec::new()]);
    }

    fn walk_findings(found: &[Violation]) -> Vec<&Violation> {
        found
            .iter()
            .filter(|v| v.rule == "eess-ts: disk walk")
            .collect()
    }

    /// `the finding names what consumed the walk, not the size of the repository`, with its
    /// control: a walk that finishes reports the ratchet itself, and one that gave up (eess-ts's
    /// `DEEP_BUDGET`, 120 entries) reports the walk, naming `generated-output` first, never as a
    /// green (bug 0359). Before, the native walk that gave up answered nothing at all.
    #[test]
    fn a_walk_that_gave_up_says_so_and_names_what_consumed_it_first() {
        let dir = std::env::temp_dir().join(format!("eess-ts-0359-a-{}", std::process::id()));
        let tsconfig = fixture(&dir.join("repo"));
        // The recorded answer counts the folder's entries, and a `.git` was none of them.
        std::fs::remove_dir(dir.join("repo/.git")).unwrap();
        let control = ratchet(&tsconfig, "test/0359", None);
        assert!(!control.is_empty() && walk_findings(&control).is_empty());
        let found = ratchet(&tsconfig, "test/0359", Some(120));
        std::fs::remove_dir_all(&dir).unwrap();
        let walk = walk_findings(&found);
        assert_eq!(walk.len(), 1, "{found:?}");
        let v = walk[0];
        assert!(v.bypass_filters);
        assert_eq!(v.rule_id.as_deref(), Some("eess-ts: disk walk"));
        assert!(v.message.contains("gave up after 120 directory entries"));
        assert!(
            !v.suggestion
                .as_deref()
                .unwrap_or_default()
                .contains("too large")
        );
        let named = v
            .message
            .split("Largest first, what the walk read under ")
            .nth(1)
            .and_then(|rest| rest.split_once(": "))
            .map(|(_, list)| list.split(" (").next().unwrap_or_default());
        assert_eq!(named, Some("generated-output"), "{}", v.message);
        // eess-ts's own answer for this test (the recorded case of this test, its root
        // `/tmp/eess-0359-…/repo`): the same words, every key in the same order, and the same
        // directories read before the walk gave up, in eess-ts's order (finding 5800: the fixture
        // made `apps` first, which a tmpfs lists last).
        let cases: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../conformance/cases/eess-ts/core__a-walk-that-gave-up-says-so.json"
            ))
            .unwrap(),
        )
        .unwrap();
        let case = cases["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| {
                c["tests"][0].as_str().is_some_and(|t| {
                    t.ends_with(
                        "the finding names what consumed the walk, not the size of the repository",
                    )
                })
            })
            .unwrap();
        assert_eq!(case["walkBudget"], 120);
        let recorded = &case["findings"][0];
        let root = recorded["element"].as_str().unwrap();
        assert_eq!(
            v.message.replace(v.element.as_str(), "<root>"),
            recorded["message"]
                .as_str()
                .unwrap()
                .replace(root, "<root>")
        );
        assert_eq!(v.because.as_deref(), recorded["because"].as_str());
        assert_eq!(v.suggestion.as_deref(), recorded["suggestion"].as_str());
        assert_eq!(
            (v.rule.as_str(), v.rule_id.as_deref()),
            (
                recorded["rule"].as_str().unwrap(),
                recorded["ruleId"].as_str()
            )
        );
        let keys: Vec<&str> = case["keys"]["violations"][0]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(serde_json::Value::as_str)
            .collect();
        assert_eq!(crate::shapes::WALK_EXHAUSTED, &keys[..9]);
    }

    /// `the stated remedy, applied, clears the finding`: the directory the finding names removed,
    /// the walk finishes within the same budget, and the ratchet reports `apps/legacy` again.
    #[test]
    fn the_stated_remedy_applied_clears_the_walk_finding() {
        let dir = std::env::temp_dir().join(format!("eess-ts-0359-b-{}", std::process::id()));
        let repo = dir.join("remedy");
        let tsconfig = fixture(&repo);
        let before = ratchet(&tsconfig, "test/0359", Some(120));
        assert_eq!(walk_findings(&before).len(), 1);
        assert!(
            walk_findings(&before)[0]
                .message
                .contains("generated-output")
        );
        std::fs::remove_dir_all(repo.join("generated-output")).unwrap();
        let after = ratchet(&tsconfig, "test/0359", Some(120));
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(walk_findings(&after).is_empty(), "{after:?}");
        assert!(!after.is_empty());
    }

    /// `three rules that all lost the check collapse to one report`: one finding per rule from
    /// `violations()`, each with the walk's own `ruleId`, so that the kernel's
    /// `dedupeConfigFindings` (the command line's collapse) leaves one, its count stated.
    #[test]
    fn three_rules_that_lost_the_walk_collapse_to_one_report() {
        let dir = std::env::temp_dir().join(format!("eess-ts-0359-c-{}", std::process::id()));
        let tsconfig = fixture(&dir.join("repo"));
        let raw: Vec<Violation> = ["r/one", "r/two", "r/three"]
            .iter()
            .flat_map(|id| ratchet(&tsconfig, id, Some(120)))
            .collect();
        std::fs::remove_dir_all(&dir).unwrap();
        let walk = walk_findings(&raw);
        assert_eq!(walk.len(), 3);
        assert!(
            walk.iter()
                .all(|v| v.rule_id.as_deref() == Some("eess-ts: disk walk"))
        );
        let collapsed = eess_kernel::dedupe::dedupe_config_findings(raw);
        let walk = walk_findings(&collapsed);
        assert_eq!(walk.len(), 1);
        assert!(
            walk[0]
                .message
                .split(|c: char| !c.is_ascii_digit())
                .any(|n| n == "3"),
            "{}",
            walk[0].message
        );
    }

    /// `a rule with no path glob is neither walked for nor blamed`: a ratchet that selects by
    /// name has no glob the disk decides, so a walk that would give up says nothing of it.
    #[test]
    fn a_ratchet_with_no_path_glob_is_not_blamed_for_the_walk() {
        let dir = std::env::temp_dir().join(format!("eess-ts-0359-d-{}", std::process::id()));
        let tsconfig = fixture(&dir.join("repo"));
        let project = json!({ "chain": [{ "name": "project", "from": "@nielspeter/eess-ts", "args": [tsconfig] }] });
        let plan = json!({ "chain": [
            { "name": "classes", "from": "@nielspeter/eess-ts", "args": [project] },
            { "name": "that", "args": [] },
            { "name": "haveNameMatching", "args": [{ "regex": "^NoSuchClass$", "flags": "" }] },
            { "name": "should", "args": [] },
            { "name": "notExist", "args": [] },
        ] });
        let mut registry = crate::eval::Registry::new(0);
        let rule =
            crate::eval::rule_of("test/0359-globless", &plan, &HashMap::new(), &mut registry)
                .unwrap();
        let loaded = crate::loading::load(&project, &crate::reader::Matchers::none(), "/").unwrap();
        let world = crate::rest::World::new(&loaded).with_walk_budget(1);
        let mut session = eess_kernel::session::Session::new("/");
        let found = crate::eval::evaluate(&rule, &loaded, &world, &HashMap::new(), &mut session)
            .receipt
            .violations;
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(walk_findings(&found).is_empty(), "{found:?}");
    }

    /// `diskSet(project)` walks once per project and answers every glob from that walk, as
    /// eess-ts's did (finding 5323): a folder made after the walk is not seen by the project's
    /// later globs, and is by another project's walk. The walk is held until the host gives it
    /// back, however many other projects are held meanwhile (finding 5350).
    #[test]
    fn a_project_s_disk_set_is_walked_once_and_held() {
        let dir = std::env::temp_dir().join(format!("eess-ts-5323-{}", std::process::id()));
        let tsconfig = fixture(&dir.join("repo"));
        let mut held = super::DiskSets::default();
        let first = held.hold(super::DiskSet::of(&tsconfig));
        assert_eq!(
            held.of(first, &tsconfig).classify("apps/legacy/**"),
            "holds-typescript"
        );
        for i in 0..20 {
            let _ = held
                .of(first, &tsconfig)
                .classify(&format!("generated-output/chunk{i}/**"));
        }
        std::fs::create_dir_all(dir.join("repo/apps/later")).unwrap();
        std::fs::write(dir.join("repo/apps/later/x.ts"), "export const x = 1\n").unwrap();
        assert_eq!(
            held.of(first, &tsconfig).classify("apps/later/**"),
            "absent"
        );
        assert_eq!(held.walks(), 1);
        let second = held.hold(super::DiskSet::of(&tsconfig));
        assert_ne!(first, second);
        assert_eq!(
            held.of(second, &tsconfig).classify("apps/later/**"),
            "holds-typescript"
        );
        let others: Vec<u64> = (0..20)
            .map(|_| held.hold(super::DiskSet::of(&tsconfig)))
            .collect();
        assert_eq!(held.walks(), 22);
        // Project 1 is the least recently asked, and still answers from its own walk.
        assert_eq!(
            held.of(first, &tsconfig).classify("apps/later/**"),
            "absent"
        );
        assert_eq!(held.walks(), 22);
        assert_eq!(held.held(), 22);
        // Given back, each walk goes; a number given again names no walk held before.
        for id in others.into_iter().chain([first, second]) {
            assert!(held.release(id).is_some());
        }
        assert_eq!(held.held(), 0);
        assert!(held.release(first).is_none());
        let again = held.hold(super::DiskSet::of(&tsconfig));
        assert!(again != first && again != second);
        // A number the engine did not give is walked when asked, and held by it.
        assert_eq!(
            held.of(first, &tsconfig).classify("apps/later/**"),
            "holds-typescript"
        );
        assert_eq!(held.held(), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Disk sets of an unchanged project read one walk, so a host that never gives them back holds
    /// one walk, not one each (finding 5370); a walk after the disk changed is its own, and each
    /// disk set still answers from the disk as it was at its walk.
    #[test]
    fn equal_walks_of_a_project_are_held_once() {
        let dir = std::env::temp_dir().join(format!("eess-ts-5370-{}", std::process::id()));
        let tsconfig = fixture(&dir.join("repo"));
        let other_config = dir.join("repo/apps/legacy/tsconfig.json");
        std::fs::write(&other_config, "{}").unwrap();
        let other_config = std::fs::canonicalize(other_config)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let mut held = super::DiskSets::default();
        let ids: Vec<u64> = (0..50)
            .map(|_| held.hold(super::DiskSet::of(&tsconfig)))
            .collect();
        let first = std::sync::Arc::clone(&held.held[&ids[0]].0);
        assert!(
            ids.iter()
                .all(|id| std::sync::Arc::ptr_eq(&held.held[id].0, &first))
        );
        assert_eq!(std::sync::Arc::strong_count(&first), 51);
        // Another project of the same repository is held apart, and is no project's last walk but
        // its own.
        let other = held.hold(super::DiskSet::of(&other_config));
        assert!(!std::sync::Arc::ptr_eq(&held.held[&other].0, &first));
        let after_other = held.hold(super::DiskSet::of(&tsconfig));
        assert!(std::sync::Arc::ptr_eq(&held.held[&after_other].0, &first));
        // The disk changes: the next walk is its own; the earlier disk sets answer as before.
        std::fs::create_dir_all(dir.join("repo/apps/later")).unwrap();
        std::fs::write(dir.join("repo/apps/later/x.ts"), "export const x = 1\n").unwrap();
        let changed = held.hold(super::DiskSet::of(&tsconfig));
        assert!(!std::sync::Arc::ptr_eq(&held.held[&changed].0, &first));
        assert_eq!(
            held.of(changed, &tsconfig).classify("apps/later/**"),
            "holds-typescript"
        );
        assert_eq!(
            held.of(ids[0], &tsconfig).classify("apps/later/**"),
            "absent"
        );
        let again = held.hold(super::DiskSet::of(&tsconfig));
        assert!(std::sync::Arc::ptr_eq(
            &held.held[&again].0,
            &held.held[&changed].0
        ));
        drop(first);
        // Given back, the walks go, and no project's last walk is kept for comparison.
        for id in ids.into_iter().chain([other, after_other, changed, again]) {
            assert!(held.release(id).is_some());
        }
        assert_eq!(held.held(), 0);
        assert!(held.latest.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The project of [`fixture`] with a folder named `(staff)` in it and a module that imports a
    /// file of that folder, and a folder named `(old)` beside the project, on disk alone.
    fn named_like_a_group(repo: &std::path::Path) -> String {
        let tsconfig = fixture(repo);
        std::fs::create_dir_all(repo.join("apps/api/src/(staff)")).unwrap();
        std::fs::create_dir_all(repo.join("apps/(old)")).unwrap();
        std::fs::write(repo.join("apps/(old)/gone.ts"), "export const g = 1\n").unwrap();
        std::fs::write(
            repo.join("apps/api/src/(staff)/rota.ts"),
            "export const rota = 1\n",
        )
        .unwrap();
        std::fs::write(
            repo.join("apps/api/src/home.ts"),
            "import { rota } from './(staff)/rota'\nexport const home = rota\n",
        )
        .unwrap();
        tsconfig
    }

    /// [`named_like_a_group`] in a temporary folder named for the test, which removes it.
    fn in_a_folder_of_its_own(test: &str) -> (std::path::PathBuf, String) {
        let name = format!("eess-ts-1118-{test}-{}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        let tsconfig = named_like_a_group(&dir.join("repo"));
        (dir, tsconfig)
    }

    /// One finding, which says `said`.
    #[track_caller]
    fn one_that_says(found: &[Violation], said: &str) {
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].message.contains(said), "{}", found[0].message);
    }

    /// `modules(p).that().resideInFile('src/home.ts').should().<condition>`.
    fn of_home(
        tsconfig: &str,
        condition: serde_json::Value,
        budget: Option<i64>,
    ) -> Vec<Violation> {
        let steps = json!([
            { "name": "that", "args": [] },
            { "name": "resideInFile", "args": ["src/home.ts"] },
            { "name": "should", "args": [] },
            condition,
        ]);
        modules_rule(tsconfig, steps, "test/1118", budget)
    }

    /// eess bug 1118: an import condition whose glob is written like a folder that is there, and
    /// reads its name as a group, passed over the import. Each condition that takes a glob says
    /// so, once for the glob, with the folder and the two ways to write it.
    #[test]
    fn a_condition_s_glob_that_misreads_a_folder_s_name_fails_the_rule() {
        let (dir, tsconfig) = in_a_folder_of_its_own("a");
        let glob = "src/(staff)/**";
        for condition in [
            json!({ "name": "notImportFrom", "args": [glob] }),
            json!({ "name": "notImportFromWithOptions", "args": [[glob], { "ignoreTypeImports": true }] }),
            json!({ "name": "onlyHaveTypeImportsFrom", "args": [glob] }),
            json!({ "name": "onlyImportFrom", "args": [glob] }),
            json!({ "name": "satisfy", "args": [{ "chain": [{ "name": "dependOn", "from": "@nielspeter/eess-ts", "args": [glob] }] }] }),
            json!({ "name": "onlyBeImportedVia", "args": [glob] }),
        ] {
            let found = of_home(&tsconfig, condition.clone(), None);
            assert_eq!(found.len(), 1, "{condition}: {found:?}");
            let message = &found[0].message;
            assert_eq!(found[0].element, glob, "{condition}");
            for said in [
                "A glob of this rule's import condition misses the path it is written like",
                r#""(staff)" is read as pattern syntax"#,
                r#"does not name "src/(staff)", which exists (1 path of that name is missed)"#,
                r#"write "src/\\(staff\\)/**" or "src/[(]staff[)]/**""#,
                "If the pattern is what you mean",
                super::UNSUPPRESSABLE,
            ] {
                assert!(message.contains(said), "{condition}: {message}");
            }
        }
        // Once for the text, where two conditions hold it.
        let twice = modules_rule(
            &tsconfig,
            json!([
                { "name": "that", "args": [] },
                { "name": "resideInFile", "args": ["src/home.ts"] },
                { "name": "should", "args": [] },
                { "name": "notImportFrom", "args": [glob] },
                { "name": "andShould", "args": [] },
                { "name": "onlyBeImportedVia", "args": [glob] },
            ]),
            "test/1118",
            None,
        );
        assert_eq!(twice.len(), 1, "{twice:?}");
        // Written as the finding says, the import is found; and a folder that is not there, or
        // one the glob matches as a glob, is no finding of the glob.
        for (glob, findings) in [
            ("src/\\(staff\\)/**", 1),
            ("src/[(]staff[)]/**", 1),
            ("src/(gone)/**", 0),
            ("src/legacy/**", 0),
            ("(src|lib)/nothing/**", 0),
        ] {
            let found = of_home(
                &tsconfig,
                json!({ "name": "notImportFrom", "args": [glob] }),
                None,
            );
            assert_eq!(found.len(), findings, "{glob}: {found:?}");
            let said = |v: &Violation| v.message.contains("forbidden");
            assert!(found.iter().all(said), "{glob}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A folder on disk alone, outside what the tsconfig includes, is seen by one look at the place
    /// the glob names. The disk is not walked for an import's glob, so a walk's budget, which a
    /// large repository runs out of, changes no answer (ADR-016 clauses 1 and 6).
    #[test]
    fn an_import_s_glob_looks_at_one_place_on_disk_and_never_walks_it() {
        let (dir, tsconfig) = in_a_folder_of_its_own("b");
        let project = std::path::Path::new(&tsconfig).parent().unwrap();
        std::fs::create_dir_all(project.join("(attic)")).unwrap();
        std::fs::write(project.join("(attic)/gone.ts"), "export const g = 1\n").unwrap();
        let repo = project.parent().unwrap().parent().unwrap();
        let absolute = format!("{}/apps/(old)/**", repo.display());
        for budget in [None, Some(1)] {
            let not_import = |glob: &str| {
                let condition = json!({ "name": "notImportFrom", "args": [glob] });
                of_home(&tsconfig, condition, budget)
            };
            one_that_says(
                &not_import("(attic)/**"),
                r#"does not name "(attic)", which exists. To name"#,
            );
            one_that_says(&not_import("(attic)/*.ts"), r#""(attic)", which exists"#);
            // The place is a file.
            one_that_says(&not_import("(attic)/gone\\.ts"), "which exists");
            one_that_says(&not_import(&absolute), r#"apps/(old)", which exists"#);
            // What the glob names when read as text is not there: nothing imports a folder that is
            // gone, and a rule says so.
            assert!(not_import("(attic)/legacy/**").is_empty());
            // A wildcard before the name: there is no one place to look at. No module of the
            // project is in that folder and none imports a file of it, so no import is passed
            // over; when one does, it is seen among the imports the rule examines.
            assert!(not_import("**/apps/(old)/**").is_empty());
        }
        // A selector is asked of the walk as before: what it misreads there is its dead glob's
        // cause, and where the walk gave up a rule of absence is not passed.
        let absent = |budget| ratchet_of(&tsconfig, "**/apps/(old)/**", "test/1118", budget);
        one_that_says(&absent(None), r#"does not name "apps/(old)", which exists"#);
        assert_eq!(walk_findings(&absent(Some(1))).len(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// eess bug 1131: an import is matched by its specifier too, so a glob written over an alias
    /// misreads the name in the specifier, and no path is called that. The import the rule passed
    /// over is named, with where it is.
    #[test]
    fn a_glob_that_passes_over_an_import_by_its_specifier_names_that_import() {
        let (dir, tsconfig) = in_a_folder_of_its_own("g");
        let src = std::path::Path::new(&tsconfig)
            .parent()
            .unwrap()
            .join("src");
        std::fs::write(
            &tsconfig,
            r#"{"compilerOptions":{"paths":{"@/*":["./src/*"]},"module":"esnext","moduleResolution":"bundler"},"include":["src"]}"#,
        )
        .unwrap();
        for (name, text) in [
            (
                "home.ts",
                "export const home = 1\nimport { rota } from '@/(staff)/rota'\n",
            ),
            (
                "typed.ts",
                "import type { rota } from '@/(staff)/rota'\nexport type R = typeof rota\n",
            ),
            (
                "later.ts",
                "export const later = () => import('@/(staff)/rota')\n",
            ),
            (
                "cjs.ts",
                "import rota = require('@/(staff)/rota')\nexport const r = rota\n",
            ),
        ] {
            std::fs::write(src.join(name), text).unwrap();
        }
        let over = |file: &str, condition: &serde_json::Value| {
            let steps = json!([
                { "name": "that", "args": [] },
                { "name": "resideInFile", "args": [file] },
                { "name": "should", "args": [] },
                condition,
            ]);
            modules_rule(&tsconfig, steps, "test/1131", None)
        };
        let glob = "@/(staff)/**";
        let not_import = json!({ "name": "notImportFrom", "args": [glob] });
        let typed_only = json!({ "name": "onlyHaveTypeImportsFrom", "args": [glob] });
        for condition in [
            &not_import,
            &typed_only,
            &json!({ "name": "onlyImportFrom", "args": [glob] }),
            &json!({ "name": "satisfy", "args": [{ "chain": [{ "name": "dependOn", "from": "@nielspeter/eess-ts", "args": [glob] }] }] }),
        ] {
            let found = over("src/home.ts", condition);
            for said in [
                "A glob of this rule's import condition passes over the import it is written for",
                r#""@/(staff)/**" does not name "@/(staff)/rota", which src/home.ts:2 imports (1 import of that name is missed)"#,
                r#"To name "@/(staff)", write "@/\\(staff\\)/**" or "@/[(]staff[)]/**""#,
                super::UNSUPPRESSABLE,
            ] {
                one_that_says(&found, said);
            }
        }
        one_that_says(
            &over(
                "src/home.ts",
                &json!({ "name": "notImportFrom", "args": ["@/\\(staff\\)/**"] }),
            ),
            "which matches forbidden",
        );
        // An import the condition does not read is not one it passes over.
        let no_types = json!({ "name": "notImportFromWithOptions", "args": [[glob], { "ignoreTypeImports": true }] });
        for (file, condition, passed_over) in [
            ("src/a.ts", &not_import, false),
            ("src/typed.ts", &not_import, true),
            ("src/typed.ts", &no_types, false),
            ("src/later.ts", &not_import, true),
            ("src/later.ts", &typed_only, false),
            ("src/cjs.ts", &not_import, false),
        ] {
            let found = over(file, condition);
            let said = found.iter().any(|v| v.message.contains("passes over"));
            assert_eq!(said, passed_over, "{file} {condition}: {found:?}");
        }
        // A predicate is asked of every module, so a rule of absence over it names the import too.
        let steps = json!([
            { "name": "that", "args": [] },
            { "name": "importFrom", "args": [glob] },
            { "name": "should", "args": [] },
            { "name": "satisfy", "args": [{ "chain": [{ "name": "notExist", "from": "@nielspeter/eess-ts", "args": [] }] }] },
        ]);
        let absent = modules_rule(&tsconfig, steps, "test/1131", None);
        one_that_says(
            &absent,
            "A glob of this rule's import predicate passes over the import it is written for",
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `onlyImportFrom('!src/(staff)/**')`, everything but that folder, left nothing out and passed
    /// over the import: the pattern behind the `!` is read, and the way to write it keeps the `!`.
    /// So is a name escaped in part.
    #[test]
    fn a_negated_glob_and_a_name_escaped_in_part_are_misread_too() {
        let (dir, tsconfig) = in_a_folder_of_its_own("d");
        let only = |glob: &str| {
            of_home(
                &tsconfig,
                json!({ "name": "onlyImportFrom", "args": [glob] }),
                None,
            )
        };
        let found = only("!src/(staff)/**");
        one_that_says(&found, r#"write "!src/\\(staff\\)/**" or"#);
        let escaped = only("!src/\\(staff\\)/**");
        one_that_says(&escaped, "which does not match any of");
        assert!(only("!src/(gone)/**").is_empty());
        let in_part = of_home(
            &tsconfig,
            json!({ "name": "notImportFrom", "args": ["src/(staff\\)/**"] }),
            None,
        );
        one_that_says(&in_part, r#"write "src/\\(staff\\)/**""#);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `that().importFrom('src/(staff)/**')` selected no module, so a rule of absence over it, "no
    /// module imports that folder", passed while one did; `notImportFrom` selected every module.
    #[test]
    fn a_predicate_s_glob_that_misreads_a_folder_s_name_fails_the_rule() {
        let (dir, tsconfig) = in_a_folder_of_its_own("e");
        let absent = json!({ "name": "satisfy", "args": [{ "chain": [{ "name": "notExist", "from": "@nielspeter/eess-ts", "args": [] }] }] });
        let of = |predicate: serde_json::Value, condition: &serde_json::Value| {
            let steps = json!([{ "name": "that", "args": [] }, predicate, { "name": "should", "args": [] }, condition]);
            modules_rule(&tsconfig, steps, "test/1118", None)
        };
        let import = |glob: &str| json!({ "name": "importFrom", "args": [glob] });
        // The predicate under a combinator: `satisfy(not(importFrom('src/(staff)/**')))`.
        let under = |combinator: &str, more: &[serde_json::Value]| {
            let call = |name: &str, args: serde_json::Value| json!({ "chain": [{ "name": name, "from": "@nielspeter/eess-ts", "args": args }] });
            let mut parts = vec![call("importFrom", json!(["src/(staff)/**"]))];
            parts.extend(
                more.iter()
                    .map(|glob| call("resideInFolder", json!([glob]))),
            );
            json!({ "name": "satisfy", "args": [call(combinator, json!(parts))] })
        };
        let no_legacy = json!({ "name": "notImportFrom", "args": ["src/legacy/**"] });
        for (predicate, condition) in [
            (import("src/(staff)/**"), absent.clone()),
            (
                json!({ "name": "notImportFrom", "args": ["src/(staff)/**"] }),
                no_legacy.clone(),
            ),
            (under("not", &[]), no_legacy.clone()),
            (under("and", &[json!("src/**")]), no_legacy.clone()),
            (under("or", &[json!("src/**")]), no_legacy.clone()),
        ] {
            let found = of(predicate.clone(), &condition);
            one_that_says(
                &found,
                "A glob of this rule's import predicate misses the path",
            );
        }
        assert_eq!(of(import("src/\\(staff\\)/**"), &absent).len(), 1);
        assert!(of(import("src/(gone)/**"), &absent).is_empty());
        // A rule that asserts nothing is told that first, and a query of the selection
        // (`subjects()`) is answered with it: neither is this finding.
        let project = json!({ "chain": [{ "name": "project", "from": "@nielspeter/eess-ts", "args": [tsconfig] }] });
        let that = json!([{ "name": "that", "args": [] }, import("src/(staff)/**"), { "name": "should", "args": [] }]);
        let unasserted = modules_of(&project, that.clone(), "test/1118", None);
        assert_eq!(unasserted.len(), 1, "{unasserted:?}");
        let mut steps = that.as_array().unwrap().clone();
        steps.push(json!({ "name": "notImportFrom", "args": ["src/legacy/**"] }));
        let mut query = rule_over(&project, &json!(steps), "test/1118");
        crate::eval::for_query(&mut query);
        let queried = judged(&project, query, None);
        let mut said = unasserted.iter().chain(&queried).map(|v| &v.message);
        assert!(!said.any(|message| message.contains("misses the path")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// In a workspace a path is named from the folder of the project it is in, whichever comes
    /// first; and a name the engine reads no glob of this spelling by (from the repository's root,
    /// for a project-relative one) is no path the glob is written like.
    #[test]
    fn a_glob_is_misread_by_the_names_the_engine_reads_it_by() {
        let dir = std::env::temp_dir().join(format!("eess-ts-1118-f-{}", std::process::id()));
        let repo = dir.join("repo");
        let tsconfig = named_like_a_group(&repo);
        // A project the workspace holds first, whatever the order they are written in.
        std::fs::create_dir_all(repo.join("apps/admin/src")).unwrap();
        std::fs::write(repo.join("apps/admin/src/b.ts"), "export const b = 1\n").unwrap();
        let include = r#"{"include":["src"]}"#;
        std::fs::write(repo.join("apps/admin/tsconfig.json"), include).unwrap();
        let other = tsconfig.replace("apps/api/tsconfig.json", "apps/admin/tsconfig.json");
        for order in [[&other, &tsconfig], [&tsconfig, &other]] {
            let project = json!({ "chain": [{ "name": "workspace", "from": "@nielspeter/eess-ts", "args": [order] }] });
            let steps = json!([
                { "name": "that", "args": [] },
                { "name": "resideInFile", "args": ["**/src/home.ts"] },
                { "name": "should", "args": [] },
                { "name": "notImportFrom", "args": ["src/(staff)/**"] },
            ]);
            let found = modules_of(&project, steps, "test/1118", None);
            one_that_says(&found, "misses the path");
        }
        let from_the_repository = of_home(
            &tsconfig,
            json!({ "name": "notImportFrom", "args": ["apps/api/src/(staff)/**"] }),
            None,
        );
        assert!(from_the_repository.is_empty(), "{from_the_repository:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// eess bug 1131: one glob of `or(…)` that misreads a folder's name, beside one that matches. The
    /// selection was live and left the folder's modules out in silence.
    #[test]
    fn a_misread_glob_beside_a_live_one_is_said() {
        let (dir, tsconfig) = in_a_folder_of_its_own("h");
        let over = |globs: &[&str], condition: serde_json::Value| {
            let call = |name: &str, args: serde_json::Value| json!({ "chain": [{ "name": name, "from": "@nielspeter/eess-ts", "args": args }] });
            let either: Vec<_> = globs
                .iter()
                .map(|glob| call("resideInFolder", json!([glob])))
                .collect();
            let steps = json!([
                { "name": "that", "args": [] },
                { "name": "satisfy", "args": [call("or", json!(either))] },
                { "name": "should", "args": [] },
                condition,
            ]);
            modules_rule(&tsconfig, steps, "test/1131", None)
        };
        let no_legacy = json!({ "name": "notImportFrom", "args": ["src/legacy/**"] });
        let absent = json!({ "name": "satisfy", "args": [{ "chain": [{ "name": "notExist", "from": "@nielspeter/eess-ts", "args": [] }] }] });
        let staff = "src/(staff)/**";
        for condition in [&no_legacy, &absent] {
            let found = over(&["src", staff, staff], condition.clone());
            one_that_says(&found, "A glob of this rule's selection misses the path");
            one_that_says(&found, r#"write "src/\\(staff\\)/**""#);
            assert_eq!(found[0].element, staff);
        }
        // Escaped, its modules are judged; written like nothing the project holds, it is let be, a
        // folder on disk alone and a dead `./` among them, which no escape would select by.
        assert_eq!(over(&["src", "src/\\(staff\\)/**"], absent).len(), 3);
        for other in ["src/(gone)/**", "**/apps/(old)/**", "./src/(staff)/**"] {
            let found = over(&["src", other], no_legacy.clone());
            assert!(found.is_empty(), "{other}: {found:?}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// eess bug 1126: every step that asks a folder holds for the files directly in the folder it
    /// names, before `/**`, where that level ends in a star: a selection of each subject, a condition
    /// of each, and the check that a glob is dead, which would else call the live one so.
    #[test]
    fn every_step_that_asks_a_folder_reads_the_one_its_glob_names() {
        let (dir, tsconfig) = in_a_folder_of_its_own("j");
        let http = std::path::Path::new(&tsconfig)
            .parent()
            .unwrap()
            .join("src/core/http");
        std::fs::create_dir_all(&http).unwrap();
        let text = "export class Backend {}\nexport function call() {\n  return 1\n}\n";
        std::fs::write(http.join("backend.ts"), text).unwrap();
        let project = json!({ "chain": [{ "name": "project", "from": "@nielspeter/eess-ts", "args": [tsconfig] }] });
        let of = |head: &str, steps: serde_json::Value| {
            let mut chain =
                vec![json!({ "name": head, "from": "@nielspeter/eess-ts", "args": [project] })];
            chain.extend(steps.as_array().unwrap().iter().cloned());
            let mut registry = crate::eval::Registry::new(0);
            let plan = json!({ "chain": chain });
            let rule = crate::eval::rule_of("test/1126", &plan, &HashMap::new(), &mut registry);
            judged(&project, rule.unwrap(), None)
        };
        let in_folder = |glob: &str| json!({ "name": "resideInFolder", "args": [glob] });
        let (that, should) = (
            json!({ "name": "that", "args": [] }),
            json!({ "name": "should", "args": [] }),
        );
        let absent = json!({ "name": "satisfy", "args": [{ "chain": [{ "name": "notExist", "from": "@nielspeter/eess-ts", "args": [] }] }] });
        for (head, not_there) in [
            ("modules", absent.clone()),
            ("classes", json!({ "name": "notExist", "args": [] })),
            ("functions", json!({ "name": "notExist", "args": [] })),
        ] {
            // Held for `src/core/http` alone: the folder holds a file, and no folder.
            let selected = of(
                head,
                json!([that, in_folder("src/core/*/**"), should, not_there]),
            );
            assert_eq!(selected.len(), 1, "{head}: {selected:?}");
            assert!(selected[0].file.ends_with("http/backend.ts"), "{head}");
            let of_backend =
                json!({ "name": "resideInFile", "args": ["src/core/http/backend.ts"] });
            let resides = |glob: &str| of(head, json!([that, of_backend, should, in_folder(glob)]));
            // An assertion over it is judged: the glob is live, by a file directly in the folder.
            let named = json!({ "name": "resideInFile", "args": ["src/core/**"] });
            let judged = of(
                head,
                json!([that, in_folder("src/core/h*/**"), should, named]),
            );
            assert!(judged.is_empty(), "{head}: {judged:?}");
            assert!(resides("src/core/h*/**").is_empty(), "{head}");
            assert_eq!(resides("src/core/x*/**").len(), 1, "{head}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// eess bug 1131: each `inFolder()` of a smells detector is asked by itself. One that misreads a
    /// folder's name beside a live one left that folder's files out in silence, and two were refused.
    #[test]
    fn a_misread_folder_of_a_detector_is_said() {
        let (dir, tsconfig) = in_a_folder_of_its_own("k");
        let project = json!({ "chain": [{ "name": "project", "from": "@nielspeter/eess-ts", "args": [tsconfig] }] });
        let call = json!({ "chain": [{ "name": "call", "from": "@nielspeter/eess-ts", "args": ["nothing"] }] });
        let over = |detector: &str, folders: &[&str]| {
            let mut chain = vec![
                json!({ "name": "smells", "from": "@nielspeter/eess-ts" }),
                json!({ "name": detector, "args": [project] }),
            ];
            if detector == "inconsistentSiblings" {
                chain.push(json!({ "name": "forPattern", "args": [call] }));
            }
            chain.extend(
                folders
                    .iter()
                    .map(|f| json!({ "name": "inFolder", "args": [f] })),
            );
            let mut registry = crate::eval::Registry::new(0);
            let plan = json!({ "chain": chain });
            let rule = crate::eval::rule_of("test/1131", &plan, &HashMap::new(), &mut registry);
            let rule = rule.unwrap();
            let loaded = crate::loading::load(&project, &crate::reader::Matchers::none(), "/");
            let loaded = loaded.unwrap();
            let world = crate::rest::World::new(&loaded);
            let refused = crate::eval::cannot_judge(&rule, &loaded, &world);
            (refused, judged(&project, rule, None))
        };
        for detector in ["duplicateBodies", "inconsistentSiblings"] {
            for folders in [
                &["src/*", "src/(staff)/**"][..],
                &["src/(staff)/**"],
                &["src/(gone)/**", "src/(staff)/**"],
            ] {
                let (refused, found) = over(detector, folders);
                assert_eq!(refused, None, "{detector} {folders:?}");
                one_that_says(&found, "A glob of inFolder() misses the path");
                assert_eq!(found[0].element, "src/(staff)/**");
            }
            let (_, both) = over(detector, &["src/*", "src/\\(staff\\)/**"]);
            assert!(both.iter().all(|v| !v.message.contains("misses the path")));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The disk a folder's glob is told of is read as the glob is (eess bug 1126): a folder that holds
    /// no TypeScript, named by a level that ends in a star, exists.
    #[test]
    fn a_folder_glob_names_the_folder_on_disk_too() {
        let (dir, tsconfig) = in_a_folder_of_its_own("i");
        let project = std::path::Path::new(&tsconfig).parent().unwrap();
        std::fs::create_dir_all(project.join("src/notes")).unwrap();
        std::fs::write(project.join("src/notes/a.txt"), "x\n").unwrap();
        std::fs::create_dir_all(project.join("src/empty")).unwrap();
        let of = |glob: &str| {
            let steps = json!([
                { "name": "that", "args": [] },
                { "name": "resideInFolder", "args": [glob] },
                { "name": "should", "args": [] },
                { "name": "notImportFrom", "args": ["src/legacy/**"] },
            ]);
            modules_rule(&tsconfig, steps, "test/1126", None)
        };
        for glob in ["src/n*/**", "src/e*/**"] {
            one_that_says(&of(glob), "this path exists but contains no TypeScript");
        }
        one_that_says(
            &of("src/x*/**"),
            "no file or directory matching this was found",
        );
        // A file, and no folder of that name: the glob names a file where a folder is read.
        one_that_says(&of("src/a.ts"), "this matches a FILE");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A selector's dead glob for the same reason says how to write the name, where it said to
    /// match the level with `*` (eess bug 1119), for a rule that asserts and one of absence.
    #[test]
    fn a_dead_selector_that_misreads_a_folder_s_name_says_how_to_write_it() {
        let (dir, tsconfig) = in_a_folder_of_its_own("c");
        let asserting = modules_rule(
            &tsconfig,
            json!([
                { "name": "that", "args": [] },
                { "name": "resideInFolder", "args": ["src/(staff)/**"] },
                { "name": "should", "args": [] },
                { "name": "notImportFrom", "args": ["src/legacy/**"] },
            ]),
            "test/1119",
            None,
        );
        let absent = ratchet_of(&tsconfig, "src/(staff)/**", "test/1119", None);
        let gone = ratchet_of(&tsconfig, "src/(gone)/**", "test/1119", None);
        std::fs::remove_dir_all(&dir).unwrap();
        for found in [&asserting, &absent] {
            assert_eq!(found.len(), 1, "{found:?}");
            let message = &found[0].message;
            assert!(
                message.contains("can never match anything in this project"),
                "{message}"
            );
            assert!(
                message.contains(r#"write "src/\\(staff\\)/**""#),
                "{message}"
            );
            assert!(!message.contains("match that level with"), "{message}");
        }
        assert!(gone.is_empty(), "{gone:?}");
    }
}
