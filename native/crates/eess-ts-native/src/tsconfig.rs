//! Read a tsconfig and list the files it names, the way the TypeScript compiler does. Every path
//! the read touches is asked through its door ([`crate::disk`], bug 0716).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use regress::Regex;
use serde_json::Value;

use crate::disk::{Door, Reading};

/// A tsconfig as read: its files, folders and the options the project's read takes from it. A shared
/// project is reused while its read's fingerprint holds, which covers the tsconfigs it read (bug
/// 0716), not by comparing these.
pub struct Config {
    pub path: String,
    /// The directory the tsconfig sits in: a project root.
    pub root: String,
    pub files: Vec<String>,
    /// How many of `files` the tsconfig's own `files` names: the first ones, before those its
    /// include walk found.
    pub listed: usize,
    /// The directories the include walk visited that an include spec covers, in walk order:
    /// ts-morph registers each of them after the files, whether or not it holds a file.
    pub directories: Vec<String>,
    pub verbatim_module_syntax: bool,
    /// `customConditions`: extra names a package's `exports` may be keyed on.
    pub custom_conditions: Vec<String>,
    /// Whether the tsconfig maps specifiers itself, with `paths` or `baseUrl`, or reads a relative
    /// one under its `rootDirs` (`tryLoadModuleUsingRootDirs`, finding 6055).
    pub maps_paths: bool,
    /// `noResolve`: the compiler adds no file an import names, so the project holds what the tsconfig lists and nothing more.
    pub no_resolve: bool,
    /// `typeRoots`, each made absolute from the tsconfig that wrote it: where the program looks
    /// for type packages (`None`: `node_modules/@types` of the tsconfig's folder and each folder
    /// above it).
    pub type_roots: Option<Vec<String>>,
    /// `types`: the type packages the program reads without a directive naming them (`None`:
    /// every package folder of the type roots).
    pub types: Option<Vec<String>>,
    /// `preserveSymlinks`: a resolved file keeps the path it was found by.
    pub preserve_symlinks: bool,
    /// Whether the module resolution is `node16` or `nodenext`, written or implied by `module`:
    /// then a type reference directive with `resolution-mode="import"` is resolved in ES module
    /// mode.
    pub node_resolution: bool,
    /// Whether the program takes JavaScript files: `allowJs`, else `checkJs`
    /// (`getAllowJSCompilerOption`).
    pub allow_js: bool,
    /// Whether `jsx` is set: an import takes a `.jsx` file only then (`getResolutionDiagnostic`).
    pub jsx: bool,
    /// The module resolution, written or implied by `module`, itself written or implied by the
    /// target (`getEmitModuleResolutionKind`, findings 5582 and 5683).
    pub resolution: Resolution,
    /// The extensions a `/// <reference path>` may name: TypeScript's, JavaScript's with
    /// `allowJs`, and `.json` with `resolveJsonModule`.
    pub reference_extensions: Vec<&'static str>,
    /// `getAllowSyntheticDefaultImports`: a default import of a CommonJS module is its whole value
    /// (finding 5826).
    pub synthetic_default: bool,
    /// `noLib`: no default library, so no global `Object` (finding 5826).
    pub no_lib: bool,
    /// `allowArbitraryExtensions`: an import takes a declaration of an extension TypeScript does
    /// not know (`style.d.css.ts` for `./style.css`, finding 6055).
    pub arbitrary_extensions: bool,
    /// The library the program reads (finding 5858).
    pub libraries: Libraries,
    /// The compiler options as written, `extends` folded in, hashed: part of what names a read by
    /// its content ([`crate::project::name_by_content`]), so a host's checker built over other
    /// options is not handed out after they change (spike 0726).
    pub options_key: u64,
}

/// The library a program reads (finding 5858): `target` and `lib` as written, lower-cased (a host
/// sends `target` as a number and `lib` as file names).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Libraries {
    pub target: Option<String>,
    pub lib: Option<Vec<String>>,
}

impl Libraries {
    /// `target` and `lib` of compiler options as a tsconfig or a host writes them.
    pub fn of(options: &serde_json::Map<String, Value>) -> Libraries {
        Libraries {
            target: match options.get("target") {
                Some(Value::String(name)) => Some(name.to_ascii_lowercase()),
                Some(Value::Number(n)) => Some(n.to_string()),
                _ => None,
            },
            lib: strings(options.get("lib"))
                .map(|lib| lib.iter().map(|l| l.to_ascii_lowercase()).collect()),
        }
    }
}

/// `getAllowSyntheticDefaultImports` (finding 5826): `allowSyntheticDefaultImports` as written, else
/// `esModuleInterop` as written (on, unset, for `module` `node16` to `nodenext` and `preserve`), or
/// `module` `system`, or the `bundler` module resolution. `module` as `named` gives it (a host's
/// options name it by number: System 4, Node16 to NodeNext 100 to 199, Preserve 200).
pub fn synthetic_default(
    allow: Option<bool>,
    interop: Option<bool>,
    module: Option<&str>,
    resolution: Resolution,
) -> bool {
    let module = module.map(str::to_ascii_lowercase);
    let interop_implied = matches!(
        module.as_deref(),
        Some("node16" | "node18" | "node20" | "nodenext" | "preserve")
    );
    allow.unwrap_or_else(|| {
        interop.unwrap_or(interop_implied)
            || module.as_deref() == Some("system")
            || resolution == Resolution::Other
    })
}

/// How TypeScript resolves a module name, as far as this engine resolves differently by it
/// (`ModuleResolutionKind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resolution {
    /// `node10` (or `node`): TypeScript's own files and declarations everywhere before JavaScript
    /// (finding 5582).
    Node10,
    /// `classic`: a name is a file, beside the importer or in an ancestor folder, never a folder's
    /// index or a package outside `@types` (finding 5683); `json`: `resolveJsonModule`.
    Classic { json: bool },
    /// `node16` or `nodenext` (`node18` and `node20` as `module`): as [`Resolution::Other`], and an
    /// `import()` call resolves in ES module mode (finding 5741); `json`: `resolveJsonModule`, as
    /// TypeScript computes it (on for `module` `node20` and `nodenext`).
    Node16 { json: bool },
    /// `bundler`: one pass, a file with any extension before a folder.
    Other,
}

struct Raw {
    dir: PathBuf,
    include: Option<Vec<String>>,
    exclude: Option<Vec<String>>,
    files: Option<Vec<String>>,
    options: serde_json::Map<String, Value>,
}

fn strings(value: Option<&Value>) -> Option<Vec<String>> {
    Some(
        value?
            .as_array()?
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect(),
    )
}

/// One tsconfig with its `extends` chain folded in: the nearest file's `include`, `exclude`
/// and `files` win whole, and compiler options merge key by key.
/// A tsconfig that cannot be read or parsed is an error naming the file.
fn load(path: &Path, door: Door) -> Result<Raw, String> {
    load_extending(path, &mut Vec::new(), door)
}

/// [`load`], with the tsconfigs whose `extends` led here (`extending`, outermost first): a base that
/// is one of them is a circle, which the compiler reports ("Circularity detected while resolving
/// configuration") and this engine refuses by name, never following it again (finding 5020).
fn load_extending(path: &Path, extending: &mut Vec<PathBuf>, door: Door) -> Result<Raw, String> {
    let seen = door
        .canonicalize(path)
        .unwrap_or_else(|_| path.to_path_buf());
    if extending.contains(&seen) {
        let chain: Vec<String> = extending
            .iter()
            .chain([&seen])
            .map(|p| p.display().to_string())
            .collect();
        return Err(format!(
            "{}: a tsconfig that extends itself (circularity detected while resolving configuration: {})",
            path.display(),
            chain.join(" -> ")
        ));
    }
    extending.push(seen);
    let raw = load_one(path, extending, door);
    extending.pop();
    raw
}

/// One tsconfig, its bases read by [`load_extending`].
fn load_one(path: &Path, extending: &mut Vec<PathBuf>, door: Door) -> Result<Raw, String> {
    let text = door
        .read_to_string(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let json: Value = json5::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let dir = path
        .parent()
        .ok_or_else(|| format!("{}: a tsconfig path with no directory", path.display()))?
        .to_path_buf();
    let mut raw = Raw {
        dir: dir.clone(),
        include: strings(json.get("include")),
        exclude: strings(json.get("exclude")),
        files: strings(json.get("files")),
        options: json
            .get("compilerOptions")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default(),
    };
    // `extends` is one path or a list of them; a later one overrides an earlier one, and this
    // file overrides them all. A base that cannot be found is skipped, as the compiler skips it
    // after reporting it.
    let bases: Vec<String> = match json.get("extends") {
        Some(Value::String(one)) => vec![one.clone()],
        Some(Value::Array(many)) => many
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    };
    let mut inherited: Option<Raw> = None;
    for extends in bases {
        let Some(base_path) = base_config(&dir, &extends, door) else {
            continue;
        };
        let base = load_extending(&base_path, extending, door)?;
        inherited = Some(match inherited {
            None => base,
            Some(earlier) => merge(earlier, base),
        });
    }
    if let Some(base) = inherited {
        raw = merge(base, raw);
    }
    Ok(raw)
}

/// Where an `extends` entry points: a path beside the tsconfig, or a package's tsconfig found the
/// way Node finds a package.
fn base_config(dir: &Path, extends: &str, door: Door) -> Option<PathBuf> {
    let with_json = |path: PathBuf| -> Option<PathBuf> {
        if door.is_file(&path) {
            return Some(path);
        }
        let mut named = path.clone().into_os_string();
        named.push(".json");
        let named = PathBuf::from(named);
        if door.is_file(&named) {
            return Some(named);
        }
        let inside = path.join("tsconfig.json");
        door.is_file(&inside).then_some(inside)
    };
    if extends.starts_with('.') || extends.starts_with('/') {
        return with_json(dir.join(extends));
    }
    dir.ancestors()
        .find_map(|up| with_json(up.join("node_modules").join(extends)))
}

/// A base, then what overrides it: file lists win whole, compiler options merge key by key.
fn merge(base: Raw, over: Raw) -> Raw {
    let rebased = |list: Option<Vec<String>>, from: &Path| {
        list.map(|l| {
            l.into_iter()
                .map(|p| from.join(p).to_string_lossy().into_owned())
                .collect::<Vec<_>>()
        })
    };
    let mut options = base.options;
    // A path option of a base is relative to the base (`typeRoots` lists them).
    if let Some(roots) = strings(options.get("typeRoots")) {
        options.insert(
            "typeRoots".into(),
            Value::Array(
                roots
                    .into_iter()
                    .map(|r| Value::String(absolute(&base.dir, &r)))
                    .collect(),
            ),
        );
    }
    if let Some(Value::String(out)) = options.get("outDir").cloned() {
        options.insert(
            "outDir".into(),
            Value::String(base.dir.join(out).to_string_lossy().into_owned()),
        );
    }
    for (key, value) in over.options {
        options.insert(key, value);
    }
    let own_lists = over.include.is_some() || over.files.is_some();
    Raw {
        include: if own_lists {
            over.include
        } else {
            rebased(base.include, &base.dir)
        },
        files: if own_lists {
            over.files
        } else {
            rebased(base.files, &base.dir)
        },
        exclude: if over.exclude.is_some() {
            over.exclude
        } else {
            rebased(base.exclude, &base.dir)
        },
        dir: over.dir,
        options,
    }
}

/// A path as ts-morph's tsconfig reading compares paths: its parse host says file names are not
/// case-sensitive on every platform (`getTsParseConfigHost`, `useCaseSensitiveFileNames = false`),
/// so TypeScript keys them by `toFileNameLowerCase`: each run of characters other than `a-z`,
/// `0-9`, `\\/:-_. `, `İ`, `ı` and `ß` lower-cased on its own (finding 5473).
pub(crate) fn file_name_key(path: &str) -> String {
    let kept = |c: char| {
        c.is_ascii_lowercase() || c.is_ascii_digit() || "\\/:-_. \u{130}\u{131}\u{df}".contains(c)
    };
    let mut out = String::with_capacity(path.len());
    let mut run = String::new();
    for c in path.chars() {
        if kept(c) {
            out.push_str(&run.to_lowercase());
            run.clear();
            out.push(c);
        } else {
            run.push(c);
        }
    }
    out.push_str(&run.to_lowercase());
    out
}

/// A pattern of the include walk, compiled as ts-morph's parse host compiles it: ignoring case
/// (`getRegexFromPattern` with the flag `i`, finding 5473).
fn walk_regex(pattern: &str) -> Result<Regex, regress::Error> {
    Regex::with_flags(pattern, "i")
}

fn escape(c: char, out: &mut String) {
    if "\\^$.|?*+()[]{}".contains(c) {
        out.push('\\');
    }
    out.push(c);
}

const PACKAGE_FOLDERS: &str = "(?!(node_modules|bower_components|jspm_packages)(/|$))";

/// The compiler's wildcard grammar for `include`: `**/` is any run of directories that are
/// not package folders and do not start with a dot, `*` is anything but a separator, and a
/// name that begins with a wildcard does not match a name that begins with a dot.
fn include_pattern(absolute: &str) -> String {
    let mut out = String::from("^");
    let parts: Vec<&str> = absolute.split('/').collect();
    for (index, part) in parts.iter().enumerate() {
        if index == 0 {
            continue;
        }
        if *part == "**" {
            out.push_str(&format!("(/{PACKAGE_FOLDERS}[^/.][^/]*)*?"));
            continue;
        }
        out.push('/');
        if part.starts_with('*') || part.starts_with('?') {
            out.push_str("(?![.])");
        }
        for c in part.chars() {
            match c {
                '*' => out.push_str("[^/]*"),
                '?' => out.push_str("[^/]"),
                other => escape(other, &mut out),
            }
        }
    }
    out.push('$');
    out
}

/// The compiler's pattern for the directories an include spec reaches (its "directories" usage):
/// every component is optional after the one before it, so a prefix of the spec matches too.
/// `None` for a spec that ends in `**`, which the compiler leaves out.
fn directory_pattern(absolute: &str) -> Option<String> {
    let components: Vec<&str> = absolute.split('/').collect();
    if components.last() == Some(&"**") {
        return None;
    }
    let mut out = String::new();
    let mut optional = 0;
    for (index, component) in components.iter().enumerate() {
        if *component == "**" {
            out.push_str(&format!("(/{PACKAGE_FOLDERS}[^/.][^/]*)*?"));
            continue;
        }
        out.push('(');
        optional += 1;
        if index > 0 {
            out.push('/');
        }
        let mut pattern = String::new();
        let mut rest = *component;
        if let Some(after) = rest.strip_prefix('*') {
            pattern.push_str("([^./][^/]*)?");
            rest = after;
        } else if let Some(after) = rest.strip_prefix('?') {
            pattern.push_str("[^./]");
            rest = after;
        }
        for c in rest.chars() {
            match c {
                '*' => pattern.push_str("[^/]*"),
                '?' => pattern.push_str("[^/]"),
                other => escape(other, &mut pattern),
            }
        }
        if pattern != *component {
            out.push_str(PACKAGE_FOLDERS);
        }
        out.push_str(&pattern);
    }
    for _ in 0..optional {
        out.push_str(")?");
    }
    Some(out)
}

/// The same grammar for `exclude`, which has no implicit exclusions and covers what is under it.
fn exclude_pattern(absolute: &str) -> String {
    let mut out = String::from("^");
    for (index, part) in absolute.split('/').enumerate() {
        if index == 0 {
            continue;
        }
        if part == "**" {
            out.push_str("(/.+?)?");
            continue;
        }
        out.push('/');
        for c in part.chars() {
            match c {
                '*' => out.push_str("[^/]*"),
                '?' => out.push_str("[^/]"),
                other => escape(other, &mut out),
            }
        }
    }
    out.push_str("($|/)");
    out
}

pub(crate) fn absolute(dir: &Path, spec: &str) -> String {
    let joined = if Path::new(spec).is_absolute() {
        PathBuf::from(spec)
    } else {
        dir.join(spec)
    };
    let mut parts: Vec<&str> = Vec::new();
    let text = joined.to_string_lossy().into_owned();
    for part in text.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    format!("/{}", parts.join("/"))
}

/// The file a name with no extension names (`getSourceFileFromReferenceWorker`): the first of `.ts`,
/// `.tsx` and `.d.ts` added to `path` that exists.
pub(crate) fn with_extension(path: &str, door: Door) -> Option<String> {
    [".ts", ".tsx", ".d.ts"]
        .iter()
        .map(|e| format!("{path}{e}"))
        .find(|candidate| door.is_file(Path::new(candidate)))
}

const TS_EXTENSIONS: [&str; 7] = [".d.ts", ".d.mts", ".d.cts", ".ts", ".tsx", ".mts", ".cts"];
const JS_EXTENSIONS: [&str; 4] = [".js", ".jsx", ".mjs", ".cjs"];

/// The directory a spec starts walking from: everything before its first wildcard.
fn base_of(spec: &str) -> String {
    let mut base: Vec<&str> = Vec::new();
    for part in spec.split('/') {
        if part.contains('*') || part.contains('?') {
            break;
        }
        base.push(part);
    }
    // A spec with no wildcard that names a file starts from the file's directory.
    if base.len() == spec.split('/').count() && base.last().is_some_and(|last| last.contains('.')) {
        base.pop();
    }
    base.join("/")
}

/// The include walk below `dir`, as TypeScript's `matchFiles` walks: each real directory entered
/// once (`real`, kept across the walk's roots), by the name it is first reached by, so a link to a
/// walked folder adds nothing and a link loop ends (finding 5035). The real paths are keyed as
/// ts-morph's parse host keys them, without regard to case ([`file_name_key`]): of two folders
/// whose paths differ only in case, the first in the walk's order is entered (finding 5473).
struct Walk<'w> {
    excluded: &'w [Regex],
    covered: Option<&'w Regex>,
    door: Door<'w>,
}

fn walk(
    dir: &Path,
    how: &Walk,
    real: &mut HashSet<String>,
    visited: &mut Vec<String>,
    visit: &mut dyn FnMut(String),
) {
    let Walk {
        excluded,
        covered,
        door,
    } = *how;
    // `realpath` of a path it cannot resolve is the path itself.
    let canonical = door.canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    if !real.insert(file_name_key(&canonical.to_string_lossy())) {
        return;
    }
    let Ok(entries) = door.read_dir(dir) else {
        return;
    };
    visited.push(dir.to_string_lossy().into_owned());
    let mut files = BTreeSet::new();
    let mut dirs = BTreeSet::new();
    for path in entries {
        let text = path.to_string_lossy().into_owned();
        // A file or a folder, links followed, as the compiler lists them
        // (`getAccessibleFileSystemEntries`): a pipe, a socket or a link that leads nowhere is
        // neither, and is passed over.
        match door.metadata(&path) {
            Ok(meta) if meta.is_dir() => {
                dirs.insert(text);
            }
            Ok(meta) if meta.is_file() => {
                files.insert(text);
            }
            // An entry of a folder that may be listed and not entered: the compiler knows it by the
            // listing alone and then cannot read it, so it is the read's to refuse (bug 0910). A link
            // whose target may not be asked about is one the compiler passes over.
            Err(e)
                if e.kind() == std::io::ErrorKind::PermissionDenied
                    && door.symlink_metadata(&path).is_err() =>
            {
                files.insert(text);
            }
            _ => {}
        }
    }
    for file in files {
        if !excluded.iter().any(|r| r.find(&file).is_some()) {
            visit(file);
        }
    }
    for sub in dirs {
        // The compiler enters a directory only when an include spec can reach it.
        if covered.is_none_or(|r| r.find(&sub).is_some())
            && !excluded.iter().any(|r| r.find(&sub).is_some())
        {
            walk(Path::new(&sub), how, real, visited, visit);
        }
    }
}

/// The compiler options a tsconfig resolves to, `extends` folded in, as written.
pub fn options(path: &str) -> Result<serde_json::Map<String, Value>, String> {
    #[expect(
        clippy::disallowed_methods,
        reason = "a tsconfig's options read for a caller that keeps no read of them"
    )]
    let reading = Reading::new();
    Ok(load(Path::new(path), reading.door())?.options)
}

/// The files and directories a tsconfig names; one that cannot be read, or holds a spec this
/// reader cannot compile, is an error naming it.
pub fn read(path: &str) -> Result<Config, String> {
    #[expect(
        clippy::disallowed_methods,
        reason = "a tsconfig read for a caller that keeps no read of it; one kept is read through its read's door"
    )]
    let reading = Reading::new();
    read_through(path, reading.door())
}

/// [`read`], every path it touches asked through `door`.
pub fn read_through(path: &str, door: Door) -> Result<Config, String> {
    let raw = load(Path::new(path), door)?;
    let dir = raw.dir.clone();
    let flag = |key: &str| raw.options.get(key).and_then(Value::as_bool);
    let allow_js = flag("allowJs").unwrap_or_else(|| flag("checkJs").unwrap_or(false));
    let extensions: Vec<&str> = if allow_js {
        TS_EXTENSIONS
            .iter()
            .chain(JS_EXTENSIONS.iter())
            .copied()
            .collect()
    } else {
        TS_EXTENSIONS.to_vec()
    };
    // TypeScript keys the listed and the included files without regard to case
    // (`getFileNamesFromConfigSpecs`, [`file_name_key`]): a listed file named again by another
    // case takes the later name in the first place; an included one adds nothing.
    let mut files: Vec<String> = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    for file in raw.files.clone().unwrap_or_default() {
        let file = absolute(&dir, &file);
        // A name with no extension is the file with one added, as the compiler finds it.
        let file = match file.rsplit('/').next() {
            Some(name) if !name.contains('.') => with_extension(&file, door).unwrap_or(file),
            _ => file,
        };
        match seen.entry(file_name_key(&file)) {
            Entry::Occupied(at) => files[*at.get()] = file,
            Entry::Vacant(slot) => {
                slot.insert(files.len());
                files.push(file);
            }
        }
    }
    let listed = files.len();
    let (included, directories) = included(path, &raw, &extensions, door)?;
    for file in included {
        if let Entry::Vacant(slot) = seen.entry(file_name_key(&file)) {
            slot.insert(files.len());
            files.push(file);
        }
    }
    Ok(Config {
        path: path.to_string(),
        root: dir.to_string_lossy().into_owned(),
        files,
        listed,
        directories,
        maps_paths: ["paths", "baseUrl", "rootDirs"]
            .iter()
            .any(|key| raw.options.contains_key(*key)),
        no_resolve: raw
            .options
            .get("noResolve")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        type_roots: strings(raw.options.get("typeRoots"))
            .map(|roots| roots.iter().map(|r| absolute(&dir, r)).collect()),
        types: strings(raw.options.get("types")),
        preserve_symlinks: flag("preserveSymlinks").unwrap_or(false),
        node_resolution: node_resolution(&raw.options),
        allow_js,
        jsx: raw.options.get("jsx").and_then(Value::as_str).is_some(),
        resolution: resolution(&raw.options),
        reference_extensions: reference_extensions(&raw.options, &extensions),
        synthetic_default: synthetic_default(
            flag("allowSyntheticDefaultImports"),
            flag("esModuleInterop"),
            raw.options.get("module").and_then(Value::as_str),
            resolution(&raw.options),
        ),
        no_lib: flag("noLib").unwrap_or(false),
        arbitrary_extensions: flag("allowArbitraryExtensions").unwrap_or(false),
        libraries: Libraries::of(&raw.options),
        options_key: crate::host_view::text_key(&Value::Object(raw.options.clone()).to_string()),
        custom_conditions: custom_conditions(&raw.options),
        verbatim_module_syntax: raw
            .options
            .get("verbatimModuleSyntax")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    })
}

/// What the include specs name, less what the exclude specs do: the files, one list per include
/// spec in the order the specs are written (as the compiler returns them), and the directories the
/// walk visited that an include spec covers and no exclude spec does (ts-morph registers them).
fn included(
    path: &str,
    raw: &Raw,
    extensions: &[&str],
    door: Door,
) -> Result<(Vec<String>, Vec<String>), String> {
    let dir = &raw.dir;
    let include = match (&raw.include, &raw.files) {
        (Some(include), _) => include.clone(),
        (None, Some(_)) => Vec::new(),
        (None, None) => vec!["**/*".to_string()],
    };
    let exclude = raw.exclude.clone().unwrap_or_else(|| {
        let mut defaults: Vec<String> = ["node_modules", "bower_components", "jspm_packages"]
            .map(str::to_string)
            .to_vec();
        if let Some(Value::String(out)) = raw.options.get("outDir") {
            defaults.push(out.clone());
        }
        defaults
    });
    let excluded: Vec<Regex> = exclude
        .iter()
        .map(|spec| {
            walk_regex(&exclude_pattern(&absolute(dir, spec)))
                .map_err(|e| format!("{path}: exclude {spec}: {e}"))
        })
        .collect::<Result<_, _>>()?;
    let specs: Vec<String> = include
        .iter()
        .map(|spec| {
            let spec = absolute(dir, spec);
            let last = spec.rsplit('/').next().unwrap_or_default();
            // A last component with no dot and no wildcard names a directory.
            if last.contains('.') || last.contains('*') || last.contains('?') {
                spec
            } else {
                format!("{spec}/**/*")
            }
        })
        .collect();
    let patterns: Vec<Regex> = specs
        .iter()
        .map(|s| walk_regex(&include_pattern(s)).map_err(|e| format!("{path}: include {s}: {e}")))
        .collect::<Result<_, _>>()?;
    let directory_patterns: Vec<String> = specs
        .iter()
        .filter_map(|s| directory_pattern(s))
        .map(|p| format!("({p})"))
        .collect();
    let covered = (!directory_patterns.is_empty())
        .then(|| {
            walk_regex(&format!("^({})$", directory_patterns.join("|")))
                .map_err(|e| format!("{path}: the include directories: {e}"))
        })
        .transpose()?;
    let mut visited: Vec<String> = Vec::new();
    let mut real = HashSet::new();
    let mut per_spec: Vec<Vec<String>> = vec![Vec::new(); patterns.len()];
    let how = Walk {
        excluded: &excluded,
        covered: covered.as_ref(),
        door,
    };
    for root in walk_roots(&specs, dir) {
        walk(
            Path::new(&root),
            &how,
            &mut real,
            &mut visited,
            &mut |file| {
                if !extensions.iter().any(|e| file.ends_with(e)) {
                    return;
                }
                if let Some(index) = patterns.iter().position(|p| p.find(&file).is_some()) {
                    per_spec[index].push(file);
                }
            },
        );
    }
    // ts-morph asks of each visited directory, written with a closing slash, whether an include
    // spec covers it and no exclude does.
    let directories: Vec<String> = visited
        .into_iter()
        .filter(|d| {
            let slashed = format!("{d}/");
            covered.as_ref().is_some_and(|r| r.find(&slashed).is_some())
                && !excluded.iter().any(|r| r.find(&slashed).is_some())
        })
        .collect();
    // A file beside one of the same name with an extension before its own is left out
    // (`hasFileWithHigherPriorityExtension`, finding 5856).
    let all: HashSet<String> = per_spec.iter().flatten().cloned().collect();
    let files = per_spec
        .into_iter()
        .flatten()
        .filter(|file| !has_higher_priority(file, &all, extensions))
        .collect();
    Ok((files, directories))
}

/// Whether another included file of `file`'s name has an extension the compiler prefers to its own
/// (`hasFileWithHigherPriorityExtension`, finding 5856): in the order `.ts`, `.tsx`, `.d.ts` and,
/// where JavaScript is taken, `.js`, `.jsx` (and alike for `.cts` and `.mts`); a declaration file
/// never hides a JavaScript file.
fn has_higher_priority(file: &str, all: &HashSet<String>, extensions: &[&str]) -> bool {
    let js = |e: &str| extensions.contains(&e);
    let groups: [Vec<&str>; 3] = [
        [".ts", ".tsx", ".d.ts", ".js", ".jsx"]
            .into_iter()
            .filter(|e| !e.starts_with(".j") || js(e))
            .collect(),
        [".cts", ".d.cts", ".cjs"]
            .into_iter()
            .filter(|e| *e != ".cjs" || js(e))
            .collect(),
        [".mts", ".d.mts", ".mjs"]
            .into_iter()
            .filter(|e| *e != ".mjs" || js(e))
            .collect(),
    ];
    let own = |e: &str| file.ends_with(e) && !(e == ".ts" && file.ends_with(".d.ts"));
    let Some(group) = groups.iter().find(|g| g.iter().any(|e| own(e))) else {
        return false;
    };
    let Some(own_ext) = group.iter().filter(|e| own(e)).max_by_key(|e| e.len()) else {
        return false;
    };
    let stem = &file[..file.len() - own_ext.len()];
    let javascript = file.ends_with(".js") || file.ends_with(".jsx");
    for ext in group {
        if ext == own_ext {
            return false;
        }
        if all.contains(&format!("{stem}{ext}")) && !(*ext == ".d.ts" && javascript) {
            return true;
        }
    }
    false
}

/// Where the include walk starts, as TypeScript's `getBasePaths` has it: the tsconfig's own
/// directory, then each spec's base outside every root before it, the bases sorted and compared
/// without regard to case (ts-morph's parse host, finding 5473): a spec written `SRC` reaches `src`
/// through the walk of the tsconfig's directory.
fn walk_roots(specs: &[String], dir: &Path) -> Vec<String> {
    let mut bases: Vec<String> = specs.iter().map(|s| base_of(s)).collect();
    bases.sort_by_key(|b| b.to_uppercase());
    let contains = |parent: &str, child: &str| {
        let (parent, child) = (file_name_key(parent), file_name_key(child));
        child == parent || child.starts_with(&format!("{}/", parent.trim_end_matches('/')))
    };
    let mut roots = vec![absolute(dir, ".")];
    for base in bases {
        if !roots.iter().any(|root| contains(root, &base)) {
            roots.push(base);
        }
    }
    roots
}

/// The extensions a `/// <reference path>` may name: the project's own, and `.json` where
/// `resolveJsonModule` is on. Unset, it is on for `module` node20 or nodenext and for bundler
/// resolution, as the compiler computes it.
fn reference_extensions(
    options: &serde_json::Map<String, Value>,
    extensions: &[&'static str],
) -> Vec<&'static str> {
    let lower = |key: &str| {
        options
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_ascii_lowercase)
    };
    let module = lower("module");
    let resolution = lower("moduleResolution");
    let json = options
        .get("resolveJsonModule")
        .and_then(Value::as_bool)
        .unwrap_or_else(|| {
            matches!(module.as_deref(), Some("node20" | "nodenext"))
                || resolution.as_deref() == Some("bundler")
                || (resolution.is_none() && module.as_deref() == Some("preserve"))
        });
    let mut list = extensions.to_vec();
    if json {
        list.push(".json");
    }
    list
}

/// Whether the module resolution is `node16` or `nodenext` (`getEmitModuleResolutionKind`): as
/// written, else as `module` implies it.
fn node_resolution(options: &serde_json::Map<String, Value>) -> bool {
    let lower = |key: &str| {
        options
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_ascii_lowercase)
    };
    match lower("moduleResolution") {
        Some(resolution) => matches!(resolution.as_str(), "node16" | "nodenext"),
        None => matches!(
            lower("module").as_deref(),
            Some("node16" | "node18" | "node20" | "nodenext")
        ),
    }
}

/// The module resolution (`getEmitModuleResolutionKind`): as written; unset, `node10` where `module`
/// is CommonJS, as written, or unset with a target before ES2015 (ES5 when unset, and ES3 read as
/// unset), which implies CommonJS; `node16` and `nodenext` for those kinds and `bundler` for
/// `preserve`; `classic` for every other `module` (`none`, the AMD, UMD and System kinds and the ES
/// ones), written or implied by a target of ES2015 or later.
fn resolution(options: &serde_json::Map<String, Value>) -> Resolution {
    let lower = |key: &str| {
        options
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_ascii_lowercase)
    };
    let written_json = options.get("resolveJsonModule").and_then(Value::as_bool);
    let classic = Resolution::Classic {
        json: written_json == Some(true),
    };
    let node16 = Resolution::Node16 {
        json: written_json
            .unwrap_or_else(|| matches!(lower("module").as_deref(), Some("node20" | "nodenext"))),
    };
    match (lower("moduleResolution"), lower("module")) {
        (Some(resolution), _) => match resolution.as_str() {
            "node10" | "node" => Resolution::Node10,
            "classic" => classic,
            "node16" | "nodenext" => node16,
            _ => Resolution::Other,
        },
        (None, Some(module)) => match module.as_str() {
            "commonjs" => Resolution::Node10,
            "node16" | "node18" | "node20" | "nodenext" => node16,
            "preserve" => Resolution::Other,
            _ => classic,
        },
        (None, None) => match lower("target").as_deref() {
            None | Some("es3" | "es5") => Resolution::Node10,
            Some(_) => classic,
        },
    }
}

/// The conditions a package's `exports` are read under: the tsconfig's own, then the ones its way
/// of resolving implies ([`with_implied`]).
fn custom_conditions(options: &serde_json::Map<String, Value>) -> Vec<String> {
    let conditions = strings(options.get("customConditions")).unwrap_or_default();
    with_implied(conditions, resolution(options))
}

/// `custom`, a project's `customConditions`, then the conditions its module resolution implies
/// for an import with no mode (`getConditions`): `types` and `import` under `bundler` (TypeScript
/// reads such an import there as an ES module's), else `types`, `require` and `node`, as the loaded
/// project reads every import that is not an `import()` call (finding 5741). Also a project a host
/// holds (finding 5748).
pub fn with_implied(mut custom: Vec<String>, resolution: Resolution) -> Vec<String> {
    let implied: &[&str] = if resolution == Resolution::Other {
        &["types", "import"]
    } else {
        &["types", "require", "node"]
    };
    custom.extend(implied.iter().map(|c| (*c).to_string()));
    custom
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The module resolution as `getEmitModuleResolutionKind` computes it (findings 5582, 5683):
    /// `classic` written, or implied by a `module` that is none of CommonJS, the `node*` kinds and
    /// `preserve`, or by a target of ES2015 or later with no `module`.
    #[test]
    fn the_module_resolution_is_read_as_typescript_computes_it() {
        let of = |text: &str| {
            resolution(
                serde_json::from_str::<Value>(text)
                    .unwrap()
                    .as_object()
                    .unwrap(),
            )
        };
        let classic = Resolution::Classic { json: false };
        assert_eq!(of("{}"), Resolution::Node10);
        assert_eq!(of(r#"{"target": "ES5"}"#), Resolution::Node10);
        assert_eq!(of(r#"{"target": "es2020"}"#), classic);
        assert_eq!(of(r#"{"module": "esnext"}"#), classic);
        assert_eq!(of(r#"{"module": "None"}"#), classic);
        assert_eq!(of(r#"{"module": "amd", "target": "es5"}"#), classic);
        assert_eq!(
            of(r#"{"module": "commonjs", "target": "es2022"}"#),
            Resolution::Node10
        );
        assert_eq!(of(r#"{"module": "preserve"}"#), Resolution::Other);
        assert_eq!(
            of(r#"{"module": "NodeNext"}"#),
            Resolution::Node16 { json: true }
        );
        assert_eq!(
            of(r#"{"module": "node16", "moduleResolution": "node16"}"#),
            Resolution::Node16 { json: false }
        );
        assert_eq!(
            of(r#"{"module": "esnext", "moduleResolution": "bundler"}"#),
            Resolution::Other
        );
        assert_eq!(
            of(r#"{"module": "esnext", "moduleResolution": "node"}"#),
            Resolution::Node10
        );
        assert_eq!(
            of(
                r#"{"module": "commonjs", "moduleResolution": "Classic", "resolveJsonModule": true}"#
            ),
            Resolution::Classic { json: true }
        );
    }

    /// A tsconfig whose `extends` leads back to itself is refused by name. Before finding 5020 the
    /// reader followed the circle until the stack overflowed and the process aborted.
    #[test]
    fn a_tsconfig_that_extends_itself_is_refused_by_name() {
        let dir = std::env::temp_dir().join(format!("eess-ts-5020-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.json"), r#"{ "extends": "./b.json" }"#).unwrap();
        std::fs::write(dir.join("b.json"), r#"{ "extends": "./a" }"#).unwrap();
        std::fs::write(dir.join("self.json"), r#"{ "extends": "./self.json" }"#).unwrap();
        // A base that two tsconfigs of one chain both extend is no circle.
        std::fs::write(
            dir.join("base.json"),
            r#"{ "compilerOptions": { "strict": true } }"#,
        )
        .unwrap();
        std::fs::write(dir.join("mid.json"), r#"{ "extends": "./base.json" }"#).unwrap();
        std::fs::write(
            dir.join("diamond.json"),
            r#"{ "extends": ["./base.json", "./mid.json"], "files": [] }"#,
        )
        .unwrap();
        let a = read(&dir.join("a.json").to_string_lossy()).err().unwrap();
        assert!(a.contains("a tsconfig that extends itself"), "{a}");
        assert!(a.ends_with("a.json)"), "{a}");
        let own = read(&dir.join("self.json").to_string_lossy())
            .err()
            .unwrap();
        assert!(own.contains("a tsconfig that extends itself"), "{own}");
        let diamond = options(&dir.join("diamond.json").to_string_lossy()).unwrap();
        assert_eq!(diamond.get("strict"), Some(&Value::Bool(true)));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A directory link in the include walk (finding 5035): TypeScript's `matchFiles` enters each
    /// real directory once, by the name it first reaches it by, so a link back to a walked folder
    /// adds nothing and a link loop ends; ts-morph registers the directories it entered. The
    /// fixtures and the answers are TypeScript's and ts-morph's as eess-ts 8595143 runs them, with
    /// the case fixtures of finding 5473 (of two folders whose paths differ only in case, the first
    /// is entered; the specs match without regard to case)
    /// (`proto/conformance/record/ts-include-links.mjs`). Before the fix the walk followed every
    /// link: `src/loop/a.ts`, `src/loop/loop/a.ts`, … until the path was too long to read, and two
    /// links up from one folder never ended.
    #[cfg(unix)]
    #[test]
    fn the_include_walk_enters_each_real_directory_once() {
        let recorded: Value = serde_json::from_str(include_str!(
            "../../../conformance/cases/ts-walk/include-links.json"
        ))
        .unwrap();
        for fixture in recorded["fixtures"].as_array().unwrap() {
            let name = fixture["name"].as_str().unwrap();
            let dir =
                std::env::temp_dir().join(format!("eess-ts-5035-{name}-{}", std::process::id()));
            for (path, text) in fixture["files"].as_object().unwrap() {
                let at = dir.join(path);
                std::fs::create_dir_all(at.parent().unwrap()).unwrap();
                std::fs::write(at, text.as_str().unwrap()).unwrap();
            }
            for (path, target) in fixture["links"].as_object().unwrap() {
                std::os::unix::fs::symlink(target.as_str().unwrap(), dir.join(path)).unwrap();
            }
            let dir = std::fs::canonicalize(&dir).unwrap();
            let root = dir.to_string_lossy().into_owned();
            let config = read(&format!("{root}/tsconfig.json")).unwrap();
            let rooted = |list: &[String]| -> Vec<String> {
                list.iter().map(|p| p.replace(&root, "<root>")).collect()
            };
            let texts = |key: &str| -> Vec<String> {
                fixture[key]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| p.as_str().unwrap().to_string())
                    .collect()
            };
            // ts-morph's own reading of the tsconfig, which compares paths without regard to case
            // (finding 5473); TypeScript's with the system's host (`fileNames`) keeps both of two
            // folders that differ only in case on this disk.
            assert_eq!(rooted(&config.files), texts("morphFileNames"), "{name}");
            assert_eq!(rooted(&config.directories), texts("directories"), "{name}");
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }
}
