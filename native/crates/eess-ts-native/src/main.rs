//! eess-ts-native: the command line of the native eess-ts engine. It answers eess-ts's own commands
//! (`check`, `baseline`, `explain`, `doctor`, `init`) and this program's own (`project`, `exports`,
//! `glob`, `calls`, `spans`, `body-kinds`, `words`, `serve`).

use eess_ts_native::{check, project, reader, serve, tsconfig, unused};

mod cli;

use std::io::Write;

use eess_kernel::Invocation;
use eess_kernel::fail::{Context, Fail};
use serde_json::Value;
use std::process::ExitCode;

// The glob dialect is the kernel's.
use eess_kernel::glob;

/// What stdout is written through, for this program's own commands.
type Out<'o> = std::io::BufWriter<std::io::StdoutLock<'o>>;

fn main() -> ExitCode {
    let result = run();
    // A check that `check --watch` runs (cli/watch.rs) and that stops on an error declines, and the
    // watch ends with it.
    if let Err(fail) = &result
        && cli::watch::is_run()
    {
        return cli::finish(cli::End::Decline(fail.to_string()), "", "");
    }
    eess_kernel::fail::exit("eess-ts-native", result)
}

fn run() -> Result<ExitCode, Fail> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // An eess-ts command line: what eess-ts answers before its command runs (--help, --version,
    // no command, an unknown one). This program's own commands are not eess-ts's.
    let own = [
        "project",
        "exports",
        "glob",
        "calls",
        "spans",
        "body-kinds",
        "words",
        "serve",
    ];
    if !args.first().is_some_and(|a| own.contains(&a.as_str()))
        && let Some(code) = cli::front(&args)
    {
        return Ok(code);
    }
    let out = std::io::stdout();
    let mut out = std::io::BufWriter::new(out.lock());
    match args.first().map(String::as_str) {
        // eess-ts-native project <workspace|project> <tsconfig>...  ->  files and edges as JSON
        Some("project") => {
            let project = project_of(&args)?;
            let files: Vec<Value> = project
                .files
                .iter()
                .map(|f| serde_json::json!({ "file": f.path, "edges": f.edges }))
                .collect();
            serde_json::to_writer(&mut out, &files).context("stdout")?;
        }
        // eess-ts-native exports <workspace|project> <tsconfig>...  ->  [{file, name, used}]
        Some("exports") => {
            let project = project_of(&args)?;
            serde_json::to_writer(&mut out, &unused::analyze(&project)).context("stdout")?;
        }
        // eess-ts-native glob  ->  reads [{glob, dot, inputs}] on stdin, prints [[bool]]
        Some("glob") => globs(&mut out)?,
        // eess-ts-native calls <tsconfig>  ->  [{file, line, name, object, method, args}] for every call
        Some("calls") => calls(operand(&args, "a tsconfig")?, &mut out)?,
        // explain|doctor|init <eess-ts's options> [--matchers file] <plan.json>...  ->  what eess-ts prints, writes and exits with
        Some(command @ ("explain" | "doctor" | "init")) => {
            drop(out);
            return Ok(cli::run(command, &args[1..]));
        }
        // eess-ts-native spans <file>  ->  [[start, end, line, text]]: what `expression()` tests
        Some("spans") => {
            let file = operand(&args, "a file")?;
            let spans = reader::spans(file)?;
            serde_json::to_writer(&mut out, &spans).context("stdout")?;
        }
        // eess-ts-native body-kinds <file>  ->  [[start, end, kinds | null, reason | null]]: the
        // syntax kinds of every function body, as `smells.duplicateBodies` fingerprints them
        Some("body-kinds") => body_kinds(operand(&args, "a file")?, &mut out)?,
        // eess-ts-native words  ->  reads {"path", "text"} on each line of stdin (no text: the file's own),
        // prints {"held": [[start, end]]}, where the names and the literals the engine reads in it stand, or
        // {"refused": [line, why]}
        Some("words") => words(&mut out)?,
        // One request per line on stdin, one answer per line on stdout; projects stay loaded
        // between requests (`eess_ts_native::serve`).
        Some("serve") => answer_lines(&mut out)?,
        // check [--matchers file] <plan.json>... and the rest of `check` and `baseline`
        // (`eess_ts_native::check`): what the command says, in order, and the code it ends with.
        Some(command @ ("check" | "baseline")) => {
            drop(out);
            // Ends the process where it succeeds; a failure comes back here, for `main`.
            match check_command(command, &args[1..])? {}
        }
        _ => eprintln!(
            "usage: eess-ts-native project|exports|glob|calls|spans|words|serve|check|baseline ..."
        ),
    }
    out.flush().context("flush")?;
    Ok(ExitCode::SUCCESS)
}

/// The command's first operand (after its name), or a failure that names what was missing. Before
/// finding 5025 a command given none indexed past the arguments and aborted.
fn operand<'a>(args: &'a [String], what: &str) -> Result<&'a str, Fail> {
    args.get(1)
        .map(String::as_str)
        .ok_or_else(|| Fail::new(format!("{} takes {what}", args[0])))
}

/// `project` and `exports`: the project `<workspace|project> <tsconfig>...` names.
fn project_of(args: &[String]) -> Result<project::Project, Fail> {
    let workspace = operand(args, "workspace or project, then the tsconfig paths")? == "workspace";
    let mut paths: Vec<String> = args[2..].to_vec();
    if paths.is_empty() {
        return Err(Fail::new(format!("{} takes a tsconfig path", args[0])));
    }
    if workspace {
        paths.sort();
    }
    let configs: Vec<tsconfig::Config> = paths
        .iter()
        .map(|p| tsconfig::read(p))
        .collect::<Result<_, _>>()?;
    Ok(project::load(
        &configs,
        workspace,
        &reader::Matchers::none(),
    )?)
}

/// `glob`: each case's inputs matched by its glob.
fn globs(out: &mut Out) -> Result<(), Fail> {
    let cases: Vec<Value> = serde_json::from_reader(std::io::stdin()).context("cases")?;
    let results: Vec<Vec<bool>> = cases
        .iter()
        .map(|case| {
            let glob = glob::Glob::new(
                case["glob"].as_str().context("glob")?,
                case["dot"].as_bool().unwrap_or(false),
            )?;
            Ok(case["inputs"]
                .as_array()
                .context("inputs")?
                .iter()
                .map(|i| glob.is_match(i.as_str().unwrap_or_default()))
                .collect())
        })
        .collect::<Result<_, Fail>>()?;
    serde_json::to_writer(out, &results).context("stdout")
}

/// `calls`: every call of the project a tsconfig names.
fn calls(tsconfig: &str, out: &mut Out) -> Result<(), Fail> {
    let configs = vec![tsconfig::read(tsconfig)?];
    let project = project::load(&configs, false, &reader::Matchers::none())?;
    let mut all = Vec::new();
    for file in &project.files {
        let source = &file.facts.source;
        for call in &file.facts.call_list {
            let texts: Vec<&str> = call
                .args
                .iter()
                .map(|a| {
                    source
                        .get(a.start as usize..a.end as usize)
                        .unwrap_or_default()
                })
                .collect();
            all.push(serde_json::json!({ "file": file.path, "line": call.line, "name": call.name(source), "object": call.object(source), "method": call.method(source), "args": texts }));
        }
    }
    serde_json::to_writer(out, &all).context("stdout")
}

/// `body-kinds`: the syntax kinds of every function body of a file.
fn body_kinds(path: &str, out: &mut Out) -> Result<(), Fail> {
    let source = std::fs::read_to_string(path).context("the file")?;
    let rows: Vec<Value> = eess_ts_native::ts_kinds::file_bodies(path, &source, None)
        .into_iter()
        .map(|((start, end), kinds)| match kinds {
            Ok(items) => serde_json::json!([
                start,
                end,
                items.iter().map(|i| i.0).collect::<Vec<_>>(),
                null
            ]),
            Err(reason) => serde_json::json!([start, end, null, reason]),
        })
        .collect();
    serde_json::to_writer(out, &rows).context("stdout")
}

/// `words`: where the names and the literals of each file named on stdin stand.
fn words(out: &mut Out) -> Result<(), Fail> {
    use std::io::BufRead;
    for line in std::io::stdin().lock().lines() {
        let asked: Value = serde_json::from_str(&line.context("stdin")?).context("a request")?;
        let path = asked["path"].as_str().context("a path")?;
        let text = match asked["text"].as_str() {
            Some(text) => text.to_string(),
            None => reader::source_text(path).context(path)?,
        };
        let answer = match reader::json::held_words(&text, path) {
            Ok(held) => serde_json::json!({ "held": held }),
            Err(gave_up) => {
                serde_json::json!({ "refused": [gave_up.line(&text), gave_up.said] })
            }
        };
        writeln!(out, "{answer}").context("stdout")?;
        out.flush().context("flush")?;
    }
    Ok(())
}

/// `serve`: each request line answered on a line of its own, until stdin ends. A line that cannot
/// be read (not UTF-8, a failed read) ends the program with an error, where before finding 5025 it
/// ended it as if stdin had ended.
fn answer_lines(out: &mut Out) -> Result<(), Fail> {
    use std::io::BufRead;
    let mut link = serve::Link::new(Invocation::of_process());
    for line in std::io::stdin().lock().lines() {
        let line = line.context("stdin")?;
        let answer = link.answer_line_text(&line);
        out.write_all(answer.as_bytes()).context("stdout")?;
        out.write_all(b"\n").context("stdout")?;
        out.flush().context("flush")?;
    }
    Ok(())
}

/// `check` and `baseline`: what the command said, written in order, then the process ends with the
/// code the command ended with. The projects and the report are large and the process is over: it
/// ends inside the scope that holds them, so they are left to the system, never freed (finding
/// 5151: freeing them cost a run that loads a large project 10 to 20 ms). A failed write, or a
/// command that failed, is passed up to `main` instead.
fn check_command(command: &str, args: &[String]) -> Result<std::convert::Infallible, Fail> {
    let mut held = check::Held::default();
    // The command line's own environment names its checker; a host's never does.
    held.checker = std::env::var(check::checker::CHECKER).ok();
    let ran = check::command(
        command,
        args,
        &Invocation::of_process(),
        &|path| std::fs::read_to_string(path),
        &mut held,
    );
    for said in &ran.said {
        match said {
            check::Said::Out(text) => {
                let mut out = std::io::stdout().lock();
                out.write_all(text.as_bytes()).context("stdout")?;
                out.flush().context("flush")?;
            }
            // eess-ts ignores a failed write of its report (`process.stdout.write`).
            check::Said::Report(text) => {
                let _ = std::io::stdout().write_all(text.as_bytes());
            }
            check::Said::Err(text) => eprint!("{text}"),
        }
    }
    let code = ran.end?;
    // What the report left in stdout's buffer, as its write, unchecked; stderr is not buffered.
    let _ = std::io::stdout().flush();
    std::process::exit(code)
}
