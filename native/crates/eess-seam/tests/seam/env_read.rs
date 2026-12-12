//! The environment a host sends is only what the engines read (finding 4545): `eess_seam::ENV_READ`,
//! which `version()` names and the seam keeps of a request's `env`. An engine reads its environment
//! through `Invocation::var`, so every such call in the engines' sources must read a name the list
//! has: one that names a variable another way (a constant, a list it walks) is listed here with what
//! it reads. Any other read of the run's environment fails, so a variable an engine starts to read
//! is never left out of what the hosts send.
use std::path::{Path, PathBuf};

use eess_seam::ENV_READ;

/// The engines whose sources are read: every crate the seam carries.
const ENGINES: &[&str] = &[
    "eess-kernel-native",
    "eess-ts-native",
    "eess-md-native",
    "eess-mermaid-native",
    "eess-gherkin-native",
    "eess-crossvalidate-native",
];

/// The calls that name their variable by something other than a literal: the file, and what the
/// call reads.
const NAMED_OTHERWISE: &[(&str, &[&str])] = &[
    // `WATCH_RUN`, the watch loop's mark on the runs it starts.
    ("eess-ts-native/src/check.rs", &["EESS_TS_NATIVE_WATCH_RUN"]),
];

/// `Invocation` itself: its `var`, and its own test of a variable that is not set.
const DEFINES: &str = "eess-kernel-native/src/invocation.rs";

/// The files compiled only with the `nonvacuity-mutants` feature (finding 4850): what they read is in
/// `ENV_READ` in a library built with it, and never in one built without.
const MUTANTS_ONLY: &[&str] = &[
    "eess-md-native/src/mutants.rs",
    "eess-mermaid-native/src/mutants.rs",
];

fn sources(dir: &Path, into: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, into);
        } else if path.extension().is_some_and(|e| e == "rs") {
            into.push(path);
        }
    }
}

#[test]
fn every_variable_an_engine_reads_is_named() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut literal = Vec::new();
    let mut otherwise = Vec::new();
    let mut whole = Vec::new();
    for engine in ENGINES {
        let mut files = Vec::new();
        sources(&crates.join(engine).join("src"), &mut files);
        assert!(!files.is_empty(), "{engine} has sources");
        for file in files {
            let rel = file
                .strip_prefix(&crates)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            if rel == DEFINES {
                continue;
            }
            let text = std::fs::read_to_string(&file).unwrap();
            for (at, _) in text.match_indices(".var(") {
                let arg = text[at + ".var(".len()..].trim_start();
                match arg.strip_prefix('"').and_then(|a| a.split_once('"')) {
                    Some((name, _)) => literal.push((rel.clone(), name.to_string())),
                    None => otherwise.push(rel.clone()),
                }
            }
            // The run's whole environment, read some other way than by a name: its field. Not a
            // method named so (`Command::env`), not JavaScript's `process.env`, which eess-ts
            // names in what it reads of a program, and not a file's name quoted as text (eess-md's
            // `".env.local"`, a cited file by eess bug 0447's fix): a field is never read right
            // after a quote or a backtick.
            for (at, _) in text.match_indices(".env") {
                let next = text[at + ".env".len()..].chars().next();
                if !next.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '(')
                    && !text[..at].ends_with("process")
                    && !text[..at].ends_with(['"', '`'])
                {
                    whole.push(rel.clone());
                }
            }
        }
    }
    let (mutants, literal): (Vec<_>, Vec<_>) = literal
        .into_iter()
        .partition(|(file, _)| MUTANTS_ONLY.contains(&file.as_str()));
    assert_eq!(
        mutants.len(),
        MUTANTS_ONLY.len(),
        "each mutants-only file reads its one variable: {mutants:?}"
    );
    for (file, name) in &mutants {
        assert_eq!(
            ENV_READ.contains(&name.as_str()),
            cfg!(feature = "nonvacuity-mutants"),
            "{file} reads {name}: in ENV_READ exactly when the mutants are built"
        );
    }
    let unnamed: Vec<_> = literal
        .iter()
        .filter(|(_, name)| !ENV_READ.contains(&name.as_str()))
        .collect();
    assert!(
        unnamed.is_empty(),
        "read by an engine, not in ENV_READ: {unnamed:?}"
    );
    for file in &otherwise {
        let Some((_, names)) = NAMED_OTHERWISE.iter().find(|(f, _)| f == file) else {
            panic!("{file} reads a variable by a name that is not a literal: list what it reads");
        };
        for name in *names {
            assert!(
                ENV_READ.contains(name),
                "{file} reads {name}: not in ENV_READ"
            );
        }
    }
    for (file, _) in NAMED_OTHERWISE {
        assert!(
            otherwise.contains(&file.to_string()),
            "{file} no longer reads one: unlist it"
        );
    }
    assert!(
        whole.is_empty(),
        "the run's environment read whole, not by a name: {whole:?}"
    );
    // And nothing listed is read by no engine.
    let read: Vec<&str> = literal
        .iter()
        .chain(&mutants)
        .map(|(_, n)| n.as_str())
        .chain(NAMED_OTHERWISE.iter().flat_map(|(_, n)| n.iter().copied()))
        .collect();
    for name in ENV_READ {
        assert!(
            read.contains(name),
            "{name} is in ENV_READ, yet no engine reads it"
        );
    }
}
