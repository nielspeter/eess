//! `eess-ts init` (`packages/ts/src/cli/commands/init.ts`): scaffold the config, a rule file and an
//! empty baseline, and add two scripts to `package.json`. Every read and check comes before the
//! first write, as there.
use std::path::Path;

use serde_json::Value;

use super::{Args, End};

const FLOOR: [&str; 2] = ["recommended", "agent-guardrails"];
const SHAPES: [&str; 3] = ["layered", "strict-boundaries", "data-layer"];

/// `path.join(a, b)`: joined with `/` and normalised, `..` taken lexically.
fn join(a: &str, b: &str) -> String {
    let joined = if b.is_empty() {
        a.to_string()
    } else {
        format!("{a}/{b}")
    };
    let absolute = joined.starts_with('/');
    let trailing = joined.ends_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for part in joined.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if parts.last().is_some_and(|p| *p != "..") {
                    parts.pop();
                } else if !absolute {
                    parts.push("..");
                }
            }
            p => parts.push(p),
        }
    }
    let mut out = parts.join("/");
    if absolute {
        out.insert(0, '/');
    }
    if out.is_empty() {
        out.push('.');
    }
    if trailing && !out.ends_with('/') {
        out.push('/');
    }
    out
}

fn config_template(tsconfig: &str, baseline: bool) -> String {
    let line = if baseline {
        "\n  baseline: 'arch-baseline.json',"
    } else {
        ""
    };
    format!(
        "import {{ defineConfig }} from '@nielspeter/eess-ts'\n\nexport default defineConfig({{\n  // The active tsconfig is set in arch.rules.ts via project('{tsconfig}').\n  rules: ['arch.rules.ts'],{line}\n  format: 'auto',\n}})\n"
    )
}

fn recommended_call(root: &str) -> String {
    if root == "src" {
        "recommended(p, { report: 'builders' })".to_string()
    } else {
        format!("recommended(p, {{ include: '**/{root}/**', report: 'builders' }})")
    }
}

fn floor_template(preset: &str, tsconfig: &str, root: &str) -> String {
    let recommended = recommended_call(root);
    let agent = format!(
        "agentGuardrails(p, {{\n    src: '**/{root}/**',\n    noGenericErrors: true,\n    noStubs: true,\n    noEmptyBodies: true,\n    noCopyPaste: true,\n    report: 'builders',\n  }})"
    );
    let import = if preset == "recommended" {
        "recommended"
    } else {
        "agentGuardrails"
    };
    let lead = if preset == "recommended" {
        format!("  // Thin universal safety floor.\n  ...{recommended},")
    } else {
        format!("  // Guardrails for the mistakes AI coding agents make most.\n  ...{agent},")
    };
    let alternate = if preset == "recommended" {
        format!(
            "  // Using an AI coding agent? Add agentGuardrails — it targets the mistakes\n  // agents make most (inline logic, generic errors, stubs, empty bodies,\n  // copy-paste), and `npx eess-ts explain --format agent` emits an\n  // imperative rules block for the agent's system prompt.\n  // See https://github.com/nielspeter/eess/blob/main/docs/agent-integration.md Then, with\n  // {{ agentGuardrails }} imported from '@nielspeter/eess-ts/presets':\n  //   ...agentGuardrails(p, {{ src: '**/{root}/**', noGenericErrors: true, report: 'builders' }})"
        )
    } else {
        format!(
            "  // Thin universal safety floor (eval, Function constructor, silent catches,\n  // empty bodies). Import {{ recommended }} from '@nielspeter/eess-ts/presets':\n  //   ...{recommended},"
        )
    };
    format!(
        "import {{ project }} from '@nielspeter/eess-ts'\nimport {{ {import} }} from '@nielspeter/eess-ts/presets'\n// Uncomment the imports you need for the examples below:\n// import {{ classes, slices, call }} from '@nielspeter/eess-ts'\n\nconst p = project('{tsconfig}')\n\n// Rules are collected into the default export; `eess-ts check` runs them.\nexport default [\n{lead}\n\n{alternate}\n\n  // Add project-specific rules below — builders, no .check().\n  // (Builders default to error; append .asSeverity('warn') to warn, not fail.)\n  //   classes(p).that().resideInFolder('**/{root}/services/**')\n  //     .should().notContain(call('parseInt')),\n  //   slices(p).matching('{root}/features/*/').should().beFreeOfCycles(),\n]\n"
    )
}

fn shape(preset: &str, root: &str) -> (&'static str, &'static str, String) {
    match preset {
        "layered" => (
            "layeredArchitecture",
            "Layered architecture: dependencies flow downward, layers stay cycle-free.",
            format!(
                "layeredArchitecture(p, {{\n    // Example globs — point these at your real layer folders (top to bottom).\n    layers: {{\n      routes: '**/{root}/routes/**',\n      services: '**/{root}/services/**',\n      repositories: '**/{root}/repositories/**',\n    }},\n    shared: ['**/{root}/shared/**'],\n    report: 'builders',\n  }})"
            ),
        ),
        "strict-boundaries" => (
            "strictBoundaries",
            "Feature boundaries: each folder imports only from itself and shared.",
            format!(
                "strictBoundaries(p, {{\n    // Example glob — point this at your real feature folders.\n    folders: '**/{root}/features/*',\n    shared: ['**/{root}/shared/**'],\n    report: 'builders',\n  }})"
            ),
        ),
        _ => (
            "dataLayerIsolation",
            "Repository pattern: repositories extend a base class and throw typed errors.",
            format!(
                "dataLayerIsolation(p, {{\n    // Example values — point at your repository folder and its real base class.\n    repositories: '**/{root}/repositories/**',\n    baseClass: 'BaseRepository',\n    requireTypedErrors: true,\n    report: 'builders',\n  }})"
            ),
        ),
    }
}

fn shape_template(preset: &str, tsconfig: &str, root: &str) -> String {
    let (import, describe, call) = shape(preset, root);
    let recommended = recommended_call(root);
    format!(
        "import {{ project }} from '@nielspeter/eess-ts'\nimport {{ recommended, {import} }} from '@nielspeter/eess-ts/presets'\n// Uncomment the imports you need for the examples below:\n// import {{ classes, slices, call }} from '@nielspeter/eess-ts'\n\nconst p = project('{tsconfig}')\n\n// Rules are collected into the default export; `eess-ts check` runs them.\nexport default [\n  // The recommended safety floor ships alongside the shape rules below.\n  ...{recommended},\n\n  // {describe}\n  // IMPORTANT: the globs below are examples. A glob that matches no files\n  // enforces NOTHING (a green run that checks nothing). Point them at your\n  // real folders before you trust the result.\n  ...{call},\n\n  // Add project-specific rules below — builders, no .check().\n  // (Builders default to error; append .asSeverity('warn') to warn, not fail.)\n  //   classes(p).that().resideInFolder('**/{root}/services/**')\n  //     .should().notContain(call('parseInt')),\n]\n"
    )
}

const BASELINE: &str = "{\n  \"generatedAt\": null,\n  \"count\": 0,\n  \"violations\": []\n}\n";

/// Whether `c` is in JavaScript's `\s`.
pub(crate) fn js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

fn line_end(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// `readJsonc`'s three replacements: block comments, line comments not after `:`, trailing commas.
fn strip_jsonc(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    // /\/\*[\s\S]*?\*\//g
    let mut a: Vec<char> = Vec::with_capacity(chars.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
            let close = (i + 2..chars.len().saturating_sub(1))
                .find(|&j| chars[j] == '*' && chars[j + 1] == '/');
            if let Some(j) = close {
                i = j + 2;
                continue;
            }
        }
        a.push(chars[i]);
        i += 1;
    }
    // /(^|[^:])\/\/.*$/gm -> '$1'
    let mut b: Vec<char> = Vec::with_capacity(a.len());
    let mut i = 0;
    while i < a.len() {
        let starts = a[i] == '/' && a.get(i + 1) == Some(&'/');
        let after_ok = i == 0 || line_end(a[i - 1]) || a[i - 1] != ':';
        if starts && after_ok {
            while i < a.len() && !line_end(a[i]) {
                i += 1;
            }
            continue;
        }
        b.push(a[i]);
        i += 1;
    }
    // /,(\s*[}\]])/g -> '$1'
    let mut out = String::with_capacity(b.len());
    for (i, c) in b.iter().enumerate() {
        if *c == ',' {
            let next = b[i + 1..].iter().find(|c| !js_space(**c));
            if matches!(next, Some('}') | Some(']')) {
                continue;
            }
        }
        out.push(*c);
    }
    out
}

/// `JSON.parse`, where serde_json reads the same text the same way. `Ok(None)`: JavaScript refuses
/// it too. `Err`: a text the two may read differently (a `\u` escape, deep nesting).
fn parse(text: &str) -> Result<Option<Value>, String> {
    match serde_json::from_str::<Value>(text) {
        Ok(v) => Ok(Some(v)),
        Err(e) => {
            let deep = text.chars().filter(|c| *c == '[' || *c == '{').count() >= 100;
            if text.contains("\\u") || deep {
                Err(format!(
                    "a JSON text serde_json refuses ({e}) that JavaScript may read"
                ))
            } else {
                Ok(None)
            }
        }
    }
}

/// `leadingDir`
fn leading_dir(glob: &str) -> Option<String> {
    let glob = glob.strip_prefix("./").unwrap_or(glob);
    let first = glob.split('/').next().unwrap_or_default();
    (!(first.is_empty() || first == "." || first.contains('*'))).then(|| first.to_string())
}

/// `readFileSync(path, 'utf-8')` where eess-ts reads without a guard: what it cannot read, eess-ts
/// throws on, which is not ported.
fn read(path: &str) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| {
        format!("reading {path} fails ({e}): eess-ts throws there, which is not ported")
    })?;
    String::from_utf8(bytes)
        .map_err(|_| format!("{path} is not UTF-8: JavaScript reads it with replacements"))
}

/// `detectSourceRoot`
fn source_root(tsconfig_path: &str) -> Result<String, String> {
    if !Path::new(tsconfig_path).exists() {
        return Ok("src".to_string());
    }
    let Some(parsed) = parse(&strip_jsonc(&read(tsconfig_path)?))? else {
        return Ok("src".to_string());
    };
    let Value::Object(o) = parsed else {
        return Ok("src".to_string());
    };
    if let Some(Value::Array(include)) = o.get("include") {
        for entry in include {
            if let Some(root) = entry.as_str().and_then(leading_dir) {
                return Ok(root);
            }
        }
    }
    if let Some(Value::Object(options)) = o.get("compilerOptions")
        && let Some(root) = options
            .get("rootDir")
            .and_then(Value::as_str)
            .and_then(leading_dir)
    {
        return Ok(root);
    }
    Ok("src".to_string())
}

enum PackagePlan {
    Write { path: String, content: String },
    Skip(String),
}

/// `detectIndent`: the first `\n` followed by tabs or spaces and a `"`.
fn indent_of(raw: &str) -> String {
    let b = raw.as_bytes();
    for (i, _) in raw.match_indices('\n') {
        for unit in *b"\t " {
            let run = b[i + 1..].iter().take_while(|c| **c == unit).count();
            if run > 0 && b.get(i + 1 + run) == Some(&b'"') {
                return raw[i + 1..i + 1 + run].to_string();
            }
        }
    }
    "  ".to_string()
}

/// `planPackageJson`
fn plan_package(cwd: &str) -> Result<PackagePlan, String> {
    let path = join(cwd, "package.json");
    if !Path::new(&path).exists() {
        return Ok(PackagePlan::Skip(
            "no package.json (run `npx eess-ts check` directly)".to_string(),
        ));
    }
    let raw = read(&path)?;
    let parsed = match serde_json::from_str::<Value>(&raw) {
        Ok(v) => v,
        Err(e) => {
            return Err(format!(
                "package.json is not JSON to serde_json ({e}); eess-ts says what V8's parser says of it, which is not ported"
            ));
        }
    };
    let Value::Object(mut o) = parsed else {
        return Ok(PackagePlan::Skip(
            "package.json is not an object — skipped script entry".to_string(),
        ));
    };
    let mut scripts = match o.get("scripts") {
        Some(Value::Object(s)) => s.clone(),
        _ => serde_json::Map::new(),
    };
    if scripts.contains_key("arch") || scripts.contains_key("arch:baseline") {
        return Ok(PackagePlan::Skip(
            "an `arch` or `arch:baseline` script already exists".to_string(),
        ));
    }
    scripts.insert("arch".to_string(), Value::from("eess-ts check"));
    scripts.insert("arch:baseline".to_string(), Value::from("eess-ts baseline"));
    o.insert("scripts".to_string(), Value::Object(scripts));
    let mut content = super::json::stringify(&Value::Object(o), &indent_of(&raw))
        .map_err(|e| format!("package.json: {e}"))?;
    let crlf = raw.contains("\r\n");
    if crlf {
        content = content.replace('\n', "\r\n");
    }
    if raw.ends_with('\n') {
        content.push_str(if crlf { "\r\n" } else { "\n" });
    }
    Ok(PackagePlan::Write { path, content })
}

/// `hasSource`
fn has_source(cwd: &str, root: &str) -> bool {
    let dir = join(cwd, root);
    std::fs::metadata(&dir).is_ok_and(|m| m.is_dir())
        && std::fs::read_dir(&dir).is_ok_and(|mut d| d.next().is_some())
}

/// Node's message for a failed write: `<CODE>: <libuv's description>, open '<path>'`.
fn write_error(e: &std::io::Error, path: &str) -> Option<String> {
    let (code, text) = match e.raw_os_error()? {
        1 => ("EPERM", "operation not permitted"),
        2 => ("ENOENT", "no such file or directory"),
        13 => ("EACCES", "permission denied"),
        17 => ("EEXIST", "file already exists"),
        20 => ("ENOTDIR", "not a directory"),
        21 => ("EISDIR", "illegal operation on a directory"),
        28 => ("ENOSPC", "no space left on device"),
        30 => ("EROFS", "read-only file system"),
        36 => ("ENAMETOOLONG", "name too long"),
        40 => ("ELOOP", "too many symbolic links encountered"),
        _ => return None,
    };
    Some(format!("{code}: {text}, open '{path}'"))
}

pub fn run(args: &Args, stdout: &mut String, stderr: &mut String) -> End {
    let cwd = match std::env::current_dir() {
        Ok(d) => d.to_string_lossy().into_owned(),
        Err(e) => return End::Decline(format!("the working directory: {e}")),
    };
    let tsconfig = args.string("tsconfig").unwrap_or("tsconfig.json");
    let preset = args.string("preset").unwrap_or("recommended");
    if !FLOOR.contains(&preset) && !SHAPES.contains(&preset) {
        stderr.push_str(&format!("Error: unknown --preset '{preset}'. Valid presets: recommended, agent-guardrails, layered, strict-boundaries, data-layer.\n"));
        return End::Exit(1);
    }
    let tsconfig_path = join(&cwd, tsconfig);
    if !Path::new(&tsconfig_path).exists() {
        stderr.push_str(&format!("Error: eess-ts needs a {tsconfig} — run `tsc --init` first or pass --tsconfig <path>.\n"));
        return End::Exit(1);
    }
    let root = match source_root(&tsconfig_path) {
        Ok(root) => root,
        Err(reason) => return End::Decline(reason),
    };
    let baseline = !args.flag("no-baseline");
    let rules = if FLOOR.contains(&preset) {
        floor_template(preset, tsconfig, &root)
    } else {
        shape_template(preset, tsconfig, &root)
    };
    let mut staged: Vec<(&str, String)> = vec![
        ("eess-ts.config.ts", config_template(tsconfig, baseline)),
        ("arch.rules.ts", rules),
    ];
    if baseline {
        staged.push(("arch-baseline.json", BASELINE.to_string()));
    }
    let package = match plan_package(&cwd) {
        Ok(plan) => plan,
        Err(reason) => return End::Decline(reason),
    };
    if args.flag("dry-run") {
        stdout.push_str("Dry run — would create:\n");
        for (name, _) in &staged {
            let exists = if Path::new(&join(&cwd, name)).exists() {
                " (exists — needs --force)"
            } else {
                ""
            };
            stdout.push_str(&format!("  {name}{exists}\n"));
        }
        match &package {
            PackagePlan::Write { .. } => {
                stdout.push_str("  package.json (add `arch` + `arch:baseline` scripts)\n")
            }
            PackagePlan::Skip(reason) => stdout.push_str(&format!(
                "  (package.json script entry skipped — {reason})\n"
            )),
        }
        if has_source(&cwd, &root) {
            stdout.push_str(&format!("\nNote: this codebase already has source under {root}/ — errors fail the build, warnings don't. Run `eess-ts baseline` before gating CI on `arch`.\n"));
        }
        return End::Exit(0);
    }
    let force = args.flag("force");
    if !force {
        let conflicts: Vec<&str> = staged
            .iter()
            .filter(|(name, _)| Path::new(&join(&cwd, name)).exists())
            .map(|(name, _)| *name)
            .collect();
        if !conflicts.is_empty() {
            stderr.push_str(&format!("Error: refusing to overwrite existing file(s): {}.\nRe-run with --force to overwrite or --dry-run to preview.\n", conflicts.join(", ")));
            return End::Exit(1);
        }
    }
    let mut writes: Vec<(String, &str, bool)> = staged
        .iter()
        .map(|(name, content)| (join(&cwd, name), content.as_str(), !force))
        .collect();
    if let PackagePlan::Write { path, content } = &package {
        writes.push((path.clone(), content.as_str(), false));
    }
    for (path, content, exclusive) in &writes {
        let mut options = std::fs::OpenOptions::new();
        options.write(true);
        if *exclusive {
            options.create_new(true);
        } else {
            options.create(true).truncate(true);
        }
        let written = options
            .open(path)
            .and_then(|mut f| std::io::Write::write_all(&mut f, content.as_bytes()));
        if let Err(e) = written {
            return match write_error(&e, path) {
                Some(message) => {
                    stderr.push_str(&format!("Error: could not write files — {message}\n"));
                    End::Exit(1)
                }
                None => End::Decline(format!(
                    "writing {path} failed ({e}), an error whose Node message is not ported; the files before it were written"
                )),
            };
        }
    }
    let added = matches!(package, PackagePlan::Write { .. });
    let (run_cmd, baseline_cmd) = if added {
        ("npm run arch", "npm run arch:baseline")
    } else {
        ("npx eess-ts check", "npx eess-ts baseline")
    };
    stdout.push_str(&format!("Created {} file(s).\n", staged.len()));
    if let PackagePlan::Skip(reason) = &package {
        stdout.push_str(&format!(
            "Note: package.json script entry skipped — {reason}.\n"
        ));
    }
    if !FLOOR.contains(&preset) {
        stdout.push_str(&format!("\n⚠ arch.rules.ts contains EXAMPLE folder globs for the '{preset}' preset. Edit them to your real folders before trusting a green run — a glob that matches no files enforces nothing.\n"));
    }
    if has_source(&cwd, &root) {
        stdout.push_str(&format!("\nThis codebase already has source under {root}/. Errors fail the build; warnings are advisory and never fail CI, except a finding that a rule\nenforces nothing.\nTo accept current violations as tracked legacy debt before gating CI, run `{baseline_cmd}` and commit the result, then: `{run_cmd}`.\n"));
    } else {
        stdout.push_str(&format!("\nNext: `{run_cmd}`.\n"));
    }
    End::Exit(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jsonc_is_stripped_as_the_three_patterns_strip_it() {
        assert_eq!(
            strip_jsonc("{ /* a */ \"u\": \"http://x\", // c\n \"l\": [1,],\n}"),
            "{  \"u\": \"http://x\", \n \"l\": [1]\n}"
        );
        assert_eq!(strip_jsonc("a:///b\n/*open"), "a:/\n/*open");
    }

    #[test]
    fn paths_join_as_node_joins_them() {
        assert_eq!(join("/a/b", "../c/./d.json"), "/a/c/d.json");
        assert_eq!(join("/a", "/abs/x"), "/a/abs/x");
        assert_eq!(join("/a", ""), "/a");
    }
}
