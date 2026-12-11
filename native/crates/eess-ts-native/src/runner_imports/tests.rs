use super::*;
use serde_json::Value;

/// The sentence `doctor` adds where `importsTestRunner(file)` answers yes.
const SENTENCE: &str = "This file imports a test runner.";

/// The host cases of `cases/host/eess-ts-doctor.json` (recorded from stock eess by
/// `record/ts-host-doctor.mjs`): each rule file's text, and what stock's `doctor` said of it alone.
fn recorded() -> Vec<(String, Value, String)> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../conformance/cases/host/eess-ts-doctor.json"
    );
    let text = std::fs::read_to_string(path).expect("the recorded doctor cases");
    let cases: Value = serde_json::from_str(&text).expect("JSON");
    let mut out = Vec::new();
    for case in cases["cases"].as_array().expect("cases") {
        let answer = &case["answer"];
        for (name, file) in answer["texts"].as_object().expect("the texts") {
            let said = answer[name]["stderr"].as_str().expect("stderr").to_string();
            out.push((name.clone(), file.clone(), said));
        }
    }
    out
}

fn text_of(file: &Value) -> String {
    match file.get("text").and_then(Value::as_str) {
        Some(text) => text.to_string(),
        None => {
            let bytes: Vec<u8> = file["bytes"]
                .as_array()
                .expect("bytes")
                .iter()
                .map(|b| u8::try_from(b.as_u64().expect("a byte")).expect("a byte"))
                .collect();
            String::from_utf8_lossy(&bytes).into_owned()
        }
    }
}

#[test]
fn every_recorded_rule_file_is_answered_as_stock_answered_it() {
    let files = recorded();
    assert!(files.len() > 70, "{} texts", files.len());
    let mut declined = Vec::new();
    for (name, file, said) in &files {
        let stock = said.contains(SENTENCE);
        match imports_test_runner(&text_of(file)) {
            Ok(native) => assert_eq!(native, stock, "{name}: {said}"),
            Err(_) => declined.push(name.as_str()),
        }
    }
    // The one TypeScript recovers past a syntax error before its import (finding 6049).
    assert_eq!(declined, ["syntax-error-before"]);
}

#[test]
fn a_file_that_is_not_there_or_is_a_folder_imports_no_runner() {
    let dir = std::env::temp_dir();
    assert_eq!(
        file_imports_test_runner(&dir.join("eess-no-such-rule-file-6004.ts")),
        Ok(false)
    );
    assert_eq!(file_imports_test_runner(&dir), Ok(false));
}

#[test]
fn a_runner_is_its_name_or_a_subpath_of_it() {
    assert!(is_test_runner(b"vitest"));
    assert!(is_test_runner(b"vitest/config"));
    assert!(is_test_runner(b"@jest/globals"));
    assert!(!is_test_runner(b"vitest-like"));
    assert!(!is_test_runner(b"@vitest/expect"));
    assert!(!is_test_runner(b"node:testing"));
    assert!(!is_test_runner(b""));
}

#[test]
fn escapes_are_read_as_a_string_reads_them() {
    assert_eq!(unescaped(r"\u0076itest"), "vitest");
    assert_eq!(unescaped(r"\u{76}itest"), "vitest");
    assert_eq!(unescaped(r"\x6aest"), "jest");
    assert_eq!(unescaped(r"\166itest"), "vitest");
    assert_eq!(unescaped("vit\\\nest"), "vitest");
    assert_eq!(unescaped("vit\\\r\nest"), "vitest");
    assert_eq!(unescaped(r"\jest"), "jest");
    assert_eq!(unescaped(r"\\u0076"), r"\u0076");
}

#[test]
fn a_text_that_does_not_parse_and_names_no_runner_imports_none() {
    assert_eq!(imports_test_runner("const = ;\n/\\d+/\n"), Ok(false));
    assert_eq!(
        imports_test_runner("import 'tap'\nconst = ;\nimport 'vitest'\n"),
        Ok(true)
    );
    assert!(imports_test_runner("const = ;\nimport 'vitest'\n").is_err());
}
