//! eess-ts's glob verdicts over its own shapes: `glob-evaluator.ts` (`isDeadGlobTree`,
//! `isDeadSite`, `globSitesOf`), `glob-diagnosis.ts` (`syntacticFault`, `diagnoseGlob` without a
//! disk walk), `disk-set.ts`'s `contradictsAbsence` and the text predicates of
//! `project-relative.ts`, with `viewsFor` (`path-universe.ts`) they read, a `!` negating over all
//! the views of one path (finding 6138).
//!
//! A tree and its sites are read from eess-ts's JSON (`GlobNode`, `GlobSite`, `PathUniverse`), so
//! a site keeps every field it was written with. The rule engine's own reading of a rule's globs is
//! `vacuity.rs`, over the loaded project.
use eess_kernel::glob_syntax::{GlobTextFault, TextBase, glob_text_fault, is_anchored};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use eess_kernel::path_universe::PathGlob;

/// `GlobSite['kind']`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlobKind {
    FilePath,
    ParentDir,
    ImportTarget,
    Specifier,
    Literal,
}

impl GlobKind {
    pub fn parse(name: &str) -> Option<GlobKind> {
        match name {
            "file-path" => Some(GlobKind::FilePath),
            "parent-dir" => Some(GlobKind::ParentDir),
            "import-target" => Some(GlobKind::ImportTarget),
            "specifier" => Some(GlobKind::Specifier),
            "literal" => Some(GlobKind::Literal),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            GlobKind::FilePath => "file-path",
            GlobKind::ParentDir => "parent-dir",
            GlobKind::ImportTarget => "import-target",
            GlobKind::Specifier => "specifier",
            GlobKind::Literal => "literal",
        }
    }
}

/// One declared glob, read from a `GlobSite`: the fields the verdicts read, and the site as written.
pub struct GlobSite {
    pub glob: String,
    pub kind: GlobKind,
    /// `polarity === 'negative'`
    pub negative: bool,
    /// `base`, `'absolute'` when absent.
    pub base: TextBase,
    pub written: Value,
}

impl GlobSite {
    pub fn read(value: &Value) -> Result<GlobSite, String> {
        let glob = value["glob"].as_str().ok_or("a site with no glob")?;
        let kind = value["kind"].as_str().unwrap_or_default();
        let base = match value.get("base").and_then(Value::as_str) {
            None => TextBase::Absolute,
            Some(name) => TextBase::parse(name).ok_or_else(|| format!("a site of base {name}"))?,
        };
        Ok(GlobSite {
            glob: glob.to_string(),
            kind: GlobKind::parse(kind).ok_or_else(|| format!("a site of kind {kind:?}"))?,
            negative: value.get("polarity").and_then(Value::as_str) == Some("negative"),
            base,
            written: value.clone(),
        })
    }
}

/// A `GlobNode`'s child: a node, an opaque leaf, or a site.
pub enum GlobTree {
    Node { all: bool, children: Vec<GlobTree> },
    Opaque,
    Site(GlobSite),
}

impl GlobTree {
    /// `isGlobNode` (`'op' in value`), then `isOpaqueGlob` (`'opaque' in value`), else a site.
    pub fn read(value: &Value) -> Result<GlobTree, String> {
        let object = value
            .as_object()
            .ok_or("a tree position that is not an object")?;
        if let Some(op) = object.get("op") {
            let all = match op.as_str() {
                Some("all") => true,
                Some("any") => false,
                other => return Err(format!("a glob node of op {other:?}")),
            };
            let children = object
                .get("children")
                .and_then(Value::as_array)
                .ok_or("a glob node with no children")?
                .iter()
                .map(GlobTree::read)
                .collect::<Result<_, _>>()?;
            return Ok(GlobTree::Node { all, children });
        }
        if object.contains_key("opaque") {
            return Ok(GlobTree::Opaque);
        }
        GlobSite::read(value).map(GlobTree::Site)
    }
}

/// `PathUniverse`: every path the project holds, under each name a glob may read it by.
#[derive(Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PathUniverse {
    pub file_paths: Vec<String>,
    pub parent_dirs: Vec<String>,
    pub tsconfig_relative_file_paths: Vec<String>,
    pub tsconfig_relative_parent_dirs: Vec<String>,
    pub repo_relative_file_paths: Vec<String>,
    pub repo_relative_parent_dirs: Vec<String>,
}

impl PathUniverse {
    /// `pathUniverse(project)`: the project's files and their folders (each folder once, in the
    /// order first seen), as they are and as named from the tsconfig's folder and from the
    /// repository root above it.
    pub fn of(project: &crate::project::Project) -> PathUniverse {
        Self::of_paths(
            project.files.iter().map(|f| f.path.clone()).collect(),
            &project.config_path,
        )
    }

    /// The universe of these file paths, in a project whose tsconfig is `config_path`.
    pub fn of_paths(file_paths: Vec<String>, config_path: &str) -> PathUniverse {
        let mut parent_dirs: Vec<String> = Vec::new();
        for path in &file_paths {
            let dir = &path[..path.rfind('/').unwrap_or(0)];
            if !parent_dirs.iter().any(|d| d == dir) {
                parent_dirs.push(dir.to_string());
            }
        }
        let config = config_path.replace('\\', "/");
        let root = config.rfind('/').map_or("", |i| &config[..i]).to_string();
        let relative = |root: &str, list: &[String]| -> Vec<String> {
            list.iter()
                .map(|p| {
                    if root.is_empty() {
                        return p.clone();
                    }
                    let prefix = if root.ends_with('/') {
                        root.to_string()
                    } else {
                        format!("{root}/")
                    };
                    p.strip_prefix(&prefix).unwrap_or(p).to_string()
                })
                .collect()
        };
        let repo = repo_root_of(config_path);
        PathUniverse {
            tsconfig_relative_file_paths: relative(&root, &file_paths),
            tsconfig_relative_parent_dirs: relative(&root, &parent_dirs),
            repo_relative_file_paths: repo
                .as_deref()
                .map_or_else(Vec::new, |r| relative(r, &file_paths)),
            repo_relative_parent_dirs: repo
                .as_deref()
                .map_or_else(Vec::new, |r| relative(r, &parent_dirs)),
            file_paths,
            parent_dirs,
        }
    }
}

/// `/(?:^|\/)\.\.?\//`: a `./` or `../` segment anywhere.
fn has_relative_segment(glob: &str) -> bool {
    glob.starts_with("./")
        || glob.starts_with("../")
        || glob.contains("/./")
        || glob.contains("/../")
}

/// `isProjectRelative`: an unanchored, relative glob, the one shape eess-ts normalizes.
pub fn is_project_relative(glob: &str) -> bool {
    !has_relative_segment(glob) && !is_anchored(glob) && !glob.starts_with("*/")
}

/// `readsRepoRelativePath`: a `**/`-led glob with no relative segment.
pub fn reads_repo_relative_path(glob: &str) -> bool {
    !has_relative_segment(glob) && glob.starts_with("**/")
}

/// `rootFromTsConfigPath`: the folder of a tsconfig path, `/` for one at the top.
pub fn root_from_tsconfig_path(path: &str) -> Option<String> {
    if path.is_empty() {
        return None;
    }
    let normalized = path.replace('\\', "/");
    let last = normalized.rfind('/')?;
    Some(if last == 0 {
        "/".to_string()
    } else {
        normalized[..last].to_string()
    })
}

/// `repoRootOf`: the identity root above a tsconfig, for an absolute one.
pub fn repo_root_of(path: &str) -> Option<String> {
    let dir = root_from_tsconfig_path(path)?;
    std::path::Path::new(&dir)
        .is_absolute()
        .then(|| crate::vacuity::identity_root(std::path::Path::new(&dir)).replace('\\', "/"))
}

/// `syntacticFault(glob, kind, base)`: the kernel's text fault, narrowed to eess-ts's two.
pub fn syntactic_fault(glob: &str, kind: GlobKind, base: TextBase) -> Option<GlobTextFault> {
    glob_text_fault(glob, kind.as_str(), base)
        .filter(|fault| matches!(fault, GlobTextFault::DotSegment | GlobTextFault::Unanchored))
}

/// `isDeadSite(site, universe)`: whether one site's glob matches nothing in the project.
pub fn is_dead_site(site: &GlobSite, universe: &PathUniverse) -> Result<bool, String> {
    if site.negative {
        return Ok(false);
    }
    let Some(views) = Views::of(universe, site.kind) else {
        return Ok(false);
    };
    if syntactic_fault(&site.glob, site.kind, site.base).is_some() {
        return Ok(true);
    }
    let glob = names_glob(&site.glob, site.kind)?;
    Ok(!views.any_holds(&glob))
}

/// A path glob and the names of a path it reads (finding 6138), asked of the paths of `kind`.
fn names_glob(glob: &str, kind: GlobKind) -> Result<PathGlob, String> {
    if kind == GlobKind::ParentDir {
        PathGlob::folder(glob)
    } else {
        PathGlob::file(glob)
    }
    .map_err(|e| format!("the glob {glob:?} is not read: {e}"))
}

/// The views of a universe a path glob of one kind is matched against (`viewsFor`), path by path,
/// so a `!` negates over all the names of one path (finding 6138): the materializer writes one
/// entry per path to each, in the same order.
struct Views<'u> {
    absolute: &'u [String],
    tsconfig: &'u [String],
    repo: &'u [String],
}

impl<'u> Views<'u> {
    fn of(universe: &'u PathUniverse, kind: GlobKind) -> Option<Views<'u>> {
        let [absolute, tsconfig, repo] = match kind {
            GlobKind::FilePath => [
                &universe.file_paths,
                &universe.tsconfig_relative_file_paths,
                &universe.repo_relative_file_paths,
            ],
            GlobKind::ParentDir => [
                &universe.parent_dirs,
                &universe.tsconfig_relative_parent_dirs,
                &universe.repo_relative_parent_dirs,
            ],
            _ => return None,
        };
        Some(Views {
            absolute,
            tsconfig,
            repo,
        })
    }
    /// The root a view names its paths from, read off the first path it names otherwise than as it
    /// is: that path without its name and the `/` before it.
    fn root_of(&self, view: &'u [String]) -> Option<&'u str> {
        self.absolute.iter().zip(view).find_map(|(absolute, name)| {
            let cut = absolute.len().checked_sub(name.len() + 1)?;
            (absolute != name
                && absolute.ends_with(name.as_str())
                && absolute.as_bytes().get(cut) == Some(&b'/'))
            .then(|| absolute.get(..cut))
            .flatten()
            .map(|root| if root.is_empty() { "/" } else { root })
        })
    }
    /// Whether the glob holds for any of these paths by its views: the absolute and the
    /// tsconfig-relative ones, and the repository-relative one where the glob reads it.
    fn any_holds(&self, glob: &PathGlob) -> bool {
        let name = |list: &'u [String], at: usize| list.get(at).map(String::as_str);
        let len = self
            .absolute
            .len()
            .max(self.tsconfig.len())
            .max(self.repo.len());
        let (root, repo) = (self.root_of(self.tsconfig), self.root_of(self.repo));
        (0..len).any(|at| {
            let absolute = name(self.absolute, at).unwrap_or_default();
            // The materializer names a path outside a root, and the root itself, as it is: the
            // root is read off a path it names (finding 6139).
            let inside = |list: &'u [String], root: Option<&str>| {
                if root == Some(absolute) {
                    return Some("");
                }
                name(list, at).filter(|n| *n != absolute)
            };
            glob.holds_any(
                absolute,
                inside(self.tsconfig, root),
                inside(self.repo, repo),
            )
        })
    }
}

/// `isDeadGlobTree(node, universe)`: `all` is dead if any child is; `any` only if every child is.
pub fn is_dead_glob_tree(tree: &GlobTree, universe: &PathUniverse) -> Result<bool, String> {
    match tree {
        GlobTree::Node {
            all: true,
            children,
        } => {
            for child in children {
                if is_dead_glob_tree(child, universe)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        GlobTree::Node {
            all: false,
            children,
        } => {
            for child in children {
                if !is_dead_glob_tree(child, universe)? {
                    return Ok(false);
                }
            }
            Ok(!children.is_empty())
        }
        GlobTree::Opaque => Ok(false),
        GlobTree::Site(site) => is_dead_site(site, universe),
    }
}

/// `globSitesOf(node)`: every site of a tree in declaration order, opaque leaves skipped.
pub fn glob_sites_of(tree: &GlobTree) -> Vec<&GlobSite> {
    fn walk<'t>(tree: &'t GlobTree, out: &mut Vec<&'t GlobSite>) {
        match tree {
            GlobTree::Node { children, .. } => children.iter().for_each(|child| walk(child, out)),
            GlobTree::Site(site) => out.push(site),
            GlobTree::Opaque => {}
        }
    }
    let mut out = Vec::new();
    walk(tree, &mut out);
    out
}

/// `OnDisk`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnDisk {
    HoldsTypeScript,
    NoTypeScript,
    Absent,
    NotDetermined,
}

impl OnDisk {
    pub fn parse(name: &str) -> Option<OnDisk> {
        match name {
            "holds-typescript" => Some(OnDisk::HoldsTypeScript),
            "no-typescript" => Some(OnDisk::NoTypeScript),
            "absent" => Some(OnDisk::Absent),
            "not-determined" => Some(OnDisk::NotDetermined),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            OnDisk::HoldsTypeScript => "holds-typescript",
            OnDisk::NoTypeScript => "no-typescript",
            OnDisk::Absent => "absent",
            OnDisk::NotDetermined => "not-determined",
        }
    }
}

/// `contradictsAbsence(onDisk)`: only a path that holds TypeScript contradicts an empty selection.
pub fn contradicts_absence(on_disk: OnDisk) -> bool {
    on_disk == OnDisk::HoldsTypeScript
}

/// `GlobFault`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlobFault {
    DotSegment,
    Unanchored,
    FileNotFolder,
    NoMatch,
}

impl GlobFault {
    pub fn as_str(self) -> &'static str {
        match self {
            GlobFault::DotSegment => "dot-segment",
            GlobFault::Unanchored => "unanchored",
            GlobFault::FileNotFolder => "file-not-folder",
            GlobFault::NoMatch => "no-match",
        }
    }
}

/// `GlobDiagnosis`
pub struct GlobDiagnosis {
    pub fault: GlobFault,
    pub on_disk: Option<OnDisk>,
}

/// `diagnoseGlob(site, universe)` with no disk set: why a site already known dead matches nothing.
/// With no walk, a `no-match` is `not-determined` on disk and a file is seen only in the project.
pub fn diagnose_glob(site: &GlobSite, universe: &PathUniverse) -> Result<GlobDiagnosis, String> {
    if let Some(fault) = syntactic_fault(&site.glob, site.kind, site.base) {
        let fault = match fault {
            GlobTextFault::DotSegment => GlobFault::DotSegment,
            _ => GlobFault::Unanchored,
        };
        return Ok(GlobDiagnosis {
            fault,
            on_disk: None,
        });
    }
    // The paths of the other kind, by the names `isDeadSite` reads them by, a `!` negating over all
    // of them (finding 6140); stock read their absolute names only, so `!src/**` named a file.
    let glob = names_glob(&site.glob, GlobKind::FilePath)?;
    let other = match site.kind {
        GlobKind::ParentDir => Views::of(universe, GlobKind::FilePath),
        GlobKind::FilePath => Views::of(universe, GlobKind::ParentDir),
        _ => None,
    };
    if other.is_some_and(|views| views.any_holds(&glob)) {
        return Ok(GlobDiagnosis {
            fault: GlobFault::FileNotFolder,
            on_disk: None,
        });
    }
    Ok(GlobDiagnosis {
        fault: GlobFault::NoMatch,
        on_disk: Some(OnDisk::NotDetermined),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_all_node_with_only_an_opaque_leaf_is_alive_and_an_empty_any_is_not_dead() {
        let universe = PathUniverse::default();
        let opaque = GlobTree::read(&json!({ "op": "all", "children": [{ "opaque": true }] }));
        assert_eq!(is_dead_glob_tree(&opaque.unwrap(), &universe), Ok(false));
        let empty = GlobTree::read(&json!({ "op": "any", "children": [] }));
        assert_eq!(is_dead_glob_tree(&empty.unwrap(), &universe), Ok(false));
    }

    /// A folder glob negating the one folder every file is in names no file (finding 6140): its
    /// fault is `no-match`, where stock, reading the absolute names alone (never `src/…`), said it
    /// matched a file. One naming a file still matches it, by its name from the root.
    #[test]
    fn a_dead_negated_folder_glob_names_no_file() {
        let universe = PathUniverse::of_paths(
            vec!["/w/p/src/a.ts".to_string(), "/w/p/src/b/c.ts".to_string()],
            "/w/p/tsconfig.json",
        );
        let fault = |glob: &str| {
            let site = json!({ "glob": glob, "kind": "parent-dir", "base": "tsconfig-relative" });
            diagnose_glob(&GlobSite::read(&site).unwrap(), &universe)
                .unwrap()
                .fault
        };
        assert_eq!(fault("!src/**"), GlobFault::NoMatch);
        assert_eq!(fault("**/src/a.ts"), GlobFault::FileNotFolder);
        assert_eq!(fault("src/a.ts"), GlobFault::FileNotFolder);
    }

    /// eess bug 1126: a folder glob is not dead where a folder of the name before its `/**` holds a
    /// file, whatever that level ends in; a file's glob of the same text is asked of the file.
    #[test]
    fn a_folder_glob_is_alive_by_the_folder_it_names() {
        let universe = PathUniverse::of_paths(
            vec!["/w/p/src/core/http/a.ts".to_string()],
            "/w/p/tsconfig.json",
        );
        let dead = |glob: &str, kind: &str| {
            let site = json!({ "glob": glob, "kind": kind, "base": "tsconfig-relative" });
            is_dead_glob_tree(&GlobTree::read(&site).unwrap(), &universe)
        };
        assert_eq!(dead("src/core/*/**", "parent-dir"), Ok(false));
        assert_eq!(dead("src/core/x*/**", "parent-dir"), Ok(true));
        assert_eq!(dead("src/core/*/**", "file-path"), Ok(false));
        assert_eq!(dead("src/core/*/*/**", "parent-dir"), Ok(true));
    }

    #[test]
    fn a_tsconfig_path_names_its_folder() {
        assert_eq!(
            root_from_tsconfig_path("/tsconfig.json").as_deref(),
            Some("/")
        );
        assert_eq!(
            root_from_tsconfig_path("a\\b\\tsconfig.json").as_deref(),
            Some("a/b")
        );
        assert_eq!(root_from_tsconfig_path("tsconfig.json"), None);
        assert_eq!(repo_root_of("sub/tsconfig.json"), None);
    }
}
