//! `scripts/check-crossval.mjs`: the eight checks, in its order, printing what it prints.
use eess_gherkin_native::builder::ScenarioRule;
use eess_kernel::Session;
use eess_kernel::report::OutputFormat;

use crate::preset::{PresetOptions, format_of};
use eess_gherkin_native::load;

use crate::{gherkin_ts, md, md_gherkin, md_ts, mermaid_bind, ts};

const GHERKIN_SPECS_DIR: &str = "packages/crossvalidate/specs";
const CORE: &str = "packages/core/tsconfig.build.json";
const CORE_SCOPE: &str = "**/packages/core/src/**";

struct Gate {
    io: Session,
    failures: u32,
}

impl Gate {
    /// `gate(name, fn)`: `fn` hands back the lines it prints before the verdict, or what it threw.
    fn run(
        &mut self,
        name: &str,
        check: impl FnOnce(&mut Session) -> Result<Option<String>, String>,
    ) {
        match check(&mut self.io) {
            Ok(line) => {
                if let Some(line) = line {
                    self.io.write_stderr(&line);
                }
                self.io.write_stderr(&format!("crossval: {name} — OK"));
            }
            Err(message) => {
                self.failures += 1;
                self.io.write_stderr(&format!("crossval: {name} — FAILED"));
                self.io.write_stderr(&message);
            }
        }
        self.io.flush();
    }
}

/// What Node prints for an exception nothing catches is its stack; this prints the message alone.
fn uncaught(io: &mut Session, message: &str) -> i32 {
    io.write_stderr(&format!("Uncaught: {message}"));
    io.flush();
    1
}

/// `check:crossval`, invoked as `run` says: its working directory, and its environment's
/// `EESS_CROSSVAL_ADR_ROOT` and `EESS_CROSSVAL_GHERKIN_ROOT`.
pub fn run(args: &[String], run: &eess_kernel::Invocation) -> i32 {
    let cwd = run.cwd.as_str();
    // `process.argv.indexOf('--format')`, then the argument after it.
    let format = args
        .iter()
        .position(|a| a == "--format")
        .and_then(|i| args.get(i + 1))
        .map(String::as_str);
    let opts = PresetOptions {
        format: format_of(format),
        ..PresetOptions::default()
    };
    let mut gate = Gate {
        io: crate::preset::session(cwd),
        failures: 0,
    };
    // The run's projects, read once each.
    let mut projects = ts::Projects::default();
    let strings = |xs: &[&str]| xs.iter().map(|s| (*s).to_string()).collect::<Vec<String>>();

    gate.run("diagram↔code (kernel charter, both directions)", |io| {
        let classes = mermaid_bind::diagram_classes("docs/architecture.mmd", cwd)?;
        let project = projects.load(CORE, cwd)?;
        mermaid_bind::diagram_matches_code(&classes, &project, Some(CORE_SCOPE), None, &opts, io)?;
        Ok(None)
    });

    gate.run("ADR↔test (citations resolve in the AST)", |io| {
        let adr_root = run.var("EESS_CROSSVAL_ADR_ROOT").unwrap_or(".");
        let adrs = md::corpus(&strings(&["adr/**"]), Some(adr_root), &[], cwd)?;
        let project = projects.load("packages/ts/tsconfig.json", cwd)?;
        let options = md_ts::Options {
            dir: "adr/**".to_string(),
            expect_non_empty: true,
            preset: opts.clone(),
            ..md_ts::Options::default()
        };
        md_ts::adr_citations_resolve(&adrs, &project, &options, io)?;
        let (citations, count) = md_ts::stats(&adrs, &options)?;
        Ok(Some(format!(
            "  ADR↔test — {citations} citations across {count} ADRs"
        )))
    });

    let gherkin_root = run
        .var("EESS_CROSSVAL_GHERKIN_ROOT")
        .unwrap_or(GHERKIN_SPECS_DIR)
        .to_string();
    let roots = strings(&["**/*.feature"]);
    let specs = match load::features(&roots, &gherkin_root, cwd) {
        Ok(set) => set,
        Err(e) => return uncaught(&mut gate.io, &e.to_string()),
    };
    let spec_project = match projects.load(&format!("{gherkin_root}/gate.tsconfig.json"), cwd) {
        Ok(p) => p,
        Err(e) => return uncaught(&mut gate.io, &e),
    };

    gate.run("scenario↔test (every citation resolves)", |io| {
        gherkin_ts::scenario_tests_resolve(&spec_project, &specs, &opts, io).map(|_| None)
    });

    // `.check()` is called with no options: this one prints as the terminal does whatever `--format` says.
    gate.run("scenario↔test (scenario titles are unique)", |io| {
        ScenarioRule::unique_titles()
            .check(&specs, OutputFormat::Terminal, io)
            .map(|()| None)
            .map_err(|e| e.message())
    });

    gate.run(
        "scenario↔test (every scenario is proven by a test)",
        |io| {
            gherkin_ts::scenarios_covered(&spec_project, &specs, Some("wip"), &opts, io)?;
            let (citations, _) = gherkin_ts::stats(&spec_project, &specs);
            let in_scope = specs
                .scenarios()
                .iter()
                .filter(|s| !s.tags.iter().any(|t| t == "wip"))
                .count();
            Ok(Some(format!(
                "  scenario↔test — {citations} citations across {in_scope} in-scope scenarios"
            )))
        },
    );

    gate.run(
        "scenario↔exemption (no exempt scenario is already cited)",
        |io| {
            gherkin_ts::scenario_exemptions_current(&spec_project, &specs, "wip", &opts, io)?;
            let exempt = specs
                .scenarios()
                .iter()
                .filter(|s| s.tags.iter().any(|t| t == "wip"))
                .count();
            Ok(Some(format!(
                "  scenario↔exemption — {exempt} exempt scenario(s) evaluated"
            )))
        },
    );

    let md_gherkin_specs = match load::features(&roots, GHERKIN_SPECS_DIR, cwd) {
        Ok(set) => set,
        Err(e) => return uncaught(&mut gate.io, &e.to_string()),
    };
    gate.run(
        "md↔gherkin (story citations resolve in the corpus)",
        |io| {
            let citing = md::corpus(&strings(&["docs/crossvalidate.md"]), None, &[], cwd)?;
            md_gherkin::scenario_citations_resolve(&citing, &md_gherkin_specs, "**", &opts, io)?;
            let (citations, _, scenarios) = md_gherkin::stats(&citing, &md_gherkin_specs, "**")?;
            if citations == 0 {
                return Err("md↔gherkin scanned zero citations — green-but-empty".to_string());
            }
            Ok(Some(format!(
                "  md↔gherkin — {citations} citations across {scenarios} scenarios"
            )))
        },
    );

    gate.run("md↔mermaid (embedded diagrams match code)", |io| {
        let kernel_docs = md::corpus(&strings(&["docs/architecture.md"]), None, &[], cwd)?;
        let project = projects.load(CORE, cwd)?;
        mermaid_bind::embedded_diagrams_match_code(
            &kernel_docs,
            &project,
            Some(CORE_SCOPE),
            Some("both"),
            &opts,
            io,
        )?;
        let (documents, diagrams, skipped) = mermaid_bind::embedded_diagram_stats(&kernel_docs);
        if diagrams == 0 {
            return Err("md↔mermaid examined zero class diagrams — green-but-empty".to_string());
        }
        let tail = if skipped > 0 {
            format!(", {skipped} non-class fence(s) skipped")
        } else {
            String::new()
        };
        Ok(Some(format!(
            "  md↔mermaid — {diagrams} diagram(s) across {documents} document(s){tail}"
        )))
    });

    i32::from(gate.failures > 0)
}
