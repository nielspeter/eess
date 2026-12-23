//! A source file of a project that cannot be read (bug 0910). One a tsconfig takes in, by `files` or by
//! `include`, refuses the project, as a tsconfig that cannot be read does: by the file, what the system
//! says of it and what to do. Read as a file with no code, every rule passed over it. TypeScript's
//! compiler fails on each such file (TS6053).
//!
//! One that only an import or a reference reaches is still read as a file with no code: the compiler
//! accepts a project with one where nothing reports the import (`import './x.js'` alone, `@ts-ignore`,
//! JavaScript it does not check), so refusing it is a decision of its own (bug 0945).
use std::io::{Error, ErrorKind};
use std::path::Path;

use eess_kernel::apply_fixes::FsError;

use super::{ReadModule, parent};
use crate::disk::Door;
use crate::reader;
use crate::tsconfig::Config;

/// A source file of the project, and what reading it answered.
pub(super) struct Unread {
    path: String,
    error: Error,
}

impl Unread {
    pub(super) fn new(path: &str, error: Error) -> Unread {
        Unread {
            path: path.to_string(),
            error,
        }
    }
}

/// The modules of `read`, or why the project of `configs` is refused: the first file one of them takes
/// in that could not be read, how many more there are, and what to do about the first, on a line of its
/// own.
pub(super) fn all_read(
    read: Vec<Result<ReadModule, Unread>>,
    configs: &[Config],
    door: Door,
) -> Result<Vec<ReadModule>, String> {
    let mut modules = Vec::with_capacity(read.len());
    let mut unread = Vec::new();
    for module in read {
        match module {
            Ok(module) => modules.push(module),
            Err(file) => match configs.iter().find(|c| c.files.contains(&file.path)) {
                Some(config) => unread.push((config, file)),
                None => modules.push((reader::unread(&file.path), Vec::new(), Vec::new(), None)),
            },
        }
    }
    let more = match unread.len() {
        0 | 1 => String::new(),
        n => format!(" (and {} more)", n - 1),
    };
    let Some((config, Unread { path, error })) = unread.into_iter().next() else {
        return Ok(modules);
    };
    let fix = remedy(&path, &error, config, door);
    let folder = error.kind() == ErrorKind::IsADirectory;
    let (_, _, reason) = FsError {
        error,
        syscall: if folder { "read" } else { "open" },
        path: Some(path),
    }
    .node();
    Err(format!(
        "{}: this project holds a source file that cannot be read, so no rule can judge the project: {reason}{more}\nFix: {fix}",
        config.path
    ))
}

/// What to do about the file at `path`, which `config` takes in and reading answered with `error`.
fn remedy(path: &str, error: &Error, config: &Config, door: Door) -> String {
    let kind = error.kind();
    if kind == ErrorKind::PermissionDenied {
        return "give the user who runs eess-ts permission to read the file and to enter its folder. If no rule should judge it, take it out of the project instead: in the tsconfig, and by importing it from no file of the project.".to_string();
    }
    if kind == ErrorKind::NotFound && not_utf8(path, door) {
        return "rename the file. Its name is not UTF-8 (each byte that does not decode is shown as \u{fffd}), so neither eess-ts nor TypeScript's compiler can open it.".to_string();
    }
    let named = config.files.iter().take(config.listed).any(|f| f == path);
    match (named, kind) {
        (true, ErrorKind::NotFound | ErrorKind::NotADirectory) => format!(
            "correct the name or take it out: `files` in {}, or in a tsconfig it extends, names this file, and it is not there. If a build step generates the file, run that step first.",
            config.path
        ),
        (true, ErrorKind::IsADirectory) => format!(
            "name the folder's files, or move the folder to `include`: `files` in {}, or in a tsconfig it extends, names a folder.",
            config.path
        ),
        (false, ErrorKind::NotFound) => "run the check again. The file was there when the project's files were listed and gone when it was read: something changed them in between.".to_string(),
        _ => "clear what the system reports, then run the check again.".to_string(),
    }
}

/// Whether the folder of `path` holds an entry that is written so only because its name is not UTF-8.
fn not_utf8(path: &str, door: Door) -> bool {
    path.contains('\u{fffd}')
        && door
            .read_dir(Path::new(&parent(path)))
            .is_ok_and(|entries| {
                entries
                    .iter()
                    .any(|entry| entry.to_str().is_none() && entry.to_string_lossy() == path)
            })
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    use crate::project::{Project, load};
    use crate::reader::Matchers;
    use crate::tsconfig;

    /// A project folder of its own, made with `src/good.ts` and removed at the end.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str, tsconfig: &str) -> Folder {
            let dir = std::env::temp_dir().join(format!("eess-0910-{name}-{}", std::process::id()));
            std::fs::create_dir_all(dir.join("src")).unwrap();
            let folder = Folder(std::fs::canonicalize(dir).unwrap());
            folder.write("tsconfig.json", tsconfig);
            folder.write("src/good.ts", "export const good = 1\n");
            folder
        }
        fn write(&self, path: &str, text: &str) {
            std::fs::write(self.0.join(path), text).unwrap();
        }
        fn mode(&self, path: &str, mode: u32) {
            let permissions = std::fs::Permissions::from_mode(mode);
            std::fs::set_permissions(self.0.join(path), permissions).unwrap();
        }
        fn path(&self, path: &str) -> String {
            self.0.join(path).to_string_lossy().into_owned()
        }
        fn load(&self) -> Result<Project, String> {
            let config = tsconfig::read(&self.path("tsconfig.json")).unwrap();
            load(&[config], false, &Matchers::none())
        }
        /// Why the project is refused: its reason and its remedy.
        fn refused(&self) -> (String, String) {
            let said = self.load().err().expect("a refusal");
            let (reason, fix) = said.split_once("\nFix: ").expect("a remedy");
            (reason.to_string(), fix.to_string())
        }
        /// The project's files, by their names.
        fn files(&self) -> Vec<String> {
            let project = self.load().unwrap();
            let name = |path: &str| path.rsplit('/').next().unwrap().to_string();
            project.files.iter().map(|f| name(&f.path)).collect()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const SRC: &str = r#"{ "include": ["src"] }"#;

    /// Whether `path` can be read all the same: whoever runs as root reads any file, so a test of a
    /// file that may not be read has nothing to say there, and says so.
    fn reads_all_the_same(folder: &Folder, path: &str) -> bool {
        let reads = std::fs::read(folder.0.join(path)).is_ok();
        if reads {
            eprintln!("not tested: this user reads a file of mode 000 (root)");
        }
        reads
    }

    #[test]
    fn a_project_with_a_file_that_may_not_be_read_is_refused_by_its_name() {
        let folder = Folder::new("denied", SRC);
        for file in ["src/a.ts", "src/b.ts", "src/c.ts"] {
            folder.write(file, "eval('1')\n");
            folder.mode(file, 0o000);
        }
        if reads_all_the_same(&folder, "src/a.ts") {
            return;
        }
        let (reason, fix) = folder.refused();
        let (tsconfig, file) = (folder.path("tsconfig.json"), folder.path("src/a.ts"));
        assert!(reason.starts_with(&format!("{tsconfig}: ")), "{reason}");
        assert!(
            reason.ends_with(&format!(
                "EACCES: permission denied, open '{file}' (and 2 more)"
            )),
            "{reason}"
        );
        assert!(
            fix.contains("permission to read the file and to enter its folder"),
            "{fix}"
        );
        for file in ["src/a.ts", "src/b.ts", "src/c.ts"] {
            folder.mode(file, 0o644);
        }
        assert_eq!(folder.files(), ["a.ts", "b.ts", "c.ts", "good.ts"]);
    }

    /// A folder that may be listed and not entered: its files are the project's, and none can be read
    /// (TypeScript's compiler says so too, TS6053). A link whose target may not be asked about is one
    /// the compiler passes over.
    #[test]
    fn a_file_in_a_folder_that_may_not_be_entered_refuses_and_a_link_into_one_does_not() {
        let folder = Folder::new("not-entered", SRC);
        std::fs::create_dir_all(folder.0.join("src/sub")).unwrap();
        std::fs::create_dir_all(folder.0.join("other")).unwrap();
        folder.write("src/sub/a.ts", "eval('1')\n");
        folder.write("other/real.ts", "export const real = 1\n");
        std::os::unix::fs::symlink("../other/real.ts", folder.0.join("src/link.ts")).unwrap();
        folder.mode("src/sub", 0o444);
        folder.mode("other", 0o000);
        if reads_all_the_same(&folder, "src/sub/a.ts") {
            return;
        }
        let refused = folder.refused();
        folder.mode("src/sub", 0o755);
        let files = folder.files();
        folder.mode("other", 0o755);
        let file = folder.path("src/sub/a.ts");
        assert!(
            refused.0.ends_with(&format!("open '{file}'")),
            "{refused:?}"
        );
        assert_eq!(files, ["good.ts", "a.ts"]);
    }

    #[test]
    fn a_project_with_a_file_whose_name_is_not_utf8_is_refused_by_its_name() {
        let folder = Folder::new("not-utf8", SRC);
        let name = folder.0.join("src").join(OsStr::from_bytes(b"caf\xe9.ts"));
        if let Err(refused) = std::fs::write(&name, "eval('1')\n") {
            // macOS takes no such name, so there is no such file to pass over.
            eprintln!("not tested: this file system takes no name that is not UTF-8 ({refused})");
            return;
        }
        let (reason, fix) = folder.refused();
        let shown = folder.path("src/caf\u{fffd}.ts");
        assert!(
            reason.ends_with(&format!(
                "ENOENT: no such file or directory, open '{shown}'"
            )),
            "{reason}"
        );
        assert!(
            fix.starts_with("rename the file. Its name is not UTF-8"),
            "{fix}"
        );
    }

    /// What `files` names and the disk does not hold, as the compiler refuses it (TS6053), and a
    /// folder it names; the tsconfig that names it is said.
    #[test]
    fn a_project_whose_files_names_what_is_no_file_is_refused() {
        let folder = Folder::new(
            "listed",
            r#"{ "include": ["src"], "files": ["src/gone.ts"] }"#,
        );
        let tsconfig = folder.path("tsconfig.json");
        let (reason, fix) = folder.refused();
        assert!(
            reason.contains("ENOENT: no such file or directory"),
            "{reason}"
        );
        assert!(
            fix.contains(&format!(
                "`files` in {tsconfig}, or in a tsconfig it extends, names this file"
            )),
            "{fix}"
        );
        std::fs::create_dir_all(folder.0.join("src/gone.ts")).unwrap();
        let (reason, fix) = folder.refused();
        let path = folder.path("src/gone.ts");
        assert!(
            reason.ends_with(&format!(
                "EISDIR: illegal operation on a directory, read '{path}'"
            )),
            "{reason}"
        );
        assert!(fix.ends_with("names a folder."), "{fix}");
    }

    /// Of a workspace's tsconfigs, the one that holds the file is named.
    #[test]
    fn a_workspace_is_refused_by_the_tsconfig_that_holds_the_file() {
        let good = Folder::new("workspace-good", SRC);
        let bad = Folder::new("workspace-bad", r#"{ "files": ["src/gone.ts"] }"#);
        let paths = [good.path("tsconfig.json"), bad.path("tsconfig.json")];
        let configs = paths.each_ref().map(|path| tsconfig::read(path).unwrap());
        let said = load(&configs, true, &Matchers::none()).err().unwrap();
        assert!(said.starts_with(&format!("{}: ", paths[1])), "{said}");
    }

    /// A name in `files` with no extension is the file with one added, as the compiler finds it.
    #[test]
    fn a_name_in_files_with_no_extension_is_the_file_with_one() {
        let folder = Folder::new("no-extension", r#"{ "files": ["src/good", "types"] }"#);
        folder.write("types.d.ts", "declare const t: number\n");
        let mut files = folder.files();
        files.sort();
        assert_eq!(files, ["good.ts", "types.d.ts"]);
    }

    /// A file gone between the listing and the read: the project changed while it was read, so this
    /// read of it is refused, and the next one lists the files anew.
    #[test]
    fn a_file_gone_before_it_is_read_refuses_that_read_alone() {
        let folder = Folder::new("gone", SRC);
        folder.write("src/late.ts", "export const late = 1\n");
        let config = tsconfig::read(&folder.path("tsconfig.json")).unwrap();
        std::fs::remove_file(folder.0.join("src/late.ts")).unwrap();
        let said = load(&[config], false, &Matchers::none()).err().unwrap();
        assert!(said.contains("\nFix: run the check again."), "{said}");
        assert_eq!(folder.files(), ["good.ts"]);
    }

    /// A file only an import reaches does not refuse the project: the compiler accepts this one (exit
    /// 0), as nothing reports the import. Every rule passes over the file still: bug 0945.
    #[test]
    fn a_file_only_an_import_reaches_refuses_nothing() {
        let folder = Folder::new("imported", SRC);
        std::fs::create_dir_all(folder.0.join("lib")).unwrap();
        folder.write("lib/reached.ts", "eval('1')\n");
        folder.write("src/good.ts", "import '../lib/reached.js'\n");
        folder.mode("lib/reached.ts", 0o000);
        if reads_all_the_same(&folder, "lib/reached.ts") {
            return;
        }
        let mut files = folder.files();
        files.sort();
        assert_eq!(files, ["good.ts", "reached.ts"]);
    }

    /// What the compiler passes over is not a file of the project: a link that leads nowhere or to
    /// itself, a pipe, a socket, a folder named like a file, a file the tsconfig excludes.
    #[test]
    fn what_the_compiler_passes_over_refuses_nothing() {
        let folder = Folder::new(
            "over",
            r#"{ "include": ["src"], "exclude": ["src/excluded.ts"] }"#,
        );
        let at = |name: &str| folder.0.join("src").join(name);
        std::os::unix::fs::symlink("nowhere.ts", at("broken.ts")).unwrap();
        std::os::unix::fs::symlink("loop.ts", at("loop.ts")).unwrap();
        std::fs::create_dir_all(at("folder.ts")).unwrap();
        let _socket = std::os::unix::net::UnixListener::bind(at("s.ts")).unwrap();
        assert!(
            std::process::Command::new("mkfifo")
                .arg(at("pipe.ts"))
                .status()
                .is_ok_and(|s| s.success())
        );
        folder.write("src/excluded.ts", "eval('1')\n");
        folder.mode("src/excluded.ts", 0o000);
        // The list first: a pipe in it would be read, and no one writes to it, so that never ends.
        let listed = tsconfig::read(&folder.path("tsconfig.json")).unwrap().files;
        assert_eq!(listed, [folder.path("src/good.ts")]);
        assert_eq!(folder.files(), ["good.ts"]);
    }
}
