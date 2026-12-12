//! The `yaml` package's verdicts on front-matter blocks (`native/conformance/cases/yaml/`, schema
//! `eess-yaml-verdicts/1`, recorded by `proto/conformance/record/yaml-verdicts.mjs` from the
//! package eess-md reads, 2.9.0), replayed through the port (`src/yaml/`, finding 4693): each
//! block's refusal, as `front_matter::yaml_refusal` names it, must be eess-md's `yamlRefusal` of
//! it, the block's `---` at line 1.
//!
//! The blocks reach the port's paths that eess's documents and the recorded cases do not: chosen
//! from the 4693 oracle sets (180,000 blocks the port and the package agree on) and from YAML 1.1
//! scalars, timestamps, long integers, tags and collections written for them (finding 5115).
//!
//!   cargo test -p eess-md-native --test yaml_verdicts
use std::fs;
use std::path::Path;

use serde_json::Value;

use eess_md_native::front_matter::yaml_refusal;

#[test]
fn every_block_is_refused_as_the_yaml_package_refuses_it() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/cases/yaml/verdicts.json");
    let recorded: Value =
        serde_json::from_str(&fs::read_to_string(&path).expect("the recorded verdicts"))
            .expect("JSON");
    assert_eq!(recorded["schema"], "eess-yaml-verdicts/1");
    assert_eq!(recorded["package"], "yaml 2.9.0");
    let cases = recorded["cases"].as_array().expect("cases");
    let mut differing = Vec::new();
    for case in cases {
        let block = case["block"].as_str().expect("a block");
        let native = yaml_refusal(block);
        if native.as_deref() != case["refusal"].as_str() {
            differing.push(format!(
                "{block:?}: native {native:?}, the package {}",
                case["refusal"]
            ));
        }
    }
    println!("{} blocks, {} differ", cases.len(), differing.len());
    assert!(cases.len() >= 100, "only {} blocks recorded", cases.len());
    assert!(
        differing.is_empty(),
        "{} blocks differ: {differing:#?}",
        differing.len()
    );
}
