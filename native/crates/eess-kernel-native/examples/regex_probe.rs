//! Reads `[{source, flags, texts: [[code unit, ...], ...]}]` on stdin and prints, per case, whether
//! regress (as the workspace builds it) finds a match in each text. Node gives JavaScript's answer
//! for the same cases; `tests/js_case_fold.rs` holds the cases that matter.
use eess_kernel::fail::{Context, Fail};
use std::io::Read;
use std::process::ExitCode;

fn main() -> ExitCode {
    eess_kernel::fail::exit("regex_probe", probe())
}

fn probe() -> Result<ExitCode, Fail> {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .context("stdin")?;
    let cases: Vec<serde_json::Value> = serde_json::from_str(&input).context("cases")?;
    let out: Vec<Vec<bool>> = cases
        .iter()
        .map(|case| {
            let re = regress::Regex::with_flags(
                case["source"].as_str().context("source")?,
                case["flags"].as_str().context("flags")?,
            )
            .context("pattern")?;
            case["texts"]
                .as_array()
                .context("texts")?
                .iter()
                .map(|t| {
                    let units: Vec<u16> = t
                        .as_array()
                        .context("text")?
                        .iter()
                        .map(|u| u.as_u64().map(|u| u as u16).context("code unit"))
                        .collect::<Result<_, _>>()?;
                    Ok(re.find_from_utf16(&units, 0).next().is_some())
                })
                .collect()
        })
        .collect::<Result<_, Fail>>()?;
    println!("{}", serde_json::to_string(&out).context("json")?);
    Ok(ExitCode::SUCCESS)
}
