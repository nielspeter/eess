use eess_kernel::fail::{Context, Fail};
use eess_mermaid_native::{cli, kind, model};
use serde_json::{Value, json};
use std::process::ExitCode;

fn main() -> ExitCode {
    eess_kernel::fail::exit("eess-mermaid-native", run())
}

fn run() -> Result<ExitCode, Fail> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["model", cases, ..] => {
            let cases: Value =
                serde_json::from_str(&std::fs::read_to_string(cases).context("cases")?)
                    .context("json")?;
            let out: Vec<Value> = cases
                .as_array()
                .context("cases")?
                .iter()
                .map(|c| {
                    let text = c["text"].as_str().context("text")?;
                    Ok(json!({ "id": c["id"], "kind": kind::diagram_kind(text), "preamble": kind::diagram_preamble(text), "lineMap": kind::line_map_dump(text), "class": model::class_dump(text), "er": model::er_dump(text) }))
                })
                .collect::<Result<_, Fail>>()?;
            println!("{}", serde_json::to_string(&out).context("json")?);
        }
        // `model` without its operand
        ["model", ..] => {
            eprintln!(
                "usage: eess-mermaid-native model <cases.json> | <eess-mermaid command line>"
            );
            return Ok(ExitCode::from(2));
        }
        _ => std::process::exit(cli::run(&args, &eess_kernel::Invocation::of_process())),
    }
    Ok(ExitCode::SUCCESS)
}
