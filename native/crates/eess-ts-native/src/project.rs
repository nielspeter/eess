//! A project as the loaded one would hold it: its files, in its order, each with its edges. Every
//! path its read touches is asked through the read's door ([`crate::disk`], bug 0716): this module
//! and its parts are denied any other way to the disk.
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, OnceLock};

use oxc_resolver::{ResolveOptions, ResolverGeneric};
use serde::Serialize;

use crate::disk::{Door, Reading};
use crate::reader::{self, Facts};
use crate::tsconfig::{Config, Resolution};

mod cache;
mod classic;
pub(crate) use classic::names_by_options;
pub(crate) use installed::is_installed;
mod esm;
mod exports;
mod installed;
mod type_directives;
mod typescript_first;
mod unread;
pub use unread::SOURCE_FILE_NOT_READ;
pub(crate) use unread::held_parsed;

/// One module as read: its facts, its edges, the files it leads the compiler to, each with how,
/// and why the project is refused, where something in it names a file this engine cannot follow
/// as the compiler does.
type ReadModule = (
    Facts,
    Vec<ModuleEdge>,
    Vec<(String, Follow)>,
    Option<String>,
);

/// How a file leads the compiler to another, in the order the compiler reads them
/// (`findSourceFileWorker`: `processReferencedFiles`, `processTypeReferenceDirectives`, then
/// `processImportedModules`, whose list is the static imports, then the `import()` calls and
/// types and, in a JavaScript file, the `require()` calls, in the order they are written).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Follow {
    Reference,
    TypeReference,
    Import,
    Expression,
}

/// The file a `/// <reference path>` names, as the compiler finds it
/// (`resolveTripleslashReference`, `getSourceFileFromReferenceWorker`): the path from the
/// referencing file's directory; with an extension, a file with one of the extensions the options
/// allow; without, the first of `.ts`, `.tsx`, `.d.ts` added to it that exists.
fn referenced_file(file: &str, written: &str, extensions: &[&str], door: Door) -> Option<String> {
    let written = written.replace('\\', "/");
    if written.is_empty() {
        return None;
    }
    let joined = if written.starts_with('/') {
        written
    } else {
        format!("{}/{written}", parent(file))
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in joined.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    let path = format!("/{}", parts.join("/"));
    let base = parts.last().copied().unwrap_or_default();
    if base.contains('.') {
        let allowed = extensions.iter().any(|e| path.ends_with(e));
        return (allowed && door.is_file(Path::new(&path))).then_some(path);
    }
    crate::tsconfig::with_extension(&path, door)
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ModuleEdge {
    pub kind: &'static str,
    pub specifier: String,
    pub resolved_path: Option<String>,
    /// Where its name leads, of an import that TypeScript gives no file ([`ModuleEdge::leads`]).
    #[serde(skip)]
    pub leads_to: Option<String>,
    pub line: u32,
    pub type_only: bool,
    pub erases_module_request: bool,
    pub names: Vec<String>,
    pub bound_names: Option<Vec<String>>,
    pub ordinal: u32,
    /// The other name of the module of Node's own that it names (bug 1240): `node:fs` where `fs` is written.
    #[serde(skip)]
    pub other_name: Option<&'static str>,
    /// Its name leads to no file, and is of a package that is installed ([`ModuleEdge::by_folder`]).
    #[serde(skip)]
    installed: bool,
    /// The mode stock's program resolved it in ([`Mode`]).
    #[serde(skip)]
    pub mode: Mode,
    /// The offset of its name: its place among the file's imports.
    #[serde(skip)]
    pub pos: u32,
}

impl ModuleEdge {
    /// The path its name leads to: the file TypeScript gives the import, else [`ModuleEdge::leads`]'s.
    pub fn path(&self) -> Option<&str> {
        self.resolved_path.as_deref().or(self.leads_to.as_deref())
    }
    /// Its name by the folder of the package that it leads to, `node_modules/express/index.d.ts`, whichever folder that has
    /// (bug 1281). What an import of a package with no types leads to is told by its name alone: `node_modules/<its name>`, and
    /// the folder itself for the package as a whole.
    pub(crate) fn by_folder(&self) -> Option<String> {
        use crate::package_names::{MODULES, by_folder};
        if let Some(path) = self.path() {
            return by_folder(path);
        }
        if !self.installed {
            return None;
        }
        let name = without_mark(&self.specifier);
        let whole = typescript_first::package_name(name) == name;
        let end = if whole { "/" } else { "" };
        by_folder(&format!("/{MODULES}/{name}{end}"))
    }
    /// TypeScript gives this import no file, though its name leads to one: that one is where it leads.
    fn withhold(&mut self) {
        self.leads_to = self.resolved_path.take();
    }
    /// Where the name of this import of `file` leads, whether or not a file is there: the one it was
    /// not given, else the path a relative name is, `./a.css` a stylesheet's (bug 1189). `None` for a
    /// name that is no path and leads to nothing.
    fn leads(&mut self, file: &str) {
        if self.resolved_path.is_none() && self.leads_to.is_none() {
            self.leads_to = classic::is_relative(&self.specifier).then(|| {
                let name = without_mark(&self.specifier);
                classic::normalized(&classic::joined(&parent(file), name))
            });
        }
    }
}

/// A name as a bundler reads it, where no file says whether a mark is a letter of it: up to its `?`, or to
/// a `#` in its last part (`./icons.svg#home`), for one before that is in a folder's name (`./C#/a.css`).
fn without_mark(specifier: &str) -> &str {
    let name = specifier.split('?').next().unwrap_or(specifier);
    let last = name.rfind('/').map_or(0, |at| at + 1);
    match name[last..].find('#') {
        Some(at) if at > 0 => &name[..last + at],
        _ => name,
    }
}

pub struct File {
    pub path: String,
    pub edges: Vec<ModuleEdge>,
    /// Shared by every project [`with_matchers`] makes of this file's project (finding 4377).
    pub facts: Arc<Facts>,
    /// What a rule's matchers match, where the project is one [`with_matchers`] made: then it,
    /// not `facts`, holds them, read the first time a rule asks (finding 4542).
    overlay: Option<Overlay>,
}

/// A file's [`reader::Matched`] for a rule's matchers, read from the file's text the first time
/// something asks for it: a rule reads it only for the files it looks into, most often those its
/// selection keeps (finding 4542). Every file reads it from the same text with the same matchers,
/// so when it is read does not change what it holds.
struct Overlay {
    matchers: Arc<reader::Matchers>,
    matched: OnceLock<reader::Matched>,
}

impl File {
    /// A file read whole: its facts hold what its matchers match.
    pub fn read(path: String, edges: Vec<ModuleEdge>, facts: Facts) -> File {
        File {
            path,
            edges,
            facts: Arc::new(facts),
            overlay: None,
        }
    }
    /// What the rule's matchers match in the file, where the project is one [`with_matchers`]
    /// made: read now if no one asked before.
    fn matched(&self) -> Option<&reader::Matched> {
        self.overlay.as_ref().map(|o| {
            o.matched
                .get_or_init(|| reader::matched(&self.path, &self.facts.source, &o.matchers))
        })
    }
    /// Reads what the rule's matchers match in the file now, if no one asked before: for a caller
    /// that knows which files a rule will look into and reads them in parallel first.
    pub fn read_matched(&self) {
        self.matched();
    }
    /// Whether what the rule's matchers match in the file has been read.
    #[cfg(test)]
    pub(crate) fn matched_read(&self) -> bool {
        self.overlay
            .as_ref()
            .is_some_and(|o| o.matched.get().is_some())
    }
    /// What the data matchers and eess-ts's matcher functions match in the file.
    pub fn matches(&self) -> &[reader::Match] {
        self.matched().map_or(&self.facts.matches, |m| &m.matches)
    }
    /// Where the file's comments are, as [`File::matches`] was read: for the comments a body
    /// search's root holds itself.
    pub fn comments(&self) -> &(Vec<(u32, u32)>, u32) {
        self.matched().map_or(&self.facts.comments, |m| &m.comments)
    }
    /// What the body matchers of `functions()` match in the file.
    pub fn fn_hits(&self) -> &[crate::functions::Hit] {
        self.matched().map_or(&self.facts.fn_hits, |m| &m.fn_hits)
    }
    /// The functions `functions()` selects, with their comment matchers' lines.
    pub fn functions(&self) -> &[crate::functions::FunctionFact] {
        match self.matched().and_then(|m| m.functions.as_ref()) {
            Some(functions) => functions,
            None => &self.facts.functions,
        }
    }
    /// The functions handed to calls, with their comment matchers' lines.
    pub fn callbacks(&self) -> &[crate::functions::Callback] {
        match self.matched().and_then(|m| m.callbacks.as_ref()) {
            Some(callbacks) => callbacks,
            None => &self.facts.callbacks,
        }
    }
}

pub struct Project {
    /// The first tsconfig, as it was named.
    pub config_path: String,
    pub custom_conditions: Vec<String>,
    pub maps_paths: bool,
    /// Which JavaScript files an import that resolves to one outside `node_modules` names
    /// ([`resolve`], finding 5540).
    pub takes_js: TakesJs,
    pub roots: Vec<String>,
    /// The files the project holds that none of its tsconfigs takes in (`files`, `include`): an import or
    /// a reference brought each in, from a neighbouring package or from the package's other tsconfig. A
    /// waiver in one is for the project that takes the file in to answer for (ADR-028 clause 2).
    pub brought_in: Arc<HashSet<String>>,
    pub files: Vec<File>,
    /// A project the host holds ([`crate::held`]): how its program reaches a file outside the
    /// files it selects. `None` for a project read from its tsconfig, whose program is the disk.
    pub held: Option<Arc<crate::held::Resolving>>,
    /// Which exports no other file uses, worked out the first time a rule asks
    /// ([`crate::unused::of`]).
    pub exports: OnceLock<crate::unused::Analysis>,
    /// The type packages in `node_modules` the program reads as automatic type directives, which
    /// may declare globals (finding 5858); `None` where it is not known (a project a host holds).
    pub type_packages: Option<Vec<String>>,
    /// Which of the process's reads of a disk this is ([`crate::loading::read`]'s number, never
    /// reset): two answers of one number come from one read (bug 0705). 0 for a project read for a
    /// caller that keeps no read of it, one a host holds, or none.
    pub read: u64,
    /// What the read holds, by its content ([`name_by_content`]): two reads of the same paths, texts
    /// and options have the same, however many reads apart. Every answer about the project's files
    /// names it, and the host hands out no view of another (spike 0726). Empty for a project read
    /// for a caller that keeps no read of it, one a host holds, or none.
    pub content: String,
    /// Each file's text, hashed as the views sent to a host are keyed ([`crate::host_view::text_key`]),
    /// in the order of [`Project::files`]; empty where [`Project::content`] is.
    pub text_keys: Vec<u64>,
}

impl Project {
    /// Each file's text as the read holds it, by its path.
    pub fn texts(&self) -> std::collections::HashMap<&str, &str> {
        self.files
            .iter()
            .map(|f| (f.path.as_str(), f.facts.source.as_str()))
            .collect()
    }
}

/// The files of a project that none of its tsconfigs takes in ([`Project::brought_in`]).
fn brought_in(configs: &[Config], files: &[File]) -> Arc<HashSet<String>> {
    let taken: HashSet<&String> = configs.iter().flat_map(|c| &c.files).collect();
    let paths = files.iter().map(|f| &f.path);
    Arc::new(paths.filter(|p| !taken.contains(p)).cloned().collect())
}

/// Name `project`'s read by its content: its files' paths in order, each file's text, and
/// `options`, each tsconfig's compiler options as read ([`crate::tsconfig::Config::options_key`]).
/// 0.77 ms for 133 files (spike 0726), paid once per read.
pub fn name_by_content(project: &mut Project, options: impl Iterator<Item = u64>) {
    use std::hash::{Hash, Hasher};
    project.text_keys = project
        .files
        .iter()
        .map(|f| crate::host_view::text_key(&f.facts.source))
        .collect();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    project.config_path.hash(&mut h);
    for (file, key) in project.files.iter().zip(&project.text_keys) {
        file.path.hash(&mut h);
        key.hash(&mut h);
    }
    for key in options {
        key.hash(&mut h);
    }
    project.content = format!("{:016x}", h.finish());
}

/// The resolver of a project on the disk ([`crate::disk::Disk`]).
pub type Resolver = ResolverGeneric<crate::disk::Disk>;

/// A resolver whose every read of the disk goes through `door`.
pub fn resolver_through(
    custom_conditions: &[String],
    tsconfig: Option<&str>,
    door: Door,
) -> Resolver {
    Resolver::new_with_file_system(door.disk(), resolve_options(custom_conditions, tsconfig))
}

/// Whether the resolver reads `path` as a package's manifest.
pub(crate) fn is_package_json(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name == "package.json")
}

/// A `package.json` as TypeScript's module resolution reads it, where the resolver would read it
/// otherwise (`None`: as it is). `readJson` reads text that is not JSON with TypeScript's own
/// parser, which takes comments and trailing commas, and reads what that parser refuses as `{}`
/// (the resolver refuses the package); `exports` that JavaScript reads as false (`0`, `false`,
/// `""`, `null`) are no `exports` (`packageJsonContent.exports` is tested for truth), where the
/// resolver refuses them or reads them as a map (finding 6055).
pub(crate) fn package_json_as_typescript(text: &str) -> Option<String> {
    // A byte order mark is read past by both.
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let strict = serde_json::from_str::<serde::de::IgnoredAny>(body).is_ok();
    if strict && !body.contains("\"exports\"") {
        return None;
    }
    let read = if strict {
        serde_json::from_str::<serde_json::Value>(body).ok()
    } else {
        json5::from_str::<serde_json::Value>(body).ok()
    };
    let Some(mut read) = read.filter(serde_json::Value::is_object) else {
        return Some("{}".to_string());
    };
    let falsy = read
        .as_object_mut()
        .filter(|fields| fields.contains_key("exports") && !esm::truthy(fields.get("exports")))
        .and_then(|fields| fields.shift_remove("exports"))
        .is_some();
    (falsy || !strict).then(|| read.to_string())
}

/// What [`resolver`] resolves with: also a project a host holds in memory (`crate::held`).
pub fn resolve_options(custom_conditions: &[String], tsconfig: Option<&str>) -> ResolveOptions {
    let list = |items: &[&str]| items.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
    // The loaded project resolves every specifier as a CommonJS file would, types first, after
    // any condition the tsconfig adds.
    let conditions = custom_conditions.to_vec();
    ResolveOptions {
        condition_names: conditions,
        extensions: list(&[".ts", ".tsx", ".d.ts", ".js", ".jsx", ".json"]),
        extension_alias: vec![
            (".js".into(), list(&[".ts", ".tsx", ".d.ts", ".js", ".jsx"])),
            (".jsx".into(), list(&[".tsx", ".d.ts", ".jsx"])),
            (".mjs".into(), list(&[".mts", ".d.mts", ".mjs"])),
            (".cjs".into(), list(&[".cts", ".d.cts", ".cjs"])),
        ],
        main_fields: list(&["types", "typings", "main"]),
        // The path as found: TypeScript takes the real path only of what it names an external
        // library's ([`named`], findings 6189 and 6192).
        symlinks: false,
        // The tsconfig's `paths` and `baseUrl` are the resolver's to apply.
        tsconfig: tsconfig.map(|file| {
            oxc_resolver::TsconfigDiscovery::Manual(oxc_resolver::TsconfigOptions {
                config_file: std::path::PathBuf::from(file),
                references: oxc_resolver::TsconfigReferences::Disabled,
            })
        }),
        ..ResolveOptions::default()
    }
}

fn is_declared(path: &str) -> bool {
    [".ts", ".tsx", ".mts", ".cts", ".json"]
        .iter()
        .any(|e| path.ends_with(e))
}

/// The declaration file beside a JavaScript module, which is what an importer's types come from.
fn beside(path: &str, door: Door) -> Option<String> {
    for (js, dts) in [
        (".js", ".d.ts"),
        (".mjs", ".d.mts"),
        (".cjs", ".d.cts"),
        (".jsx", ".d.ts"),
    ] {
        if let Some(stem) = path.strip_suffix(js) {
            let declaration = format!("{stem}{dts}");
            return door.exists(Path::new(&declaration)).then_some(declaration);
        }
    }
    None
}

/// The `index.d.ts` at the root of the package a JavaScript file belongs to: where the compiler
/// looks when the package names no types and its main file has none beside it.
fn root_declaration(path: &str, door: Door) -> Option<String> {
    let root = Path::new(path)
        .ancestors()
        .skip(1)
        .find(|dir| door.is_file(&dir.join("package.json")))?;
    let declaration = root.join("index.d.ts");
    door.is_file(&declaration)
        .then(|| declaration.to_string_lossy().into_owned())
}

/// Whether `found` is the declaration `specifier` names by an extension TypeScript does not know:
/// `style.d.css.ts` for `./style.css`, `data.d.json.ts` for `./data.json` (`tryAddingExtensions`,
/// whose extension `getResolutionDiagnostic` reads as arbitrary; finding 6055).
fn arbitrary_declaration(specifier: &str, found: &str) -> bool {
    let named = specifier.rsplit(['/', '\\']).next().unwrap_or(specifier);
    let file = found.rsplit('/').next().unwrap_or(found);
    named
        .rsplit_once('.')
        .is_some_and(|(stem, extension)| file == format!("{stem}.d.{extension}.ts"))
}

/// `isDeclarationFileName`: a `.d.ts`, `.d.mts` or `.d.cts` file, or a `.ts` file whose name holds
/// `.d.` (a declaration of an arbitrary extension).
pub(crate) fn is_declaration_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    [".d.ts", ".d.mts", ".d.cts"]
        .iter()
        .any(|e| name.ends_with(e))
        || (name.ends_with(".ts") && name.contains(".d."))
}

/// A `.js`, `.jsx`, `.mjs` or `.cjs` file.
pub(crate) fn is_javascript(path: &str) -> bool {
    [".js", ".jsx", ".mjs", ".cjs"]
        .iter()
        .any(|e| path.ends_with(e))
}

/// Whether the file at `path`, whose text is `text`, is a module, as TypeScript reads it
/// ([`reader::is_external_module`], finding 5790); one the parser gives up on is one, as a file that
/// cannot be read is ([`crate::disk::Door::is_module`]).
pub fn is_module_text(path: &str, text: &str) -> bool {
    let allocator = oxc_allocator::Allocator::default();
    let Ok(parsed) = reader::json::parse(&allocator, text, path) else {
        return true;
    };
    reader::is_external_module(
        path,
        &parsed.program,
        !parsed.module_record.import_metas.is_empty(),
        reader::json::source_type(path).is_javascript(),
    )
}

/// An import of a file TypeScript reads as no module names no file (finding 5790): the checker
/// gives the module specifier no symbol (`resolveExternalModule`: "is not a module"), and eess-ts's
/// edge names none (`edgesOf` reads the specifier's symbol). The program holds the file all the
/// same, so the files it reads are what they were. A file of the project is told by its facts, one
/// outside it by `outside`. This is the last a load does to its imports, so where each leads is
/// settled here too ([`ModuleEdge::leads`]), and which are of a module of Node's own, by what the nearest
/// `package.json` asks for, and which of those that lead to no file are of a package that is `installed`, for a file in a folder.
pub(crate) fn unresolve_scripts<'f>(
    files: impl IntoIterator<Item = &'f mut File>,
    outside: &dyn Fn(&str) -> bool,
    texts: Texts,
    installed: &dyn Fn(&str, &str) -> bool,
) {
    let mut found: HashMap<(String, String), bool> = HashMap::new();
    let mut asked: HashMap<String, Vec<String>> = HashMap::new();
    let mut asks_for = |file: &str, package: &str| {
        let folder = parent(file);
        let packages = asked.entry(folder).or_insert_with_key(|folder| {
            let mut above = Path::new(folder).ancestors();
            let text = above.find_map(|at| texts(&at.join("package.json").to_string_lossy()));
            crate::node_names::packages_asked_for(&text.unwrap_or_default())
        });
        packages.iter().any(|name| name == package)
    };
    let mut files: Vec<&mut File> = files.into_iter().collect();
    let modules: HashMap<String, bool> = files
        .iter()
        .map(|f| (f.path.clone(), f.facts.module))
        .collect();
    for file in &mut files {
        for edge in &mut file.edges {
            if let Some(target) = &edge.resolved_path
                && !modules
                    .get(target.as_str())
                    .copied()
                    .unwrap_or_else(|| outside(target))
            {
                edge.withhold();
            }
            edge.leads(&file.path);
            let own_file = |path: &str| !path.contains("/node_modules/");
            if !edge.path().is_some_and(own_file) {
                edge.other_name =
                    crate::node_names::other_name_beside(&edge.specifier, |package| {
                        asks_for(&file.path, package)
                    });
            }
            if edge.path().is_none() && edge.other_name.is_none() {
                let named = (parent(&file.path), edge.specifier.clone());
                // The name of the file's own package is that package's, as Node reads it, whatever is installed.
                let is_one = |(folder, name): &(String, String)| {
                    installed(folder, name)
                        && !cache::names_own_package(folder, without_mark(name), texts)
                };
                edge.installed = *found.entry(named).or_insert_with_key(is_one);
            }
        }
    }
}

/// Which files beyond TypeScript's own the program takes from an import (findings 5540, 5580):
/// with `allowJs` (else `checkJs`, `getAllowJSCompilerOption`) a `.js`, `.mjs` or `.cjs` file; with
/// `jsx` set a `.tsx` file, and a `.jsx` one with both (`processImportedModules` adds no file whose
/// resolution has a diagnostic, `getResolutionDiagnostic`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TakesJs {
    /// `allowJs`, else `checkJs`.
    pub js: bool,
    /// `jsx` is set.
    pub jsx: bool,
    /// The module resolution: under `node10` TypeScript looks for its own files and declarations
    /// everywhere before it looks for JavaScript (findings 5582 and 5681, [`typescript_first`]); under
    /// `classic` a name is only ever a file (finding 5683, [`classic`]).
    pub resolution: Resolution,
    /// `typeRoots`, each an absolute folder, where the options name them: a bare name no package
    /// declares is looked for in each (`resolveFromTypeRoot`, findings 5700 and 5717).
    pub type_roots: Option<Arc<[String]>>,
    /// A resolution's own answer, before the program decides what it takes of it: a JavaScript
    /// file it does not take, a package's declaration file that is no module. What the module
    /// resolution cache keeps ([`cache`], finding 5765).
    pub raw: bool,
    /// A default import of a CommonJS module is its whole value (`getAllowSyntheticDefaultImports`,
    /// finding 5826).
    pub synthetic_default: bool,
    /// `noLib`: no global `Object` refers to an `Object.defineProperty(exports, …)` export.
    pub no_lib: bool,
    /// `allowArbitraryExtensions`: an import takes a declaration of an extension TypeScript does
    /// not know ([`arbitrary_declaration`], finding 6055).
    pub arbitrary_extensions: bool,
    /// The library the program reads: what declares a global a module starts with (finding 5858).
    pub libraries: crate::tsconfig::Libraries,
    /// `preserveSymlinks`: a file the `node_modules` search finds is named by the path as found,
    /// not by its real path ([`named`], finding 6192).
    pub preserve_symlinks: bool,
}

impl TakesJs {
    /// Neither option: no JavaScript file, and no `.tsx` file.
    pub const NONE: TakesJs = TakesJs {
        js: false,
        jsx: false,
        resolution: Resolution::Other,
        type_roots: None,
        raw: false,
        synthetic_default: false,
        no_lib: false,
        arbitrary_extensions: false,
        libraries: crate::tsconfig::Libraries {
            target: None,
            lib: None,
        },
        preserve_symlinks: false,
    };

    /// What a tsconfig's options take.
    pub fn of(config: &Config) -> TakesJs {
        TakesJs {
            js: config.allow_js,
            jsx: config.jsx,
            resolution: config.resolution,
            type_roots: config.type_roots.as_deref().map(Arc::from),
            raw: false,
            synthetic_default: config.synthetic_default,
            no_lib: config.no_lib,
            arbitrary_extensions: config.arbitrary_extensions,
            libraries: config.libraries.clone(),
            preserve_symlinks: config.preserve_symlinks,
        }
    }

    /// These options' resolutions answered as the module resolution cache keeps them ([`raw`]).
    ///
    /// [`raw`]: TakesJs::raw
    pub fn raw(&self) -> TakesJs {
        TakesJs {
            raw: true,
            ..self.clone()
        }
    }

    /// Whether the program takes the JavaScript file at `path`, outside `node_modules`.
    fn takes(&self, path: &str) -> bool {
        let plain = [".js", ".mjs", ".cjs"].iter().any(|e| path.ends_with(e));
        let jsx = path.ends_with(".jsx");
        if self.raw {
            return plain || jsx;
        }
        (self.js && (plain || (jsx && self.jsx))) && !path.contains("/node_modules/")
    }

    /// Whether a file a host's project holds is outside TypeScript's program: a JavaScript file
    /// where the program takes none (finding 5682). The program collects none of its imports and
    /// the checker gives it no symbol, so it has no edges and its imports name no file.
    pub fn leaves_out(&self, path: &str) -> bool {
        !self.js
            && [".js", ".jsx", ".mjs", ".cjs"]
                .iter()
                .any(|e| path.ends_with(e))
    }

    /// Whether the program takes `found`, which `specifier` in `file` resolved to: a declaration
    /// of an extension TypeScript does not know ([`arbitrary_declaration`]) only with
    /// `allowArbitraryExtensions` or from a declaration file (`getResolutionDiagnostic`; the checker
    /// gives such an import no file either, `resolveExternalModule`, finding 6055); every other
    /// file, and every file a resolution's own answer names ([`raw`]).
    ///
    /// [`raw`]: TakesJs::raw
    pub fn keeps_arbitrary(&self, file: &str, specifier: &str, found: &str) -> bool {
        self.raw
            || self.arbitrary_extensions
            || is_declaration_file(file)
            || !arbitrary_declaration(specifier, found)
    }

    /// Whether an import of the file at `path` waits on `jsx`, which is not set: a `.tsx` file, or,
    /// where the program takes JavaScript, a `.jsx` one. The program adds no file for it, and the
    /// checker gives the import the file only where the program holds it otherwise
    /// (`resolveExternalModule` accepts this one diagnostic, finding 5580).
    pub fn wants_jsx(&self, path: &str) -> bool {
        !self.jsx && (path.ends_with(".tsx") || (self.js && path.ends_with(".jsx")))
    }
}

/// How TypeScript's program resolves one import (`getModeForUsageLocation`): by the import's form
/// and its file's module format ([`file_mode`], finding 5745, fixed in the native release; stock
/// 8595143's ts-morph program gives no file a format, finding 5741). Under `node16` and `nodenext`
/// an `import()` call is resolved in ES module mode ([`esm`]), `import x = require()` and a
/// JavaScript file's `require()` in CommonJS mode, and every other import in its file's mode;
/// under `bundler` a package's `exports` are read under `require` for a `require` and in a file
/// whose format is CommonJS, else under `import` (`getConditions`, finding 5748).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Mode {
    /// No mode: every import under `node10` and `classic`, and under `node16` and `nodenext` an
    /// import of a file with no module format (an extension TypeScript gives none).
    #[default]
    Plain,
    /// ES module mode (`ESNext`): an `import()` call under `node16`, `nodenext` and `bundler`, and
    /// every other import but a `require` of a file whose format is an ES module's.
    Import,
    /// CommonJS mode: `import x = require()` and a JavaScript file's `require()` under `node16`,
    /// `nodenext` and `bundler`, and every other import but an `import()` call of a file whose
    /// format is CommonJS.
    Require,
}

impl Mode {
    /// The mode of a module edge of `kind` under `resolution`, in a file whose own mode is `file`
    /// ([`file_mode`]): the one its `resolution-mode` attribute names (`written`, finding 5749),
    /// except under `classic`, which reads none; else as `getEmitSyntaxForUsageLocationWorker`
    /// reads the import's form and its file's format.
    pub fn of(kind: &str, written: Option<Mode>, resolution: Resolution, file: Mode) -> Mode {
        if let Some(written) = written
            && !matches!(resolution, Resolution::Classic { .. })
        {
            return written;
        }
        match (resolution, kind) {
            (Resolution::Node16 { .. } | Resolution::Other, "dynamic") => Mode::Import,
            (Resolution::Node16 { .. } | Resolution::Other, "require") => Mode::Require,
            (Resolution::Node16 { .. } | Resolution::Other, _) => file,
            _ => Mode::Plain,
        }
    }
}

/// A file's module format as TypeScript's program gives it (`impliedNodeFormat`,
/// `getImpliedNodeFormatForFile`, finding 5745): an `.mts`, `.mjs` or `.d.mts` file is an ES
/// module and a `.cts`, `.cjs` or `.d.cts` file CommonJS whatever its folder; a `.ts`, `.tsx`,
/// `.js`, `.jsx` or `.d.ts` file under `node16` and `nodenext`, or in a `node_modules` folder,
/// takes the `type` of the nearest `package.json` above it (`getPackageScopeForPath`: `module`, an
/// ES module; anything else, or none, CommonJS); any other file has none. `texts` reads a
/// `package.json`. With the `type` it read: what `getImpliedNodeFormatForEmitWorker` reads too.
fn implied_format(
    path: &str,
    resolution: Resolution,
    texts: Texts,
) -> Option<(bool, Option<String>)> {
    let ends = |list: &[&str]| list.iter().any(|e| path.ends_with(e));
    if ends(&[".mts", ".mjs"]) {
        return Some((true, None));
    }
    if ends(&[".cts", ".cjs"]) {
        return Some((false, None));
    }
    let lookup = matches!(resolution, Resolution::Node16 { .. }) || path.contains("/node_modules/");
    if !lookup || !ends(&[".ts", ".tsx", ".js", ".jsx"]) {
        return None;
    }
    let kind = Path::new(path).ancestors().skip(1).find_map(|folder| {
        let text = texts(&folder.join("package.json").to_string_lossy())?;
        Some(
            serde_json::from_str::<serde_json::Value>(&text)
                .ok()
                .and_then(|json| json.get("type")?.as_str().map(str::to_string)),
        )
    });
    let kind = kind.flatten();
    Some((kind.as_deref() == Some("module"), kind))
}

/// The mode an import declaration, a re-export, an import type or a JSDoc `@import` of the file at
/// `path` is resolved in (`getEmitSyntaxForUsageLocationWorker` of its format, finding 5745):
/// under `node16` and `nodenext` its format's ([`implied_format`]: an ES module's, CommonJS, or
/// none); under `bundler` CommonJS only where the file says so (`getImpliedNodeFormatForEmitWorker`
/// under an ES `module`: a `.cts` or `.cjs` file, or one whose `package.json` says `"type":
/// "commonjs"`), else an ES module's; under `node10` and `classic` none.
pub fn file_mode(path: &str, resolution: Resolution, texts: Texts) -> Mode {
    match resolution {
        Resolution::Node16 { .. } => match implied_format(path, resolution, texts) {
            Some((true, _)) => Mode::Import,
            Some((false, _)) => Mode::Require,
            None => Mode::Plain,
        },
        Resolution::Other => match implied_format(path, resolution, texts) {
            Some((false, kind))
                if kind.as_deref() == Some("commonjs")
                    || [".cts", ".cjs"].iter().any(|e| path.ends_with(e)) =>
            {
                Mode::Require
            }
            _ => Mode::Import,
        },
        Resolution::Node10 | Resolution::Classic { .. } => Mode::Plain,
    }
}

/// The conditions a package's `exports` are read under for an import in `mode`, from the ones the
/// resolver reads a project's imports under (`getConditions`, finding 5748): under `bundler`
/// `require` in place of `import` for a `require`; under `node10` the mode's own for an import a
/// `resolution-mode` attribute gives one (finding 5749); else the resolver's own (an `import()`
/// call under `node16` and `nodenext` reads its own, [`esm`]).
fn conditions_in(
    resolver_conditions: &[String],
    resolution: Resolution,
    mode: Mode,
) -> Vec<String> {
    let mut conditions = resolver_conditions.to_vec();
    let named = match (resolution, mode) {
        (Resolution::Other | Resolution::Node10, Mode::Require) => "require",
        (Resolution::Node10, Mode::Import) => "import",
        _ => return conditions,
    };
    // The mode's own condition the resolution implied comes last ([`crate::tsconfig::with_implied`]);
    // a `customConditions` that names `import` or `require` keeps it (finding 5765).
    if let Some(implied) = conditions
        .iter()
        .rposition(|c| c == "import" || c == "require")
    {
        conditions.remove(implied);
    }
    conditions.push(named.to_string());
    conditions
}

/// The text of a file of a resolver's file system: what a resolution in ES module mode reads a
/// `package.json` with ([`esm`]), as the resolver reads none it can be asked for.
pub type Texts<'t> = &'t dyn Fn(&str) -> Option<String>;

/// [`crate::judging::resolve_imported_in`] in a project's read: what it probes beside the resolver
/// goes through the read's `door`.
pub(crate) fn resolve_through<Fs: oxc_resolver::FileSystem + 'static>(
    resolver: &oxc_resolver::ResolverGeneric<Fs>,
    file: &str,
    specifier: &str,
    takes_js: &TakesJs,
    mode: Mode,
    texts: Texts,
    door: Door,
) -> Option<String> {
    let at = Asking {
        takes_js,
        mode,
        texts,
        door,
    };
    let find = |name: &str| {
        found_in(resolver, &at, file, name).map(|found| named(resolver, name, takes_js, found))
    };
    find(specifier).or_else(|| without_query(specifier).find_map(find))
}

/// What a bundler reads of a name with a query or a fragment in it: the name before the mark. TypeScript
/// follows no such import, and a rule does: `./w?worker` is code that runs, and a layer that may not import
/// `./w` may not import it so either. `./a.css?raw` leads to no source, as `./a.css` leads to none (bug 1168).
fn without_query(specifier: &str) -> impl Iterator<Item = &str> {
    ['?', '#'].into_iter().filter_map(|mark| {
        let (at, _) = specifier
            .char_indices()
            .skip(1)
            .find(|(_, letter)| *letter == mark)?;
        specifier.get(..at)
    })
}

/// The file `resolver` finds for `name` from `dir`, by the name as it is written: the one place that asks
/// it. It drops what stands behind a `?`, and behind a `#` where no file has that in its name, and says so
/// in its answer; to TypeScript both are letters of the name. What it found by dropping is no answer here:
/// [`resolve_through`] asks for the shorter name itself, so every step sees the same one (bug 1168).
#[expect(
    clippy::disallowed_methods,
    reason = "the one place the resolver is asked"
)]
pub(crate) fn as_written(
    resolver: &oxc_resolver::ResolverImpl,
    dir: &Path,
    name: &str,
) -> Result<String, oxc_resolver::ResolveError> {
    let found = resolver.resolve(dir, name)?;
    if found.query().is_some() || found.fragment().is_some() {
        return Err(oxc_resolver::ResolveError::NotFound(name.to_string()));
    }
    Ok(found.path().to_string_lossy().into_owned())
}

/// What one resolution is asked with beside its resolver, its file and its name.
#[derive(Clone, Copy)]
struct Asking<'a> {
    takes_js: &'a TakesJs,
    mode: Mode,
    texts: Texts<'a>,
    door: Door<'a>,
}

/// The name TypeScript gives the file a resolution found
/// (`createResolvedModuleWithFailedLookupLocationsHandlingSymlink`, findings 6189 and 6192): its
/// real path where a bare name found an external library's file (`isExternalLibraryImport`: a
/// path with `node_modules` in it, which every answer of the `node_modules` search is, and an
/// answer of `paths` or `baseUrl` may be), unless `preserveSymlinks`; the path as found otherwise,
/// for a relative or rooted name, and for a `#` name a package's `imports` map. A type root's
/// answer is an external library's wherever it is ([`in_type_roots`]). What `paths` or `baseUrl`
/// found outside `node_modules` is named from the tsconfig as written ([`from_tsconfig_as_written`]).
fn named<Fs: oxc_resolver::FileSystem + 'static>(
    resolver: &oxc_resolver::ResolverGeneric<Fs>,
    specifier: &str,
    takes_js: &TakesJs,
    found: String,
) -> String {
    let imports = specifier.starts_with('#')
        && !matches!(
            takes_js.resolution,
            Resolution::Node10 | Resolution::Classic { .. }
        );
    if imports || classic::is_relative_or_rooted(specifier) {
        return found;
    }
    if !found.contains("/node_modules/") {
        return from_tsconfig_as_written(resolver, found);
    }
    if takes_js.preserve_symlinks {
        return found;
    }
    classic::real(resolver, found)
}

/// `found`, under the real folder of the resolver's tsconfig, under that tsconfig's folder as
/// written instead, where the two differ. The resolver anchors `baseUrl` and `paths` at the real
/// folder of its tsconfig; TypeScript at the folder its path names (`getPathsBasePath`), so a
/// project whose tsconfig is named through a link finds them by the link's path (findings 6189
/// and 6192).
fn from_tsconfig_as_written<Fs: oxc_resolver::FileSystem + 'static>(
    resolver: &oxc_resolver::ResolverGeneric<Fs>,
    found: String,
) -> String {
    let Some(oxc_resolver::TsconfigDiscovery::Manual(options)) = &resolver.options().tsconfig
    else {
        return found;
    };
    let written = options.config_file.to_string_lossy();
    let real = classic::real(resolver, written.to_string());
    if real == written {
        return found;
    }
    let (Some(real_dir), Some(written_dir)) =
        (Path::new(&real).parent(), options.config_file.parent())
    else {
        return found;
    };
    match Path::new(&found).strip_prefix(real_dir) {
        Ok(rest) if !rest.as_os_str().is_empty() => {
            written_dir.join(rest).to_string_lossy().into_owned()
        }
        _ => found,
    }
}

/// [`resolve_imported_in`], each file by the path it was found at.
fn found_in<Fs: oxc_resolver::FileSystem + 'static>(
    resolver: &oxc_resolver::ResolverGeneric<Fs>,
    at: &Asking,
    file: &str,
    specifier: &str,
) -> Option<String> {
    let Asking {
        takes_js,
        mode,
        texts,
        door,
    } = *at;
    let dir = Path::new(file).parent()?;
    let bare = !(specifier.starts_with('.') || specifier.starts_with('/'));
    if let Some(found) = as_typescript(resolver, dir, specifier, at) {
        return taken(found?, bare, takes_js, door)
            .filter(|found| takes_js.keeps_arbitrary(file, specifier, found));
    }
    if let Some(in_mode) = in_mode(resolver, takes_js.resolution, mode) {
        return found_in(&in_mode, at, file, specifier);
    }
    if let Some(settled) = classic::of_other_extension(resolver, dir, specifier) {
        return settled.filter(|found| takes_js.keeps_arbitrary(file, specifier, found));
    }
    let any = || {
        as_written(resolver, dir, specifier)
            .ok()
            .or_else(|| past_own_name(resolver, dir, specifier, texts))
    };
    // A bare name no package declares is looked for in the type roots in the pass that takes
    // declarations (finding 5717): under `node10` before any JavaScript, under the others only
    // where the one pass found nothing at all, a package's JavaScript included.
    let node10 = takes_js.resolution == Resolution::Node10;
    let found = if node10 {
        typescript_first::node10(resolver, dir, specifier)
            .or_else(|| in_type_roots(resolver, specifier, takes_js))
            .or_else(any)
    } else {
        typescript_first::package(resolver, dir, specifier, any(), at)
    };
    let found_nothing = found.is_none();
    let direct = found.as_deref().and_then(|path| {
        if is_declared(path) {
            Some(path.to_string())
        } else {
            beside(path, door).or_else(|| bare.then(|| root_declaration(path, door)).flatten())
        }
    });
    let javascript = move || {
        found.filter(|path| {
            takes_js.takes(path) || (takes_js.wants_jsx(path) && !path.contains("/node_modules/"))
        })
    };
    if let Some(found) = direct {
        // A package whose declaration file only declares modules by name, and is no module
        // itself, gives an import no source file.
        if bare
            && !takes_js.raw
            && found.contains("/node_modules/")
            && found.ends_with(".d.ts")
            && !door.is_module(&found)
        {
            return None;
        }
        return Some(found);
    }
    if direct.is_some() {
        return direct;
    }
    let relative = specifier.starts_with('.') || specifier.starts_with('/');
    if relative || specifier.starts_with("node:") {
        return javascript();
    }
    let mangled = match specifier.strip_prefix('@') {
        Some(scoped) => scoped.replacen('/', "__", 1),
        None => specifier.to_string(),
    };
    as_written(resolver, dir, &format!("@types/{mangled}"))
        .ok()
        .and_then(|path| {
            if is_declared(&path) {
                Some(path)
            } else {
                beside(&path, door)
            }
        })
        .or_else(|| {
            (!node10 && found_nothing)
                .then(|| in_type_roots(resolver, specifier, takes_js))
                .flatten()
        })
        .or_else(javascript)
}

/// Where the package a file in `dir` is in names itself as `specifier`'s package and its `exports`
/// give the name nothing, the `node_modules` walk's answer (finding 5762): TypeScript goes on
/// (`loadModuleFromSelfNameReference` finds nothing, then `loadModuleFromNearestNodeModulesDirectory`),
/// where the resolver ends at the package's own name, as Node does. The walk is asked one folder's
/// `node_modules` at a time from the root, which no package scope names itself from.
fn past_own_name<Fs: oxc_resolver::FileSystem + 'static>(
    resolver: &oxc_resolver::ResolverGeneric<Fs>,
    dir: &Path,
    specifier: &str,
    texts: Texts,
) -> Option<String> {
    if !cache::names_own_package(&dir.to_string_lossy(), specifier, texts) {
        return None;
    }
    let root = dir.ancestors().last()?;
    dir.ancestors()
        .filter(|folder| folder.file_name().is_none_or(|n| n != "node_modules"))
        .find_map(|folder| {
            let modules = folder.join("node_modules").to_string_lossy().into_owned();
            let level = resolver.clone_with_options(ResolveOptions {
                modules: vec![modules],
                tsconfig: None,
                ..resolver.options().clone()
            });
            as_written(&level, root, specifier).ok()
        })
}

/// What TypeScript's own resolver, followed here, finds (`Some`): under `classic` (its files and
/// declarations first, then JavaScript), and for an `import()` call under `node16` and `nodenext`
/// ([`esm`]); `None` where the resolver is read instead.
fn as_typescript<Fs: oxc_resolver::FileSystem + 'static>(
    resolver: &oxc_resolver::ResolverGeneric<Fs>,
    dir: &Path,
    specifier: &str,
    at: &Asking,
) -> Option<Option<String>> {
    let roots = at.takes_js.type_roots.as_deref();
    match (at.takes_js.resolution, at.mode) {
        (Resolution::Classic { json }, _) => {
            Some(classic::resolve(resolver, dir, specifier, json, roots))
        }
        (Resolution::Node16 { json }, Mode::Import) => {
            Some(esm::resolve(resolver, dir, specifier, json, at))
        }
        _ => None,
    }
}

/// `resolver` read under the conditions of `mode` ([`conditions_in`]), where they are not its own;
/// under `node10` with no mode, reading no package's `exports` or `imports` and so no package's
/// own name (finding 5763: `nodeModuleNameResolver` gives such an import no package feature), where
/// it reads them.
fn in_mode<Fs: oxc_resolver::FileSystem + 'static>(
    resolver: &oxc_resolver::ResolverGeneric<Fs>,
    resolution: Resolution,
    mode: Mode,
) -> Option<oxc_resolver::ResolverGeneric<Fs>> {
    let options = resolver.options();
    if resolution == Resolution::Node10
        && mode == Mode::Plain
        && !(options.exports_fields.is_empty() && options.imports_fields.is_empty())
    {
        return Some(resolver.clone_with_options(ResolveOptions {
            exports_fields: Vec::new(),
            imports_fields: Vec::new(),
            ..options.clone()
        }));
    }
    let own = &options.condition_names;
    let conditions = conditions_in(own, resolution, mode);
    (conditions != *own).then(|| {
        resolver.clone_with_options(ResolveOptions {
            condition_names: conditions,
            ..options.clone()
        })
    })
}

/// What the program takes of the file a resolution found where TypeScript's own resolver is
/// followed (`classic`, an `import()` call under `node16` and `nodenext`): a JavaScript file where
/// it takes JavaScript (or one that waits on `jsx` outside `node_modules`); a package's declaration
/// file found by a bare name where it is a module.
fn taken(found: String, bare: bool, takes_js: &TakesJs, door: Door) -> Option<String> {
    let javascript = [".js", ".jsx", ".mjs", ".cjs"]
        .iter()
        .any(|e| found.ends_with(e));
    if javascript {
        (takes_js.takes(&found)
            || (takes_js.wants_jsx(&found) && !found.contains("/node_modules/")))
        .then_some(found)
    } else {
        (!(bare
            && !takes_js.raw
            && found.contains("/node_modules/")
            && found.ends_with(".d.ts")
            && !door.is_module(&found)))
        .then_some(found)
    }
}

/// `resolveFromTypeRoot` under the Node resolutions (`nodeModuleNameResolverWorker`, after
/// `loadModuleFromNearestNodeModulesDirectory` in the pass that takes declarations; finding 5717):
/// a bare name in each of `typeRoots`, as `classic` looks (finding 5700); in ES module mode as
/// [`esm`] looks. A name with a `:` is looked for nowhere. What a type root holds is an external
/// library's, named by its real path unless `preserveSymlinks` (findings 6189 and 6192).
fn in_type_roots<Fs: oxc_resolver::FileSystem + 'static>(
    resolver: &oxc_resolver::ResolverGeneric<Fs>,
    specifier: &str,
    takes_js: &TakesJs,
) -> Option<String> {
    let roots = takes_js.type_roots.as_deref()?;
    let name = specifier.replace('\\', "/");
    if classic::is_relative_or_rooted(&name) || name.contains(':') {
        return None;
    }
    let found = classic::Files::of(resolver).in_type_roots(resolver, roots, &name)?;
    Some(if takes_js.preserve_symlinks {
        found
    } else {
        classic::real(resolver, found)
    })
}

fn by_name(a: &str, b: &str) -> std::cmp::Ordering {
    // The loaded project sorts a directory's entries with a locale comparer. For the names in a
    // source tree that is: letters without regard to case first, then upper case before lower.
    let key = |s: &str| s.to_lowercase();
    key(a).cmp(&key(b)).then_with(|| a.cmp(b))
}

fn parent(dir: &str) -> String {
    match dir.rfind('/') {
        Some(0) | None => "/".to_string(),
        Some(i) => dir[..i].to_string(),
    }
}

fn depth(dir: &str) -> usize {
    dir.split('/').filter(|p| !p.is_empty()).count()
}

/// What enters the loaded project's directory cache, in the order it does.
enum Step {
    File(String),
    /// A directory registered for itself: one the tsconfig's include walk visited.
    Directory(String),
}

/// The files in the order the loaded project yields them: its directory cache, replayed.
fn in_project_order(added: &[Step]) -> Vec<String> {
    let mut dirs: HashSet<String> = HashSet::new();
    let mut orphans: Vec<String> = Vec::new();
    let mut child_dirs: HashMap<String, Vec<String>> = HashMap::new();
    let mut files_in: HashMap<String, Vec<String>> = HashMap::new();
    fn insert_sorted(list: &mut Vec<String>, item: &str) {
        if list.iter().any(|x| x == item) {
            return;
        }
        let base = |p: &str| p.rsplit('/').next().unwrap_or_default().to_string();
        let position = list
            .iter()
            .position(|x| by_name(&base(x), &base(item)).is_ge());
        list.insert(position.unwrap_or(list.len()), item.to_string());
    }
    fn add_directory(
        dir: &str,
        dirs: &mut HashSet<String>,
        orphans: &mut Vec<String>,
        child_dirs: &mut HashMap<String, Vec<String>>,
    ) {
        let up = parent(dir);
        orphans.retain(|o| parent(o) == *o || parent(o) != dir);
        if up != dir {
            insert_sorted(child_dirs.entry(up.clone()).or_default(), dir);
        }
        if !dirs.contains(&up) && !orphans.iter().any(|o| o == dir) {
            orphans.push(dir.to_string());
        }
        dirs.insert(dir.to_string());
        for orphan in orphans.clone() {
            if orphan != dir && orphan.starts_with(&format!("{}/", dir.trim_end_matches('/'))) {
                fill_parents(&orphan, dirs, orphans, child_dirs);
            }
        }
    }
    fn fill_parents(
        start: &str,
        dirs: &mut HashSet<String>,
        orphans: &mut Vec<String>,
        child_dirs: &mut HashMap<String, Vec<String>>,
    ) {
        let mut passed: Vec<String> = Vec::new();
        let mut dir = start.to_string();
        let mut up = parent(&dir);
        while dir != up {
            dir = up;
            up = parent(&dir);
            if dirs.contains(&dir) {
                for each in passed.clone() {
                    add_directory(&each, dirs, orphans, child_dirs);
                }
                break;
            }
            passed.insert(0, dir.clone());
        }
    }
    for step in added {
        let dir = match step {
            Step::File(file) => parent(file),
            Step::Directory(dir) => dir.clone(),
        };
        if !dirs.contains(&dir) {
            fill_parents(&dir, &mut dirs, &mut orphans, &mut child_dirs);
            add_directory(&dir, &mut dirs, &mut orphans, &mut child_dirs);
        }
        if let Step::File(file) = step {
            insert_sorted(files_in.entry(dir).or_default(), file);
        }
    }
    let mut levels: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for orphan in &orphans {
        levels
            .entry(depth(orphan))
            .or_default()
            .push(orphan.clone());
    }
    let mut ordered = Vec::new();
    while let Some((&level, _)) = levels.iter().next() {
        let mut index = 0;
        while let Some(dir) = levels.get(&level).and_then(|l| l.get(index)).cloned() {
            index += 1;
            ordered.extend(files_in.get(&dir).cloned().unwrap_or_default());
            for child in child_dirs.get(&dir).cloned().unwrap_or_default() {
                levels.entry(depth(&child)).or_default().push(child);
            }
        }
        levels.remove(&level);
    }
    ordered
}

/// `project`, a project read with no matcher, as [`load`] reads it for `matchers`: the same files,
/// edges and facts, shared, each file read again only for what the matchers match, from the text
/// the project read (finding 4377), and only when a rule first asks for it ([`File::read_matched`]):
/// a rule over one folder reads no other folder's files again (finding 4542). A rule with a matcher
/// read the whole project again before 4377, and every file of it again before 4542.
pub fn with_matchers(project: &Project, matchers: reader::Matchers) -> Project {
    let matchers = Arc::new(matchers);
    Project {
        config_path: project.config_path.clone(),
        custom_conditions: project.custom_conditions.clone(),
        maps_paths: project.maps_paths,
        takes_js: project.takes_js.clone(),
        roots: project.roots.clone(),
        brought_in: Arc::clone(&project.brought_in),
        held: project.held.clone(),
        exports: OnceLock::new(),
        type_packages: project.type_packages.clone(),
        read: project.read,
        content: project.content.clone(),
        text_keys: project.text_keys.clone(),
        files: project
            .files
            .iter()
            .map(|file| File {
                path: file.path.clone(),
                edges: file.edges.clone(),
                facts: Arc::clone(&file.facts),
                overlay: Some(Overlay {
                    matchers: Arc::clone(&matchers),
                    matched: OnceLock::new(),
                }),
            })
            .collect(),
    }
}

/// The project `configs` name, read with the first one's options: a list of none is refused by
/// each caller before it gets here (finding 5021). A project that holds a form this engine cannot
/// follow as the compiler does is refused by name: a type reference it cannot look up, a JSDoc
/// comment of a JavaScript file that names a file the program would add (finding 3850); so is one
/// that holds a source file that cannot be read ([`unread`], bug 0910).
pub fn load(
    configs: &[Config],
    per_root_options: bool,
    matchers: &reader::Matchers,
) -> Result<Project, String> {
    #[expect(
        clippy::disallowed_methods,
        reason = "a project read for a caller that keeps no read of it; one kept is read through its read's door"
    )]
    let reading = Reading::new();
    load_through(configs, per_root_options, matchers, reading.door())
}

/// [`load`], every path the read touches asked through `door` ([`crate::disk`], bug 0716).
pub fn load_through(
    configs: &[Config],
    per_root_options: bool,
    matchers: &reader::Matchers,
    door: Door,
) -> Result<Project, String> {
    let primary = &configs[0];
    // The resolver is handed the tsconfig only where it has aliases to apply: a tsconfig it
    // cannot load whole (a base that is not installed) would fail every resolution.
    let resolver = resolver_through(
        &primary.custom_conditions,
        primary.maps_paths.then_some(primary.path.as_str()),
        door,
    );
    let listed_elsewhere: HashSet<&String> = configs[1..].iter().flat_map(|c| &c.files).collect();
    let mut follows: HashSet<String> = primary.files.iter().cloned().collect();
    let mut files: HashMap<String, File> = HashMap::new();
    let mut dependencies: HashMap<String, Vec<String>> = HashMap::new();
    // Per file, the files its reference directives lead to, read before its imports.
    let mut before: HashMap<String, Vec<String>> = HashMap::new();
    let verbatim_for = |file: &str| verbatim_of(configs, per_root_options, file);

    let (automatic, automatic_files) = automatic_of(primary, door)?;
    follows.extend(automatic_files.iter().cloned());
    let mut given_up = unread::GivenUp::new();
    let mut frontier = first_read(configs, &automatic_files);
    let mut seen_frontier: HashSet<String> = frontier.iter().cloned().collect();
    while !frontier.is_empty() {
        let read: Vec<Result<ReadModule, unread::Unread>> = crate::pool::map(&frontier, |path| {
            read_module(path, matchers, &resolver, configs, verbatim_for(path), door)
        });
        let mut next: Vec<String> = Vec::new();
        for (facts, edges, followed, refused) in
            unread::all_read(read, configs, door, &mut given_up)?
        {
            if let Some(why) = refused {
                return Err(why);
            }
            let path = facts.file.clone();
            if follows.contains(&path) {
                let mut followed = followed;
                followed.sort_by_key(|(_, kind)| *kind);
                before.insert(path.clone(), referenced(&followed));
                let ordered: Vec<String> = followed.into_iter().map(|(p, _)| p).collect();
                for dependency in &ordered {
                    if files.contains_key(dependency)
                        || listed_elsewhere.contains(dependency)
                        || seen_frontier.contains(dependency)
                    {
                        continue;
                    }
                    follows.insert(dependency.clone());
                    seen_frontier.insert(dependency.clone());
                    next.push(dependency.clone());
                }
                dependencies.insert(path.clone(), ordered);
            }
            files.insert(path.clone(), File::read(path, edges, facts));
        }
        frontier = next;
    }
    unread::all_parsed(&given_up, configs)?;
    through_cache(
        configs,
        &automatic,
        &before,
        &mut files,
        &mut dependencies,
        door,
    );
    if primary.no_resolve {
        unresolve_unheld(&automatic, &mut files);
    }
    let takes_js = TakesJs::of(primary);
    unresolve_unheld_jsx(&takes_js, &mut files);
    unresolve_scripts(
        files.values_mut(),
        &|path| door.is_module(path),
        &|path| door.text(path),
        &|folder, name| is_installed(&resolver, folder, name),
    );
    let ordered = in_project_order(&added_order(
        configs,
        &automatic_files,
        &dependencies,
        &files,
    ));
    let files: Vec<File> = ordered
        .into_iter()
        .filter_map(|path| files.remove(&path))
        .collect();
    Ok(Project {
        config_path: primary.path.clone(),
        custom_conditions: primary.custom_conditions.clone(),
        maps_paths: primary.maps_paths,
        takes_js,
        roots: configs.iter().map(|c| c.root.clone()).collect(),
        brought_in: brought_in(configs, &files),
        files,
        held: None,
        exports: OnceLock::new(),
        type_packages: Some(type_packages_of(&automatic)),
        read: 0,
        content: String::new(),
        text_keys: Vec::new(),
    })
}

/// Those of the automatic type directives' files that are a package's, in `node_modules`.
fn type_packages_of(automatic: &[String]) -> Vec<String> {
    let of_a_package = |file: &&String| file.contains("/node_modules/");
    automatic.iter().filter(of_a_package).cloned().collect()
}

/// The files the reading of a project starts from, each once: those its tsconfigs take in, then those of its
/// type packages.
fn first_read(configs: &[Config], automatic_files: &[String]) -> Vec<String> {
    let mut seen: HashSet<&String> = HashSet::new();
    let files = configs.iter().flat_map(|c| &c.files).chain(automatic_files);
    files.filter(|file| seen.insert(file)).cloned().collect()
}

/// The type packages the program reads after the root files (automatic type directives, which
/// `noResolve` does not stop), and those of them outside `node_modules`, which are files of the
/// project.
fn automatic_of(primary: &Config, door: Door) -> Result<(Vec<String>, Vec<String>), String> {
    let automatic = type_directives::automatic(primary, door)
        .map_err(|why| format!("{}: {why}", primary.path))?;
    let files = automatic
        .iter()
        .filter(|file| !file.contains("/node_modules/"))
        .cloned()
        .collect();
    Ok((automatic, files))
}

/// The files of the automatic type directives a program of `config` reads
/// ([`type_directives::automatic`]): a project a host holds over the disk (finding 5910).
pub(crate) fn automatic_type_files(config: &Config) -> Result<Vec<String>, String> {
    #[expect(
        clippy::disallowed_methods,
        reason = "a project the host holds over the disk, whose type packages are read for it once"
    )]
    let reading = Reading::new();
    type_directives::automatic(config, reading.door())
}

/// Whether `file`'s imports keep their module request as written (`verbatimModuleSyntax`): its
/// own tsconfig's option where each root reads its own (`per_root_options`), else the first's.
fn verbatim_of(configs: &[Config], per_root_options: bool, file: &str) -> bool {
    let owner = if per_root_options {
        configs
            .iter()
            .filter(|c| file.starts_with(&format!("{}/", c.root)))
            .max_by_key(|c| c.root.len())
    } else {
        None
    };
    owner.unwrap_or(&configs[0]).verbatim_module_syntax
}

/// The files a file's reference directives lead to, of what it leads the compiler to (in order):
/// read before its imports are resolved.
fn referenced(followed: &[(String, Follow)]) -> Vec<String> {
    followed
        .iter()
        .filter(|(_, kind)| *kind < Follow::Import)
        .map(|(p, _)| p.clone())
        .collect()
}

/// One file read for the project: its facts, its module edges (each resolved, and whether the
/// compiler erases its request), and what the compiler reads after it, in its order: the files
/// its reference directives name, then its imports, then the modules it names in expressions. A
/// file that cannot be read is an error, and [`unread`] says what it makes of the project.
fn read_module(
    path: &str,
    matchers: &reader::Matchers,
    resolver: &Resolver,
    configs: &[Config],
    verbatim: bool,
    door: Door,
) -> Result<ReadModule, unread::Unread> {
    let primary = &configs[0];
    let source = door
        .source_text(Path::new(path))
        .map_err(|error| unread::Unread::new(path, error))?;
    let mut facts = unread::whole(reader::read_held(path, source, matchers), configs)?;
    let texts = |path: &str| door.text(path);
    facts.edges.sort_by_key(|e| e.pos);
    let mut followed: Vec<(String, Follow)> = Vec::new();
    let mut refused = None;
    let takes_js = TakesJs::of(primary);
    // The file's module format (finding 5745): its imports' mode, and its type directives'.
    let file = file_mode(path, takes_js.resolution, &texts);
    if !primary.no_resolve {
        followed.extend(
            facts
                .references
                .iter()
                .filter_map(|written| {
                    referenced_file(path, written, &primary.reference_extensions, door)
                })
                .filter(|target| !target.contains("/node_modules/"))
                .map(|target| (target, Follow::Reference)),
        );
        for (name, mode) in &facts.type_references {
            // A directive with no `resolution-mode` takes its file's format
            // (`getModeForFileReference`).
            let mode = mode
                .as_deref()
                .or((file == Mode::Import).then_some("import"));
            match type_directives::referenced(primary, path, name, mode, door) {
                Ok(Some(target)) if !target.contains("/node_modules/") => {
                    followed.push((target, Follow::TypeReference));
                }
                Ok(_) => {}
                Err(why) => refused = refused.or(Some(format!("{path}: {why}"))),
            }
        }
    }
    let edges = module_edges(
        std::mem::take(&mut facts.edges),
        verbatim,
        takes_js.resolution,
        file,
        &|specifier, mode| {
            resolve_through(resolver, path, specifier, &takes_js, mode, &texts, door)
        },
    );
    if !primary.no_resolve {
        let tags = jsdoc_targets(&facts, file, &|specifier, mode| {
            resolve_through(resolver, path, specifier, &takes_js, mode, &texts, door)
        });
        followed.extend(edge_follows(path, &edges, &tags, &takes_js));
    }
    Ok((facts, edges, followed, refused))
}

/// Whether the program reads the file `edge` resolves to after its importer's imports: one outside
/// `node_modules` that waits on no `jsx` (and none with `noResolve`).
fn follows_edge(edge: &ModuleEdge, takes_js: &TakesJs) -> bool {
    edge.resolved_path
        .as_deref()
        .is_some_and(|target| !target.contains("/node_modules/") && !takes_js.wants_jsx(target))
}

/// The files a module's edges lead the compiler to, each with how ([`Follow`]), in its order.
/// The files a JavaScript file's JSDoc `@import` tags name (finding 5777), each with the offset
/// of its name, resolved as an import declaration is, where the program follows them.
fn jsdoc_targets(
    facts: &Facts,
    file: Mode,
    resolve: &dyn Fn(&str, Mode) -> Option<String>,
) -> Vec<(u32, String)> {
    facts
        .jsdoc_imports
        .iter()
        .filter_map(|(specifier, pos)| Some((*pos, resolve(specifier, file)?)))
        .collect()
}

fn edge_follows(
    path: &str,
    edges: &[ModuleEdge],
    tags: &[(u32, String)],
    takes_js: &TakesJs,
) -> Vec<(String, Follow)> {
    let javascript =
        oxc_span::SourceType::from_path(path).is_ok_and(oxc_span::SourceType::is_javascript);
    let mut followed: Vec<(Follow, u32, String)> = edges
        .iter()
        .filter(|edge| follows_edge(edge, takes_js))
        .filter_map(|edge| {
            // A `require()` call (only a JavaScript file's is read) is read with the `import()`
            // calls (`forEachDynamicImportOrRequireCall`), and so is a JSDoc comment's import
            // type and `@import` tag, in the order they are written (finding 5777).
            let kind = if edge.kind == "dynamic"
                || edge.kind == "type-expression"
                || (javascript && edge.kind == "require")
            {
                Follow::Expression
            } else {
                Follow::Import
            };
            Some((kind, edge.pos, edge.resolved_path.clone()?))
        })
        .collect();
    followed.extend(
        tags.iter()
            .filter(|(_, target)| !target.contains("/node_modules/") && !takes_js.wants_jsx(target))
            .map(|(pos, target)| (Follow::Expression, *pos, target.clone())),
    );
    followed.sort_by_key(|(kind, pos, _)| (*kind, *pos));
    followed
        .into_iter()
        .map(|(kind, _, target)| (target, kind))
        .collect()
}

/// The edges of a file the program reaches outside the project's (a package's declaration file, a
/// file of a held project the caller's list leaves out), each resolved by `resolve` as the program
/// resolves it: what the module resolution cache replays (finding 5794).
pub(crate) fn edges_of(
    path: &str,
    text: String,
    resolution: Resolution,
    texts: Texts,
    resolve: &dyn Fn(&str, Mode) -> Option<String>,
) -> Vec<ModuleEdge> {
    let mut edges = reader::edges_only(path, text);
    edges.sort_by_key(|e| e.pos);
    let file = file_mode(path, resolution, texts);
    module_edges(edges, false, resolution, file, resolve)
}

/// [`through_cache`] for a project a host holds (finding 5746): its program's roots are the files of
/// the caller's ts-morph project in the order they were made (`order`, finding 5794), else the
/// files it selects in the order it sent them; `texts` reads a `package.json` the host sent, and
/// `outside` the edges of a file the program reaches that the project does not select.
pub(crate) fn held_through_cache<Fs: oxc_resolver::FileSystem + 'static>(
    files: &mut Vec<File>,
    order: &[String],
    takes_js: &TakesJs,
    conditions: &[String],
    texts: Texts,
    resolver: &oxc_resolver::ResolverGeneric<Fs>,
    outside: &dyn Fn(&str) -> Option<Vec<ModuleEdge>>,
) {
    let raw_takes = takes_js.raw();
    let raw = |file: &str, edge: &ModuleEdge| {
        #[expect(
            clippy::disallowed_methods,
            reason = "judgement time, outside any project's read: the held project's file system answers from its texts, and from the disk for a project over the disk"
        )]
        crate::judging::resolve_imported_in(
            resolver,
            file,
            &edge.specifier,
            &raw_takes,
            edge.mode,
            texts,
        )
    };
    let selected: Vec<String> = files.iter().map(|f| f.path.clone()).collect();
    let roots: &[String] = if order.is_empty() { &selected } else { order };
    let mut held: HashMap<String, File> = files.drain(..).map(|f| (f.path.clone(), f)).collect();
    let program = cache::Program {
        roots,
        before: &HashMap::new(),
        follows: &|_, edge| edge.resolved_path.is_some(),
        resolution: takes_js.resolution,
        conditions,
        texts,
        real: &|_| None,
        raw: &raw,
        takes: &|specifier, found| {
            #[expect(
                clippy::disallowed_methods,
                reason = "judgement time, outside any project's read: whether a package's file is a module is read from the disk, kept by the file's stamp (bug 0721)"
            )]
            let door = crate::disk::plain();
            takes_answer(takes_js, specifier, found, door)
        },
        package: outside,
    };
    cache::replay(&mut held, &program);
    files.extend(selected.iter().filter_map(|path| held.remove(path)));
}

/// Whether the program takes `found`, a resolution's answer for `specifier` as the cache keeps it
/// ([`TakesJs::raw`]): a JavaScript file only where it takes JavaScript, a package's declaration
/// file only where it is a module.
fn takes_answer(takes_js: &TakesJs, specifier: &str, found: &str, door: Door) -> bool {
    let javascript = [".js", ".jsx", ".mjs", ".cjs"]
        .iter()
        .any(|e| found.ends_with(e));
    if javascript {
        return takes_js.takes(found)
            || (takes_js.wants_jsx(found) && !found.contains("/node_modules/"));
    }
    let bare = !(specifier.starts_with('.') || specifier.starts_with('/'));
    !(bare
        && found.contains("/node_modules/")
        && found.ends_with(".d.ts")
        && !door.is_module(found))
}

/// The answers the program's module resolution cache gives a project's imports where they differ
/// from each one's own ([`cache`], finding 5746), replayed in the program's order: the first
/// tsconfig's files, the automatic type directives' files, then the other tsconfigs' files, and
/// the package declaration files each reaches, read from the disk (finding 5794). The files whose
/// answers change lead the compiler on by them.
fn through_cache(
    configs: &[Config],
    automatic: &[String],
    before: &HashMap<String, Vec<String>>,
    files: &mut HashMap<String, File>,
    dependencies: &mut HashMap<String, Vec<String>>,
    door: Door,
) {
    let primary = &configs[0];
    if primary.no_resolve {
        return;
    }
    let takes_js = TakesJs::of(primary);
    let roots: Vec<String> = primary
        .files
        .iter()
        .chain(automatic)
        .chain(configs[1..].iter().flat_map(|c| &c.files))
        .cloned()
        .collect();
    let real = |folder: &str| {
        door.canonicalize(Path::new(folder))
            .ok()
            .map(|p| p.to_string_lossy().into_owned())
    };
    let texts = |path: &str| door.text(path);
    let resolver = resolver_through(
        &primary.custom_conditions,
        primary.maps_paths.then_some(primary.path.as_str()),
        door,
    );
    let raw = takes_js.raw();
    let package = |path: &str| {
        let text = door.source_text(Path::new(path)).ok()?;
        Some(edges_of(
            path,
            text,
            primary.resolution,
            &texts,
            &|specifier, mode| {
                resolve_through(&resolver, path, specifier, &takes_js, mode, &texts, door)
            },
        ))
    };
    let program = cache::Program {
        package: &package,
        roots: &roots,
        before,
        follows: &|_, edge| follows_edge(edge, &takes_js),
        resolution: primary.resolution,
        conditions: &primary.custom_conditions,
        texts: &texts,
        real: &real,
        raw: &|file, edge| {
            resolve_through(
                &resolver,
                file,
                &edge.specifier,
                &raw,
                edge.mode,
                &texts,
                door,
            )
        },
        takes: &|specifier, found| takes_answer(&takes_js, specifier, found, door),
    };
    for path in cache::replay(files, &program) {
        let Some(file) = files.get(&path) else {
            continue;
        };
        let mode = file_mode(&path, takes_js.resolution, &texts);
        let tags = jsdoc_targets(&file.facts, mode, &|specifier, mode| {
            resolve_through(&resolver, &path, specifier, &takes_js, mode, &texts, door)
        });
        let mut followed = edge_follows(&path, &file.edges, &tags, &takes_js);
        followed.sort_by_key(|(_, kind)| *kind);
        let mut ordered = before.get(&path).cloned().unwrap_or_default();
        ordered.extend(followed.into_iter().map(|(p, _)| p));
        dependencies.insert(path, ordered);
    }
}

/// The reader's edges become the module's, moved: a loaded project's facts keep none of their own
/// (the api project's 1,140 files: 1.9 MB, finding 4611). Each is resolved (`resolve`, given its
/// specifier and its [`Mode`] under `resolution`, which may change what it finds), numbered
/// among the file's edges of its kind and specifier, and told whether the compiler erases its
/// module request (`verbatim`: `verbatimModuleSyntax`).
pub(crate) fn module_edges(
    read: Vec<reader::Edge>,
    verbatim: bool,
    resolution: Resolution,
    file: Mode,
    resolve: &dyn Fn(&str, Mode) -> Option<String>,
) -> Vec<ModuleEdge> {
    let mut counters: HashMap<String, u32> = HashMap::new();
    read.into_iter()
        .map(|edge| {
            let mode = Mode::of(edge.kind, edge.written_mode, resolution, file);
            let resolved_path = resolve(&edge.specifier, mode);
            let counter = counters
                .entry(format!("{}::{}", edge.kind, edge.specifier))
                .or_insert(0);
            let ordinal = *counter;
            *counter += 1;
            let declaration_form = edge.kind == "import" || edge.kind == "reexport";
            ModuleEdge {
                kind: edge.kind,
                specifier: edge.specifier,
                resolved_path,
                leads_to: None,
                other_name: None,
                installed: false,
                line: edge.line,
                type_only: edge.type_only,
                erases_module_request: edge.type_only
                    && (!verbatim || !declaration_form || edge.decl_type_only),
                names: edge.names,
                bound_names: match edge.kind {
                    "import" => Some(edge.bound.unwrap_or_default()),
                    "reexport" => edge.bound,
                    _ => None,
                },
                ordinal,
                mode,
                pos: edge.pos,
            }
        })
        .collect()
}

/// With `noResolve` the compiler still resolves each specifier but adds no file for it
/// (`processImportedModules`: `shouldAddFile` needs `!noResolve`), and the checker gives a
/// specifier the file only when the program holds it (`resolveExternalModule`,
/// `host.getSourceFile`): a file the tsconfigs list, or a file of a type package the program reads
/// without an import (`automatic`: the automatic type directives, which `noResolve` does not stop).
fn unresolve_unheld(automatic: &[String], files: &mut HashMap<String, File>) {
    let held: HashSet<String> = files.keys().cloned().collect();
    for file in files.values_mut() {
        for edge in &mut file.edges {
            if let Some(target) = &edge.resolved_path
                && !held.contains(target)
                && !automatic.contains(target)
            {
                edge.withhold();
            }
        }
    }
}

/// An import of a file that waits on `jsx` ([`TakesJs::wants_jsx`]) adds no file, and the checker
/// gives it the file only where the program holds it otherwise (`resolveExternalModule`,
/// `host.getSourceFile`): a file the tsconfigs list, or one another file of the program reaches
/// (finding 5580).
fn unresolve_unheld_jsx(takes_js: &TakesJs, files: &mut HashMap<String, File>) {
    if takes_js.jsx {
        return;
    }
    let held: HashSet<String> = files.keys().cloned().collect();
    for file in files.values_mut() {
        for edge in &mut file.edges {
            if let Some(target) = &edge.resolved_path
                && takes_js.wants_jsx(target)
                && !held.contains(target)
            {
                edge.withhold();
            }
        }
    }
}

/// Why a held project with a relative type root is refused: the compiler looks for a bare name no
/// package declares in each type root (`resolveFromTypeRoot`, under every module resolution), a
/// relative one from the host's current folder, which the host does not send (findings 5700 and
/// 5717).
pub const RELATIVE_TYPE_ROOT: &str = "a relative type root: the compiler looks for a module name in each type root, a relative one from the host's current folder, which is not sent (finding 5700; under the Node resolutions finding 5717)";

/// The order the files entered the loaded project: the first tsconfig's files, the directories
/// its include walk visited, then what the compiler reads from each root file, then the files of
/// the automatic type directives and what it reads from them, then the other tsconfigs' files and
/// directories.
fn added_order(
    configs: &[Config],
    automatic: &[String],
    dependencies: &HashMap<String, Vec<String>>,
    files: &HashMap<String, File>,
) -> Vec<Step> {
    let primary = &configs[0];
    let mut added: Vec<Step> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for file in &primary.files {
        if files.contains_key(file) && seen.insert(file.clone()) {
            added.push(Step::File(file.clone()));
        }
    }
    // After a tsconfig's files, the directories its include walk visited.
    added.extend(primary.directories.iter().cloned().map(Step::Directory));
    // The compiler reads each root file and everything it imports before the next root file, and
    // it reads an imported root file's own imports at that moment: a file enters the project
    // the first time that walk reaches it.
    fn visit(
        file: &str,
        dependencies: &HashMap<String, Vec<String>>,
        files: &HashMap<String, File>,
        seen: &mut HashSet<String>,
        walked: &mut HashSet<String>,
        added: &mut Vec<Step>,
    ) {
        if !walked.insert(file.to_string()) {
            return;
        }
        let Some(list) = dependencies.get(file) else {
            return;
        };
        for dependency in list {
            if !files.contains_key(dependency) {
                continue;
            }
            if seen.insert(dependency.clone()) {
                added.push(Step::File(dependency.clone()));
            }
            visit(dependency, dependencies, files, seen, walked, added);
        }
    }
    let mut walked: HashSet<String> = HashSet::new();
    for file in &primary.files {
        visit(
            file,
            dependencies,
            files,
            &mut seen,
            &mut walked,
            &mut added,
        );
    }
    for file in automatic {
        if files.contains_key(file) && seen.insert(file.clone()) {
            added.push(Step::File(file.clone()));
        }
        visit(
            file,
            dependencies,
            files,
            &mut seen,
            &mut walked,
            &mut added,
        );
    }
    for config in &configs[1..] {
        for file in &config.files {
            if files.contains_key(file) && seen.insert(file.clone()) {
                added.push(Step::File(file.clone()));
            }
        }
        added.extend(config.directories.iter().cloned().map(Step::Directory));
    }
    added
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_package_json_is_read_as_typescript_reads_it() {
        // JSON whose `exports` are true, or that has none, is the resolver's as it is
        assert_eq!(package_json_as_typescript(r#"{ "types": "a.d.ts" }"#), None);
        let mapped = r#"{ "exports": { "import": "./a.js", "require": "./b.js" } }"#;
        assert_eq!(package_json_as_typescript(mapped), None);
        assert_eq!(
            package_json_as_typescript("\u{feff}{ \"main\": \"m\" }"),
            None
        );
        // `exports` JavaScript reads as false are none; the other fields keep their order
        for falsy in ["0", "false", r#""""#, "null"] {
            let text = format!(r#"{{ "types": "z.d.ts", "exports": {falsy}, "main": "m" }}"#);
            assert_eq!(
                package_json_as_typescript(&text).as_deref(),
                Some(r#"{"types":"z.d.ts","main":"m"}"#)
            );
        }
        // comments and a trailing comma, after a byte order mark; text that is no JSON is `{}`
        let commented = "\u{feff}{\n  // a comment\n  \"types\": \"c.d.ts\",\n}\n";
        assert_eq!(
            package_json_as_typescript(commented).as_deref(),
            Some(r#"{"types":"c.d.ts"}"#)
        );
        assert_eq!(
            package_json_as_typescript("{ not json").as_deref(),
            Some("{}")
        );
    }

    #[test]
    fn a_declaration_of_an_arbitrary_extension_is_told_from_one_with_an_extension_added() {
        assert!(arbitrary_declaration("./style.css", "/p/style.d.css.ts"));
        assert!(arbitrary_declaration("../d/data.json", "/d/data.d.json.ts"));
        assert!(!arbitrary_declaration("./style.css", "/p/style.css.d.ts"));
        assert!(!arbitrary_declaration("./x.d.css", "/p/x.d.css.ts"));
        assert!(!arbitrary_declaration("./a", "/p/a.d.ts"));
        assert!(is_declaration_file("/p/a.d.ts"));
        assert!(is_declaration_file("/p/style.d.css.ts"));
        assert!(!is_declaration_file("/p/a.ts"));
    }

    /// A module found through a link is named as TypeScript names it (findings 6189 and 6192): a
    /// relative or rooted name, and what `paths` and `baseUrl` find, by the path as written; what the
    /// `node_modules` search or a type root finds by its real path, or, with `preserveSymlinks`, by
    /// the path as found. The fixtures and the names are TypeScript's `resolveModuleName` as eess-ts
    /// 8595143 runs it (`proto/conformance/record/ts-resolve-links.mjs`). Before the fix every
    /// answer was the real path: `./b` from a project named through a link named `real/src/b.ts`.
    #[cfg(unix)]
    #[test]
    fn a_module_is_named_through_a_link_as_typescript_names_it() {
        let recorded: serde_json::Value = serde_json::from_str(include_str!(
            "../../../conformance/cases/ts-resolve/module-links.json"
        ))
        .unwrap();
        for fixture in recorded["fixtures"].as_array().unwrap() {
            let name = format!(
                "{}-{}",
                fixture["name"].as_str().unwrap(),
                fixture["preserveSymlinks"]
            );
            let dir =
                std::env::temp_dir().join(format!("eess-ts-6189-{name}-{}", std::process::id()));
            // The folder of `path` made, `path` under the fixture's folder.
            let made = |path: &str| {
                let at = dir.join(path);
                std::fs::create_dir_all(at.parent().unwrap()).unwrap();
                at
            };
            for (path, text) in fixture["files"].as_object().unwrap() {
                std::fs::write(made(path), text.as_str().unwrap()).unwrap();
            }
            for (path, target) in fixture["links"].as_object().unwrap() {
                std::os::unix::fs::symlink(target.as_str().unwrap(), made(path)).unwrap();
            }
            let dir = std::fs::canonicalize(&dir).unwrap();
            let root = dir.to_string_lossy().into_owned();
            let config =
                crate::tsconfig::read(&format!("{root}/{}", fixture["tsconfig"].as_str().unwrap()))
                    .unwrap();
            let resolver = crate::judging::resolver(
                &config.custom_conditions,
                config.maps_paths.then_some(config.path.as_str()),
            );
            let takes_js = TakesJs::of(&config);
            for resolution in fixture["resolutions"].as_array().unwrap() {
                let file = format!("{root}/{}", resolution["file"].as_str().unwrap());
                let specifier = resolution["specifier"].as_str().unwrap();
                let texts = |path: &str| crate::disk::plain().text(path);
                let mode = file_mode(&file, takes_js.resolution, &texts);
                let found = crate::judging::resolve_imported_in(
                    &resolver, &file, specifier, &takes_js, mode, &texts,
                );
                assert_eq!(
                    found.map(|p| p.replace(&root, "<root>")).as_deref(),
                    resolution["resolvedFileName"].as_str(),
                    "{name}: {specifier}"
                );
            }
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }
}
