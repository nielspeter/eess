//! The library judges on at most `eess_seam::THREADS` threads of its own, however many handles a
//! host makes and whatever it asks (finding 4286): every dialect's work, `documents` and a request
//! with a host included, and reads eess-ts's projects on as many of its own (finding 4522). It
//! starts no other thread that stays (eess-py judges on one that ends with its request): none of
//! rayon's global pool, whose size is the host's (ADR-025 clause 15). Every dialect's: a wide
//! request of each of the seven is asked, and after each the library says that it started a thread
//! exactly where the system lists one (plan 0686, task 119), so a part of the kernel, eess-mermaid,
//! eess-gherkin or eess-py that asks a pool nobody named, and a part of eess-crossvalidate that
//! asks the handle's, is red here, as is a thread started past `eess_kernel::pool`. Five of them
//! (eess-py's and the four that name no pool of their own) are then asked again from several
//! threads at once, and answer byte for byte as they did alone; eess-ts's and eess-md's are asked
//! there too, and held to their verdict and what they examined. A test program of its own, so no
//! other test's threads are counted. It reads the threads from `/proc`, which is Linux's: on any
//! other system the test is not run, and the test program says so by its name and reason
//! (`ignored`, below; finding 4252), never as a pass.
use std::num::NonZeroUsize;

use eess_seam::{Engine, Handles, THREADS, threads_started};
use serde_json::{Value, json};

#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the process's threads are read from /proc, which is Linux's (finding 4252)"
)]
#[test]
fn every_request_of_every_handle_is_judged_on_the_librarys_few_threads() {
    // The process's threads, each by its id and name.
    let threads = || -> Vec<(String, String)> {
        std::fs::read_dir("/proc/self/task")
            .unwrap()
            .filter_map(Result::ok)
            .map(|t| {
                let name = std::fs::read_to_string(t.path().join("comm")).unwrap_or_default();
                (
                    t.file_name().to_string_lossy().into_owned(),
                    name.trim_end().to_string(),
                )
            })
            .collect()
    };
    let before: Vec<String> = threads().into_iter().map(|(id, _)| id).collect();
    let started = || -> Vec<String> {
        threads()
            .into_iter()
            .filter(|(id, _)| !before.contains(id))
            .map(|(_, name)| name)
            .collect()
    };
    let cores = std::thread::available_parallelism().map_or(1, NonZeroUsize::get);
    let most = cores.min(THREADS);

    let dir = std::env::temp_dir().join(format!("eess-seam-threads-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    let dir = std::fs::canonicalize(&dir).unwrap();
    std::fs::write(
        dir.join("tsconfig.json"),
        r#"{"compilerOptions":{"strict":true},"include":["src"]}"#,
    )
    .unwrap();
    for i in 0..64 {
        std::fs::write(
            dir.join(format!("src/f{i}.ts")),
            format!("export const x{i} = {i}\n"),
        )
        .unwrap();
        std::fs::write(dir.join(format!("f{i}.py")), format!("X{i} = {i}\n")).unwrap();
        std::fs::write(
            dir.join(format!("d{i}.md")),
            format!("# D{i}\n\n[next](d{}.md)\n", i + 1),
        )
        .unwrap();
    }
    // What the four engines that are asked nothing above read: 64 features of a scenario each, a
    // test that cites each, a diagram of 64 classes, and 64 files that each waive a finding.
    let four = dir.join("four");
    std::fs::create_dir_all(four.join("features")).unwrap();
    std::fs::create_dir_all(four.join("src")).unwrap();
    std::fs::write(
        four.join("tsconfig.json"),
        r#"{"compilerOptions":{},"include":["src"]}"#,
    )
    .unwrap();
    let mut cited = String::new();
    let mut classes = String::from("classDiagram\n");
    for i in 0..64 {
        std::fs::write(
            four.join(format!("features/f{i}.feature")),
            format!("Feature: F{i}\n\n  Scenario: s{i}\n    Given x\n"),
        )
        .unwrap();
        cited.push_str(&format!("it('f{i}.feature › s{i}', () => {{}})\n"));
        classes.push_str(&format!("  class C{i}\n"));
        std::fs::write(
            four.join(format!("k{i}.ts")),
            "// eess-exclude my/rule: accepted here\nconst a = 1\n",
        )
        .unwrap();
    }
    std::fs::write(four.join("src/cited.test.ts"), cited).unwrap();
    std::fs::write(four.join("wide.mmd"), classes).unwrap();
    let request = |dialect: &str, op: &str, body: Value| {
        let mut r = json!({ "version": "eess-plan/1", "dialect": dialect, "op": op, "cwd": dir.to_string_lossy() });
        for (k, v) in body.as_object().unwrap() {
            r[k] = v.clone();
        }
        r.to_string()
    };
    let strict = json!({ "chain": [
        { "name": "tsconfig", "from": "@nielspeter/eess-ts", "args": [{ "chain": [
            { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
        ] }] },
        { "name": "requires", "args": [{ "strict": true }] },
    ] });
    let files: Vec<String> = (0..64).map(|i| format!("d{i}.md")).collect();
    let texts: serde_json::Map<String, Value> = files
        .iter()
        .map(|f| {
            (
                f.clone(),
                json!(std::fs::read_to_string(dir.join(f)).unwrap()),
            )
        })
        .collect();
    let documents: Vec<Value> = files.iter().map(|f| json!([f, false, texts[f]])).collect();
    let fixture: Value = serde_json::from_str(include_str!("seam/host-callback.json")).unwrap();
    // `modules(project('tsconfig.json')).should().<last>.rule(…)`: a rule line, whose project is
    // read in the read pool.
    let rule = |id: &str, last: Value| {
        request(
            "eess-ts",
            "rule",
            json!({ "id": id, "collect": true, "plan": { "chain": [
                { "name": "modules", "from": "@nielspeter/eess-ts", "args": [{ "chain": [
                    { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
                ] }] },
                { "name": "should", "args": [] },
                last,
                { "name": "rule", "args": [{ "id": id, "because": "a reason" }] },
            ] } }),
        )
    };
    let by_hand = rule(
        "t/by-hand",
        json!({ "name": "satisfy", "args": [{ "host": 0, "description": "be looked at by hand" }] }),
    );
    let built_in = rule(
        "t/built-in",
        json!({ "name": "notImportFrom", "args": ["**/nowhere/**"] }),
    );
    let requests = [
        request(
            "eess-ts",
            "check",
            json!({ "plans": [{ "file": "a.rules.ts", "plan": [{ "id": "t/strict", "plan": strict }] }] }),
        ),
        request(
            "eess-md",
            "documents",
            json!({ "files": files, "out": "payload.bin" }),
        ),
        request(
            "eess-md",
            "corpus",
            json!({ "id": "c", "root": dir.to_string_lossy(), "documents": documents,
            "fileIndex": files, "roots": files, "ignore": [], "texts": texts }),
        ),
        request(
            "eess-md",
            "judge",
            json!({ "kind": "rule", "plan": { "chain": [
            { "name": "links", "args": [{ "corpus": "c" }] }, { "name": "should", "args": [] },
            { "name": "resolve", "args": [] }, { "name": "rule", "args": [{ "id": "t/links" }] },
        ] } }),
        ),
        fixture["corpus"].to_string(),
    ];
    // Every document's task boxes, read when the rule asks: a part with work for every thread.
    let hosted_boxes = request(
        "eess-md",
        "judge",
        json!({ "kind": "rule", "plan": { "chain": [
            { "name": "taskItems", "args": [{ "corpus": "c" }] }, { "name": "that", "args": [] },
            { "name": "satisfy", "args": [{ "host": 1, "description": "are looked at" }] },
            { "name": "should", "args": [] },
            { "name": "satisfy", "args": [{ "host": 2, "description": "be looked at" }] },
            { "name": "rule", "args": [{ "id": "t/hosted-boxes" }] },
        ] } }),
    );
    // What the library says of its threads is what the process has: a host reads it in a process
    // forked from this one, where a request for a thread that is not there would wait for ever.
    let one = Engine::new();
    let agree = |some: bool, after: &str| {
        assert_eq!(threads_started(), some, "{after}");
        // A joined thread, as eess-py's own is, may stay listed a moment after it ended.
        let mut there = started();
        for _ in 0..100 {
            if !there.is_empty() == some {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
            there = started();
        }
        assert_eq!(!there.is_empty(), some, "{after}: {there:?}");
    };
    agree(false, "nothing asked");
    let small = request(
        "eess-md",
        "corpus",
        json!({ "id": "small", "root": "/t", "documents": [["a.md", false, "# A\n"]],
        "fileIndex": ["a.md"], "roots": ["a.md"], "ignore": [], "texts": { "a.md": "# A\n" } }),
    );
    one.judge(&small);
    agree(false, "one document");
    // eess-py's engine names no pool: a part it asked for would run in rayon's global one.
    let modules = request(
        "eess-py",
        "rule",
        json!({
            "plan": { "chain": [
                { "name": "modules", "args": [{ "chain": [{ "name": "project", "args": [{}] }] }] },
                { "name": "should", "args": [] },
                { "name": "beFreeOfCycles", "args": [] },
            ] },
            "environment": {
                "version_info": [3, 12, 0], "sys_path": [], "builtin_module_names": [],
                "frozen_module_names": [], "frozen_package_names": [], "stdlib_module_names": ["os"],
                "extension_suffixes": [], "meta_path_finders": [], "pth_import_lines": [],
                "builtin_names": [], "named_stdlib_modules": {},
            },
            "roots": [{ "path": ".", "reason": "the test's" }],
        }),
    );
    let answer: Value = serde_json::from_str(&one.judge(&modules)).unwrap();
    let said = answer["stdout"].as_str().unwrap_or_default();
    assert!(said.contains("\"examined\":64"), "judged: {answer}");
    agree(false, "an eess-py project of 64 files");
    // The four that are asked nothing above, each of 64 items where a parallel part would have work
    // for two threads. The kernel's, eess-mermaid's and eess-gherkin's engines name no pool, as
    // eess-py's; eess-crossvalidate's names the handle's, which a part of 64 items would build
    // where the handle has two threads: on a machine of one core that slip is not seen here.
    let made = |factory: &str, args: Value| json!({ "chain": [{ "name": factory, "args": args }] });
    let features = json!([{ "roots": ["features/*.feature"] }]);
    let waived: Vec<Value> = (0..64)
        .map(|i| {
            json!({ "rule": "a rule", "element": format!("K{i}"), "file": four.join(format!("k{i}.ts")),
                    "line": 2, "message": "is wrong" })
        })
        .collect();
    let wide = [
        (
            "the kernel's check of 64 findings, each waived in a file of its own",
            request(
                "eess",
                "terminal",
                json!({ "cwd": four.to_string_lossy(), "terminal": "check",
                    "receipt": { "violations": waived, "evidence": { "examined": 64 } },
                    "rule": { "id": "my/rule", "reason": "it matters", "exclusions": [], "silent": [] } }),
            ),
            "\"threw\":null",
        ),
        (
            "an eess-gherkin rule over 64 features",
            request(
                "eess-gherkin",
                "rule",
                json!({ "cwd": four.to_string_lossy(), "plan": { "chain": [
                    { "name": "scenarios", "from": "@nielspeter/eess-gherkin", "args": [
                        { "chain": [{ "name": "features", "from": "@nielspeter/eess-gherkin", "args": features.clone() }] },
                    ] },
                    { "name": "should", "args": [] },
                    { "name": "haveUniqueTitles", "args": [] },
                    { "name": "rule", "args": [{ "id": "t/unique" }] },
                ] } }),
            ),
            "\"examined\":64",
        ),
        (
            "an eess-mermaid rule over a diagram of 64 classes",
            request(
                "eess-mermaid",
                "rule",
                json!({ "cwd": four.to_string_lossy(), "plan": { "chain": [
                    { "name": "classes", "from": "@nielspeter/eess-mermaid", "args": [
                        { "chain": [{ "name": "diagram", "from": "@nielspeter/eess-mermaid", "args": ["wide.mmd"] }] },
                    ] },
                    { "name": "should", "args": [] },
                    { "name": "notExist", "args": [] },
                ] } }),
            ),
            "\"examined\":64",
        ),
        (
            "eess-crossvalidate's 64 scenarios, each cited by a test",
            request(
                "eess-crossvalidate",
                "call",
                json!({ "cwd": four.to_string_lossy(), "function": "scenariosCovered", "args": [
                    made("project", json!(["tsconfig.json"])),
                    made("features", features.clone()),
                    {},
                ] }),
            ),
            "\"examined\":64",
        ),
    ];
    // What each answered alone, held for the threads below.
    let mut alone = vec![(modules.clone(), one.judge(&modules))];
    for (what, asked, holds) in &wide {
        // A handle of its own: the kernel's keeps a run's waivers.
        let answer = Engine::new().judge(asked);
        let said: Value = serde_json::from_str(&answer).unwrap();
        assert_eq!(said["exit"], 0, "{what}: {said}");
        assert!(
            said["stdout"].as_str().unwrap_or_default().contains(holds),
            "{what}: {said}"
        );
        agree(false, what);
        alone.push((asked.clone(), answer));
    }
    one.judge(&built_in);
    agree(true, "an eess-ts project read");
    // Handles on several threads at once, as a test runner's workers make them.
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                let engine = Engine::new();
                let mut host = |text: String| -> Result<String, String> {
                    let call: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
                    let n = call["elements"].as_array().map_or(0, Vec::len);
                    Ok(json!({ "values": vec![true; n], "violations": [] }).to_string())
                };
                // An eess-ts rule with a hand-written condition first: its project is the first
                // read, its parallel loops the first run.
                let a: Value =
                    serde_json::from_str(&engine.judge_with(&by_hand, &mut host)).unwrap();
                assert_eq!(a["exit"], 0, "judged: {a}");
                assert!(
                    a["stdout"].as_str().unwrap().contains("\"examined\":64"),
                    "judged by the host: {a}"
                );
                for r in requests.iter().chain([&built_in]) {
                    let a: Value = serde_json::from_str(&engine.judge(r)).unwrap();
                    assert_eq!(a["exit"], 0, "judged: {a}");
                }
                for c in fixture["cases"].as_array().unwrap().iter().take(3) {
                    engine.judge_with(&c["request"].to_string(), &mut host);
                }
                eess_seam::judge(&requests[0]);
                // Each of the others, on a handle of its own: as it answered alone.
                for (asked, answer) in &alone {
                    assert_eq!(&Engine::new().judge(asked), answer, "asked: {asked}");
                }
                // As a host whose threads share handles asks (Python), once the pool is built: a
                // request with a host is judged on a thread of its own, its parts in the pool.
                let handles = Handles::new(Engine::new());
                // Other texts than before, whose boxes no request has read yet.
                let corpus = requests[2].replace("# D", "- [ ] ");
                handles.judge(&corpus, None, None);
                let a: Value =
                    serde_json::from_str(&handles.judge(&hosted_boxes, None, Some(&mut host)))
                        .unwrap();
                assert!(
                    a["stdout"].as_str().unwrap().contains("\"examined\":64"),
                    "judged by the host: {a}"
                );
                assert_eq!(a["exit"], 0, "judged: {a}");
            });
        }
    });
    // The library's own pools' threads, at most `most` in each: `eess-judge-<n>` judge,
    // `eess-read-<n>` read projects.
    let own = |name: &str| {
        ["eess-judge-", "eess-read-"].iter().any(|pool| {
            name.strip_prefix(pool)
                .and_then(|n| n.parse::<usize>().ok())
                .is_some_and(|n| n < most)
        })
    };
    // A joined thread may stay listed a moment after it ended.
    let mut grown = started();
    for _ in 0..100 {
        if grown.iter().all(|name| own(name)) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        grown = started();
    }
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(
        grown.iter().all(|name| own(name)) && grown.len() <= 2 * most,
        "the library started {} threads, {grown:?}; it judges on at most {most} and reads on as many",
        grown.len()
    );
    assert_eq!(Engine::new().threads(), most);
}
