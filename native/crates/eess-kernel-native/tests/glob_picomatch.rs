//! The kernel glob against picomatch 4.0.4 (the version eess uses), extglobs included. Each case is
//! a glob, the dot option, whether a leading `!` negates, and picomatch's answer for each of PATHS
//! (1 = matches). The fuller comparison (the same globs against 611 paths, real eess paths among
//! them) is reproduced by generating cases in Node and running examples/glob_probe.rs.
/// The known list and decided answers of the picomatch pools (finding 6127), shared with the case
/// runners.
#[path = "../../../conformance/replay/known.rs"]
mod known;

const PATHS: &[&str] = &[
    "family.rules.ts",
    "soup-a.feature",
    "soup.feature",
    "salad.feature",
    ".soup-x.feature",
    "a.ts",
    "b.ts",
    "c.ts",
    "a.d.ts",
    "x.d.ts",
    "ab.c",
    "abab.c",
    "b.c",
    "c",
    "y",
    "z",
    "yy",
    "x.js",
    "x.tsx",
    "soup-",
    "ay",
    "a/soup-a.feature",
    "a/soup.feature",
    "a/salad.feature",
    "a/.soup-x.feature",
    "a/a.ts",
    "a/b.ts",
    "a/c.ts",
    "a/a.d.ts",
    "a/x.d.ts",
    "a/ab.c",
    "a/abab.c",
    "a/.c",
    "a/b.c",
    "a/c",
    "a/y",
    "a/z",
    "a/yy",
    "a/x.js",
    "a/x.tsx",
    "a/.ts",
    "a/soup-",
    "a/ay",
    "src/soup-a.feature",
    "src/soup.feature",
    "src/salad.feature",
    "src/.soup-x.feature",
    "src/a.ts",
    "src/b.ts",
    "src/c.ts",
    "src/a.d.ts",
    "src/x.d.ts",
    "src/ab.c",
    "src/abab.c",
    "src/.c",
    "src/b.c",
    "src/c",
    "src/y",
    "src/z",
    "src/yy",
    "src/x.js",
    "src/x.tsx",
    "src/.ts",
    "src/soup-",
    "src/ay",
    "src/x/soup-a.feature",
    "src/x/soup.feature",
    "src/x/salad.feature",
    "src/x/.soup-x.feature",
    "src/x/a.ts",
    "src/x/b.ts",
    "src/x/c.ts",
    "src/x/a.d.ts",
    "src/x/x.d.ts",
    "src/x/ab.c",
    "src/x/abab.c",
    "src/x/.c",
    "src/x/b.c",
    "src/x/c",
    "src/x/y",
    "src/x/z",
    "src/x/yy",
    "src/x/x.js",
    "src/x/x.tsx",
    "src/x/.ts",
    "src/x/soup-",
    "src/x/ay",
    "features/soup-a.feature",
    "features/soup.feature",
    "features/salad.feature",
    "features/.soup-x.feature",
    "features/a.ts",
    "features/b.ts",
    "features/c.ts",
    "features/a.d.ts",
    "features/x.d.ts",
    "features/ab.c",
    "features/abab.c",
    "features/.c",
    "features/b.c",
    "features/c",
    "features/y",
    "features/z",
    "features/yy",
    "features/x.js",
    "features/x.tsx",
    "features/.ts",
    "features/soup-",
    "features/ay",
    "x/y/z/soup-a.feature",
    "x/y/z/soup.feature",
    "x/y/z/salad.feature",
    "x/y/z/.soup-x.feature",
    "x/y/z/a.ts",
    "x/y/z/b.ts",
    "x/y/z/c.ts",
    "x/y/z/a.d.ts",
    "x/y/z/x.d.ts",
    "x/y/z/ab.c",
    "x/y/z/abab.c",
    "x/y/z/.c",
    "x/y/z/b.c",
    "x/y/z/c",
    "x/y/z/y",
    "x/y/z/z",
    "x/y/z/yy",
    "x/y/z/x.js",
    "x/y/z/x.tsx",
    "x/y/z/.ts",
    "x/y/z/soup-",
    "x/y/z/ay",
    ".hidden/soup-a.feature",
    ".hidden/soup.feature",
    ".hidden/salad.feature",
    ".hidden/.soup-x.feature",
    ".hidden/a.ts",
    ".hidden/b.ts",
    ".hidden/c.ts",
    ".hidden/a.d.ts",
    ".hidden/x.d.ts",
    ".hidden/ab.c",
    ".hidden/abab.c",
    ".hidden/.c",
    ".hidden/b.c",
    ".hidden/c",
    ".hidden/y",
    ".hidden/z",
    ".hidden/yy",
    ".hidden/x.js",
    ".hidden/x.tsx",
    ".hidden/.ts",
    ".hidden/soup-",
    ".hidden/ay",
    "src/.cache/soup-a.feature",
    "src/.cache/soup.feature",
    "src/.cache/salad.feature",
    "src/.cache/.soup-x.feature",
    "src/.cache/a.ts",
    "src/.cache/b.ts",
    "src/.cache/c.ts",
    "src/.cache/a.d.ts",
    "src/.cache/x.d.ts",
    "src/.cache/ab.c",
    "src/.cache/abab.c",
    "src/.cache/.c",
    "src/.cache/b.c",
    "src/.cache/c",
    "src/.cache/y",
    "src/.cache/z",
    "src/.cache/yy",
    "src/.cache/x.js",
    "src/.cache/x.tsx",
    "src/.cache/.ts",
    "src/.cache/soup-",
    "src/.cache/ay",
    "x/y/z",
    "x/a/z",
    "x/yy/z",
    "x//z",
    "src/y/b.ts",
    "src/z/c.ts",
    "a/bb.c",
];
const CASES: &[(&str, bool, bool, &str)] = &[
    (
        "**/!(soup-*).feature",
        false,
        false,
        "00111000000000000000001110000000000000000000111000000000000000000011100000000000000000001110000000000000000000111000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "**/!(soup-*).feature",
        true,
        false,
        "00111000000000000000001110000000000000000000111000000000000000000011100000000000000000001110000000000000000000111000000000000000000011100000000000000000001110000000000000000000000000",
    ),
    (
        "!(a|b).ts",
        false,
        false,
        "10000001010000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "!(a|b).ts",
        true,
        false,
        "10000001010000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "src/@(x|y)/*.ts",
        false,
        false,
        "00000000000000000000000000000000000000000000000000000000000000000000011111000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000100",
    ),
    (
        "src/@(x|y)/*.ts",
        true,
        false,
        "00000000000000000000000000000000000000000000000000000000000000000000011111000000000010000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000100",
    ),
    (
        "a/?(b).c",
        false,
        false,
        "00000000000000000000000000000000110000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "a/?(b).c",
        true,
        false,
        "00000000000000000000000000000000110000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "*(ab).c",
        false,
        false,
        "00000000001100000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "*(ab).c",
        true,
        false,
        "00000000001100000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "+(ab).c",
        false,
        false,
        "00000000001100000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "+(ab).c",
        true,
        false,
        "00000000001100000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "!(*.d).ts",
        false,
        false,
        "10000111000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "!(*.d).ts",
        true,
        false,
        "10000111000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "x/!(y)/z",
        false,
        false,
        "00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000101000",
    ),
    (
        "x/!(y)/z",
        true,
        false,
        "00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000101000",
    ),
    (
        "!(soup-*)",
        false,
        false,
        "10111111111111111110100000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "!(soup-*)",
        true,
        false,
        "10111111111111111110100000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "**/!(*.d).ts",
        false,
        false,
        "10000111000000000000000001110000000000001000000111000000000000100000011100000000000010000001110000000000001000000111000000000000100000000000000000000000000000000000000000000000000110",
    ),
    (
        "**/!(*.d).ts",
        true,
        false,
        "10000111000000000000000001110000000000001000000111000000000000100000011100000000000010000001110000000000001000000111000000000000100000011100000000000010000001110000000000001000000110",
    ),
    (
        "**/*.@(ts|tsx)",
        false,
        false,
        "10000111110000000010000001111100000000010000000111110000000001000000011111000000000100000001111100000000010000000111110000000001000000000000000000000000000000000000000000000000000110",
    ),
    (
        "**/*.@(ts|tsx)",
        true,
        false,
        "10000111110000000010000001111100000000011000000111110000000001100000011111000000000110000001111100000000011000000111110000000001100000011111000000000110000001111100000000011000000110",
    ),
    (
        "**/@(soup|salad).feature",
        false,
        false,
        "00110000000000000000001100000000000000000000110000000000000000000011000000000000000000001100000000000000000000110000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "**/@(soup|salad).feature",
        true,
        false,
        "00110000000000000000001100000000000000000000110000000000000000000011000000000000000000001100000000000000000000110000000000000000000011000000000000000000001100000000000000000000000000",
    ),
    (
        "features/!(soup*).feature",
        false,
        false,
        "00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000110000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "features/!(soup*).feature",
        true,
        false,
        "00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000110000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "**/?(soup-)a.feature",
        false,
        false,
        "01000000000000000000010000000000000000000001000000000000000000000100000000000000000000010000000000000000000001000000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "**/?(soup-)a.feature",
        true,
        false,
        "01000000000000000000010000000000000000000001000000000000000000000100000000000000000000010000000000000000000001000000000000000000000100000000000000000000010000000000000000000000000000",
    ),
    (
        "**/+(a|b).ts",
        false,
        false,
        "00000110000000000000000001100000000000000000000110000000000000000000011000000000000000000001100000000000000000000110000000000000000000000000000000000000000000000000000000000000000100",
    ),
    (
        "**/+(a|b).ts",
        true,
        false,
        "00000110000000000000000001100000000000000000000110000000000000000000011000000000000000000001100000000000000000000110000000000000000000011000000000000000000001100000000000000000000100",
    ),
    (
        "**/*(a|b).ts",
        false,
        false,
        "00000110000000000000000001100000000000001000000110000000000000100000011000000000000010000001100000000000001000000110000000000000100000000000000000000000000000000000000000000000000100",
    ),
    (
        "**/*(a|b).ts",
        true,
        false,
        "00000110000000000000000001100000000000001000000110000000000000100000011000000000000010000001100000000000001000000110000000000000100000011000000000000010000001100000000000001000000100",
    ),
    (
        "+(a|).ts",
        false,
        false,
        "00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "+(a|).ts",
        true,
        false,
        "00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "*(a|*).ts",
        false,
        false,
        "00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "*(a|*).ts",
        true,
        false,
        "00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "**/!(a).ts",
        false,
        false,
        "10000011010000000000000000110100000000001000000011010000000000100000001101000000000010000000110100000000001000000011010000000000100000000000000000000000000000000000000000000000000110",
    ),
    (
        "**/!(a).ts",
        true,
        false,
        "10000011010000000000000000110100000000001000000011010000000000100000001101000000000010000000110100000000001000000011010000000000100000001101000000000010000000110100000000001000000110",
    ),
    (
        "**/*.feature",
        false,
        false,
        "01110000000000000000011100000000000000000001110000000000000000000111000000000000000000011100000000000000000001110000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "**/*.feature",
        true,
        false,
        "01111000000000000000011110000000000000000001111000000000000000000111100000000000000000011110000000000000000001111000000000000000000111100000000000000000011110000000000000000000000000",
    ),
    (
        "src/**",
        false,
        false,
        "00000000000000000000000000000000000000000001110111111101111111011111011111110111111101100000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000110",
    ),
    (
        "src/**",
        true,
        false,
        "00000000000000000000000000000000000000000001111111111111111111111111111111111111111111100000000000000000000000000000000000000000000000000000000000000000011111111111111111111110000110",
    ),
    (
        "**/*.ts",
        false,
        false,
        "10000111110000000000000001111100000000000000000111110000000000000000011111000000000000000001111100000000000000000111110000000000000000000000000000000000000000000000000000000000000110",
    ),
    (
        "**/*.ts",
        true,
        false,
        "10000111110000000000000001111100000000001000000111110000000000100000011111000000000010000001111100000000001000000111110000000000100000011111000000000010000001111100000000001000000110",
    ),
    (
        "!**/*.ts",
        false,
        true,
        "01111000001111111111111110000011111111111111111000001111111111111111100000111111111111111110000011111111111111111000001111111111111111111111111111111111111111111111111111111111111001",
    ),
    (
        "!**/*.ts",
        true,
        true,
        "01111000001111111111111110000011111111110111111000001111111111011111100000111111111101111110000011111111110111111000001111111111011111100000111111111101111110000011111111110111111001",
    ),
    (
        "features/**/*.feature",
        false,
        false,
        "00000000000000000000000000000000000000000000000000000000000000000000000000000000000000011100000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "features/**/*.feature",
        true,
        false,
        "00000000000000000000000000000000000000000000000000000000000000000000000000000000000000011110000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "{src,a}/*.ts",
        false,
        false,
        "00000000000000000000000001111100000000000000000111110000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "{src,a}/*.ts",
        true,
        false,
        "00000000000000000000000001111100000000001000000111110000000000100000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "**/.*",
        false,
        false,
        "00001000000000000000000010000000100000001000001000000010000000100000100000001000000010000010000000100000001000001000000010000000100000000000000000000000000000000000000000000000000000",
    ),
    (
        "**/.*",
        true,
        false,
        "00001000000000000000000010000000100000001000001000000010000000100000100000001000000010000010000000100000001000001000000010000000100000100000001000000010000010000000100000001000000000",
    ),
    (
        "**/*.d.ts",
        false,
        false,
        "00000000110000000000000000001100000000000000000000110000000000000000000011000000000000000000001100000000000000000000110000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "**/*.d.ts",
        true,
        false,
        "00000000110000000000000000001100000000000000000000110000000000000000000011000000000000000000001100000000000000000000110000000000000000000011000000000000000000001100000000000000000000",
    ),
    (
        "src/*/[ab].ts",
        false,
        false,
        "00000000000000000000000000000000000000000000000000000000000000000000011000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000100",
    ),
    (
        "src/*/[ab].ts",
        true,
        false,
        "00000000000000000000000000000000000000000000000000000000000000000000011000000000000000000000000000000000000000000000000000000000000000000000000000000000000001100000000000000000000100",
    ),
    (
        "**/soup-?.feature",
        false,
        false,
        "01000000000000000000010000000000000000000001000000000000000000000100000000000000000000010000000000000000000001000000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "**/soup-?.feature",
        true,
        false,
        "01000000000000000000010000000000000000000001000000000000000000000100000000000000000000010000000000000000000001000000000000000000000100000000000000000000010000000000000000000000000000",
    ),
    // A star or a `?` that opens a brace option has no dot-file guard in picomatch (finding 4955);
    // the kernel's answers that differ are pinned in `picomatch_pool/decided.json` (finding 6075).
    (
        "**/{*.feature,x.js}",
        false,
        false,
        "01111000000000000100011110000000000000100001111000000000000010000111100000000000001000011110000000000000100001111000000000000010000000000000000000000000000000000000000000000000000000",
    ),
    (
        "**/{*.feature,x.js}",
        true,
        false,
        "01111000000000000100011110000000000000100001111000000000000010000111100000000000001000011110000000000000100001111000000000000010000111100000000000001000011110000000000000100000000000",
    ),
    (
        "src/{?c,*.ts}",
        false,
        false,
        "00000000000000000000000000000000000000000000000111110010000000100000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "src/{?c,*.ts}",
        true,
        false,
        "00000000000000000000000000000000000000000000000111110010000000100000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "{*.ts,y}",
        false,
        false,
        "10000111110000100000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "{*.ts,y}",
        true,
        false,
        "10000111110000100000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    ),
];

#[test]
fn globs_match_as_picomatch_does() {
    let compared: Vec<Compared> = CASES
        .iter()
        .map(|&(glob, dot, negatable, answers)| Compared::of(glob, dot, negatable, PATHS, answers))
        .collect();
    assert_known(&compared, "cases");
}

/// One glob of a pool as compared: its key in the lists beside the pools (`<glob> (dot <dot>)`) and
/// the paths the kernel answers otherwise than picomatch, each with picomatch's answer, in the
/// pool's order.
struct Compared {
    key: String,
    differ: Vec<(String, bool)>,
    /// Why the kernel declines the glob, where it does: only a glob of [`DECLINED`].
    declined: Option<String>,
}

/// The globs of the pools the kernel declines, each with the reason it names: none since the port
/// of picomatch reads a glob by UTF-16 unit, as JavaScript does (finding 6174: `x/[a/b]😀`, a
/// shape its own reader hands to the port, was declined).
const DECLINED: &[(&str, &str)] = &[];

impl Compared {
    /// `glob` with `dot` (a leading `!` negating when `negatable`) against `paths`, whose picomatch
    /// answers are `answers` (`1` matches).
    fn of(glob: &str, dot: bool, negatable: bool, paths: &[&str], answers: &str) -> Compared {
        let key = format!("{glob} (dot {dot})");
        let compiled = if negatable {
            eess_kernel::glob::Glob::negatable(glob, dot)
        } else {
            eess_kernel::glob::Glob::new(glob, dot)
        };
        let g = match compiled {
            Ok(g) => g,
            Err(error) => {
                let reason = DECLINED
                    .iter()
                    .find(|(declined, _)| *declined == glob)
                    .map(|(_, reason)| format!("glob {glob}: {reason}"));
                assert_eq!(
                    Some(&error),
                    reason.as_ref(),
                    "every glob of these cases compiles but those DECLINED lists"
                );
                return Compared {
                    key,
                    differ: Vec::new(),
                    declined: Some(error),
                };
            }
        };
        let differ = paths
            .iter()
            .zip(answers.chars())
            .map(|(path, answer)| (*path, answer == '1'))
            .filter(|(path, picomatch)| g.is_match(path) != *picomatch)
            .map(|(path, picomatch)| (path.to_string(), picomatch))
            .collect();
        Compared {
            key,
            differ,
            declined: None,
        }
    }

    /// Each difference as a line: `<glob> (dot <dot>) on <path>: picomatch <answer>`.
    fn lines(&self) -> impl Iterator<Item = String> + '_ {
        self.differ
            .iter()
            .map(|(path, picomatch)| format!("{} on {path}: picomatch {picomatch}", self.key))
    }

    /// The kernel's answer as compared and pinned: each path it answers otherwise than picomatch,
    /// with its own answer (`true`: matches), in the pool's order.
    fn native(&self) -> serde_json::Value {
        serde_json::Value::Object(
            self.differ
                .iter()
                .map(|(path, picomatch)| (path.clone(), serde_json::Value::Bool(!picomatch)))
                .collect(),
        )
    }
}

/// The differences from picomatch's recorded answers listed as limits in
/// `picomatch_pool/known-differences.json` for `pool`: per glob (`<glob> (dot <dot>)`), its paths.
#[expect(
    clippy::expect_used,
    reason = "a test helper: a list it cannot read stops the test"
)]
fn known_differences(
    pool: &str,
) -> std::collections::BTreeMap<String, std::collections::BTreeSet<String>> {
    let doc: serde_json::Value =
        serde_json::from_str(include_str!("picomatch_pool/known-differences.json"))
            .expect("the known differences");
    let mut known = std::collections::BTreeMap::new();
    for (glob, entry) in doc["pools"][pool].as_object().into_iter().flatten() {
        assert!(
            entry["cause"]
                .as_str()
                .is_some_and(|c| c.contains("finding")),
            "{glob}: a known difference names its cause and its record"
        );
        let paths = entry["paths"].as_array().expect("paths");
        known.insert(
            glob.clone(),
            paths
                .iter()
                .map(|p| p.as_str().expect("a path").to_string())
                .collect(),
        );
    }
    known
}

/// The comparisons of `pool` against the lists beside the pools. A glob the kernel answers otherwise
/// on purpose is pinned in `picomatch_pool/decided.json` (section `pools.<pool>`, finding 6127):
/// its answer ([`Compared::native`]) is compared with the pinned one, paths in order
/// (`replay/decided.rs`), and a change fails naming the record that decided it. A glob listed in
/// `known-differences.json` differs on exactly the paths listed; any other glob on none. A listed
/// or pinned glob that no longer differs fails too.
fn assert_known(compared: &[Compared], pool: &str) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/picomatch_pool");
    let mut known = known_differences(pool);
    let mut used = known::KnownUse::new(
        &format!("picomatch_pool/known-differences.json pools {pool}"),
        known.keys().cloned().collect::<Vec<_>>(),
        &dir,
        &["pools", pool],
    );
    let mut unlisted = Vec::new();
    for c in compared {
        used.saw(&c.key, Ok(!c.differ.is_empty()), &|| c.native());
        if used.is_decided(&c.key) {
            continue;
        }
        let mut listed = known.get_mut(&c.key);
        for (line, (path, _)) in c.lines().zip(&c.differ) {
            if !listed.as_mut().is_some_and(|paths| paths.remove(path)) {
                unlisted.push(line);
            }
        }
    }
    used.check(true);
    assert!(
        unlisted.is_empty(),
        "{} differ from picomatch:\n{}",
        unlisted.len(),
        unlisted.join("\n")
    );
    let stale: Vec<String> = known
        .iter()
        .flat_map(|(key, paths)| paths.iter().map(move |path| format!("{key} on {path}")))
        .collect();
    assert!(
        stale.is_empty(),
        "listed in known-differences.json and answered as picomatch does now:\n{}",
        stale.join("\n")
    );
}

/// Every glob of a recorded pool (`picomatch_pool/record.mjs`) against every path of it, with and
/// without dot files, as compared.
#[expect(
    clippy::expect_used,
    reason = "a test helper: a pool it cannot read stops the test"
)]
fn compared_in(pool: &str) -> Vec<Compared> {
    let doc: serde_json::Value = serde_json::from_str(pool).expect("the recorded answers");
    assert_eq!(doc["schema"], "eess-picomatch-answers/1");
    assert_eq!(doc["picomatch"], "4.0.4");
    let paths: Vec<&str> = doc["paths"]
        .as_array()
        .expect("paths")
        .iter()
        .map(|p| p.as_str().expect("a path"))
        .collect();
    let cases = doc["cases"].as_array().expect("cases");
    assert!(cases.len() >= 60, "the pool holds {} cases", cases.len());
    cases
        .iter()
        .map(|case| {
            let glob = case["glob"].as_str().expect("glob");
            let dot = case["dot"].as_bool().expect("dot");
            let answers = case["answers"].as_str().expect("answers");
            assert_eq!(answers.len(), paths.len(), "{glob}: one answer per path");
            Compared::of(glob, dot, case["negatable"] == true, &paths, answers)
        })
        .collect()
}

/// The lines where the kernel's glob and picomatch differ, of every glob of a recorded pool.
fn differences_in(pool: &str) -> Vec<String> {
    compared_in(pool).iter().flat_map(Compared::lines).collect()
}

/// The shapes of a trailing `/**` (after a star, a `?`, a class, a brace, an extglob, a globstar;
/// the full globs `matching()` builds), with picomatch's answers recorded by
/// `picomatch_pool/record.mjs` (finding 2900: `x/*/**` matched `x/b` here, not in picomatch).
#[test]
fn a_trailing_globstar_matches_as_picomatch_does() {
    let wrong = differences_in(include_str!("picomatch_pool/trailing-globstar.json"));
    assert!(
        wrong.is_empty(),
        "{} differ from picomatch:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// A globstar inside a brace (finding 3201), a `*` segment that is not the glob's last against
/// absolute paths and empty segments (finding 3200), a leading `./` (finding 1004) and a path
/// written exactly as its glob, with picomatch's answers recorded by `picomatch_pool/record.mjs`.
#[test]
fn braces_stars_and_a_leading_dot_slash_match_as_picomatch_does() {
    let wrong = differences_in(include_str!("picomatch_pool/shapes.json"));
    assert!(
        wrong.is_empty(),
        "{} differ from picomatch:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// The shapes the mutation run found no test telling apart (finding 4803): a `}` before any `{`,
/// nested braces, a globstar in a brace with no comma, an extglob left open, classes, an escaped `|`
/// and nested extglobs inside one, a `+(…)` read as text, `!(…)` before an extension, a backslash
/// that ends a segment or escapes a star, and a leading `!` through `Glob::negatable`, with
/// picomatch's answers recorded by `picomatch_pool/record.mjs`.
#[test]
fn the_shapes_mutation_testing_found_unpinned_match_as_picomatch_does() {
    let compared = compared_in(include_str!("picomatch_pool/mutants.json"));
    assert_known(&compared, "mutants.json");
    for (glob, _) in DECLINED {
        for dot in [false, true] {
            let key = format!("{glob} (dot {dot})");
            assert!(
                compared
                    .iter()
                    .any(|c| c.key == key && c.declined.is_some()),
                "{key} is listed as declined and answers"
            );
        }
    }
}

/// An extglob holding '/' spans segments, which this reader's own translation does not read: it
/// must never match it literally (it used to say `a/salad.feature` does not match
/// `!(**/soup-*.feature)`; picomatch says it does). It was refused; since finding 5595 it is read
/// with picomatch's own regex, and answers as picomatch does.
#[test]
fn an_extglob_across_segments_matches_as_picomatch_does() {
    let glob =
        eess_kernel::glob::Glob::new("!(**/soup-*.feature)", false).expect("the glob compiles");
    assert!(glob.is_match("a/salad.feature"));
    assert!(!glob.is_match("a/soup-x.feature"));
}

/// The regex source the kernel's port of picomatch writes (`eess_kernel::picomatch::make_re`), and
/// whether it compiles, against picomatch's own for every glob of `picomatch_pool/sources.json`
/// (recorded by `picomatch_pool/record-sources.mjs`, the globs chosen to reach each line of the
/// port, finding 5954): character for character (UTF-16 unit for unit: the port carries each half
/// of a character outside the BMP as its stand-in, finding 6174), a glob picomatch throws on
/// refused.
#[test]
fn the_port_writes_picomatchs_source_for_the_recorded_globs() {
    let doc: serde_json::Value =
        serde_json::from_str(include_str!("picomatch_pool/sources.json")).expect("the pool");
    assert_eq!(doc["schema"], "eess-picomatch-sources/1");
    assert_eq!(doc["picomatch"], "4.0.4");
    let cases = doc["cases"].as_array().expect("cases");
    assert!(cases.len() >= 100, "the pool holds {} cases", cases.len());
    let (mut same, mut wrong) = (0, Vec::new());
    for case in cases {
        let glob = match case["repeat"].as_array() {
            Some(r) => r[0]
                .as_str()
                .expect("text")
                .repeat(usize::try_from(r[1].as_u64().expect("times")).expect("a count")),
            None => case["glob"].as_str().expect("glob").to_string(),
        };
        let dot = case["dot"].as_bool().expect("dot");
        let port = eess_kernel::picomatch::make_re(&glob, dot);
        let named = glob.chars().take(40).collect::<String>();
        match (case["source"].as_str(), port) {
            (Some(source), Ok(mine)) => {
                let compiles = eess_kernel::picomatch::compile(&mine).is_some();
                let units = eess_kernel::carried::units(&mine);
                if units == source.encode_utf16().collect::<Vec<_>>()
                    && Some(compiles) == case["compiles"].as_bool()
                {
                    same += 1;
                } else {
                    wrong.push(format!(
                        "{named:?} (dot {dot}): picomatch {source:?} {}, port {mine:?} {compiles}",
                        case["compiles"]
                    ));
                }
            }
            (None, Err(_)) if case["threw"].is_string() => same += 1,
            (_, port) => wrong.push(format!(
                "{named:?} (dot {dot}): picomatch {}, port {port:?}",
                case["source"]
                    .as_str()
                    .map_or(&case["threw"], |_| &case["source"])
            )),
        }
    }
    assert!(
        wrong.is_empty(),
        "{} differ from picomatch ({same} the same):\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
