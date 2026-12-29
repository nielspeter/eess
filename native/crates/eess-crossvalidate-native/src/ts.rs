//! The TypeScript side of a binding: the project a tsconfig loads (eess-ts's `project()`), with the
//! calls and the classes of each source file, in the loaded project's order.
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use eess_kernel::bounded::Arrivals;
use eess_kernel::path_universe::{PathGlob, name_under};
use eess_kernel::paths;
use eess_ts_native::{loading, reader};

pub struct Call {
    pub line: u32,
    /// `getObjectName()`
    pub object: Option<String>,
    /// `getMethodName()`
    pub method: String,
    /// `getName()`
    pub name: String,
    /// `getName({ withArgument: 0 })`
    pub enriched: String,
}

pub struct Class {
    /// `getName()`: absent for an anonymous class.
    pub name: Option<String>,
    pub line: u32,
}

pub struct File {
    pub path: String,
    pub calls: Vec<Call>,
    pub classes: Vec<Class>,
}

pub struct Project {
    pub tsconfig: String,
    /// The directory the tsconfig sits in.
    pub root: String,
    pub files: Vec<File>,
}

/// One class of `classes(project).that().resideInFolder(scope)`, as `identifyTsClass` names it.
pub struct SelectedClass {
    pub name: String,
    pub file: String,
    pub line: u64,
}

impl Project {
    /// `projectLoadedNothing`
    pub fn loaded_nothing(&self) -> bool {
        self.files.is_empty()
    }

    /// `classes(project).that().resideInFolder(scope).select(...)`: eess-ts's `matchesPath`. The
    /// glob is matched against the directory a class's file is in, absolutely; then from the
    /// project root where the glob is written from there; then, for a glob that says "anywhere"
    /// (`**/`-led, no relative segment: `readsRepoRelativePath`), from the identity root (the `.git`
    /// or workspace root above the project, `discoverIdentityRoot`). Without the third view a
    /// `**/` glob matches nothing when the checkout sits under a dot directory, since `**` does
    /// not cross a segment that starts with `.` (eess bug 0339; finding 0109). A leading `!`
    /// negates the answer over all three (`PathGlob`, finding 6138), so `!**/deep/**` leaves
    /// `deep` out wherever the checkout sits, under a dot folder or not. `src/core/*/**` holds for
    /// each folder of `core` as well as below it (`PathGlob::folder`, eess bug 1126).
    pub fn classes_in_folder(&self, scope: &str) -> Result<Vec<SelectedClass>, String> {
        let glob = PathGlob::folder(scope)?;
        let repo_root = Some(eess_kernel::baseline::discover_identity_root(&self.root));
        let mut out = Vec::new();
        for file in &self.files {
            let dir = &file.path[..file.path.rfind('/').unwrap_or(0)];
            let from_root = name_under(&self.root, dir);
            let from_repo = repo_root.as_deref().and_then(|repo| name_under(repo, dir));
            if !glob.holds(dir, from_root, from_repo) {
                continue;
            }
            for class in &file.classes {
                out.push(SelectedClass {
                    name: class
                        .name
                        .clone()
                        .unwrap_or_else(|| "<anonymous>".to_string()),
                    file: file.path.clone(),
                    line: u64::from(class.line),
                });
            }
        }
        Ok(out)
    }
}

/// The projects one run has read, by resolved tsconfig path: a command line's run, or a host's
/// handle, which trims them between requests (findings 4164, 4175).
#[derive(Default)]
pub struct Projects {
    /// Each project, with what its read depended on: handed out again only while that holds,
    /// checked once a request (eess-ts bug 0720).
    read: HashMap<String, (Arc<Project>, loading::Holding<()>)>,
    /// The projects checked since the last request ended.
    checked: HashSet<String>,
    arrivals: Arrivals,
}

impl Projects {
    /// `project(tsConfigPath)` in the working directory `cwd`, read once per resolved path while
    /// its read holds; `Err` is the `ArchConfigError`'s message.
    pub fn load(&mut self, tsconfig_path: &str, cwd: &str) -> Result<Arc<Project>, String> {
        let resolved = paths::resolve(cwd, tsconfig_path);
        if let Some((found, holding)) = self.read.get(&resolved) {
            if !self.checked.insert(resolved.clone()) || holding.holds() {
                return Ok(found.clone());
            }
            self.read.remove(&resolved);
        }
        let (project, holding) = read(resolved.clone())?;
        self.read
            .insert(resolved.clone(), (project.clone(), holding));
        self.checked.insert(resolved);
        Ok(project)
    }

    /// Keeps at most `cap` projects, the earliest-read going first and never one the last request
    /// read (finding 4164); the next request checks each against the disk again.
    pub fn trim(&mut self, cap: usize) {
        self.arrivals.trim(&mut self.read, cap, |_| 1);
        self.checked.clear();
    }
}

/// The project of the tsconfig at `resolved`, read now, with what the read depended on.
fn read(resolved: String) -> Result<(Arc<Project>, loading::Holding<()>), String> {
    if !std::path::Path::new(&resolved).exists() {
        return Err(format!(
            "tsconfig not found: {resolved}\nProvide a valid path to tsconfig.json, e.g. project('tsconfig.json') or project('./packages/app/tsconfig.json')"
        ));
    }
    let (loaded, fingerprint) = loading::read(
        std::slice::from_ref(&resolved),
        false,
        &reader::Matchers::none(),
    )?;
    let roots = loaded.roots.clone();
    let files = loaded
        .files
        .into_iter()
        .map(|f| {
            let source = &f.facts.source;
            File {
                calls: f
                    .facts
                    .call_list
                    .iter()
                    .map(|c| Call {
                        line: c.line,
                        object: c.object(source).map(str::to_string),
                        method: c.method(source).to_string(),
                        name: c.name(source),
                        enriched: c.identified(source, Some(0), false),
                    })
                    .collect(),
                classes: f
                    .facts
                    .classes
                    .iter()
                    .map(|c| Class {
                        name: c.name.clone(),
                        line: c.line,
                    })
                    .collect(),
                path: f.path,
            }
        })
        .collect();
    let root = roots.first().cloned().unwrap_or_default();
    let (project, holding) = loading::Holding::read(
        Project {
            tsconfig: resolved,
            root,
            files,
        },
        fingerprint,
    )
    .split();
    Ok((Arc::new(project), holding))
}

#[cfg(test)]
mod tests {
    use super::Projects;

    /// One small project, `src/a.ts` and `src/deep/nested/b.ts`, written under `at`: its own
    /// repository (`.git`), so the identity root is the project.
    fn write_project(at: &std::path::Path) {
        for (file, text) in [
            ("tsconfig.json", r#"{"include": ["src"]}"#),
            ("src/a.ts", "export class A {}\n"),
            ("src/deep/nested/b.ts", "export class Deep {}\n"),
        ] {
            let path = at.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        std::fs::create_dir_all(at.join(".git")).unwrap();
    }

    /// The classes a scope keeps in the project at `at`, by name.
    fn kept(at: &std::path::Path, scope: &str) -> Vec<String> {
        let at = at.to_str().unwrap();
        let project = Projects::default()
            .load(&format!("{at}/tsconfig.json"), at)
            .unwrap();
        let mut names: Vec<String> = project
            .classes_in_folder(scope)
            .unwrap()
            .into_iter()
            .map(|class| class.name)
            .collect();
        names.sort();
        names
    }

    /// The same project judged at a plain path and under a dot folder gives the same answer to a
    /// negated scope, and leaves `deep` out at both (finding 6138): stock read the absolute path
    /// too, where `**` does not cross the dot folder, and kept `Deep` there.
    #[test]
    fn a_negated_scope_answers_the_same_under_a_dot_folder() {
        let base = std::env::temp_dir().join(format!("eess-f6138-{}", std::process::id()));
        let plain = base.join("plain").join("project");
        let dotted = base.join(".dot").join("project");
        write_project(&plain);
        write_project(&dotted);
        let answers = [
            kept(&plain, "!**/deep/**"),
            kept(&dotted, "!**/deep/**"),
            kept(&plain, "!src/deep/**"),
            kept(&dotted, "!src/deep/**"),
        ];
        std::fs::remove_dir_all(&base).unwrap();
        for answer in answers {
            assert_eq!(answer, ["A"]);
        }
    }
}
