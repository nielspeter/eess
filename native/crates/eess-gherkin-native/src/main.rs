//! eess-gherkin-native: what `@nielspeter/eess-gherkin` reads and judges, as JSON, for comparison.
//!
//!   eess-gherkin-native parse <file> <relPath>      parseFeature(text, file, relPath)
//!   eess-gherkin-native load <cwd> <glob>...        features({ cwd, roots }) -> { root, features }
//!   eess-gherkin-native rule <spec.json>            a builder chain run over a set (see `rule`)
use eess_gherkin_native::load::{self, feature_json};
use eess_gherkin_native::plan;
use eess_kernel::fail::{Context, Fail};
use eess_kernel::report::OutputFormat;
use eess_kernel::{Invocation, Session, js};
use serde_json::{Value, json};
use std::process::ExitCode;

/// The builder calls a request makes, in the plan's shape (`{ name, args }`).
fn steps(spec: &Value) -> Result<Vec<Value>, Fail> {
    let call = |name: &str, args: Vec<Value>| json!({ "name": name, "args": args });
    let mut steps = vec![call("that", vec![])];
    for s in spec["steps"].as_array().context("steps")? {
        let name = s[0].as_str().context("step")?;
        steps.push(call(name, s.get(1).cloned().into_iter().collect()));
    }
    let meta: serde_json::Map<String, Value> = ["id", "because", "suggestion", "docs"]
        .into_iter()
        .filter_map(|k| spec.get(k).map(|v| (k.to_string(), v.clone())))
        .collect();
    match meta.get("because") {
        Some(because) if meta.len() == 1 => steps.push(call("because", vec![because.clone()])),
        _ if !meta.is_empty() => steps.push(call("rule", vec![Value::Object(meta)])),
        _ => {}
    }
    match spec.get("expect").and_then(Value::as_str) {
        Some("empty") => steps.push(call("expectEmpty", vec![])),
        Some("nonEmpty") => steps.push(call("expectNonEmpty", vec![])),
        _ => {}
    }
    Ok(steps)
}

/// `{ cwd, roots, steps: [["haveTag","x"],["should"],["haveUniqueTitles"]], id?, because?, suggestion?,
/// docs?, expect?: "empty"|"nonEmpty", terminal: "violations"|"check", format? }`, as the harness's
/// `js-side.mjs` runs it on `scenarios(set).that()`: each step `[name, arg?]` is the builder method of
/// that name (`["excluding", { regex, flags }]` an `.excluding(new RegExp(regex, flags))`), then the
/// metadata (`.because(b)` when it is the only one, else `.rule({…})`), then `expect`.
fn rule(spec: &Value, run: &Invocation) -> Result<Value, Fail> {
    let roots: Vec<String> = spec["roots"]
        .as_array()
        .context("roots")?
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    let set =
        load::features(&roots, spec["cwd"].as_str().context("cwd")?, &run.cwd).context("load")?;
    let rule = plan::read_steps(&steps(spec)?).map_err(Fail::new)?;
    // The report is read back by a program: colour is off whatever the environment says.
    let mut io = Session::new(run.cwd.clone());
    let mut out = json!({});
    if spec["terminal"] == "check" {
        // `--format <x>`: anything that is neither `json` nor `github` prints as the terminal does.
        let format = match spec.get("format").and_then(Value::as_str) {
            Some("json") => OutputFormat::Json,
            Some("github") => OutputFormat::Github,
            _ => OutputFormat::Terminal,
        };
        let thrown = rule.check(&set, format, &mut io).err().map(|e| e.message());
        out["thrown"] = json!(thrown);
    } else {
        out["receipt"] = rule.violations(&set, &mut io).flat_json();
    }
    out["stdout"] = json!(io.stdout);
    out["stderr"] = json!(io.stderr);
    Ok(out)
}

fn main() -> ExitCode {
    eess_kernel::fail::exit("eess-gherkin-native", run())
}

fn run() -> Result<ExitCode, Fail> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let run = Invocation::of_process();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = match args.as_slice() {
        ["parse", file, rel_path, ..] => feature_json(&load::parse_feature(
            &js::read_utf8(file).context("read")?,
            file,
            rel_path,
        )),
        ["parse-list", list, ..] => {
            let list: Value = serde_json::from_str(&std::fs::read_to_string(list).context("list")?)
                .context("json")?;
            Value::Array(
                list.as_array()
                    .context("array")?
                    .iter()
                    .map(|e| {
                        let (file, rel) = (
                            e["file"].as_str().context("file")?,
                            e["rel"].as_str().context("rel")?,
                        );
                        Ok(feature_json(&load::parse_feature(
                            &js::read_utf8(file).context("read")?,
                            file,
                            rel,
                        )))
                    })
                    .collect::<Result<_, Fail>>()?,
            )
        }
        ["load", cwd, roots @ ..] => {
            let roots: Vec<String> = roots.iter().map(|r| (*r).to_string()).collect();
            load::load_answer(&roots, cwd, &run.cwd)
        }
        ["rule", spec, ..] => {
            let spec: Value = serde_json::from_str(&std::fs::read_to_string(spec).context("spec")?)
                .context("json")?;
            match spec.as_array() {
                Some(many) => Value::Array(
                    many.iter()
                        .map(|spec| rule(spec, &run))
                        .collect::<Result<_, _>>()?,
                ),
                None => rule(&spec, &run)?,
            }
        }
        // No command, an unknown one, or one without its operands.
        _ => {
            eprintln!(
                "usage: eess-gherkin-native parse <file> <relPath> | parse-list <list.json> | load <cwd> <glob>... | rule <spec.json>"
            );
            std::process::exit(2);
        }
    };
    println!("{}", serde_json::to_string(&out).context("json")?);
    Ok(ExitCode::SUCCESS)
}
