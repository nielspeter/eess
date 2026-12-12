//! ts-morph's `Project.getSourceFiles()` and `SourceFile.getExportedDeclarations()` against the
//! engine's native answers (finding 5160, `eess_ts_native::exported`), as recorded in
//! `native/conformance/cases/ts-view/exports.json` (`node proto/conformance/record/ts-exports.mjs`):
//! per project, the files in their order, and every file's exported names in their order, each
//! declaration's file, kind and span. The recorder's own forms are written to a scratch folder and
//! always replayed; eess's own workspace is replayed in the eess tree it was recorded from
//! (`EESS_ROOT`, else `eess-main/` beside this repository, built), and said loudly not replayed
//! where that tree is absent or at another commit.
#![expect(
    clippy::unwrap_used,
    reason = "an integration test: what it cannot read stops it"
)]

use std::path::{Path, PathBuf};

use eess_ts_native::exported::{Cache, of_project};
use eess_ts_native::{project, reader, tsconfig};
use serde_json::Value;

type Answer = (String, Vec<(String, String, u64, u64)>);

#[path = "../../../conformance/replay/scratch.rs"]
mod scratch;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap()
}

fn cases() -> Value {
    let path = repo().join("native/conformance/cases/ts-view/exports.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// One project replayed in `root`: how many names compared, and each difference.
fn replay(case: &Value, root: &Path) -> (usize, Vec<String>) {
    let rel = |p: &str| {
        Path::new(p)
            .strip_prefix(root)
            .map_or_else(|_| p.to_string(), |r| r.to_string_lossy().into_owned())
    };
    let configs: Vec<tsconfig::Config> = {
        let mut paths: Vec<String> = case["tsconfigs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| {
                root.join(t.as_str().unwrap())
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        paths.sort();
        paths.iter().map(|p| tsconfig::read(p).unwrap()).collect()
    };
    let workspace = case["workspace"].as_bool().unwrap();
    let loaded = project::load(&configs, workspace, &reader::Matchers::none()).unwrap();
    let mut differences = Vec::new();
    let files: Vec<String> = loaded.files.iter().map(|f| rel(&f.path)).collect();
    let recorded: Vec<String> = case["sourceFiles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f.as_str().unwrap().to_string())
        .collect();
    if files != recorded {
        differences.push(format!(
            "{}: getSourceFiles() differs: native {} files, ts-morph {}; first different at {:?}",
            case["name"],
            files.len(),
            recorded.len(),
            files.iter().zip(&recorded).position(|(a, b)| a != b)
        ));
    }
    let mut cache = Cache::new();
    let mut names = 0;
    for file in case["exports"].as_array().unwrap() {
        let path = file[0].as_str().unwrap();
        let want: Vec<Answer> = file[1]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                let ds = e[1]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|d| {
                        (
                            d[0].as_str().unwrap().to_string(),
                            d[1].as_str().unwrap().to_string(),
                            d[2].as_u64().unwrap(),
                            d[3].as_u64().unwrap(),
                        )
                    })
                    .collect();
                (e[0].as_str().unwrap().to_string(), ds)
            })
            .collect();
        names += want.len();
        let absolute = root.join(path).to_string_lossy().into_owned();
        let got: Vec<Answer> = match of_project(&loaded, &absolute, &mut cache) {
            Ok(exported) => exported
                .into_iter()
                .map(|(name, ds)| {
                    let ds = ds
                        .into_iter()
                        .map(|d| {
                            (
                                rel(&d.path),
                                d.kind.to_string(),
                                u64::from(d.start),
                                u64::from(d.end),
                            )
                        })
                        .collect();
                    (name, ds)
                })
                .collect(),
            Err(reason) => {
                differences.push(format!("{path}: declined: {reason}"));
                continue;
            }
        };
        if got != want {
            let at = got.iter().zip(&want).position(|(a, b)| a != b);
            differences.push(format!(
                "{path}: {} names native, {} ts-morph; first different: native {:?}, ts-morph {:?}",
                got.len(),
                want.len(),
                at.and_then(|i| got.get(i)).or_else(|| got.get(want.len())),
                at.and_then(|i| want.get(i)).or_else(|| want.get(got.len())),
            ));
        }
    }
    (names, differences)
}

fn report(name: &str, names: usize, differences: &[String]) {
    println!(
        "ts-exports {name}: {names} names compared, {} file(s) different",
        differences.len()
    );
    for d in differences.iter().take(40) {
        println!("  {d}");
    }
}

#[test]
fn the_recorded_forms_answer_as_ts_morph() {
    let all = cases();
    let case = &all["projects"][0];
    assert_eq!(case["name"], "forms");
    let scratch =
        scratch::scratch(&repo()).join(format!("ts-exports-replay-{}", std::process::id()));
    for (name, text) in case["files"].as_object().unwrap() {
        let p = scratch.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, text.as_str().unwrap()).unwrap();
    }
    let root = scratch.canonicalize().unwrap();
    let (names, differences) = replay(case, &root);
    std::fs::remove_dir_all(&scratch).unwrap();
    report("forms", names, &differences);
    assert!(names > 100, "too few names recorded: {names}");
    assert!(
        differences.is_empty(),
        "{} file(s) differ",
        differences.len()
    );
}

#[test]
fn eess_s_own_workspace_answers_as_ts_morph() {
    let all = cases();
    let case = &all["projects"][1];
    assert_eq!(case["name"], "eess-workspace");
    let root = std::env::var_os("EESS_ROOT")
        .map_or_else(|| repo().join("native/eess-stock"), PathBuf::from);
    let commit = std::process::Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    let recorded = all["eess"]["commit"].as_str().unwrap();
    if commit.as_deref() != Some(recorded) {
        println!(
            "ts-exports eess-workspace: NOT REPLAYED: {} is not eess at {recorded} (it is {commit:?})",
            root.display()
        );
        return;
    }
    let root = root.canonicalize().unwrap();
    let (names, differences) = replay(case, &root);
    report("eess-workspace", names, &differences);
    assert!(names > 1000, "too few names recorded: {names}");
    assert!(
        differences.is_empty(),
        "{} file(s) differ",
        differences.len()
    );
}
