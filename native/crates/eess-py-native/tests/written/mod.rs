//! A finding's file as the kernel's report writes it, shared by the runners that compare findings with what was
//! written by a person or recorded from the fixture (bug 0788).
use serde_json::{Value, json};

/// `said` with each finding's file written from the working directory `cwd`, as the kernel's report writes it
/// (`paths::relative`), once it is seen to be absolute: a finding names its file by its absolute path, as eess-ts's and
/// eess-md's do (bug 0788), and the recordings and the verdicts written by hand name it as a person reads it, from the
/// fixture, so that they hold wherever the fixture lies. A finding of no file names none.
pub fn as_the_report_writes(said: &mut Value, cwd: &str) {
    for finding in said["findings"].as_array_mut().into_iter().flatten() {
        let file = finding["file"].as_str().unwrap_or_default();
        if file.is_empty() {
            continue;
        }
        assert!(
            file.starts_with('/'),
            "a finding names its file by its absolute path (bug 0788): {finding}"
        );
        finding["file"] = json!(eess_kernel::paths::relative(cwd, cwd, file));
    }
}
