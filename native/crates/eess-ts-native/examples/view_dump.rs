//! Each file of a recorded `ts-view` case file (`native/conformance/cases/ts-view/views.json`), as
//! the engine views it (`host_view::file_view`), one JSON line per file in the case file's order,
//! for the JavaScript replay of the host's view objects (`native/conformance/replay/ts-view-objects.mjs`):
//!
//!   cargo run --offline -p eess-ts-native --example view_dump -- <views.json> > views.jsonl
use std::io::Write;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args().nth(1).ok_or("the case file to read")?;
    let cases: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path)?)?;
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for file in cases["files"].as_array().into_iter().flatten() {
        let name = file["name"].as_str().unwrap_or_default();
        let text = file["text"].as_str().unwrap_or_default();
        // As the recorder names it: a `.d.ts` or a `.tsx` file where the name says so.
        let path = [("/f.d.ts", ".d.ts"), ("/f.tsx", "x")]
            .iter()
            .find(|(_, ending)| name.ends_with(ending))
            .map_or("/f.ts", |(path, _)| path);
        let line = eess_ts_native::host_view::file_view(path, text)
            .unwrap_or_else(|reason| serde_json::json!({ "name": name, "declined": reason }));
        writeln!(out, "{line}")?;
    }
    out.flush()?;
    Ok(())
}
