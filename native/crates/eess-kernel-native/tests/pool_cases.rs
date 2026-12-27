//! eess's answers for the kernel's smaller modules (`tests/eess_pool/rest.json`, recorded by
//! `tests/eess_pool/record.mjs` from eess-main's packages/core), replayed through their public
//! functions: the shapes the mutation run found unpinned (finding 5081).

#[path = "../../../conformance/replay/stage_root.rs"]
mod stage_root;

// In a test module: its helpers unwrap and panic as the tests do (clippy.toml).
#[cfg(test)]
mod pool {
    use eess_kernel::collect_result::{
        CollectResult, Evidence, merge_collect_results, with_source_empty,
    };
    use eess_kernel::config_error::{ConfigError, Thrown, is_arch_config_error};
    use eess_kernel::glob_site::{GlobPosition, Tree, stamp_globs};
    use eess_kernel::path_suffix::{Resolved, resolve_suffix};
    use eess_kernel::session::Session;
    use eess_kernel::undecided::{
        Door, Membership, Op, Predicate, Undecided, membership, refuse_undecided,
    };
    use eess_kernel::vacuity::{
        RuleFacts, cardinality_selector_fault_violation, zero_examined_violation,
    };
    use eess_kernel::violation::{Violation, host_object};
    use serde_json::{Value, json};

    fn eess() -> Value {
        let doc: Value = serde_json::from_str(include_str!("eess_pool/rest.json")).unwrap();
        assert_eq!(doc["schema"], "eess-pool-answers/1");
        doc
    }

    /// A finding as the host's object, written as the recorder writes eess's: `[key, value]`.
    fn entries(v: &Violation) -> Value {
        match host_object(v) {
            Value::Object(map) => map.into_iter().map(|(k, x)| json!([k, x])).collect(),
            other => panic!("not an object: {other}"),
        }
    }

    /// A recorded receipt, `[findings, evidence | null]`: that many copies of one finding.
    fn receipt(r: &Value) -> CollectResult {
        let finding = Violation {
            rule: "r".into(),
            element: "a".into(),
            file: "src/a.ts".into(),
            line: 1,
            message: "a is wrong".into(),
            ..Violation::default()
        };
        let violations = vec![finding; r[0].as_u64().unwrap() as usize];
        if r[1].is_null() {
            CollectResult::bare(violations)
        } else {
            CollectResult::new(
                violations,
                serde_json::from_value::<Evidence>(r[1].clone()).unwrap(),
            )
        }
    }

    fn shown(r: &CollectResult) -> Value {
        json!({ "violations": r.violations.len(), "evidence": r.evidence.as_ref().map_or(Value::Null, |e| serde_json::to_value(e).unwrap()) })
    }

    /// `mergeCollectResults` and `withSourceEmpty`: the findings and the evidence each answers.
    #[test]
    fn receipts_merge_as_eess_merges_them() {
        let doc = eess();
        for case in doc["merged"].as_array().unwrap() {
            let parts: Vec<CollectResult> = case["parts"]
                .as_array()
                .unwrap()
                .iter()
                .map(receipt)
                .collect();
            assert_eq!(
                shown(&merge_collect_results(&parts)),
                case["answer"],
                "{case}"
            );
        }
        for case in doc["sourceEmpty"].as_array().unwrap() {
            let answer =
                with_source_empty(case["loadedNothing"] == true, receipt(&case["receipt"]));
            assert_eq!(shown(&answer), case["answer"], "{case}");
        }
    }

    /// `generateCodeFrame` with its three lines of context, `None` where it gives `''`.
    #[test]
    fn a_code_frame_is_eess_s_or_none() {
        let doc = eess();
        let source = doc["source"].as_str().unwrap();
        for case in doc["frames"].as_array().unwrap() {
            let line = u32::try_from(case[0].as_u64().unwrap()).unwrap();
            let frame = case[1].as_str().unwrap();
            let expected = (!frame.is_empty()).then(|| frame.to_string());
            assert_eq!(
                eess_kernel::code_frame::code_frame(source, line),
                expected,
                "{case}"
            );
        }
    }

    /// `isArchConfigError` of a configuration error, a rule's error and any other.
    #[test]
    fn only_a_configuration_error_is_one() {
        let doc = eess();
        for case in doc["configErrors"].as_array().unwrap() {
            let thrown = match case[0].as_str().unwrap() {
                "ArchConfigError" => Thrown::Config(ConfigError::new("report", "bad")),
                "ArchRuleError" => Thrown::Rule(eess_kernel::report::RuleError {
                    violations: Vec::new(),
                    reason: None,
                    evidence: None,
                }),
                _ => Thrown::Other {
                    name: "Error".into(),
                    message: "x".into(),
                },
            };
            assert_eq!(is_arch_config_error(&thrown), case[1] == true, "{case}");
        }
    }

    /// `dedupeConfigFindings`: what is one misconfiguration, and what has no name to be one by.
    #[test]
    fn configuration_findings_are_deduplicated_as_eess_does() {
        for case in eess()["dedupe"].as_array().unwrap() {
            let set: Vec<Violation> = serde_json::from_value(case["set"].clone()).unwrap();
            let out: Vec<Value> = eess_kernel::dedupe::dedupe_config_findings(set)
                .iter()
                .map(entries)
                .collect();
            assert_eq!(Value::from(out), case["answer"], "{case}");
        }
    }

    /// `diffAware` where git cannot answer (a folder that does not exist, one no repository holds,
    /// a file where the folder should be) and where it can: a repository against a base it changed
    /// two files since, and against its own branch.
    /// What it says, and that it then filters nothing (`size` -1).
    #[test]
    fn a_diff_git_cannot_give_is_said_and_filters_nothing() {
        for case in eess()["diffs"].as_array().unwrap() {
            let made = crate::stage_root::temp_dir()
                .join(format!("eess-pool-norepo-{}", std::process::id()));
            let cwd = match case["cwd"].as_str().unwrap() {
                "(a new temporary folder)" => {
                    std::fs::create_dir_all(&made).unwrap();
                    made.to_string_lossy().into_owned()
                }
                "(a new repository)" => {
                    a_repository(&made);
                    made.to_string_lossy().into_owned()
                }
                "(the crate's Cargo.toml)" => {
                    format!("{}/Cargo.toml", env!("CARGO_MANIFEST_DIR"))
                }
                given => given.to_string(),
            };
            let mut session = Session::new(cwd);
            let filter =
                eess_kernel::diff_aware::diff_aware(&mut session, case["base"].as_str().unwrap());
            std::fs::remove_dir_all(&made).ok();
            assert_eq!(filter.size(), case["size"].as_i64().unwrap(), "{case}");
            assert_eq!(
                Value::from(session.stderr_writes().to_vec()),
                case["stderr"],
                "{case}"
            );
        }
    }

    /// A repository whose HEAD changed two files since `base`, made as the recorder made eess's.
    fn a_repository(at: &std::path::Path) {
        std::fs::create_dir_all(at).unwrap();
        let git = |args: &[&str]| {
            let ran = std::process::Command::new("git")
                .args([
                    "-c",
                    "user.name=eess",
                    "-c",
                    "user.email=eess@example.invalid",
                ])
                .args(["-c", "commit.gpgsign=false"])
                .args(args)
                .current_dir(at)
                .output()
                .unwrap();
            assert!(ran.status.success(), "git {args:?}: {ran:?}");
        };
        git(&["init", "-q", "-b", "main"]);
        std::fs::write(at.join("a.txt"), "1\n").unwrap();
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "one"]);
        git(&["branch", "base"]);
        std::fs::write(at.join("a.txt"), "2\n").unwrap();
        std::fs::write(at.join("b.txt"), "b\n").unwrap();
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "two"]);
    }

    /// `parseExclusionComments` of a one-line directive whose text begins `-start` or `-end`.
    #[test]
    fn a_one_line_directive_named_like_a_block_is_eess_s() {
        for case in eess()["comments"].as_array().unwrap() {
            let parsed = eess_kernel::exclusion_comments::parse_exclusion_comments(
                case[0].as_str().unwrap(),
                "a.ts",
                None,
            );
            assert_eq!(serde_json::to_value(parsed).unwrap(), case[1], "{case}");
        }
    }

    /// `pathSuffixIndex(paths).resolve(wanted)`: exact, by suffix, ambiguous or none.
    #[test]
    fn a_path_suffix_resolves_as_eess_resolves_it() {
        let doc = eess();
        let known: Vec<String> = serde_json::from_value(doc["known"].clone()).unwrap();
        for case in doc["suffixes"].as_array().unwrap() {
            let answer = match resolve_suffix(&known, case[0].as_str().unwrap()) {
                Resolved::Exact(file) => json!({ "kind": "exact", "file": file }),
                Resolved::Unique(file) => json!({ "kind": "unique", "file": file }),
                Resolved::Ambiguous(files) => json!({ "kind": "ambiguous", "files": files }),
                Resolved::None => json!({ "kind": "none" }),
            };
            assert_eq!(answer, case[1], "{case}");
        }
    }

    /// `stampGlobs`: every glob in a tree, nested or not, given its position and origin; an opaque
    /// glob left alone.
    #[test]
    fn globs_are_stamped_as_eess_stamps_them() {
        let doc = eess();
        let tree: Tree = serde_json::from_value(doc["tree"].clone()).unwrap();
        let stamped = stamp_globs(&tree, GlobPosition::Condition, &|l| {
            format!("from {}", l.glob)
        });
        assert_eq!(serde_json::to_value(stamped).unwrap(), doc["stamped"]);
    }

    /// A predicate that answers one way, or cannot judge, with the recorder's message.
    struct Answers(&'static str);

    impl Predicate<&str> for Answers {
        fn test(&self, _element: &&str) -> bool {
            self.0 == "yes"
        }
        fn undecided(&self, _element: &&str) -> Vec<Undecided> {
            if matches!(self.0, "yes" | "no") {
                return Vec::new();
            }
            vec![Undecided {
                file: "f.ts".into(),
                line: 2,
                element: "e".into(),
                message: self.0.into(),
                advice: None,
            }]
        }
    }

    fn cause_of(u: &Undecided) -> Value {
        json!({ "file": u.file, "line": u.line, "element": u.element, "message": u.message })
    }

    /// `membership` of two predicates for each pair of answers, all and any: decided, or the causes.
    #[test]
    fn membership_is_kleene_s_as_eess_has_it() {
        let name = |v: &Value| -> &'static str {
            match v.as_str().unwrap() {
                "yes" => "yes",
                "no" => "no",
                "cannot tell" => "cannot tell",
                _ => "cannot see",
            }
        };
        for case in eess()["memberships"].as_array().unwrap() {
            let op = if case[0] == "all" { Op::All } else { Op::Any };
            let predicates: Vec<Answers> = case[1]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| Answers(name(a)))
                .collect();
            let refs: Vec<&dyn Predicate<&str>> = predicates
                .iter()
                .map(|p| p as &dyn Predicate<&str>)
                .collect();
            let answer = match membership(&refs, op, &"e") {
                Membership::Yes => json!(true),
                Membership::No => json!(false),
                Membership::Undecided(causes) => causes.iter().map(cause_of).collect(),
            };
            assert_eq!(answer, case[2], "{case}");
        }
    }

    /// `refuseUndecided`: nothing for no causes, else the first named and the rest counted, with the
    /// door's remedy.
    #[test]
    fn a_door_refuses_as_eess_refuses() {
        for case in eess()["refusals"].as_array().unwrap() {
            let causes: Vec<Undecided> = case["undecided"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| Undecided {
                    file: c["file"].as_str().unwrap().into(),
                    line: u32::try_from(c["line"].as_u64().unwrap()).unwrap(),
                    element: c["element"].as_str().unwrap().into(),
                    message: c["message"].as_str().unwrap().into(),
                    advice: None,
                })
                .collect();
            let door = &case["door"];
            let door = match door.as_str() {
                Some(name) => Door::named(name),
                None => Door {
                    name: door["name"].as_str().unwrap(),
                    remedy: door["remedy"].as_str().unwrap(),
                },
            };
            let thrown = refuse_undecided(&causes, door).err().map(|e| e.message);
            assert_eq!(thrown.as_deref(), case["thrown"].as_str(), "{case}");
        }
    }

    /// `zeroExaminedViolation` and `cardinalitySelectorFaultViolation` for a rule with nothing to name
    /// it by but its class, a sentence and a reason, and an id: each key in order.
    #[test]
    fn vacuity_findings_are_eess_s() {
        for case in eess()["vacuities"].as_array().unwrap() {
            let facts = &case["facts"];
            let facts = RuleFacts {
                words: &eess_kernel::words::TYPESCRIPT,
                rule: facts["rule"].as_str(),
                id: facts["id"].as_str(),
                class_name: "RuleBuilder",
                reason: facts["reason"].as_str(),
            };
            let finding = if case["call"] == "zeroExamined" {
                zero_examined_violation(&facts)
            } else {
                cardinality_selector_fault_violation(
                    &facts,
                    "'src/**'",
                    "it matches nothing",
                    "fix the glob",
                )
            };
            assert_eq!(entries(&finding), case["answer"], "{case}");
        }
    }
}
