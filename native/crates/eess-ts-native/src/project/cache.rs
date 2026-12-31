//! TypeScript's module resolution cache where it changes an answer (finding 5746).
//!
//! The program resolves every file's imports through one `moduleResolutionCache`
//! (`createModuleResolutionCache`, a new one per program: ts-morph's host resolves no name itself).
//! A bare name's answer is kept for the importer's folder and, in its non-relative name cache, for
//! every folder from there up to the one the importer and the answer share (`set` of
//! `createPerModuleNameCache`; to the root where there is none); the walk of a later resolution of
//! the same name in the same mode through the `node_modules` folders reads that cache in each
//! folder before the folder's `node_modules` (`loadModuleFromNearestNodeModulesDirectoryWorker`,
//! `tryFindNonRelativeModuleNameInCache`). An answer found by that walk is what the walk finds from
//! every folder it covers, so the cache changes no answer, but for one found by the package's own
//! name (`loadModuleFromSelfNameReference`, before the walk): it is kept for folders of another
//! package nested in that package, whose files then resolve the outer package's own name, and so
//! does every answer taken from it. Which file resolves first decides, so the resolutions are
//! replayed in the program's order.
//!
//! Measured against stock eess 8595143: the cache key a resolution is kept under is its mode
//! (`resolutionMode`: none for an import or re-export under `node16` and `nodenext`), and the one a
//! walk reads is the mode its conditions imply (CommonJS for those): such an import reads what a
//! `require` kept, never what it keeps itself.
use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde_json::Value;

use super::{File, Mode, ModuleEdge};
use crate::tsconfig::Resolution;

/// A cache key: a resolution mode as TypeScript numbers it (`CommonJS` 1, `ESNext` 99), or none.
type Key = Option<u8>;

/// The key a resolution in `mode` is kept under (`resolutionMode`).
fn kept_under(mode: Mode) -> Key {
    match mode {
        Mode::Plain => None,
        Mode::Import => Some(99),
        Mode::Require => Some(1),
    }
}

/// The key a walk in `mode` reads (`loadModuleFromNearestNodeModulesDirectoryWorker`): none where
/// the resolution reads no package feature (`node10` with no mode), `ESNext` in ES module mode or
/// where its conditions name `import`, else `CommonJS`.
fn read_under(mode: Mode, resolution: Resolution, conditions: &[String]) -> Key {
    match (resolution, mode) {
        (Resolution::Node10, Mode::Plain) => None,
        (Resolution::Node16 { .. }, Mode::Import) => Some(99),
        _ => {
            let named = super::conditions_in(conditions, resolution, mode);
            Some(if named.iter().any(|c| c == "import") {
                99
            } else {
                1
            })
        }
    }
}

/// How the program reaches its files and what it reads them with.
pub(crate) struct Program<'a> {
    /// The files the program starts from, in its order.
    pub roots: &'a [String],
    /// Per file, the files its reference directives lead to: read before its imports are
    /// resolved (`findSourceFileWorker`).
    pub before: &'a HashMap<String, Vec<String>>,
    /// Whether the program reads the file an edge resolves to after its importer's imports.
    pub follows: &'a dyn Fn(&str, &ModuleEdge) -> bool,
    pub resolution: Resolution,
    /// The conditions the project's imports with no mode are read under.
    pub conditions: &'a [String],
    /// The text of a file, for a `package.json`.
    pub texts: super::Texts<'a>,
    /// The real path of a folder, where it is a link.
    pub real: &'a dyn Fn(&str) -> Option<String>,
    /// A file's edge's answer as the cache keeps it, before the program decides what it takes of
    /// it (a JavaScript file it does not take, finding 5765), where its own answer is none.
    pub raw: &'a dyn Fn(&str, &ModuleEdge) -> Option<String>,
    /// Whether the program takes an answer for a specifier (its edge's answer, else none).
    pub takes: &'a dyn Fn(&str, &str) -> bool,
    /// The edges of a file the program reaches outside the project's files (a package's
    /// declaration file), each resolved as the program resolves it: the program resolves its
    /// imports in its order too (finding 5794).
    pub package: &'a dyn Fn(&str) -> Option<Vec<ModuleEdge>>,
}

/// Whether `path` is a package's declaration file: one the program holds from `node_modules`.
fn is_package_declaration(path: &str) -> bool {
    path.contains("/node_modules/")
        && [".d.ts", ".d.mts", ".d.cts"]
            .iter()
            .any(|e| path.ends_with(e))
}

/// The answers `files`' bare imports get through the cache, where they differ from each one's own:
/// the paths of the files whose edges changed.
pub(crate) fn replay(files: &mut HashMap<String, File>, program: &Program) -> HashSet<String> {
    if matches!(program.resolution, Resolution::Classic { .. }) {
        return HashSet::new();
    }
    let mut scopes = Scopes::new(program.texts);
    let named = self_named(files, &mut scopes, program);
    if named.is_empty() {
        return HashSet::new();
    }
    let mut replay = Replay {
        program,
        scopes,
        named,
        seen: HashSet::new(),
        folders: HashMap::new(),
        names: HashMap::new(),
        changed: HashSet::new(),
    };
    for root in program.roots {
        replay.visit(files, root);
    }
    replay.changed
}

/// The names some file of `files` resolves by its own package's name: only they can be answered
/// differently through the cache.
fn self_named(
    files: &HashMap<String, File>,
    scopes: &mut Scopes,
    program: &Program,
) -> HashSet<String> {
    let mut named = HashSet::new();
    for file in files.values() {
        let dir = parent(&file.path);
        for edge in &file.edges {
            if is_bare(&edge.specifier)
                && !named.contains(&edge.specifier)
                && scopes.self_names(&dir, &edge.specifier)
                && (edge.resolved_path.is_some() || (program.raw)(&file.path, edge).is_some())
            {
                named.insert(edge.specifier.clone());
            }
        }
    }
    named
}

/// Whether `name`, imported from a file in `dir`, names the package `dir` is in, whose `exports`
/// are then read first (`loadModuleFromSelfNameReference`).
pub(super) fn names_own_package(dir: &str, name: &str, texts: super::Texts) -> bool {
    is_bare(name) && Scopes::new(texts).self_names(dir, name)
}

/// A name the walk through `node_modules` may resolve: not relative, not rooted, not `#…`, not a
/// URL.
pub(super) fn is_bare(name: &str) -> bool {
    !(name.starts_with('.') || name.starts_with('/') || name.starts_with('#') || name.contains(':'))
}

fn parent(path: &str) -> String {
    super::parent(path)
}

/// The `package.json` scope of each folder (`getPackageScopeForPath`).
struct Scopes<'a> {
    texts: super::Texts<'a>,
    /// Per folder, its scope's `package.json`, where it has one.
    of: HashMap<String, Option<std::rc::Rc<Value>>>,
}

impl<'a> Scopes<'a> {
    fn new(texts: super::Texts<'a>) -> Scopes<'a> {
        Scopes {
            texts,
            of: HashMap::new(),
        }
    }
    fn scope(&mut self, dir: &str) -> Option<std::rc::Rc<Value>> {
        if let Some(known) = self.of.get(dir) {
            return known.clone();
        }
        let own = (self.texts)(&format!("{}/package.json", dir.trim_end_matches('/')));
        let found = match own {
            // One that is not JSON reads as `{}`.
            Some(text) => Some(std::rc::Rc::new(
                serde_json::from_str::<Value>(&text)
                    .unwrap_or_else(|_| Value::Object(serde_json::Map::new())),
            )),
            None if dir == "/" || dir.is_empty() => None,
            None => self.scope(&parent(dir)),
        };
        self.of.insert(dir.to_string(), found.clone());
        found
    }
    /// Whether `name` from a file in `dir` names `dir`'s own package with its `exports`
    /// (`loadModuleFromSelfNameReference`).
    fn self_names(&mut self, dir: &str, name: &str) -> bool {
        let Some(scope) = self.scope(dir) else {
            return false;
        };
        if !super::esm::truthy(scope.get("exports")) {
            return false;
        }
        let Some(own) = scope.get("name").and_then(Value::as_str) else {
            return false;
        };
        let parts: Vec<&str> = name.split('/').collect();
        let own: Vec<&str> = own.split('/').collect();
        own.len() <= parts.len() && own.iter().zip(&parts).all(|(a, b)| a == b)
    }
}

/// The program's resolutions replayed in its order.
struct Replay<'p, 'a> {
    program: &'p Program<'a>,
    scopes: Scopes<'a>,
    /// The names that can be answered through the cache ([`self_named`]).
    named: HashSet<String>,
    seen: HashSet<String>,
    /// The answer for a name in a mode from a folder (`getFromDirectoryCache`).
    folders: HashMap<(String, String, Key), Option<String>>,
    /// The non-relative name cache: per name and key, the answer kept for each folder.
    names: HashMap<(String, Key), HashMap<String, Option<String>>>,
    changed: HashSet<String>,
}

impl Replay<'_, '_> {
    /// `findSourceFileWorker`: the files a file's references lead to, then its imports resolved,
    /// then the files they lead to.
    fn visit(&mut self, files: &mut HashMap<String, File>, path: &str) {
        if !files.contains_key(path) {
            self.visit_outside(files, path);
            return;
        }
        if !self.seen.insert(path.to_string()) {
            return;
        }
        for before in self.program.before.get(path).cloned().unwrap_or_default() {
            self.visit(files, &before);
        }
        let dir = parent(path);
        let mut next: Vec<String> = Vec::new();
        if let Some(file) = files.get_mut(path) {
            let mut changed = false;
            for edge in &mut file.edges {
                if self.named.contains(&edge.specifier) {
                    let answer = self.resolve(path, &dir, edge);
                    if answer != edge.resolved_path {
                        edge.resolved_path = answer;
                        changed = true;
                    }
                }
            }
            if changed {
                self.changed.insert(path.to_string());
            }
            let follows = self.program.follows;
            next.extend(
                file.edges
                    .iter()
                    .filter(|edge| {
                        follows(path, edge)
                            || edge
                                .resolved_path
                                .as_deref()
                                .is_some_and(is_package_declaration)
                    })
                    .filter_map(|edge| edge.resolved_path.clone()),
            );
        }
        for target in next {
            self.visit(files, &target);
        }
    }

    /// [`Replay::visit`] of a file the program reaches outside the project's files (finding 5794): a
    /// package's declaration file, or a root of a held project the caller's list leaves out. Its
    /// imports are resolved through the cache in the program's order, which keeps their answers
    /// for the folders up from it, then the files they lead to.
    fn visit_outside(&mut self, files: &mut HashMap<String, File>, path: &str) {
        if !self.seen.insert(path.to_string()) {
            return;
        }
        let Some(mut edges) = (self.program.package)(path) else {
            return;
        };
        let dir = parent(path);
        let mut next = Vec::new();
        for edge in &mut edges {
            if self.named.contains(&edge.specifier) {
                edge.resolved_path = self.resolve(path, &dir, edge);
            }
            if let Some(target) = &edge.resolved_path
                && (is_package_declaration(target) || (self.program.follows)(path, edge))
            {
                next.push(target.clone());
            }
        }
        for target in next {
            self.visit(files, &target);
        }
    }

    /// `resolveModuleName` of `edge`'s name from `dir` (the folder of `path`), through the cache:
    /// what the program takes of the answer the cache keeps.
    fn resolve(&mut self, path: &str, dir: &str, edge: &ModuleEdge) -> Option<String> {
        let answer = self.kept_answer(path, dir, edge);
        answer.filter(|found| (self.program.takes)(&edge.specifier, found))
    }

    /// The answer the cache keeps for `edge`'s name from `dir`: one the program takes no file
    /// from included (finding 5765).
    fn kept_answer(&mut self, path: &str, dir: &str, edge: &ModuleEdge) -> Option<String> {
        let kept = kept_under(edge.mode);
        let folder_key = (dir.to_string(), edge.specifier.clone(), kept);
        if let Some(answer) = self.folders.get(&folder_key) {
            return answer.clone();
        }
        let own = edge
            .resolved_path
            .clone()
            .or_else(|| (self.program.raw)(path, edge));
        // An answer by the package's own name reads no cache; one the name finds nothing for goes
        // on to the walk.
        let by_own_name = own.is_some() && self.scopes.self_names(dir, &edge.specifier);
        let answer = if by_own_name {
            own
        } else {
            let read = read_under(edge.mode, self.program.resolution, self.program.conditions);
            self.walked(dir, &edge.specifier, read, own)
        };
        self.folders.insert(folder_key, answer.clone());
        self.keep(dir, &edge.specifier, kept, answer.as_deref());
        answer
    }

    /// The walk from `dir` up: the answer kept for the first folder that has one, unless the
    /// resolution's own answer (`own`) is a package's file in a `node_modules` it reaches first.
    fn walked(&self, dir: &str, name: &str, read: Key, own: Option<String>) -> Option<String> {
        let Some(kept) = self.names.get(&(name.to_string(), read)) else {
            return own;
        };
        let mut folder = dir.to_string();
        loop {
            let is_modules = Path::new(&folder)
                .file_name()
                .is_some_and(|n| n == "node_modules");
            if !is_modules {
                if let Some(answer) = kept.get(&folder) {
                    return answer.clone();
                }
                if own
                    .as_deref()
                    .is_some_and(|found| self.found_in(&folder, name, found))
                {
                    return own;
                }
            }
            let up = parent(&folder);
            if up == folder {
                return own;
            }
            folder = up;
        }
    }

    /// Whether `found` is a declaration of `name`'s package (or its `@types` package) in
    /// `folder`'s `node_modules`, where the walk finds it: by its path or the package folder's
    /// real path, or, where it names no folder of the package at all (a file a link leads out
    /// of the package, finding 5765), by the package folder being there.
    fn found_in(&self, folder: &str, name: &str, found: &str) -> bool {
        let modules = format!("{}/node_modules", folder.trim_end_matches('/'));
        let segments = if name.starts_with('@') { 2 } else { 1 };
        let package: String = name.split('/').take(segments).collect::<Vec<_>>().join("/");
        let types = format!("@types/{}", super::classic::mangled(&package));
        [package, types].iter().any(|package| {
            let dir = format!("{modules}/{package}");
            let real = (self.program.real)(&dir);
            found.starts_with(&format!("{dir}/"))
                || real.as_ref().is_some_and(|real| {
                    found.starts_with(&format!("{real}/"))
                        || !found.contains(&format!("/node_modules/{package}/"))
                })
        })
    }

    /// `set` of the non-relative name cache: the answer for `dir` and each folder up to the one
    /// `dir` and the answer share (the root where there is no answer), stopping at one that has an
    /// answer already.
    fn keep(&mut self, dir: &str, name: &str, key: Key, answer: Option<&str>) {
        let kept = self.names.entry((name.to_string(), key)).or_default();
        if kept.contains_key(dir) {
            return;
        }
        kept.insert(dir.to_string(), answer.map(str::to_string));
        let shared = answer.and_then(|answer| common_prefix(dir, answer));
        let mut current = dir.to_string();
        while Some(current.as_str()) != shared.as_deref() {
            let up = parent(&current);
            if up == current || kept.contains_key(&up) {
                break;
            }
            kept.insert(up.clone(), answer.map(str::to_string));
            current = up;
        }
    }
}

/// `getCommonPrefix` of a folder and a resolved file: the folder itself where the file is in it,
/// else the deepest folder both are in (`None` where that is only the root).
fn common_prefix(directory: &str, resolution: &str) -> Option<String> {
    let folder = parent(resolution);
    let (a, b) = (directory.as_bytes(), folder.as_bytes());
    let same = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    if same == a.len() && (b.len() == same || b.get(same) == Some(&b'/')) {
        return Some(directory.to_string());
    }
    // The root's length: `/`.
    if same < 1 {
        return None;
    }
    let separator = directory[..same].rfind('/')?;
    Some(directory[..separator.max(1)].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A package in a folder's `node_modules` whose file is a link out of it is found there, as
    /// TypeScript's walk finds it (finding 5765): by the package folder being there, where the
    /// answer names no folder of the package. Before, it was read as not found there, and the
    /// walk went on to a folder above it that kept another answer.
    #[test]
    fn a_package_file_a_link_leads_out_of_is_found_in_its_folder() {
        let real = |dir: &str| (dir == "/p/esm/node_modules/selfpkg").then(|| dir.to_string());
        let program = Program {
            roots: &[],
            before: &HashMap::new(),
            follows: &|_, _| false,
            resolution: Resolution::Other,
            conditions: &[],
            texts: &|_| None,
            real: &real,
            raw: &|_, _| None,
            takes: &|_, _| true,
            package: &|_| None,
        };
        let replay = Replay {
            program: &program,
            scopes: Scopes::new(&|_| None),
            named: HashSet::new(),
            seen: HashSet::new(),
            folders: HashMap::new(),
            names: HashMap::new(),
            changed: HashSet::new(),
        };
        assert!(replay.found_in("/p/esm", "selfpkg/x", "/shared/x.d.ts"));
        assert!(replay.found_in("/p/esm", "selfpkg/x", "/p/esm/node_modules/selfpkg/x.d.ts"));
        assert!(!replay.found_in("/p", "selfpkg/x", "/shared/x.d.ts"));
        assert!(!replay.found_in("/p/esm", "selfpkg/x", "/q/node_modules/selfpkg/x.d.ts"));
    }

    #[test]
    fn the_common_prefix_is_typescripts() {
        assert_eq!(
            common_prefix("/w/p/src", "/w/p/lib/x.ts").as_deref(),
            Some("/w/p")
        );
        assert_eq!(
            common_prefix("/w/p/src", "/w/p/src/x.ts").as_deref(),
            Some("/w/p/src")
        );
        assert_eq!(
            common_prefix("/w/p/src", "/w/p/src/a/x.ts").as_deref(),
            Some("/w/p/src")
        );
        assert_eq!(common_prefix("/w/p", "/v/x.ts").as_deref(), Some("/"));
    }
}
