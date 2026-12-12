//! Reads `[{glob, dot, negatable, paths: [...]}]` on stdin and prints whether the kernel's glob
//! matches each path; Node gives picomatch's answer (`tests/glob_picomatch.rs` holds the cases).
use eess_kernel::fail::{Context, Fail};
use std::io::Read;
use std::process::ExitCode;

fn main() -> ExitCode {
    eess_kernel::fail::exit("glob_probe", probe())
}

fn probe() -> Result<ExitCode, Fail> {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .context("stdin")?;
    let cases: Vec<serde_json::Value> = serde_json::from_str(&input).context("cases")?;
    let out: Vec<Vec<bool>> = cases
        .iter()
        .map(|c| {
            let (glob, dot) = (
                c["glob"].as_str().context("glob")?,
                c["dot"].as_bool().context("dot")?,
            );
            let g = if c["negatable"].as_bool().context("negatable")? {
                eess_kernel::glob::Glob::negatable(glob, dot)
            } else {
                eess_kernel::glob::Glob::new(glob, dot)
            }
            .context("glob")?;
            c["paths"]
                .as_array()
                .context("paths")?
                .iter()
                .map(|p| Ok(g.is_match(p.as_str().context("path")?)))
                .collect()
        })
        .collect::<Result<_, Fail>>()?;
    println!("{}", serde_json::to_string(&out).context("json")?);
    Ok(ExitCode::SUCCESS)
}
