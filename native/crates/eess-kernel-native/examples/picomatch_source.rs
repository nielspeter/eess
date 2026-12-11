//! Reads `[{glob, dot}]` on stdin and prints, for each, the regex source the kernel's port of
//! picomatch writes (`eess_kernel::picomatch::make_re`) and whether it compiles, or why the port
//! writes none (`tests/picomatch_pool/sources.mjs` compares them with picomatch's own).
use eess_kernel::fail::{Context, Fail};
use serde_json::json;
use std::io::Read;
use std::process::ExitCode;

fn main() -> ExitCode {
    eess_kernel::fail::exit("picomatch_source", probe())
}

fn probe() -> Result<ExitCode, Fail> {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .context("stdin")?;
    let cases: Vec<serde_json::Value> = serde_json::from_str(&input).context("cases")?;
    let out: Vec<serde_json::Value> = cases
        .iter()
        .map(|c| {
            let glob = c["glob"].as_str().context("glob")?;
            let dot = c["dot"].as_bool().context("dot")?;
            Ok(match eess_kernel::picomatch::make_re(glob, dot) {
                Ok(source) => {
                    let compiles = eess_kernel::picomatch::compile(&source).is_some();
                    json!({ "source": source, "compiles": compiles })
                }
                Err(error) => json!({ "error": error }),
            })
        })
        .collect::<Result<_, Fail>>()?;
    // A half of a character outside the BMP is carried as its stand-in: `\udXXX` to Node.
    let json = serde_json::to_string(&out).context("json")?;
    println!("{}", eess_kernel::carried::json_escaped(&json));
    Ok(ExitCode::SUCCESS)
}
