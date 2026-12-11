//! eess-crossvalidate-native: eess's cross-validation bindings and its `check:crossval` gate, with no
//! JavaScript.
//!
//!   eess-crossvalidate-native [gate] [--format json|github]   what `node scripts/check-crossval.mjs` prints
//!   eess-crossvalidate-native rules check|baseline …           `eess-ts check` over recorded cross-dialect rule files (recorded.rs)
//!   eess-crossvalidate-native calls <tsconfig>                 every call of the project, with its titles
//!   eess-crossvalidate-native title-fns <strings.json>         the three functions of it-title.ts over strings
use eess_crossvalidate_native::{cases, gate, it_title, ts};

use eess_kernel::fail::{Context, Fail};
use serde_json::{Value, json};
use std::process::ExitCode;

// The same allocator as eess-md-native's binary: the parse runs about 7% faster on it (finding 1701).
#[cfg(feature = "mimalloc")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn calls(tsconfig: &str, cwd: &str) -> Value {
    let project = match ts::Projects::default().load(tsconfig, cwd) {
        Ok(p) => p,
        Err(e) => return json!({ "error": e }),
    };
    let mut out = Vec::new();
    for file in &project.files {
        for c in &file.calls {
            out.push(json!({
                "file": file.path, "line": c.line, "name": c.name, "enriched": c.enriched, "object": c.object, "method": c.method,
                "it": it_title::it_title_of(&c.enriched), "itOrTest": it_title::it_or_test_title_of(&c.enriched),
            }));
        }
    }
    json!({ "files": project.files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), "calls": out })
}

fn main() -> ExitCode {
    eess_kernel::fail::exit("eess-crossvalidate-native", run())
}

fn run() -> Result<ExitCode, Fail> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let run = eess_kernel::Invocation::of_process();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = match words.as_slice() {
        [] | ["gate" | "--format", ..] => std::process::exit(gate::run(&args, &run)),
        ["rules", ..] => {
            std::process::exit(eess_crossvalidate_native::recorded::run(&args[1..], &run))
        }
        ["calls", tsconfig, ..] => calls(tsconfig, &run.cwd),
        ["title-fns", list, ..] => {
            let list: Vec<String> =
                serde_json::from_str(&std::fs::read_to_string(list).context("list")?)
                    .context("json")?;
            Value::Array(list.iter().map(|s| json!({ "it": it_title::it_title_of(s), "itOrTest": it_title::it_or_test_title_of(s), "cited": it_title::cited_it_titles(s) })).collect())
        }
        ["bindings", cases, ..] => cases::run_all(
            &serde_json::from_str(&std::fs::read_to_string(cases).context("cases")?)
                .context("json")?,
            &run.cwd,
            &mut ts::Projects::default(),
        )?,
        // An unknown command, or one without its operands.
        _ => {
            eprintln!("usage: see src/main.rs");
            std::process::exit(2);
        }
    };
    println!("{}", serde_json::to_string(&out).context("json")?);
    Ok(ExitCode::SUCCESS)
}
