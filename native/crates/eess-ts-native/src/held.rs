//! A project the host holds: a ts-morph project the caller built by hand (`{ tsConfigPath,
//! _project: new Project(…) }`, in memory or over the disk), sent across the seam as its files'
//! texts and its compiler options, and read here as [`crate::project::load`] reads a project from
//! its tsconfig. Its files are the host's, in the host's order (the caller's `getSourceFiles()`);
//! each import is resolved by this engine against those texts, and, for a project over the disk,
//! against the disk beneath them, as TypeScript's program resolves it.
//!
//!   {"held": {"id", "roots"?, "configs"?, "tsConfigPath", "options", "files": [{"path", "text"}], "also"?: […],
//!             "disk"}}
//!
//! `also` holds the files of the ts-morph project the caller's `getSourceFiles()` leaves out: an
//! import resolves to them, and no rule selects them.
#![expect(
    clippy::disallowed_types,
    reason = "the host's own disk beneath the texts it sent, for a ts-morph project over the disk"
)]
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use oxc_resolver::{FileMetadata, FileSystem, FileSystemOs, ResolveError, ResolverGeneric};
use serde_json::Value;

use crate::project::{self, File, Project};
use crate::reader;
use crate::tsconfig::Resolution;

/// The files a host holds, and the folders they are in; beneath them the disk, for a project over
/// it.
#[derive(Default)]
pub struct Held {
    files: HashMap<PathBuf, String>,
    dirs: HashSet<PathBuf>,
    disk: bool,
}

impl Held {
    fn of(texts: &[(String, String)], disk: bool) -> Held {
        let mut held = Held {
            disk,
            ..Held::default()
        };
        for (path, text) in texts {
            let path = PathBuf::from(path);
            for dir in path.ancestors().skip(1) {
                held.dirs.insert(dir.to_path_buf());
            }
            held.files.insert(path, text.clone());
        }
        held
    }
    fn not_here(path: &Path) -> io::Error {
        io::Error::new(io::ErrorKind::NotFound, path.display().to_string())
    }
}

impl FileSystem for Held {
    fn new() -> Self {
        Held::default()
    }
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        if project::is_package_json(path) {
            return self.read_to_string(path).map(String::into_bytes);
        }
        match self.files.get(path) {
            Some(text) => Ok(text.clone().into_bytes()),
            None if self.disk => FileSystemOs::new().read(path),
            None => Err(Held::not_here(path)),
        }
    }
    /// A `package.json` as TypeScript reads it ([`crate::disk::Disk`], finding 6055).
    fn read_to_string(&self, path: &Path) -> io::Result<String> {
        let text = match self.files.get(path) {
            Some(text) => text.clone(),
            None if self.disk => FileSystemOs::new().read_to_string(path)?,
            None => return Err(Held::not_here(path)),
        };
        if !project::is_package_json(path) {
            return Ok(text);
        }
        Ok(project::package_json_as_typescript(&text).unwrap_or(text))
    }
    fn metadata(&self, path: &Path) -> io::Result<FileMetadata> {
        if self.files.contains_key(path) {
            return Ok(FileMetadata::new(true, false, false));
        }
        if self.dirs.contains(path) {
            return Ok(FileMetadata::new(false, true, false));
        }
        if self.disk {
            return FileSystemOs::new().metadata(path);
        }
        Err(Held::not_here(path))
    }
    fn symlink_metadata(&self, path: &Path) -> io::Result<FileMetadata> {
        if self.files.contains_key(path) || self.dirs.contains(path) || !self.disk {
            return self.metadata(path);
        }
        FileSystemOs::new().symlink_metadata(path)
    }
    fn read_link(&self, path: &Path) -> Result<PathBuf, ResolveError> {
        if self.disk && !self.files.contains_key(path) && !self.dirs.contains(path) {
            return FileSystemOs::new().read_link(path);
        }
        Err(io::Error::new(io::ErrorKind::InvalidInput, "not a link").into())
    }
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        if self.files.contains_key(path) || self.dirs.contains(path) {
            return Ok(path.to_path_buf());
        }
        if self.disk {
            return FileSystemOs::new().canonicalize(path);
        }
        Err(Held::not_here(path))
    }
}

/// How a held project's program reaches a file: its imports resolved against the texts the host
/// sent (and, for a project over the disk, the disk beneath them), as TypeScript's program
/// resolves them, and the texts of the files of the ts-morph project the caller's
/// `getSourceFiles()` leaves out (`also`). The unused-exports analysis follows a project's imports
/// outside the files it selects ([`crate::unused::analyze`]); over a held project it follows them
/// here, never through the disk alone, as eess-ts's `findReferencesAsNodes` searches the caller's
/// in-memory program.
pub struct Resolving {
    /// The tsconfig whose `paths` the resolver applies, as the project's load applied it.
    tsconfig: Option<String>,
    also: HashMap<String, String>,
    /// The tsconfig of `paths` given as options, written beside the files ([`load_with`]).
    written: Option<(String, String)>,
    /// The files the program holds: the texts the host sent. With `noResolve` the program gives a
    /// specifier only one of them, and an import of a file that waits on `jsx` is given it only
    /// then ([`project::TakesJs::wants_jsx`]).
    holds: HashSet<String>,
    no_resolve: bool,
    /// What the host's options take ([`takes_js`]).
    takes_js: project::TakesJs,
    disk: bool,
}

impl Resolving {
    /// Whether the disk is beneath the texts: not for a project held in memory alone.
    pub fn on_disk(&self) -> bool {
        self.disk
    }
    /// The resolver of `project`'s program, over the texts the host sent, as its load had. Made
    /// when the analysis asks, from the texts the project keeps, so that a project kept between
    /// requests holds them once.
    pub fn resolver(&self, project: &Project) -> ResolverGeneric<Held> {
        let texts: Vec<(String, String)> = project
            .files
            .iter()
            .map(|f| (f.path.clone(), f.facts.source.clone()))
            .chain(self.also.iter().map(|(p, t)| (p.clone(), t.clone())))
            .chain(self.written.clone())
            .collect();
        ResolverGeneric::new_with_file_system(
            Held::of(&texts, self.disk),
            project::resolve_options(&project.custom_conditions, self.tsconfig.as_deref()),
        )
    }
    /// The file `specifier`, imported from `file`, is in this project's program.
    pub fn resolve(
        &self,
        resolver: &ResolverGeneric<Held>,
        file: &str,
        specifier: &str,
    ) -> Option<String> {
        self.resolved(resolver, file, specifier, project::Mode::Plain, &|_| None)
    }
    /// [`Resolving::resolve`] of `project`, in the mode of the import ([`project::Mode`]): one
    /// in ES module mode reads a `package.json` from the texts the host sent (the project's own,
    /// then those `also` holds), else, for a project over the disk, from the disk.
    pub fn resolve_in(
        &self,
        project: &Project,
        resolver: &ResolverGeneric<Held>,
        file: &str,
        specifier: &str,
        mode: project::Mode,
    ) -> Option<String> {
        let texts = |path: &str| self.text(project, path);
        self.resolved(resolver, file, specifier, mode, &texts)
    }
    /// The text of a file of `project`'s program: the project's own, then those `also` holds,
    /// else, for a project over the disk, the disk's.
    pub fn text(&self, project: &Project, path: &str) -> Option<String> {
        project
            .files
            .iter()
            .find(|f| f.path == path)
            .map(|f| f.facts.source.clone())
            .or_else(|| self.also.get(path).cloned())
            .or_else(|| self.disk.then(|| crate::disk::disk_text(path)).flatten())
    }
    fn resolved(
        &self,
        resolver: &ResolverGeneric<Held>,
        file: &str,
        specifier: &str,
        mode: project::Mode,
        texts: project::Texts,
    ) -> Option<String> {
        if self.takes_js.leaves_out(file) {
            return None;
        }
        crate::judging::resolve_imported_in(resolver, file, specifier, &self.takes_js, mode, texts)
            .filter(|to| {
                !(self.no_resolve || self.takes_js.wants_jsx(to)) || self.holds.contains(to)
            })
    }
    /// The facts of a file the program reaches outside the files the project selects: read from
    /// the text the host sent, else, for a project over the disk, from the disk; `None` for one
    /// the program does not hold.
    pub fn read(&self, path: &str, matchers: &reader::Matchers) -> Option<reader::Facts> {
        match self.also.get(path) {
            Some(text) => Some(reader::read_held(path, text.clone(), matchers)),
            None if self.disk => Some(reader::read(path, matchers)),
            None => None,
        }
    }
}

/// What a held project's imports take, read from the compiler options the host sent as a project
/// read from its tsconfig reads them ([`project::TakesJs`], findings 5540, 5580, 5581, 5582, 5683):
/// `allowJs`, else `checkJs`; `jsx` set (a `JsxEmit` other than none); and the module resolution as
/// `getEmitModuleResolutionKind` computes it: as written (`ModuleResolutionKind` Classic 1, Node10
/// 2); unset, `node10` for `module` CommonJS (1), or unset with a target before ES2015 (2) or none,
/// ES3 read as none; `node16` and `nodenext` (3 and 99, read as one: finding 5741) for `module`
/// Node16 to NodeNext (100 to 199), and `bundler` for Preserve (200); `classic` for every other
/// `module`, or a target of ES2015 or later; and `typeRoots` as the host's options name them
/// (finding 5700). A host that sends the options as written in a tsconfig is read as one.
fn takes_js(options: &Value) -> project::TakesJs {
    let flag = |key: &str| options[key].as_bool();
    let jsx = match &options["jsx"] {
        Value::Number(n) => n.as_u64() != Some(0),
        Value::String(_) => true,
        _ => false,
    };
    let named = |key: &str| options[key].as_str().map(str::to_ascii_lowercase);
    let classic = Resolution::Classic {
        json: flag("resolveJsonModule") == Some(true),
    };
    // `resolveJsonModule`, unset, is on for `module` Node20 (102) and NodeNext (199).
    let node16 = Resolution::Node16 {
        json: flag("resolveJsonModule").unwrap_or_else(|| match &options["module"] {
            Value::Number(n) => matches!(n.as_u64(), Some(102 | 199)),
            _ => matches!(named("module").as_deref(), Some("node20" | "nodenext")),
        }),
    };
    let resolution = match (&options["moduleResolution"], &options["module"]) {
        (Value::Number(n), _) => match n.as_u64() {
            Some(1) => classic,
            Some(2) => Resolution::Node10,
            Some(3 | 99) => node16,
            _ => Resolution::Other,
        },
        (Value::String(_), _) => match named("moduleResolution").as_deref() {
            Some("node10" | "node") => Resolution::Node10,
            Some("classic") => classic,
            Some("node16" | "nodenext") => node16,
            _ => Resolution::Other,
        },
        (_, Value::Number(n)) => match n.as_u64() {
            Some(1) => Resolution::Node10,
            Some(100..=199) => node16,
            Some(200) => Resolution::Other,
            _ => classic,
        },
        (_, Value::String(_)) => match named("module").as_deref() {
            Some("commonjs") => Resolution::Node10,
            Some("node16" | "node18" | "node20" | "nodenext") => node16,
            Some("preserve") => Resolution::Other,
            _ => classic,
        },
        _ => match &options["target"] {
            Value::Number(n) if n.as_u64().is_some_and(|t| t >= 2) => classic,
            Value::String(_) if !matches!(named("target").as_deref(), Some("es3" | "es5")) => {
                classic
            }
            _ => Resolution::Node10,
        },
    };
    project::TakesJs {
        js: flag("allowJs").unwrap_or_else(|| flag("checkJs").unwrap_or(false)),
        jsx,
        resolution,
        type_roots: options["typeRoots"].as_array().map(|roots| {
            roots
                .iter()
                .filter_map(|r| r.as_str().map(str::to_string))
                .collect()
        }),
        raw: false,
        synthetic_default: crate::tsconfig::synthetic_default(
            flag("allowSyntheticDefaultImports"),
            flag("esModuleInterop"),
            match &options["module"] {
                Value::Number(n) => match n.as_u64() {
                    Some(4) => Some("system"),
                    Some(100..=199) => Some("nodenext"),
                    Some(200) => Some("preserve"),
                    _ => None,
                },
                other => other.as_str(),
            },
            resolution,
        ),
        no_lib: flag("noLib").unwrap_or(false),
        arbitrary_extensions: flag("allowArbitraryExtensions") == Some(true),
        libraries: options
            .as_object()
            .map(crate::tsconfig::Libraries::of)
            .unwrap_or_default(),
        preserve_symlinks: flag("preserveSymlinks") == Some(true),
    }
}

/// [`project::Texts`] of the texts a host sent (`all`), then, for a project over the disk, of the
/// disk.
fn sent_texts(all: &[(String, String)], disk: bool) -> impl Fn(&str) -> Option<String> + '_ {
    let sent: HashMap<&str, &str> = all.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
    move |path| match sent.get(path) {
        Some(text) => Some((*text).to_string()),
        None if disk => crate::disk::disk_text(path),
        None => None,
    }
}

/// The texts of a list the host sent (none where it sent no list).
fn strings(list: &Value) -> Vec<String> {
    list.as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect()
}

/// Each `{path, text}` of a list the host sent.
fn texts(list: &Value) -> Result<Vec<(String, String)>, String> {
    list.as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .map(|f| {
            let path = f["path"].as_str().ok_or("a held file with no path")?;
            let text = f["text"].as_str().ok_or("a held file with no text")?;
            Ok((path.to_string(), text.to_string()))
        })
        .collect()
}

/// The folder of a tsconfig path, as `rootFromTsConfigPath` reads it; none for a relative one.
fn root_of(config: &str) -> Option<String> {
    crate::glob_eval::root_from_tsconfig_path(config)
}

/// The project `held` names, read from the texts the host sent.
pub fn load(held: &Value) -> Result<Project, String> {
    load_with(held, &reader::Matchers::none())
}

/// A version of a held project as a link keeps it (finding 4745): read once from the texts the
/// host sent with it, and named after by its number and version alone. eess-ts freezes a
/// population at its first collection until `resetProjectCache()`; the host names, for each
/// request, the version that population was collected from, so a rule is judged over the files
/// and texts eess-ts's caches hold for it.
pub struct Kept {
    /// Its read: made when it was sent, or, sent with a request that reads nothing of it (a fact
    /// read off the plan, finding 6030), when a request first reads it ([`Kept::project`]).
    pub project: Option<Arc<Project>>,
    /// What the host sent: its options (a `tsconfig()` rule reads them) and its texts (a preset
    /// over it discovers its rules in them again).
    pub sent: Arc<Value>,
}

impl Kept {
    /// `{"id", "version", "realm"?, "tsConfigPath", "options", "files", "also"?, "order"?, "disk",
    /// "roots"?}`, as a request's `heldProjects` sends it: its name ([`version_key`]) and the
    /// version read, which the process shares while this is kept ([`shared`]).
    pub fn read(sent: Value) -> Result<(String, Kept), String> {
        let (name, mut kept) = Kept::unread(sent)?;
        kept.project()?;
        Ok((name, kept))
    }

    /// [`Kept::read`], its texts not read yet: a request whose every fact is read off the plan
    /// reads none of them, and the version is read when a later request first reads it.
    pub fn unread(sent: Value) -> Result<(String, Kept), String> {
        let name = version_key(&sent).ok_or("a held project sent with no id or version")?;
        let sent = Arc::new(sent);
        Ok((
            name,
            Kept {
                project: None,
                sent,
            },
        ))
    }

    /// The version's read, read from what the host sent where it is not yet, and then shared while
    /// this is kept ([`shared`]).
    pub fn project(&mut self) -> Result<Arc<Project>, String> {
        if let Some(project) = &self.project {
            return Ok(Arc::clone(project));
        }
        let project = Arc::new(load(&self.sent)?);
        share(&self.sent, &project);
        self.project = Some(Arc::clone(&project));
        Ok(project)
    }
}

/// A version of a project built by hand some link of the process keeps ([`Kept`]): what the host
/// sent and its read, by the host's realm, number and version ([`realm_key`]).
type Shared = Vec<(String, Weak<Value>, Weak<Project>)>;

/// The versions of projects built by hand the process's links keep, while one keeps each (finding
/// 5692): a token a hand-written function asks inside a rule's call back is asked on the next
/// handle, which is judged on the read the rule's link made of the same version, not sent its texts
/// and read again. Named with the host's realm (the module that numbers its projects: Node's
/// workers share this library, and each numbers its own from one).
static SHARED: Mutex<Shared> = Mutex::new(Vec::new());

/// The name a version is shared by: the realm, number and version a host names it by; `None`
/// where it names no realm.
fn realm_key(held: &Value) -> Option<String> {
    Some(format!(
        "{}\u{0}{}",
        held.get("realm")?.as_str()?,
        version_key(held)?
    ))
}

/// `sent`, read as `project`, shared while a link keeps it.
fn share(sent: &Arc<Value>, project: &Arc<Project>) {
    let Some(key) = realm_key(sent) else {
        return;
    };
    let mut shared = SHARED.lock().unwrap_or_else(PoisonError::into_inner);
    shared.retain(|(k, s, _)| *k != key && s.strong_count() > 0);
    shared.push((key, Arc::downgrade(sent), Arc::downgrade(project)));
}

/// What the host sent of the version `held` names (`{"id", "version", "realm"}`) and its read,
/// where some link of the process keeps it now.
pub fn shared(held: &Value) -> Option<(Arc<Value>, Arc<Project>)> {
    let key = realm_key(held)?;
    let shared = SHARED.lock().unwrap_or_else(PoisonError::into_inner);
    let (_, sent, project) = shared.iter().find(|(k, _, _)| *k == key)?;
    Some((sent.upgrade()?, project.upgrade()?))
}

/// The name a version of a held project is kept by: its number and version; `None` for a held
/// value that names no version (its texts sent with the plan itself, read for that request).
pub fn version_key(held: &Value) -> Option<String> {
    Some(format!(
        "{}\u{0}{}",
        held.get("id")?.as_u64()?,
        held.get("version")?.as_u64()?
    ))
}

/// A held value that names a version the link keeps (`{"id", "version"}`, no texts).
pub fn reference(held: &Value) -> Option<String> {
    if held.get("files").is_some() {
        return None;
    }
    version_key(held)
}

/// Each version of a held project `request` names that `kept` does not hold, as
/// `{"id", "version"}`: the host sends it again (a link keeps at most so many, finding 4164).
pub fn missing(request: &Value, kept: &HashMap<String, Kept>) -> Vec<Value> {
    fn walk(v: &Value, kept: &HashMap<String, Kept>, out: &mut Vec<Value>) {
        match v {
            Value::Array(list) => list.iter().for_each(|x| walk(x, kept, out)),
            Value::Object(o) => {
                for (k, x) in o {
                    if k == "heldProjects" {
                        continue;
                    }
                    if k == "held"
                        && let Some(name) = reference(x)
                    {
                        let named = serde_json::json!({ "id": x["id"], "version": x["version"] });
                        if !kept.contains_key(&name) && !out.contains(&named) {
                            out.push(named);
                        }
                        continue;
                    }
                    walk(x, kept, out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(request, kept, &mut out);
    out
}

/// Each version of a project built by hand `request` names with the host's realm that `kept` does
/// not hold and some link of the process keeps ([`shared`]), kept in `kept` as that link read it
/// (finding 5696): a rule a hand-written function asks inside a call back of a rule over the same
/// version is judged on that read, not sent its texts and read again.
pub fn keep_shared(request: &Value, kept: &mut HashMap<String, Kept>) {
    match request {
        Value::Array(list) => list.iter().for_each(|x| keep_shared(x, kept)),
        Value::Object(o) => {
            for (k, x) in o {
                if k == "heldProjects" {
                    continue;
                }
                if k == "held"
                    && let Some(name) = reference(x)
                {
                    if !kept.contains_key(&name)
                        && let Some((sent, project)) = shared(x)
                    {
                        let project = Some(project);
                        kept.insert(name, Kept { project, sent });
                    }
                    continue;
                }
                keep_shared(x, kept);
            }
        }
        _ => {}
    }
}

/// The tsconfig of a held project's `paths` or `rootDirs` given as options, and its text: those,
/// and `baseUrl`, alone, in the folder TypeScript reads `paths` from (`pathsBasePath`, else the
/// tsconfig's); `rootDirs` come absolute, as TypeScript's options hold them.
fn paths_tsconfig(
    options: &Value,
    paths: Option<&Value>,
    root_dirs: Option<&Value>,
    config_path: &str,
) -> (String, String) {
    let folder = options["pathsBasePath"]
        .as_str()
        .map(str::to_string)
        .or_else(|| root_of(config_path))
        .unwrap_or_else(|| "/".to_string());
    let path = format!("{}/tsconfig.eess-held.json", folder.trim_end_matches('/'));
    let mut compiler = serde_json::Map::new();
    if let Some(paths) = paths {
        compiler.insert("paths".to_string(), paths.clone());
    }
    if let Some(roots) = root_dirs {
        compiler.insert("rootDirs".to_string(), roots.clone());
    }
    if let Some(base) = options.get("baseUrl").filter(|b| b.is_string()) {
        compiler.insert("baseUrl".to_string(), base.clone());
    }
    let text = serde_json::json!({ "compilerOptions": compiler }).to_string();
    (path, text)
}

/// `resolve`, each name asked once per folder and mode (finding 5796): what an import resolves to
/// is a function of the folder it is written in, never of its file ([`crate::judging::resolve_imported_in`]
/// reads the file's folder alone), as the program's resolution cache keeps it per folder (finding
/// 5746). In a project in memory a package's or a Node module's name resolves to nothing only after
/// every ancestor's `node_modules` is looked in, in each of TypeScript's passes: once per folder,
/// not once per file that imports it.
fn once_per_folder(
    resolve: impl Fn(&str, &str, project::Mode) -> Option<String> + Sync,
) -> impl Fn(&str, &str, project::Mode) -> Option<String> + Sync {
    let resolved: Mutex<HashMap<(PathBuf, String, project::Mode), Option<String>>> =
        Mutex::default();
    move |path, s, mode| {
        let Some(dir) = Path::new(path).parent() else {
            return resolve(path, s, mode);
        };
        let key = (dir.to_path_buf(), s.to_string(), mode);
        if let Some(known) = resolved
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
        {
            return known.clone();
        }
        let found = resolve(path, s, mode);
        resolved
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, found.clone());
        found
    }
}

/// How a held project's program resolves an import: of a file, a specifier, in a mode.
type Resolve<'r> = &'r (dyn Fn(&str, &str, project::Mode) -> Option<String> + Sync);

/// Each file the host selects, read for what `matchers` match, its imports resolved by `resolve`,
/// as `project::load` makes a module's edges from the reader's.
fn read_selected(
    files: Vec<(String, String)>,
    matchers: &reader::Matchers,
    takes: &project::TakesJs,
    verbatim: bool,
    texts: &(dyn Fn(&str) -> Option<String> + Sync),
    resolve: Resolve,
) -> Result<Vec<File>, String> {
    let read = crate::pool::map_owned(files, |(path, text)| {
        reader::read_held(&path, text, matchers)
    });
    let modules = crate::pool::map_owned(project::held_parsed(read)?, |mut facts| {
        let path = facts.file.clone();
        facts.edges.sort_by_key(|e| e.pos);
        // A JavaScript file the program does not take has no imports: the program collects
        // a file's module references (`imports`, which eess-ts's edges read) only for the
        // files it holds (finding 5682).
        if takes.leaves_out(&path) {
            facts.edges.clear();
        }
        // The file's module format, from the `package.json` texts the host sent (finding 5745).
        let file = project::file_mode(&path, takes.resolution, texts);
        let edges = project::module_edges(
            std::mem::take(&mut facts.edges),
            verbatim,
            takes.resolution,
            file,
            &|s, mode| resolve(&path, s, mode),
        );
        File::read(path, edges, facts)
    });
    Ok(modules)
}

/// The edges of the files read as the program answers them: through its module resolution cache
/// (finding 5746), in the order the caller's ts-morph project made its files (`order`, finding
/// 5794), and none to a file that is no module (finding 5790).
fn through_the_program(
    read: &mut Vec<File>,
    held: &Value,
    takes: &project::TakesJs,
    custom_conditions: &[String],
    texts: project::Texts,
    resolver: &ResolverGeneric<Held>,
    resolve: Resolve,
) {
    let order = strings(&held["order"]);
    let outside = |path: &str| {
        let text = texts(path)?;
        Some(project::edges_of(
            path,
            text,
            takes.resolution,
            texts,
            &|s, mode| resolve(path, s, mode),
        ))
    };
    project::held_through_cache(
        read,
        &order,
        takes,
        custom_conditions,
        texts,
        resolver,
        &outside,
    );
    project::unresolve_scripts(
        read,
        &|path| texts(path).is_none_or(|text| project::is_module_text(path, &text)),
        texts,
        &|folder, name| project::is_installed(resolver, folder, name),
    );
}

/// [`load`], each file read for what `matchers` match: a preset's built rules (`crate::presets`).
pub fn load_with(held: &Value, matchers: &reader::Matchers) -> Result<Project, String> {
    // A version named by number is read from the link that keeps it ([`Kept`]), never as a
    // project of no files.
    if reference(held).is_some() {
        return Err(
            "a held project named by its version is read from the link that keeps it".to_string(),
        );
    }
    let files = texts(&held["files"])?;
    let also = texts(&held["also"])?;
    let disk = held["disk"].as_bool() == Some(true);
    let options = &held["options"];
    let config_path = held["tsConfigPath"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    // `paths` are applied from a tsconfig on the disk, as `project()` applies them; a project in
    // memory has none the resolver can read.
    let config_file = options["configFilePath"]
        .as_str()
        .filter(|p| disk && Path::new(p).is_file());
    let paths = options.get("paths").filter(|p| p.is_object());
    // `rootDirs` read for a relative name (finding 6055), as `paths` are, from the same tsconfig.
    let root_dirs = options.get("rootDirs").filter(|r| r.is_array());
    let maps_paths = config_file.is_some() && (paths.is_some() || root_dirs.is_some());
    let verbatim = options["verbatimModuleSyntax"].as_bool() == Some(true);
    let no_resolve = options["noResolve"].as_bool() == Some(true);
    let takes = takes_js(options);
    // The conditions a package's `exports` are read under, as a project read from its tsconfig
    // reads them (finding 5748).
    let custom_conditions =
        crate::tsconfig::with_implied(strings(&options["customConditions"]), takes.resolution);
    if takes
        .type_roots
        .as_deref()
        .is_some_and(|roots| roots.iter().any(|r| !r.starts_with('/')))
    {
        return Err(format!("{config_path}: {}", project::RELATIVE_TYPE_ROOT));
    }
    let mut all: Vec<(String, String)> = files.iter().chain(also.iter()).cloned().collect();
    let also: HashMap<String, String> = also.into_iter().collect();
    // `paths` given as options, with no tsconfig on the disk that holds them (a project in memory):
    // a tsconfig of those options only, held beside the files, which the resolver reads as it reads
    // one on the disk; from the folder TypeScript reads them from (`pathsBasePath`, else the
    // tsconfig's).
    let written = (config_file.is_none() && (paths.is_some() || root_dirs.is_some()))
        .then(|| paths_tsconfig(options, paths, root_dirs, &config_path));
    let written = written.map(|(path, text)| {
        all.push((path.clone(), text));
        path
    });
    let tsconfig = config_file
        .filter(|_| maps_paths)
        .or(written.as_deref())
        .map(str::to_string);
    let resolver = ResolverGeneric::new_with_file_system(
        Held::of(&all, disk),
        project::resolve_options(&custom_conditions, tsconfig.as_deref()),
    );
    let held_paths: HashSet<&str> = all.iter().map(|(p, _)| p.as_str()).collect();
    let texts = sent_texts(&all, disk);
    // With `noResolve` the program gives a specifier only a file it holds, and an import of a file
    // that waits on `jsx` too.
    let resolve = once_per_folder(|path: &str, s: &str, mode: project::Mode| {
        crate::judging::resolve_imported_in(&resolver, path, s, &takes, mode, &texts)
            .filter(|t| !((no_resolve || takes.wants_jsx(t)) && !held_paths.contains(t.as_str())))
    });
    let mut read = read_selected(files, matchers, &takes, verbatim, &texts, &resolve)?;
    through_the_program(
        &mut read,
        held,
        &takes,
        &custom_conditions,
        &texts,
        &resolver,
        &resolve,
    );
    let holds = held_paths.iter().map(|p| (*p).to_string()).collect();
    let written = written.and_then(|path| all.iter().find(|(p, _)| *p == path).cloned());
    // A `project()`/`workspace()` the caller took in hand names its tsconfigs' folders; any other
    // project, its own tsconfig's.
    let roots = match held["roots"] {
        Value::Array(_) => strings(&held["roots"]),
        _ => root_of(&config_path).into_iter().collect(),
    };
    let made_of = match held["configs"] {
        Value::Array(_) => strings(&held["configs"]),
        _ => config_file.map(str::to_string).into_iter().collect(),
    };
    Ok(Project {
        config_path: config_path.clone(),
        custom_conditions,
        maps_paths,
        takes_js: takes.clone(),
        roots,
        brought_in: Arc::new(if disk {
            brought_in(&made_of, &read)
        } else {
            HashSet::new()
        }),
        files: read,
        held: Some(Arc::new(Resolving {
            tsconfig,
            also,
            written,
            holds,
            no_resolve,
            takes_js: takes.clone(),
            disk,
        })),
        exports: std::sync::OnceLock::new(),
        // The host's program reads its type packages; which they are is read from its options
        // (finding 5910).
        type_packages: type_packages(options, &all, &takes, disk),
        read: 0,
        content: String::new(),
        text_keys: Vec::new(),
    })
}

/// The files an import brought into a project over the disk that was made of the tsconfigs `made_of`
/// ([`Project::brought_in`]). The caller's ts-morph project does not tell them from the files a tsconfig
/// takes in, nor from one the caller made in it: so each is one that no tsconfig takes in and that another
/// file of the project leads to. A project made of none, or of one that cannot be read now, has none.
fn brought_in(made_of: &[String], files: &[File]) -> HashSet<String> {
    let read: Result<Vec<_>, _> = made_of.iter().map(|p| crate::tsconfig::read(p)).collect();
    let configs = read.unwrap_or_default();
    if configs.is_empty() {
        return HashSet::new();
    }
    let taken: HashSet<&String> = configs.iter().flat_map(|c| &c.files).collect();
    let edges = files.iter().flat_map(|f| &f.edges);
    let led_to: HashSet<&String> = edges.filter_map(|e| e.resolved_path.as_ref()).collect();
    let paths = files.iter().map(|f| &f.path);
    paths
        .filter(|p| !taken.contains(p) && led_to.contains(p))
        .cloned()
        .collect()
}

/// The type packages a held project's program reads as automatic type directives (finding 5910):
/// in memory, none where the host sent no file in a `node_modules` folder or a type root (its
/// program finds none); over the disk, as a project read from its tsconfig finds them, from the
/// folder of the tsconfig its options name (`configFilePath`). `None` where they are not known:
/// a project over the disk with no tsconfig named (its program looks from the host's working
/// folder), or one in memory that holds such a file.
fn type_packages(
    options: &Value,
    sent: &[(String, String)],
    takes: &project::TakesJs,
    disk: bool,
) -> Option<Vec<String>> {
    let roots = takes.type_roots.as_deref().unwrap_or_default();
    if !disk {
        let holds = sent.iter().any(|(path, _)| {
            path.contains("/node_modules/") || roots.iter().any(|r| path.starts_with(r.as_str()))
        });
        return (!holds).then(Vec::new);
    }
    let config_path = options["configFilePath"].as_str()?;
    let root = Path::new(config_path)
        .parent()?
        .to_string_lossy()
        .into_owned();
    let config = crate::tsconfig::Config {
        path: config_path.to_string(),
        root,
        files: Vec::new(),
        listed: 0,
        directories: Vec::new(),
        verbatim_module_syntax: false,
        custom_conditions: Vec::new(),
        maps_paths: false,
        no_resolve: false,
        type_roots: takes.type_roots.as_deref().map(<[String]>::to_vec),
        types: options["types"].as_array().map(|types| {
            types
                .iter()
                .filter_map(|t| t.as_str().map(str::to_string))
                .collect()
        }),
        preserve_symlinks: options["preserveSymlinks"].as_bool() == Some(true),
        node_resolution: matches!(takes.resolution, Resolution::Node16 { .. }),
        allow_js: takes.js,
        jsx: takes.jsx,
        resolution: takes.resolution,
        reference_extensions: Vec::new(),
        synthetic_default: takes.synthetic_default,
        no_lib: takes.no_lib,
        arbitrary_extensions: takes.arbitrary_extensions,
        libraries: takes.libraries.clone(),
        options_key: 0,
    };
    project::automatic_type_files(&config).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Where each import of the first file of a held project at `/w` of `files` resolves to, read
    /// with `options`.
    fn first_file_edges(files: &Value, options: Value) -> Vec<Option<String>> {
        let held =
            json!({ "tsConfigPath": "/w/tsconfig.json", "options": options, "files": files });
        let project = load(&held).unwrap();
        project.files[0]
            .edges
            .iter()
            .map(|e| e.resolved_path.clone())
            .collect()
    }

    /// ADR-028 clause 2: a project taken in hand holds the files its tsconfig takes in, those the caller made in it and
    /// those an import brought in, all alike. The last are the ones no tsconfig takes in that another file leads to. Of a
    /// project in memory, or made of no tsconfig, every file is the caller's.
    #[test]
    fn what_an_import_brought_into_a_project_taken_in_hand_is_told_from_what_the_caller_made() {
        let dir =
            std::env::temp_dir().join(format!("eess-ts-held-brought-in-{}", std::process::id()));
        for folder in ["a", "b"] {
            std::fs::create_dir_all(dir.join(folder)).unwrap();
        }
        let dir = std::fs::canonicalize(&dir).unwrap();
        let at = |file: &str| dir.join(file).to_string_lossy().into_owned();
        let texts = [
            ("a/f.ts", "import { x } from '../b/x'\nexport const y = x\n"),
            ("b/x.ts", "export const x = 1\n"),
        ];
        for (file, text) in texts {
            std::fs::write(at(file), text).unwrap();
        }
        std::fs::write(at("a/tsconfig.json"), r#"{ "include": ["*.ts"] }"#).unwrap();
        let made = [texts.as_slice(), &[("a/made.ts", "export const z = 1\n")]].concat();
        let files: Vec<Value> = made
            .iter()
            .map(|(file, text)| json!({ "path": at(file), "text": text }))
            .collect();
        let brought_in = |disk: bool, options: Value, configs: Value| {
            let mut held = json!({ "id": 1, "tsConfigPath": at("a/tsconfig.json"), "options": options, "files": files, "disk": disk });
            if configs.is_array() {
                held["configs"] = configs;
            }
            let project = load(&held).unwrap();
            assert_eq!(project.files.len(), 3);
            let mut paths: Vec<String> = project.brought_in.iter().cloned().collect();
            paths.sort_unstable();
            paths
        };
        let config = at("a/tsconfig.json");
        let imported = [at("b/x.ts")];
        assert_eq!(brought_in(true, json!({}), json!([config])), imported);
        assert_eq!(
            brought_in(true, json!({ "configFilePath": config }), Value::Null),
            imported
        );
        assert!(brought_in(true, json!({}), Value::Null).is_empty());
        assert!(brought_in(false, json!({ "configFilePath": config }), Value::Null).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_project_in_memory_is_read_from_the_texts_the_host_sent_and_its_imports_resolve_among_them()
    {
        let held = json!({
            "id": 1,
            "tsConfigPath": "/app/tsconfig.json",
            "options": {},
            "disk": false,
            "files": [
                { "path": "/app/src/b.ts", "text": "import { a } from './a.js'\nimport x from 'nowhere'\nexport const b = a\n" },
                { "path": "/app/src/a.ts", "text": "export const a = 1\n" },
            ],
        });
        let project = load(&held).unwrap();
        let paths: Vec<&str> = project.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["/app/src/b.ts", "/app/src/a.ts"]);
        let edges = &project.files[0].edges;
        assert_eq!(edges.len(), 2);
        assert_eq!(edges[0].resolved_path.as_deref(), Some("/app/src/a.ts"));
        assert_eq!(edges[1].resolved_path, None);
        assert_eq!(project.roots, ["/app"]);
        assert_eq!(project.config_path, "/app/tsconfig.json");
    }

    /// An import of a file TypeScript reads as no module names no file, as stock's edge names none
    /// (finding 5790): a script the host selects, one only its program holds (`also`), and one a
    /// package's own name leads to, by an import and an `import()` call; a module names its file.
    /// Before, each named the file.
    #[test]
    fn an_import_of_a_file_that_is_no_module_names_no_file() {
        let held = json!({
            "tsConfigPath": "/w/tsconfig.json",
            "options": { "module": 199, "moduleResolution": 99 },
            "files": [
                { "path": "/w/src/main.ts", "text": "import '../lib/rel'\nimport '../lib/rels'\nimport 'selfpkg/s'\nimport '../lib/mod'\nexport const a = import('../lib/rels.js')\n" },
                { "path": "/w/lib/rels.ts", "text": "const rels = 1\n" },
                { "path": "/w/lib/s.ts", "text": "const s = 1\n" },
                { "path": "/w/lib/mod.ts", "text": "export const m = 1\n" },
            ],
            "also": [
                { "path": "/w/lib/rel.d.ts", "text": "declare const rel: number\n" },
                { "path": "/w/package.json", "text": r#"{ "name": "selfpkg", "exports": { "./s": "./lib/s.js" } }"# },
            ],
        });
        let project = load(&held).unwrap();
        let edges: Vec<Option<&str>> = project.files[0]
            .edges
            .iter()
            .map(|e| e.resolved_path.as_deref())
            .collect();
        assert_eq!(edges, [None, None, None, Some("/w/lib/mod.ts"), None]);
        assert_eq!(project.files.len(), 4);
    }

    #[test]
    fn a_file_the_callers_list_leaves_out_is_resolved_to_and_not_selected() {
        let held = json!({
            "tsConfigPath": "/t/tsconfig.json",
            "options": {},
            "files": [{ "path": "/t/a.ts", "text": "import './hidden'\n" }],
            "also": [{ "path": "/t/hidden/index.ts", "text": "export {}\n" }],
        });
        let project = load(&held).unwrap();
        assert_eq!(project.files.len(), 1);
        assert_eq!(
            project.files[0].edges[0].resolved_path.as_deref(),
            Some("/t/hidden/index.ts")
        );
    }

    #[test]
    fn paths_given_as_options_resolve_in_memory() {
        let held = json!({
            "tsConfigPath": "/tsconfig.json",
            "options": { "baseUrl": "/", "paths": { "@app/*": ["src/*"] } },
            "files": [
                { "path": "/src/feature/index.ts", "text": "import { old } from '@app/legacy/index.js'\nimport { old as o } from '../legacy/index.js'\n" },
                { "path": "/src/legacy/index.ts", "text": "export const old = 1\n" },
            ],
        });
        let project = load(&held).unwrap();
        let resolved: Vec<Option<&str>> = project.files[0]
            .edges
            .iter()
            .map(|e| e.resolved_path.as_deref())
            .collect();
        assert_eq!(
            resolved,
            [Some("/src/legacy/index.ts"), Some("/src/legacy/index.ts")]
        );
        assert_eq!(project.files.len(), 2);
    }

    /// A project in memory resolves as the loaded one does (finding 6055, the `ts-loader` cases
    /// `*-root-dirs`, `*-other-extensions*` and `*-odd-package-json*`): `rootDirs` given as options
    /// read a relative name under another root; a declaration of an extension TypeScript does not
    /// know is the import's only with `allowArbitraryExtensions`; a `package.json` that is not JSON
    /// reads as `{}`, and `exports` of `0` as none.
    #[test]
    fn a_held_project_reads_root_dirs_other_extensions_and_odd_package_files() {
        let files = json!([
            { "path": "/w/src/main.ts", "text": "import { gen } from './gen'\nimport style from './style.css'\nimport { b } from 'broken'\nimport { z } from 'zero'\n" },
            { "path": "/w/generated/gen.ts", "text": "export const gen = 1\n" },
            { "path": "/w/src/style.d.css.ts", "text": "declare const s: string\nexport default s\n" },
            { "path": "/w/node_modules/broken/package.json", "text": "{ not json\n" },
            { "path": "/w/node_modules/broken/index.d.ts", "text": "export declare const b: number\n" },
            { "path": "/w/node_modules/zero/package.json", "text": r#"{ "name": "zero", "exports": 0, "types": "z.d.ts" }"# },
            { "path": "/w/node_modules/zero/z.d.ts", "text": "export declare const z: number\n" },
        ]);
        let some = |p: &str| Some(p.to_string());
        // CommonJS (node10), NodeNext, then ESNext (classic, which reads no package outside `@types`)
        for (module, packages) in [(1, true), (199, true), (99, false)] {
            let options = json!({ "module": module, "rootDirs": ["/w/src", "/w/generated"] });
            let package = |p: &str| packages.then(|| p.to_string());
            assert_eq!(
                first_file_edges(&files, options),
                [
                    some("/w/generated/gen.ts"),
                    None,
                    package("/w/node_modules/broken/index.d.ts"),
                    package("/w/node_modules/zero/z.d.ts"),
                ],
                "module {module}"
            );
        }
        let allowed = json!({ "module": 1, "allowArbitraryExtensions": true });
        assert_eq!(
            first_file_edges(&files, allowed)[1],
            some("/w/src/style.d.css.ts")
        );
    }

    /// A held value that names a version by number holds no texts: it is never read as a project
    /// of no files, only from the link that keeps it (finding 4745).
    #[test]
    fn a_version_named_by_number_is_never_read_as_a_project_of_no_files() {
        let named = json!({ "id": 3, "version": 9 });
        assert_eq!(reference(&named).as_deref(), Some("3\u{0}9"));
        assert!(load(&named).is_err());
        let sent = json!({ "id": 3, "version": 9, "tsConfigPath": "/tsconfig.json", "options": {}, "files": [] });
        assert_eq!(reference(&sent), None);
        assert_eq!(version_key(&sent).as_deref(), Some("3\u{0}9"));
        let request = json!({ "plan": { "chain": [{ "name": "modules", "args": [{ "held": named }] }] },
            "heldProjects": [{ "held": { "id": 4, "version": 1 } }] });
        assert_eq!(
            missing(&request, &HashMap::new()),
            [json!({ "id": 3, "version": 9 })]
        );
    }

    #[test]
    fn a_project_in_memory_never_reads_the_disk() {
        let dir = std::env::current_dir().unwrap();
        let cargo = dir.join("Cargo.toml").to_string_lossy().into_owned();
        let held = json!({
            "tsConfigPath": dir.join("tsconfig.json").to_string_lossy(),
            "options": {},
            "files": [{ "path": dir.join("x.ts").to_string_lossy(), "text": "import './Cargo.toml'\nimport './src/lib.rs'\n" }],
        });
        let project = load(&held).unwrap();
        assert!(Path::new(&cargo).is_file());
        assert!(
            project.files[0]
                .edges
                .iter()
                .all(|e| e.resolved_path.is_none())
        );
    }

    /// Over the disk, the held files are the host's and every other path is the disk's: a link
    /// read and a path made real there; in memory, a path the host did not send is not found.
    #[cfg(unix)]
    #[test]
    fn a_project_over_the_disk_reads_links_and_real_paths_from_it() {
        let dir = std::env::temp_dir().join(format!("eess-ts-held-disk-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("real")).unwrap();
        std::fs::write(dir.join("real/x.ts"), "export const x = 1\n").unwrap();
        std::os::unix::fs::symlink("real", dir.join("link")).unwrap();
        let dir = std::fs::canonicalize(&dir).unwrap();
        let held_file = dir.join("held.ts");
        let texts = [(
            held_file.to_string_lossy().into_owned(),
            "export {}\n".to_string(),
        )];
        let disk = Held::of(&texts, true);
        assert_eq!(disk.canonicalize(&held_file).unwrap(), held_file);
        assert_eq!(
            disk.canonicalize(&dir.join("link/x.ts")).unwrap(),
            dir.join("real/x.ts")
        );
        assert_eq!(
            disk.read_link(&dir.join("link")).unwrap(),
            Path::new("real")
        );
        assert!(disk.read_link(&held_file).is_err());
        assert_eq!(
            disk.read(&dir.join("link/x.ts")).unwrap(),
            b"export const x = 1\n"
        );
        let memory = Held::of(&texts, false);
        assert!(memory.canonicalize(&dir.join("real/x.ts")).is_err());
        assert!(memory.read(&dir.join("real/x.ts")).is_err());
        let none = <Held as FileSystem>::new();
        assert!(none.metadata(&held_file).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The options the host sent: its `customConditions` and `roots` kept, `noResolve` giving a
    /// specifier only a file the host holds, and `paths` of a project whose tsconfig is named
    /// relatively written beside the files at `/`.
    /// A held project's options imply `classic` as a tsconfig's do (finding 5683): a name is a
    /// file, never a folder's index.
    #[test]
    fn a_held_project_resolves_as_classic_where_its_options_imply_it() {
        let files = json!([
            { "path": "/w/src/main.ts", "text": "import { s } from '../lib/s'\nimport { t } from '../lib/t'\nimport { far } from 'far'\n" },
            { "path": "/w/lib/s/index.ts", "text": "export const s = 1\n" },
            { "path": "/w/lib/t.ts", "text": "export const t = 1\n" },
            { "path": "/w/far.ts", "text": "export const far = 1\n" },
        ]);
        let edges = |options: Value| first_file_edges(&files, options);
        let some = |p: &str| Some(p.to_string());
        // ScriptTarget ES2020 (7), no module: classic
        assert_eq!(
            edges(json!({ "target": 7 })),
            [None, some("/w/lib/t.ts"), some("/w/far.ts")]
        );
        // ModuleKind CommonJS (1): node10, which finds the folder's index and no file by a bare name
        assert_eq!(
            edges(json!({ "module": 1 })),
            [some("/w/lib/s/index.ts"), some("/w/lib/t.ts"), None]
        );
        // classic with `typeRoots` looks in them (finding 5700); a relative one, which the
        // compiler reads from the host's current folder, is refused by name
        let rooted = load(&json!({
            "tsConfigPath": "/w/tsconfig.json",
            "options": { "module": 99, "typeRoots": ["/w/types"] },
            "files": files,
        }));
        assert!(rooted.is_ok());
        let refused = load(&json!({
            "tsConfigPath": "/w/tsconfig.json",
            "options": { "module": 99, "typeRoots": ["types"] },
            "files": files,
        }));
        assert!(refused.is_err_and(|why| why.contains("finding 5700")));
    }

    /// Every module resolution looks for a bare name no package declares in the type roots
    /// (finding 5717): `node10` before a package's JavaScript, `bundler` only where it finds
    /// nothing at all. A relative type root is refused by name under each.
    #[test]
    fn a_held_project_looks_in_its_type_roots_under_every_resolution() {
        let files = json!([
            { "path": "/w/src/main.ts", "text": "import { foo } from 'foo'\nimport { js } from 'js'\n" },
            { "path": "/w/types/foo.d.ts", "text": "export declare const foo: number\n" },
            { "path": "/w/types/js/index.d.ts", "text": "export declare const js: number\n" },
            { "path": "/w/node_modules/js/index.js", "text": "exports.js = 1\n" },
        ]);
        let edges = |options: Value| first_file_edges(&files, options);
        let some = |p: &str| Some(p.to_string());
        assert_eq!(
            edges(json!({ "module": 1, "typeRoots": ["/w/types"] })),
            [some("/w/types/foo.d.ts"), some("/w/types/js/index.d.ts")]
        );
        assert_eq!(
            edges(json!({ "module": 99, "moduleResolution": 100, "typeRoots": ["/w/types"] })),
            [some("/w/types/foo.d.ts"), None]
        );
        assert_eq!(edges(json!({ "module": 1 })), [None, None]);
        let refused = load(&json!({
            "tsConfigPath": "/w/tsconfig.json",
            "options": { "module": 99, "moduleResolution": 100, "typeRoots": ["types"] },
            "files": files,
        }));
        assert!(refused.is_err_and(|why| why.contains("finding 5717")));
    }

    /// A package's `exports` are read under the conditions of each import's mode (finding 5748):
    /// under `bundler` `import` for an import and `require` for `import x = require()`; under
    /// `node16` `types`, `require` and `node` for an import, as a project read from its tsconfig.
    #[test]
    fn a_held_project_reads_a_package_s_exports_under_each_import_s_conditions() {
        let files = json!([
            { "path": "/w/src/main.ts", "text": "import { a } from 'pexp'\nimport r = require('pexp')\nexport const all = [a, r]\n" },
            { "path": "/w/node_modules/pexp/package.json", "text": r#"{ "name": "pexp", "exports": { ".": { "import": { "types": "./esm.d.ts" }, "require": { "types": "./cjs.d.ts" }, "default": "./def.d.ts" } } }"# },
            { "path": "/w/node_modules/pexp/esm.d.ts", "text": "export declare const a: number\n" },
            { "path": "/w/node_modules/pexp/cjs.d.ts", "text": "export declare const a: number\n" },
            { "path": "/w/node_modules/pexp/def.d.ts", "text": "export declare const a: number\n" },
        ]);
        let edges = |options: Value| first_file_edges(&files, options);
        let some = |p: &str| Some(p.to_string());
        assert_eq!(
            edges(json!({ "module": 99, "moduleResolution": 100 })),
            [
                some("/w/node_modules/pexp/esm.d.ts"),
                some("/w/node_modules/pexp/cjs.d.ts")
            ]
        );
        assert_eq!(
            edges(json!({ "module": 100, "moduleResolution": 3 })),
            [
                some("/w/node_modules/pexp/cjs.d.ts"),
                some("/w/node_modules/pexp/cjs.d.ts")
            ]
        );
    }

    /// An import type and an exclusively type-only import are resolved in the mode their
    /// `resolution-mode` attribute names (finding 5749): under `nodenext` `import` reads `exports`
    /// under `import` and adds no extension; under `bundler` `require` reads them under `require`;
    /// an import with a type-only member is no type-only import.
    #[test]
    fn a_held_project_resolves_an_import_in_the_mode_its_resolution_mode_names() {
        let main = [
            "export type A = typeof import('./rel', { with: { 'resolution-mode': 'import' } })",
            "export type B = typeof import('pexp', { with: { 'resolution-mode': 'require' } })",
            "import type { a } from 'pexp' with { 'resolution-mode': 'import' }",
            "import { type a as b } from 'pexp' with { 'resolution-mode': 'import' }",
            "export type C = [typeof a, typeof b]",
            "",
        ]
        .join("\n");
        let files = json!([
            { "path": "/w/src/main.ts", "text": main },
            { "path": "/w/src/rel.ts", "text": "export const rel = 1\n" },
            { "path": "/w/node_modules/pexp/package.json", "text": r#"{ "name": "pexp", "exports": { ".": { "import": { "types": "./esm.d.ts" }, "require": { "types": "./cjs.d.ts" } } } }"# },
            { "path": "/w/node_modules/pexp/esm.d.ts", "text": "export declare const a: number\n" },
            { "path": "/w/node_modules/pexp/cjs.d.ts", "text": "export declare const a: number\n" },
        ]);
        let edges = |options: Value| first_file_edges(&files, options);
        let (esm, cjs) = (
            Some("/w/node_modules/pexp/esm.d.ts".to_string()),
            Some("/w/node_modules/pexp/cjs.d.ts".to_string()),
        );
        // In source order: the two import types, then the two imports.
        assert_eq!(
            edges(json!({ "module": 199, "moduleResolution": 99 })),
            [None, cjs.clone(), esm.clone(), cjs.clone()]
        );
        assert_eq!(
            edges(json!({ "module": 99, "moduleResolution": 100 })),
            [Some("/w/src/rel.ts".to_string()), cjs, esm.clone(), esm]
        );
    }

    /// An `import()` of a package's own name from a package nested in it resolves through the
    /// program's module resolution cache (finding 5746): to what a file of the outer package
    /// resolved it to by that name, where that file comes first; to nothing where it comes after.
    #[test]
    fn a_package_s_own_name_from_a_nested_package_resolves_as_the_cache_answers() {
        let text = |path: &str, text: &str| json!({ "path": path, "text": text });
        let outer = text("/w/a/main.ts", "export const a = import('w/x')\n");
        let nested = text("/w/z/main.ts", "export const z = import('w/x')\n");
        let rest = [
            text("/w/lib/x-esm.ts", "export const x = 1\n"),
            text(
                "/w/package.json",
                r#"{ "name": "w", "exports": { "./x": { "import": "./lib/x-esm.js" } } }"#,
            ),
            text("/w/z/package.json", r#"{ "type": "module" }"#),
        ];
        let options = json!({ "module": 199, "moduleResolution": 99 });
        let edges = |first: &Value, second: &Value| {
            let mut files = vec![first.clone(), second.clone()];
            files.extend(rest.iter().cloned());
            let held =
                json!({ "tsConfigPath": "/w/tsconfig.json", "options": options, "files": files });
            let project = load(&held).unwrap();
            let of = |path: &str| {
                project
                    .files
                    .iter()
                    .find(|f| f.path == path)
                    .and_then(|f| f.edges[0].resolved_path.clone())
            };
            (of("/w/a/main.ts"), of("/w/z/main.ts"))
        };
        let x = Some("/w/lib/x-esm.ts".to_string());
        assert_eq!(edges(&outer, &nested), (x.clone(), x.clone()));
        assert_eq!(edges(&nested, &outer), (x, None));
    }

    /// A package's own name whose subpath its `exports` lack goes on to the `node_modules` walk
    /// (finding 5762), an import and an `import()` call alike, under `nodenext` and `bundler`; a
    /// subpath they have stays the package's own. Before, the name resolved to nothing.
    #[test]
    fn a_package_s_own_name_its_exports_lack_resolves_through_node_modules() {
        let files = json!([
            { "path": "/w/p/src/main.ts", "text": "import { z } from 'selfpkg/z'\nimport { x } from 'selfpkg/x'\nexport const a = [z, x, import('selfpkg/z')]\n" },
            { "path": "/w/p/x.ts", "text": "export const x = 1\n" },
            { "path": "/w/p/package.json", "text": r#"{ "name": "selfpkg", "exports": { "./x": "./x.js" } }"# },
            { "path": "/w/node_modules/selfpkg/package.json", "text": r#"{ "name": "selfpkg", "exports": { "./z": { "types": "./z.d.ts" } } }"# },
            { "path": "/w/node_modules/selfpkg/z.d.ts", "text": "export declare const z: number\n" },
        ]);
        let held = |options: Value| {
            let held =
                json!({ "tsConfigPath": "/w/p/tsconfig.json", "options": options, "files": files });
            let project = load(&held).unwrap();
            project.files[0]
                .edges
                .iter()
                .map(|e| e.resolved_path.clone())
                .collect::<Vec<_>>()
        };
        let (z, x) = (
            Some("/w/node_modules/selfpkg/z.d.ts".to_string()),
            Some("/w/p/x.ts".to_string()),
        );
        let expected = [z.clone(), x, z];
        assert_eq!(
            held(json!({ "module": 199, "moduleResolution": 99 })),
            expected
        );
        assert_eq!(
            held(json!({ "module": 99, "moduleResolution": 100 })),
            expected
        );
    }

    /// Under `node10` an import with no `resolution-mode` reads no package's `exports`, `imports`
    /// or own name (finding 5763): `types`, then the folder; one with a mode reads them under its
    /// conditions. Before, every import read `exports` under `require`.
    #[test]
    fn under_node10_an_import_with_no_mode_reads_no_exports() {
        let files = json!([
            { "path": "/w/src/main.ts", "text": "import { a } from 'both'\nimport { b } from 'pexp'\nimport { i } from '#i'\nexport type M = typeof import('both', { with: { 'resolution-mode': 'require' } })\nexport const all = [a, b, i]\n" },
            { "path": "/w/package.json", "text": r##"{ "name": "own", "imports": { "#i": "./lib/i.js" } }"## },
            { "path": "/w/lib/i.ts", "text": "export const i = 1\n" },
            { "path": "/w/node_modules/both/package.json", "text": r#"{ "name": "both", "types": "./main.d.ts", "exports": { ".": { "types": "./exp.d.ts" } } }"# },
            { "path": "/w/node_modules/both/main.d.ts", "text": "export declare const a: number\n" },
            { "path": "/w/node_modules/both/exp.d.ts", "text": "export declare const a: number\n" },
            { "path": "/w/node_modules/pexp/package.json", "text": r#"{ "name": "pexp", "exports": { ".": { "types": "./cjs.d.ts" } } }"# },
            { "path": "/w/node_modules/pexp/cjs.d.ts", "text": "export declare const b: number\n" },
        ]);
        assert_eq!(
            first_file_edges(&files, json!({ "module": 1, "moduleResolution": 2 })),
            [
                Some("/w/node_modules/both/main.d.ts".to_string()),
                None,
                None,
                Some("/w/node_modules/both/exp.d.ts".to_string()),
            ]
        );
    }

    /// A `customConditions` that names `import` or `require` keeps it in every import's conditions
    /// (finding 5765): under `bundler` a `require` reads `import` too, and an `import()` call under
    /// `nodenext` reads `require` too, each the first its package's `exports` name. Before, the
    /// written condition was dropped with the mode's own.
    #[test]
    fn a_written_import_or_require_condition_is_kept_in_every_mode() {
        let files = |first: &str| {
            let exports = if first == "import" {
                r#"{ "name": "pexp", "exports": { ".": { "import": { "types": "./esm.d.ts" }, "require": { "types": "./cjs.d.ts" } } } }"#
            } else {
                r#"{ "name": "pexp", "exports": { ".": { "require": { "types": "./cjs.d.ts" }, "import": { "types": "./esm.d.ts" } } } }"#
            };
            json!([
                { "path": "/w/src/main.ts", "text": "import r = require('pexp')\nexport const a = [r, import('pexp')]\n" },
                { "path": "/w/node_modules/pexp/package.json", "text": exports },
                { "path": "/w/node_modules/pexp/esm.d.ts", "text": "export declare const a: number\n" },
                { "path": "/w/node_modules/pexp/cjs.d.ts", "text": "export declare const a: number\n" },
            ])
        };
        let (esm, cjs) = (
            Some("/w/node_modules/pexp/esm.d.ts".to_string()),
            Some("/w/node_modules/pexp/cjs.d.ts".to_string()),
        );
        assert_eq!(
            first_file_edges(
                &files("import"),
                json!({ "module": 99, "moduleResolution": 100, "customConditions": ["import"] })
            ),
            [esm.clone(), esm]
        );
        assert_eq!(
            first_file_edges(
                &files("require"),
                json!({ "module": 199, "moduleResolution": 99, "customConditions": ["require"] })
            ),
            [cjs.clone(), cjs]
        );
    }

    /// The program's roots are the caller's files in the order its ts-morph project made them
    /// (`order`), and the imports of a package's declaration file it reaches are resolved in that
    /// order too (finding 5794, stock's fixture `dep-mode-first`): `dep`'s
    /// `typeof import('selfpkg/x', { with: { 'resolution-mode': 'import' } })`, reached from
    /// `src/a.ts` first, keeps no answer for `p` and up, so `esm/main.ts`'s `import('selfpkg/x')`
    /// is nothing. Sent with no order, `src/main.mts` comes first and its answer reaches `esm`.
    /// Before, the package's file was not replayed, and both answered `x-esm.ts`.
    #[test]
    fn a_package_file_s_imports_are_replayed_in_the_order_the_project_made_its_files() {
        let held = |order: &[&str]| {
            json!({
                "tsConfigPath": "/p/tsconfig.json",
                "options": { "module": 199, "moduleResolution": 99 },
                "files": [
                    { "path": "/p/src/main.mts", "text": "export const a = import('selfpkg/x')\n" },
                    { "path": "/p/esm/main.ts", "text": "export const a = import('selfpkg/x')\n" },
                    { "path": "/p/src/a.ts", "text": "import { d } from 'dep'\nexport const a = d\n" },
                    { "path": "/p/lib/x-esm.ts", "text": "export const xesm = 1\n" },
                    { "path": "/p/lib/x-cjs.ts", "text": "export const xcjs = 1\n" },
                ],
                "also": [
                    { "path": "/p/package.json", "text": r#"{ "name": "selfpkg", "exports": { "./x": { "import": "./lib/x-esm.js", "require": "./lib/x-cjs.js" } } }"# },
                    { "path": "/p/esm/package.json", "text": r#"{ "type": "module" }"# },
                    { "path": "/p/node_modules/dep/package.json", "text": r#"{ "name": "dep", "types": "./index.d.ts" }"# },
                    { "path": "/p/node_modules/dep/index.d.ts", "text": "export declare const d: number\nexport type X = typeof import('selfpkg/x', { with: { 'resolution-mode': 'import' } })\n" },
                ],
                "order": order,
            })
        };
        let esm = |order: &[&str]| {
            let project = load(&held(order)).unwrap();
            project.files[1].edges[0].resolved_path.clone()
        };
        let made = [
            "/p/src/a.ts",
            "/p/src/main.mts",
            "/p/esm/main.ts",
            "/p/lib/x-esm.ts",
        ];
        assert_eq!(esm(&made), None);
        assert_eq!(esm(&[]).as_deref(), Some("/p/lib/x-esm.ts"));
    }

    /// The module resolution cache keeps an answer the program takes no file from (finding 5765):
    /// `selfpkg/x` is `w/p/x.js` by the package's own name, which the program without `allowJs`
    /// does not take, kept up to `w`, so `w/q`'s import of it reads that answer and holds no file.
    /// Before, the replay saw no answer, and `w/q` found the package in `w/node_modules`.
    #[test]
    fn the_cache_keeps_an_answer_the_program_takes_no_file_from() {
        let held = json!({
            "tsConfigPath": "/w/p/tsconfig.json",
            "options": { "module": 199, "moduleResolution": 99 },
            "files": [
                { "path": "/w/p/src/main.mts", "text": "export const a = import('selfpkg/x')\n" },
                { "path": "/w/q/main.ts", "text": "export const a = import('selfpkg/x')\n" },
            ],
            "also": [
                { "path": "/w/p/package.json", "text": r#"{ "name": "selfpkg", "exports": { "./x": "./x.js" } }"# },
                { "path": "/w/p/x.js", "text": "exports.x = 1\n" },
                { "path": "/w/node_modules/selfpkg/package.json", "text": r#"{ "name": "selfpkg", "exports": { "./x": { "types": "./x.d.ts" } } }"# },
                { "path": "/w/node_modules/selfpkg/x.d.ts", "text": "export declare const x: number\n" },
            ],
        });
        let project = load(&held).unwrap();
        let answers: Vec<Option<String>> = project
            .files
            .iter()
            .map(|f| f.edges[0].resolved_path.clone())
            .collect();
        assert_eq!(answers, [None, None]);
    }

    /// A JavaScript file a held project selects while its options take no JavaScript is outside
    /// TypeScript's program, which collects none of its imports (finding 5682).
    #[test]
    fn a_held_javascript_file_outside_the_program_has_no_imports() {
        let files = json!([
            { "path": "/w/src/script.js", "text": "import { t } from '../lib/t'\n" },
            { "path": "/w/lib/t.ts", "text": "export const t = 1\n" },
        ]);
        let edges = |options: Value| -> Vec<Option<String>> {
            let held =
                json!({ "tsConfigPath": "/w/tsconfig.json", "options": options, "files": files });
            let project = load(&held).unwrap();
            let resolving = project.held.as_ref().unwrap();
            let resolver = resolving.resolver(&project);
            let mut out: Vec<Option<String>> = project.files[0]
                .edges
                .iter()
                .map(|e| e.resolved_path.clone())
                .collect();
            out.push(resolving.resolve(&resolver, "/w/src/script.js", "../lib/t"));
            out
        };
        assert_eq!(
            edges(json!({ "module": 99, "moduleResolution": 100 })),
            [None]
        );
        let taken = Some("/w/lib/t.ts".to_string());
        assert_eq!(
            edges(json!({ "module": 99, "moduleResolution": 100, "allowJs": true })),
            [taken.clone(), taken]
        );
    }

    #[test]
    fn the_options_the_host_sent_are_read() {
        let held = json!({
            "tsConfigPath": "tsconfig.json",
            "roots": ["/r", 5],
            "options": {
                "customConditions": ["dev", 1], "noResolve": true,
                "paths": { "@x/*": ["x/*"] }, "configFilePath": "/nowhere/tsconfig.json",
            },
            "files": [
                { "path": "/x/a.ts", "text": "import { b } from './b'\nimport { c } from '@x/c'\n" },
                { "path": "/x/b.ts", "text": "export const b = 1\n" },
            ],
        });
        let project = load(&held).unwrap();
        assert_eq!(project.roots, ["/r"]);
        // The host's own, then those its resolution (`node10`) implies (finding 5748).
        assert_eq!(
            project.custom_conditions,
            ["dev", "types", "require", "node"]
        );
        let resolved: Vec<Option<&str>> = project.files[0]
            .edges
            .iter()
            .map(|e| e.resolved_path.as_deref())
            .collect();
        assert_eq!(resolved, [Some("/x/b.ts"), None]);
        let resolving = project.held.as_ref().unwrap();
        let resolver = resolving.resolver(&project);
        assert_eq!(
            resolving.resolve(&resolver, "/x/a.ts", "./b").as_deref(),
            Some("/x/b.ts")
        );
        assert_eq!(resolving.resolve(&resolver, "/x/a.ts", "./c"), None);
    }
}
