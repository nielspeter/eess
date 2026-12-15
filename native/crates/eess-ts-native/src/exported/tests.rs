//! What the native exports decline by name: forms ts-morph answers that this module does not read.
//! ts-morph's own answers are the recorded cases (`tests/export_cases.rs`).
use super::*;

/// A scratch folder in the system's temporary folder, outside the repository, whose corpus gate
/// indexes every file in it (finding 6132); removed when dropped.
struct Scratch(std::path::PathBuf);
impl Scratch {
    fn new(name: &str, files: &[(&str, &str)]) -> Scratch {
        let root =
            std::env::temp_dir().join(format!("eess-exported-test-{name}-{}", std::process::id()));
        for (path, text) in files {
            let p = root.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        Scratch(root.canonicalize().unwrap())
    }
    fn path(&self, p: &str) -> String {
        self.0.join(p).to_string_lossy().into_owned()
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn answer(s: &Scratch, file: &str) -> Result<Exported, String> {
    let root = s.0.clone();
    let resolve = move |_from: &str, spec: &str| -> Option<String> {
        let p = root.join(spec.trim_start_matches("./").replace(".js", ".ts"));
        p.is_file().then(|| p.to_string_lossy().into_owned())
    };
    let mut cache = Cache::new();
    Reader::new(&resolve, &|_| None, &mut cache, Vec::new()).exported_declarations(&s.path(file))
}

#[test]
fn a_module_augmentation_is_declined_by_name() {
    let s = Scratch::new(
        "augment",
        &[
            ("a.ts", "export * from './b.js'\nexport const a = 1\n"),
            (
                "b.ts",
                "export const b = 1\ndeclare module './a.js' { const c: number }\n",
            ),
            ("c.ts", "export const c = 1\n"),
        ],
    );
    let why = answer(&s, "a.ts").unwrap_err();
    assert!(why.contains("is augmented by"), "{why}");
}

#[test]
fn a_global_a_specifier_names_is_declined_by_name() {
    let s = Scratch::new("global", &[("a.ts", "export { Array }\n")]);
    let why = answer(&s, "a.ts").unwrap_err();
    assert!(why.contains("(a global)"), "{why}");
}

#[test]
fn a_member_of_a_module_with_export_assignment_is_declined_by_name() {
    let s = Scratch::new(
        "assigned",
        &[
            ("a.ts", "export { x } from './b.js'\n"),
            ("b.ts", "namespace N { export const x = 1 }\nexport = N\n"),
        ],
    );
    let why = answer(&s, "a.ts").unwrap_err();
    assert!(why.contains("a module with `export =`"), "{why}");
}

#[test]
fn a_javascript_module_is_declined_by_name() {
    let s = Scratch::new("js", &[("a.js", "export const a = 1\n")]);
    let why = answer(&s, "a.js").unwrap_err();
    assert!(why.contains("JavaScript or JSON"), "{why}");
}

#[test]
fn a_file_read_again_with_another_text_is_read_again() {
    let s = Scratch::new("again", &[("a.ts", "export const a = 1\n")]);
    let root = s.0.clone();
    let resolve = move |_f: &str, _s: &str| -> Option<String> {
        root.to_str()
            .map(|_| String::new())
            .filter(|p| !p.is_empty())
    };
    let mut cache = Cache::new();
    let first = Reader::new(&resolve, &|_| None, &mut cache, Vec::new())
        .exported_declarations(&s.path("a.ts"))
        .unwrap();
    std::fs::write(s.0.join("a.ts"), "export const b = 1\n").unwrap();
    let second = Reader::new(&resolve, &|_| None, &mut cache, Vec::new())
        .exported_declarations(&s.path("a.ts"))
        .unwrap();
    assert_eq!(first[0].0, "a");
    assert_eq!(second[0].0, "b");
}

#[test]
fn an_augmentation_of_a_module_the_answer_does_not_read_declines_nothing() {
    let s = Scratch::new(
        "elsewhere",
        &[
            ("a.ts", "export const a = 1\n"),
            (
                "b.ts",
                "export const b = 1\ndeclare module './c.js' { const d: number }\n",
            ),
            ("c.ts", "export const c = 1\n"),
        ],
    );
    let root = s.0.clone();
    let resolve = move |_from: &str, spec: &str| -> Option<String> {
        let p = root.join(spec.trim_start_matches("./").replace(".js", ".ts"));
        p.is_file().then(|| p.to_string_lossy().into_owned())
    };
    let mut cache = Cache::new();
    let found = Reader::new(&resolve, &|_| None, &mut cache, vec![s.path("b.ts")])
        .exported_declarations(&s.path("a.ts"))
        .unwrap();
    assert_eq!(found.len(), 1);
    let why = Reader::new(&resolve, &|_| None, &mut cache, vec![s.path("b.ts")])
        .exported_declarations(&s.path("c.ts"))
        .unwrap_err();
    assert!(why.contains("is augmented by"), "{why}");
}
