//! A finding's file as the kernel's report writes it, shared by the runners that compare findings with what was
//! written by a person or recorded from the fixture (bug 0788).
use serde_json::{Value, json};

/// `said` with each finding's file, and each selected element's (plan 0686, task 103), written from the working directory `cwd`, as the kernel's report writes it
/// (`paths::relative`), once it is seen to be absolute and normal, no `.` or `..` part, as the kernel's diff filter
/// compares it, string to string (the review of bug 0788, its F3): a finding names its file by its absolute path, as eess-ts's and
/// eess-md's do (bug 0788), and the recordings and the verdicts written by hand name it as a person reads it, from the
/// fixture, so that they hold wherever the fixture lies. A finding of no file names none.
pub fn as_the_report_writes(said: &mut Value, cwd: &str) {
    let (findings, elements) = (said["findings"].take(), said["elements"].take());
    for (key, mut list) in [("findings", findings), ("elements", elements)] {
        each_as_the_report_writes(&mut list, cwd);
        if !list.is_null() {
            said[key] = list;
        }
    }
}

fn each_as_the_report_writes(list: &mut Value, cwd: &str) {
    for finding in list.as_array_mut().into_iter().flatten() {
        let file = finding["file"].as_str().unwrap_or_default();
        if file.is_empty() {
            continue;
        }
        assert!(
            file.starts_with('/') && file == eess_kernel::paths::resolve(cwd, file),
            "a finding, and a selected element, names its file by its absolute path, normal (bug 0788): {finding}"
        );
        finding["file"] = json!(eess_kernel::paths::relative(cwd, cwd, file));
    }
}
