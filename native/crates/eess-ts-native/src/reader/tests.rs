use eess_kernel::filters::{WaiverSource, Waivers};

/// A run's waiver source over a project that loaded nothing: every file is read from the disk.
fn read_by_the_engine(file: &str) -> Waivers {
    let project = crate::graphql::no_project();
    let index = std::collections::HashMap::new();
    let mut source = crate::eval::ProjectWaivers {
        project: &project,
        index: &index,
        others: Default::default(),
    };
    source.waivers(file)
}

/// Every kind of eess-ts's matcher functions, each matching anything it can, and a data
/// matcher of every node kind a clause can name.
fn every_matcher() -> super::Matchers {
    use crate::rest::{Builtin, TextTest};
    let any = || TextTest::Regex(crate::jsre::JsRegex::new(".", "").unwrap());
    let builtins = vec![
        Builtin::Call(any()),
        Builtin::Access(any()),
        Builtin::New(any()),
        Builtin::Property {
            name: any(),
            value: None,
        },
        Builtin::JsxElement(any()),
        Builtin::JsxText,
        Builtin::TypeAssertion { allow_const: false },
        Builtin::NonNull,
        Builtin::Comment(any()),
        {
            let (pattern, prune) =
                crate::fn_eval::expression_pattern(&serde_json::json!("y")).unwrap();
            Builtin::Expression(pattern, prune)
        },
    ];
    let kinds = [
        "call",
        "dynamic-import",
        "identifier",
        "string",
        "member",
        "class",
        "equality",
        "assignment",
        "switch",
        "regex-literal",
    ];
    let clauses: Vec<Vec<super::Clause>> = kinds
        .iter()
        .map(|kind| vec![serde_json::from_value(serde_json::json!({ "kind": kind })).unwrap()])
        .collect();
    super::Matchers::with(&clauses, builtins).unwrap()
}

/// A read for the matchers alone walks the file offering its nodes to the matchers and keeping
/// the frames that name them, and builds nothing else: no semantic model (finding 4471; it
/// ran the reader's whole walk, which builds one). What it matches is what a whole read with
/// the same matchers matches, match for match.
#[test]
fn a_read_for_the_matchers_alone_builds_no_semantic_model_and_matches_as_a_whole_read() {
    let dir = std::env::temp_dir().join(format!("eess-ts-matchers-alone-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let files = [
        (
            "a.ts",
            "// a comment\nimport { x } from './x'\nclass A implements B.C { #p = 1; m() { return this.#p! } }\nconst o = { flag: true, n: 2, s: 'v', f() { return 1 }, get g() { return 2 } }\nexport function f(y: unknown) {\n  /** doc y */\n  const z = y as string, c = 'k' as const, t = <number>y\n  if (z === 'y') { fetch(y!).then(r => r.json()); x.a.b = /re/g }\n  switch (t) { case 1: break }\n  try { new Date(); return import('./y') } catch { return `t` }\n}\nnamespace N { export const q = process.env.Q }\n",
        ),
        (
            "b.tsx",
            "export const V = <T,>(y: T) => (\n  <div className=\"c\">\n    <Foo.Bar n={1} />\n    text {'s'} {`u`} {y}\n  </div>\n)\n",
        ),
    ];
    let matchers = every_matcher();
    let shown = |matches: &[super::Match]| -> Vec<String> {
        matches
            .iter()
            .map(|m| format!("{}{:?}", serde_json::json!(m), m.node))
            .collect()
    };
    for (name, text) in files {
        let path = dir.join(name).display().to_string();
        std::fs::write(&path, text).unwrap();
        let whole = super::read(&path, &matchers);
        assert!(whole.matches.len() > 10, "{name}: {}", whole.matches.len());
        let before = super::SEMANTIC_MODELS.with(std::cell::Cell::get);
        let alone = super::matched(&path, &whole.source, &matchers);
        let built = super::SEMANTIC_MODELS.with(std::cell::Cell::get) - before;
        assert_eq!(built, 0, "{name}: semantic models built for the matchers");
        assert_eq!(shown(&alone.matches), shown(&whole.matches), "{name}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// An `expression()` matcher (eess-ts's matcher function and the body matcher alike) whose
/// pattern needs a word: a file without the word is not parsed for it and has no match; a file
/// with it is, and has (finding 4722).
#[test]
fn a_file_without_a_matchers_word_is_not_parsed_for_it() {
    let pattern = || {
        crate::fn_eval::expression_pattern(
            &serde_json::json!({"regex": "plan[\\s\\S]*\\.limits$", "flags": "i"}),
        )
        .unwrap()
    };
    let (builtin, builtin_prune) = pattern();
    let (body, body_prune) = pattern();
    let matchers = super::Matchers(
        Vec::new(),
        vec![crate::rest::Builtin::Expression(builtin, builtin_prune)],
        vec![crate::functions::FnMatcher::Expression(body, body_prune)],
    );
    let parses = |source: &str| {
        let before = super::PARSES.with(std::cell::Cell::get);
        let matched = super::matched("a.ts", source, &matchers);
        let parsed = super::PARSES.with(std::cell::Cell::get) - before;
        (parsed, matched.matches.len(), matched.fn_hits.len())
    };
    assert_eq!(parses("function f(p) { return p.limit; }\n"), (0, 0, 0));
    assert_eq!(
        parses("function f(p) { return p.Plan.LIMITS; }\n"),
        (2, 1, 1)
    );
}

#[test]
fn a_file_outside_the_project_is_read_behind_the_typescript_mask() {
    let dir = std::env::temp_dir().join(format!("eess-ts-disk-waivers-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("Page.tsx");
    std::fs::write(
        &file,
        "export const Page = () => (\n  <p>\n    // eess-exclude my/rule: JSX text, not a comment\n  </p>\n)\n// eess-exclude my/rule: a comment\n",
    )
    .unwrap();
    let waivers = read_by_the_engine(&file.display().to_string());
    let _ = std::fs::remove_dir_all(&dir);
    let Waivers::Read(parsed) = waivers else {
        panic!("the file was not read");
    };
    assert_eq!(
        parsed.exclusions.len(),
        1,
        "only the comment is a directive"
    );
    assert_eq!(parsed.exclusions[0].line, 6);
}

#[test]
fn a_directory_is_unreadable_with_nodes_message() {
    let dir = std::env::temp_dir().join(format!("eess-ts-disk-waivers-dir-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let waivers = read_by_the_engine(&dir.display().to_string());
    let _ = std::fs::remove_dir_all(&dir);
    let Waivers::Unreadable(message) = waivers else {
        panic!("a directory was not answered as unreadable");
    };
    assert_eq!(message, "EISDIR: illegal operation on a directory, read");
}

/// [`super::code_lines`] against the set of lines it replaced (finding 4720): a line inserted
/// for every code byte on it, and every line a long token covers. Texts of code, blanks, line
/// breaks and comment spans, made by a fixed sequence.
#[test]
fn the_code_lines_are_the_lines_the_set_of_every_code_byte_s_line_held() {
    fn by_the_set(
        source: &str,
        not_code: &[oxc_span::Span],
        line_starts: &[u32],
        long_tokens: &[oxc_span::Span],
    ) -> Vec<u32> {
        let mut comment_at = vec![false; source.len()];
        for span in not_code {
            for flag in &mut comment_at[span.start as usize..span.end as usize] {
                *flag = true;
            }
        }
        let mut lines = std::collections::BTreeSet::new();
        let mut line = 1u32;
        for (offset, byte) in source.bytes().enumerate() {
            if byte == b'\n' {
                line += 1;
            } else if !byte.is_ascii_whitespace() && !comment_at[offset] {
                lines.insert(line);
            }
        }
        for span in long_tokens {
            let first = line_starts.partition_point(|&start| start <= span.start) as u32;
            let last = line_starts
                .partition_point(|&start| start <= span.end.saturating_sub(1).max(span.start))
                as u32;
            lines.extend(first..=last);
        }
        lines.into_iter().collect()
    }
    let mut seed = 4720u64;
    let mut next = |below: u64| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % below
    };
    for _ in 0..2000 {
        let length = next(60) as usize;
        let source: String = (0..length)
            .map(|_| b"a \n\t\r/"[next(6) as usize] as char)
            .collect();
        let n = source.len() as u64 + 1;
        let mut spans = |count: u64| -> Vec<oxc_span::Span> {
            (0..count)
                .map(|_| {
                    let (a, b) = (next(n) as u32, next(n) as u32);
                    oxc_span::Span::new(a.min(b), a.max(b))
                })
                .collect()
        };
        let not_code = spans(3);
        let long_tokens = spans(2);
        let line_starts = super::line_starts_of(&source);
        assert_eq!(
            super::code_lines(&source, &not_code, &line_starts, &long_tokens),
            by_the_set(&source, &not_code, &line_starts, &long_tokens),
            "{source:?} {not_code:?} {long_tokens:?}"
        );
    }
}

/// A JSDoc comment's import type with a `resolution-mode` attribute is resolved in the mode it
/// names, as stock eess 8595143 resolves it (finding 5793): its edge and its member's use carry
/// the mode. Before, both carried none.
#[test]
fn a_jsdoc_import_type_s_resolution_mode_is_read() {
    use crate::project::Mode;
    let text = [
        "/** @type {import('p', { with: { 'resolution-mode': 'import' } }).E} */",
        "export const a = 1",
        "/** @type {typeof import('p', { with: { \"resolution-mode\": \"require\" } })} */",
        "export const b = 1",
        "/** @type {import('p').C} */",
        "export const c = 1",
        "",
    ]
    .join("\n");
    let facts = super::read_held("/w/main.js", text, &super::Matchers::none());
    let modes: Vec<Option<Mode>> = facts.edges.iter().map(|e| e.written_mode).collect();
    assert_eq!(modes, [Some(Mode::Import), Some(Mode::Require), None]);
    let used: Vec<(&str, Option<Mode>)> = facts
        .type_expression_uses
        .iter()
        .map(|u| (u.member.as_str(), u.written_mode))
        .collect();
    assert_eq!(used, [("E", Some(Mode::Import)), ("C", None)]);
}

/// The literals are masked from a parse of the file as its own kind (finding 6096, eess bug 0668:
/// stock 8595143 parses every file as TSX): in a `.ts` file `<div>` and `<T>` are a type assertion
/// and a generic arrow, so the directives after them are read; in a `.tsx` file they open JSX,
/// whose text masks them. Where the parse has an error, behind TypeScript's recovery of that kind
/// (finding 5883).
#[test]
fn waivers_are_read_behind_a_parse_of_the_file_s_own_kind() {
    let ids = |text: &str, path: &str| -> Vec<String> {
        super::waivers_read(text, path)
            .unwrap()
            .exclusions
            .iter()
            .map(|e| e.rule_id.clone())
            .collect()
    };
    let asserted = "export const s = <div>// eess-exclude probe/a: text</div>\n// eess-exclude probe/b: a comment\nexport const y = 1\n";
    assert_eq!(ids(asserted, "/p/a.ts"), ["probe/a", "probe/b"]);
    assert_eq!(ids(asserted, "/p/a.tsx"), ["probe/b"]);
    let arrow = "export const id = <T>(x: T) => x\n// eess-exclude probe/a: after\n";
    assert_eq!(ids(arrow, "/p/a.ts"), ["probe/a"]);
    assert_eq!(ids(arrow, "/p/a.mts"), ["probe/a"]);
    assert!(ids(arrow, "/p/a.tsx").is_empty());
    let assertion = "export const s = <string>'x'\n// eess-exclude probe/a: after an assertion\n";
    assert_eq!(ids(assertion, "/p/a.cts"), ["probe/a"]);
    // A `.ts` file with a syntax error after a generic arrow: TypeScript's recovery without JSX.
    let both =
        "export const id = <T>(x: T) => x\n// eess-exclude probe/a: after\nexport const a = (\n";
    assert_eq!(ids(both, "/p/a.ts"), ["probe/a"]);
    let broken = "export const a = (\n// eess-exclude probe/a: after\n";
    let read = super::waivers_read(broken, "/p/a.ts").unwrap();
    let ids: Vec<&str> = read.exclusions.iter().map(|e| e.rule_id.as_str()).collect();
    assert_eq!(ids, ["probe/a"]);
    assert!(
        super::waivers_read(
            "export const id = <T,>(x: T) => x\n// eess-exclude probe/a: after\n",
            "/p/a.ts"
        )
        .is_ok()
    );
    let facts = super::read_text(
        "/p/a.ts",
        std::borrow::Cow::Borrowed(broken),
        &every_matcher(),
        true,
        true,
    );
    assert!(facts.waivers_unread.is_none());
}

/// Bug 1171: the comment of JSX, `{/* … */}`, is left to the kernel, which reads a waiver in it. Every other block
/// comment is blanked, and a tag's slash hides none.
#[test]
fn a_waiver_in_the_braces_of_jsx_is_left_to_the_kernel() {
    let page = "const text = 'a'\nexport const Page = () => (\n  <p title=\"it's\">\n    don't <i>x</i> {/* eess-exclude my/rule: why */}\n    <b />\n  </p>\n)\n/* eess-exclude my/rule: none */\n";
    for file in ["/p/page.tsx", "/p/page.jsx", "/p/page.js"] {
        let read = super::waivers_read(page, file).unwrap();
        let lines: Vec<_> = read.exclusions.iter().map(|c| c.line).collect();
        assert_eq!(lines, [4], "{file}");
    }
    let block = "try {\n  a()\n} catch {/* eess-exclude my/rule: why */}\n";
    assert!(
        super::waivers_read(block, "/p/a.ts")
            .unwrap()
            .exclusions
            .is_empty()
    );
}

/// The lines of the waivers read of `text` as the file `path`: a line, or `(first, last)` of a region.
fn waived(text: &str, path: &str) -> Vec<(u32, u32)> {
    let read = super::waivers_read(text, path).unwrap();
    let lines = |c: &eess_kernel::exclusion_comments::ExclusionComment| {
        (c.line, c.end_line.unwrap_or(c.line))
    };
    read.exclusions.iter().map(lines).collect()
}

/// Bug 1175: a `/*` in a `//` comment opens nothing, so the marks below it are read, and two regions are two. A block
/// comment is blanked all the same, whatever stands in it and before it: the kernel's own mask alone would take the
/// division for the start of a regular expression that ends in the comment, and the quote in it for a string.
#[test]
fn a_glob_in_a_line_comment_hides_no_waiver() {
    let two = "// eess-exclude-start r: a\nbad(1) // as src/*.ts does\n// eess-exclude-end\nbad(2)\n// eess-exclude-start r: b\nbad(3) /* c */\n// eess-exclude-end\n";
    assert_eq!(waived(two, "/p/a.ts"), [(1, 3), (5, 7)]);
    let page = "// eess-exclude-start r: a\nbad(1) // as src/*.ts does\n// eess-exclude-end\nconst a = <p>\n{/* eess-exclude-start r: b */}\n<i/>\n{/* eess-exclude-end */}\n</p>\n";
    assert_eq!(waived(page, "/p/a.tsx"), [(1, 3), (5, 7)]);
    let divided = "let i = 1\nconst half = i++ / 2 /* don`t */\n// eess-exclude r: why\nbad(half)\n/*\n// eess-exclude r: in a comment\n*/\n";
    assert_eq!(waived(divided, "/p/a.ts"), [(3, 3)]);
}

/// Bug 1174: the slash of a tag, or of a division, hides no comment behind it on its line.
#[test]
fn a_tag_on_its_line_hides_no_waiver() {
    for before in [
        "const a = <i>x</i>",
        "const a = <i a={1} />",
        "const a = <i a=\"1\" />",
        "const a = <></>",
        "const a = i++ / 2",
    ] {
        let text = format!("let i = 1\n{before} // eess-exclude r: why\nbad(a)\n");
        assert_eq!(waived(&text, "/p/a.tsx"), [(2, 2)], "{before}");
    }
}

/// Bug 1171: a comment beside a literal in its braces is no comment of JSX, though the mask blanks the literal.
#[test]
fn a_comment_beside_a_literal_in_its_braces_is_no_waiver() {
    for literal in ["'a'", "`a`", "/a/"] {
        let text = format!("const a = <p>\n{{{literal} /* eess-exclude r: why */}}\n<b />\n</p>\n");
        assert_eq!(waived(&text, "/p/a.tsx"), [], "{literal}");
    }
}

/// Bug 1176: a template's own text is a literal, and what stands in its holes is code, its comments with it; so is a hole of
/// a template type, whose text is a literal too. Two regions with a mark in a hole are two, and not one over what lies
/// between them. The same where TypeScript's recovery reads the text.
#[test]
fn a_waiver_in_a_hole_of_a_template_is_read() {
    let regions = "// eess-exclude-start r: a\nconst a = `${\n  bad(1) // eess-exclude-end\n}`\nbad(2)\nconst b = `${\n  // eess-exclude-start r: b\n  bad(3)\n}`\n// eess-exclude-end\n";
    let one = "const a = `// eess-exclude r: text ${\n  // eess-exclude r: why\n  bad(1)\n} // eess-exclude r: text ${b} /* it's\n// eess-exclude r: text\n`\n// eess-exclude r: why\n";
    let nested = "const a = `a${ `/* ${\n  // eess-exclude r: why\n  bad(`'${1}`)\n}` }'`\n// eess-exclude r: why\n";
    let tagged =
        "const a = css`a: ${\n  // eess-exclude r: why\n  bad(1)\n}/*`\n// eess-exclude r: why\n";
    let typed = "type R = `/api/${string}/*`\n// eess-exclude r: why\ntype S = `it's ${ `${1}/*` }`\n// eess-exclude r: why\n";
    for (text, read) in [
        (regions, vec![(1, 3), (7, 10)]),
        (one, vec![(2, 2), (7, 7)]),
        (nested, vec![(2, 2), (5, 5)]),
        (tagged, vec![(2, 2), (5, 5)]),
        (typed, vec![(2, 2), (4, 4)]),
    ] {
        for path in ["/p/a.ts", "/p/a.tsx"] {
            assert_eq!(waived(text, path), read, "{path}: {text}");
            let broken = format!("{text}bad((\n");
            assert_eq!(waived(&broken, path), read, "{path}: {broken}");
        }
    }
}

/// Bug 1176: a file that is no code is read by the kernel's own mask of its kind. TypeScript's literals are none there, and
/// a glob opens no comment.
#[test]
fn a_file_that_is_no_code_is_read_by_the_kernel_alone() {
    let regions = "<!-- eess-exclude-start r: a -->\nsee src/*.ts\n<!-- eess-exclude-end -->\nbetween\n<!-- eess-exclude-start r: b -->\nb */\n<!-- eess-exclude-end -->\n";
    let after_a_glob = "see src/*.ts\n\n<!-- eess-exclude r: why -->\nb */\n";
    let after_an_apostrophe = "it's here <!-- eess-exclude r: why -->\nb\n";
    let shown = "```ts\n// eess-exclude r: an example\n```\n\n    // eess-exclude r: an example\n";
    for path in ["/p/a.md", "/p/a.markdown", "/p/a.mdx"] {
        assert_eq!(waived(regions, path), [(1, 3), (5, 7)], "{path}");
        assert_eq!(waived(after_a_glob, path), [(3, 3)], "{path}");
        assert_eq!(waived(after_an_apostrophe, path), [(1, 1)], "{path}");
        assert_eq!(waived(shown, path), [], "{path}");
    }
    let two = super::waivers_read("<!-- eess-exclude a/b, c/d-e: why -->\n", "/p/a.md").unwrap();
    let ids: Vec<_> = two.exclusions.iter().map(|c| c.rule_id.as_str()).collect();
    assert_eq!(ids, ["a/b", "c/d-e"]);
}

/// Bug 1176: the first line that names an interpreter is no comment, whatever stands in it, and hides none.
#[test]
fn the_line_that_names_an_interpreter_holds_no_waiver() {
    let text = "#!/usr/bin/env node // eess-exclude r: none /* it's `\nbad(1)\n// eess-exclude r: why\nbad(2)\n";
    for path in ["/p/a.ts", "/p/a.js", "/p/a.mjs"] {
        assert_eq!(waived(text, path), [(3, 3)], "{path}");
        assert_eq!(waived(&format!("{text}bad((\n"), path), [(3, 3)], "{path}");
    }
}

/// An id with a slash in it is read whole, in each form of comment and each kind of file eess-ts hands the kernel. The
/// first form of bug 1174's mend blanked the slash of an id in a Markdown file, whose waiver then named another rule.
#[test]
fn the_slash_of_an_id_is_no_tags() {
    let named = |text: &str, path: &str| {
        let read = super::waivers_read(text, path).unwrap();
        assert_eq!(read.warnings, [], "{path}: {text}");
        let ids = read.exclusions.iter().map(|c| c.rule_id.clone());
        ids.collect::<Vec<_>>()
    };
    let html = "# A\n\n<!-- eess-exclude a/b: why -->\nsee c/d\n";
    for path in ["/p/a.md", "/p/a.markdown", "/p/a.mdx"] {
        assert_eq!(named(html, path), ["a/b"], "{path}");
    }
    let region = "<!-- eess-exclude-start a/b: why -->\nc/d\n<!-- eess-exclude-end -->\n";
    assert_eq!(named(region, "/p/a.md"), ["a/b"]);
    let line = "// eess-exclude a/b: why, as c/d\nbad(1)\n";
    for path in ["/p/a.ts", "/p/a.tsx", "/p/a.cjs", "/p/a.md"] {
        assert_eq!(named(line, path), ["a/b"], "{path}");
    }
    let page = "<script>\n// eess-exclude a/b: why\nbad(1)\n</script>\n";
    for path in ["/p/a.vue", "/p/a.svelte"] {
        assert_eq!(named(page, path), ["a/b"], "{path}");
    }
    let braces = "const a = <p>\n{/* eess-exclude a/b: why */}\n<i/>\n</p>\n";
    for path in ["/p/a.tsx", "/p/a.jsx", "/p/a.js"] {
        assert_eq!(named(braces, path), ["a/b"], "{path}");
    }
    // A text TypeScript cannot parse is read by its recovery, and a comment never closed runs to the end of the file.
    let broken = "const a = <i>x</i> // eess-exclude a/b: why\nbad((\n";
    assert_eq!(named(broken, "/p/a.tsx"), ["a/b"]);
    let unclosed = "// eess-exclude a/b: why\nbad(1)\n/* c/d\n// eess-exclude e/f: why\n";
    assert_eq!(named(unclosed, "/p/a.ts"), ["a/b"]);
    // What the kernel cannot lex holds no waiver, whatever it is written in.
    for (text, path) in [
        ("# eess-exclude a/b: why\ntype A { b: C }\n", "/p/a.graphql"),
        ("# eess-exclude a/b: why\na: b\n", "/p/a.yaml"),
        ("<!-- eess-exclude a/b: why -->\n<p></p>\n", "/p/a.html"),
        ("/* eess-exclude a/b: why */\np {}\n", "/p/a.css"),
        ("{} // eess-exclude a/b: why\n", "/p/a.json"),
    ] {
        assert_eq!(named(text, path), Vec::<String>::new(), "{path}");
    }
}
