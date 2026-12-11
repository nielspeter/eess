// Records picomatch's answers for the glob shapes `glob_picomatch.rs` reads from
// `trailing-globstar.json`, `shapes.json` and `mutants.json`: each glob, with and without `dot`, against every path
// of its pool. The answers come from eess's own picomatch (the copy eess-main resolves), never from
// a hand.
//   node record.mjs [<eess root>]      (default: the repository's eess-main/)
import { createRequire } from 'node:module'
import { writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))
const eess = resolve(process.argv[2] ?? join(here, '../../../../../native/eess-stock'))
const require = createRequire(join(eess, 'package.json'))
const picomatch = require('picomatch')
const version = require('picomatch/package.json').version

// A trailing `/**` after each kind of last token in the segment before it (picomatch makes the
// separator optional unless that token is a star), the full globs `matching()` builds (glob +
// `*/**`), and a `/**` that does not end the glob.
const globs = [
  'x/**',
  'x/*/**',
  'x/***/**',
  'x/b*/**',
  'x/b**/**',
  'x/*b/**',
  'x/b*c/**',
  'x/*/*/**',
  'x/**/**',
  'x/**/**/**',
  '*/**',
  '**/*/**',
  '**/x/***/**',
  '**/x/*/**',
  'x/?/**',
  'x/b?/**',
  'x/*?/**',
  'x/[bc]/**',
  'x/[bc]*/**',
  'x/[*]/**',
  'x/b\\*/**',
  'x/{b,c}/**',
  'x/{b,c}*/**',
  'x/{b,c*}/**',
  'x/{b*,c}/**',
  'x/*{b,c}/**',
  'x/@(b|c)/**',
  'x/@(b|c)*/**',
  'x/*(b)/**',
  'x/!(b)/**',
  'x/*/**/*.ts',
  'x/*/**/c',
  'x/*/b/**',
  '**/src/***/**',
  '**/domain/***/**',
  '**/src/**/**',
  '**/src/feature-**/**',
  '**/src/feature-*/**',
  '**/packages/*/src/**/**',
  '/r/x/***/**',
]

const paths = [
  'x',
  'x/b',
  'x/bc',
  'x/cd',
  'x/b*',
  'x/*',
  'x/b/',
  'x/b/c',
  'x/bc/d',
  'x/cd/e',
  'x/b/c/d',
  'x/b/c/d.ts',
  'x/b/c.ts',
  'x/b/b/c',
  'x/b/.c',
  'x/.b',
  'x/.b/c',
  'x/b/.c/d',
  'y/b',
  'y/b/c',
  'a/x/b',
  'a/x/b/c',
  '/r/x/b',
  '/r/x/b/c',
  '/r/x/b/c/d.ts',
  '.h/x/b/c',
  'src/a.ts',
  'src/domain/b.ts',
  'src/domain/c/d.ts',
  '/r/app/src/a.ts',
  '/r/app/src/domain/b.ts',
  '/r/app/src/domain/c/d.ts',
  '/r/app/.dot/src/domain/b.ts',
  'src/feature-x.ts',
  'src/feature-x/a.ts',
  'src/feature-x/y/a.ts',
  'packages/p/src/a.ts',
  'packages/p/src/d/a.ts',
]

// The second pool (`shapes.json`): a globstar inside a brace (finding 3201), a `*` segment that is
// not the glob's last, against absolute paths and empty segments (finding 3200), a leading `./`
// (finding 1004), a path written exactly as the glob (picomatch's `input === glob`), and a path
// that ends in a separator.
const shapeGlobs = [
  // 3201: `**` inside `{…}`, after `{`, `,` or a `/`
  'a/{b/**,c}',
  '{src,lib}/**',
  'a/{**/x,y}/z',
  '{**/a,b}/c',
  'a/{b,**}',
  'a/{**,b}/c',
  '{a,b}/**/c',
  'a/{b/**/c,d}',
  '{**,x}',
  'a/{b,c}/**/*.ts',
  '**/{a,b}/**',
  'x/{*/**,y}',
  '{a/**,b}/c',
  'a/{b/**}',
  'a/{**x,y}',
  // 3200: a `*` segment followed by more of the glob
  '*/**',
  '*/a.ts',
  '*/src/**',
  'x/*/c',
  '*/*',
  '*',
  'x/*',
  '*/x/*',
  '**/*/a.ts',
  'x/*/**',
  '*/b',
  // 1004: a leading `./`
  './guides/**',
  './a.ts',
  './**',
  './*',
  './{a,b}/**',
  '././a.ts',
  './/a.ts',
  // where picomatch lets a separator end the text: after a star or a class only
  'x/b',
  'x/*.ts',
  'x/[ab]',
  'x/{a,b*}',
  'x/b*',
  'x/@(b)',
  'x/?',
  'x/**',
  'x/a**',
  'x/***',
  'x/b\\*',
]

const shapePaths = [
  'a',
  'b',
  'a/b',
  'a/c',
  'a/z',
  'a/b/',
  'a/b/c',
  'a/b/x',
  'a/b/x/y',
  'a/b/c/d.ts',
  'a/x/z',
  'a/y/z',
  'a/b/x/z',
  'a/b/c/x/z',
  'a//x/z',
  'a/.q/x/z',
  'a/b/.c',
  'a/.b',
  'a/a/c',
  'b/c',
  'x/a/c',
  'a//c',
  'a/x/b/c',
  'a/c/e.ts',
  'a/xx',
  'x',
  'x/y',
  'x/z',
  'x/b/c',
  'x//c',
  'x//',
  'x/.y',
  'x/..',
  'x/a/b',
  '/a.ts',
  'a.ts',
  '/src/a.ts',
  'src/a.ts',
  'src',
  'lib/a.ts',
  '/r',
  'r',
  '//a',
  '//a/b',
  '/b',
  '/x/y',
  'guides',
  'guides/a.md',
  'guides/x/b.md',
  './guides/a.md',
  './a.ts',
  './/a.ts',
  '././a.ts',
  './x',
  '*',
  '*/*',
  'x/*',
  '{**,x}',
  'a/{b/**,c}',
  'x/b/',
  'x/a.ts/',
  'x/a/',
  'x/ab/',
]

// The third pool (`mutants.json`): the shapes the mutation run found unpinned (finding 4803): a `}`
// before any `{`, nested braces, a globstar in a brace with no comma, an extglob left open, classes,
// escaped `|` and nested extglobs inside one, a `+(…)` read as text, `!(…)` before an extension, a
// backslash that ends a segment or escapes a star, and a leading `!` (a case of it says `negatable`:
// the Gherkin and cross-dialect loaders' `Glob::negatable`; picomatch negates by itself). Then a star
// or a `?` that opens a brace option, which picomatch does not guard against a dot file (finding
// 4955); an extglob left open before plain text, and a glob ending in one backslash, inside
// picomatch's fast branch and outside it (finding 4956). Then the shapes the kernel's own
// translation refuses, which it reads with picomatch's regex since finding 5595: an extglob across
// segments, an extglob left open before more glob syntax, a brace option of stars alone after a
// globstar, runs of three or more backslashes, a class left open, a quantified word boundary
// (JavaScript does not compile it). A glob picomatch never returns on (four or more backslashes
// ending it outside its fast branch) is refused, pinned by `glob.rs`'s unit tests, not here.
const mutantGlobs = [
  'x}/{a,b}',
  'x/{a,{b,c}}',
  '{{a,b},c}',
  'x/{a,{b,c}d}',
  'a/{b,{c,d}/e}',
  '{a,b}/{c,d}',
  '{**/a}/x,y',
  '!(a',
  'x/!(a',
  '@([)]|b)',
  '@([ab]|c)',
  'x/*([ab])',
  '[ab]/@(c|[de])',
  '@(a\\|b)',
  'x/@(a|b\\)c)',
  '+([||])',
  '@(a|@(b|c))',
  '+(a|)*',
  '?(a|b).ts',
  '*(a|b)c',
  '!(*a).',
  '!(*a).ts',
  '!(a|b)',
  'x/!(b)',
  'x\\/y',
  'x\\/*',
  'x/@(a)\\/b',
  'x/b\\*',
  'x/b\\\\*',
  '!a',
  '!!a',
  '!x/*.ts',
  '!*.ts',
  '!(a)',
  '{a,b},**/x',
  'x/{*a,b}',
  '@(@(a)|b)',
  '+(?)',
  '*(*)',
  '+(*).ts',
  'x/[a*]',
  'x/[?b]',
  '?a',
  'x/?b',
  'x/a]',
  'x/?(a)',
  '{*a,b}',
  'x/{?a,b}',
  'x/{*,b}',
  '{***,b}',
  '{**a,b}',
  'x/{a,{*b,c}}',
  '**/{*.spec,*.test}.ts',
  '**/*.spec.ts',
  'x/{*a,b}.ts',
  '@(a',
  '?(a',
  '*(a',
  '+(a',
  'x/@(a.ts',
  'x/b?(a/c',
  '**/!(a',
  '**/@(a',
  'x\\',
  'a.b\\',
  'x/b\\',
  '*\\',
  '{a,b}\\',
  '**/x\\',
  '!x\\',
  'x\\\\',
  // 5595 (appended: the answers above keep their places)
  '@(a/b|c)/*.md',
  '!(**/soup-*.feature)',
  '!(**/x)',
  '**/+(a/b|c)/*.md',
  '@(a/**|c)/*.md',
  '*(a/|b)c',
  '?(a/b)/c',
  'x/!(a/b)',
  '!@(a/b|c)/*.md',
  'docs/@(a/b|c)/**',
  '@(a|b',
  'x/?(a*',
  '!(a.{b,c}',
  '*(a|b',
  '+(a*',
  '**/{*,b}',
  'x/**/{b,***}.ts',
  '**/{***,b}',
  'x/**/{*,b}*',
  'x\\\\\\',
  'a\\\\\\\\b',
  'x/a\\\\\\',
  '{a,b}\\\\\\',
  'x/[ab',
  '@([ab',
  'x/@(a|[b)',
  '(\\b+',
  // 6160 (appended): the shapes the glob family's mutation run found unpinned. A glob holding a
  // character outside the BMP, which the kernel's own reader reads and the port refuses: a reader
  // that hands its extglob, its class with `)` in an extglob or its class across a `/` to the port
  // refuses the glob. A `./` before a glob of picomatch's fast branch that ends in one backslash.
  // Classes opened with `]` and holding a `/`, read otherwise than picomatch (finding 6161).
  './x\\',
  'x/@(a|b)\u{1F600}.md',
  'x/@([)]|b)\u{1F600}',
  'x/[a/b]\u{1F600}',
  '*/[a/b]',
  '*/[]',
  '*/[]a]',
  '*/[ab]',
  // 6161 and 6162 (appended): one glob of each shape the kernel's own reader read otherwise than
  // picomatch, which it now hands to the port: a `|` or a parenthesis outside an extglob, a `?` or
  // a `+` after an extglob, a `*(` left open, an extglob inside another or holding a brace, a class
  // opening with `]` or `^` or holding a backslash, an escaped brace, a run of stars opening the
  // glob or against a brace or beside an extglob, a globstar after an empty segment or after
  // another, a segment opening with `.*`, an escaped backslash in the fast branch. Then a `?`, a
  // star and a class against paths outside the BMP, which JavaScript reads by UTF-16 unit, and the
  // reader's own globs holding such a character.
  '*|x',
  'x/b|',
  '(|b)',
  '(!?)',
  '?(?',
  '@(a)?',
  '@(a)+',
  '*(a)?',
  '*()?',
  '*(',
  'a*(',
  '@(a|!(b))',
  '!({a,b}|b)',
  '[]]',
  '[^a]',
  '[\\]a]',
  '\\{a,b}',
  '**.md',
  './**.md',
  'x/**{a,b}',
  '*(**)',
  'x/**@(a)*',
  '/**/x',
  '**/**',
  '.*',
  'x/.*',
  'a\\\\.b',
  '?',
  '??',
  'x/?',
  '*',
  'x/*',
  '[a]?',
  '?\u{1F600}',
  '*\u{1F600}',
  '\u{1F600}?',
  'x/@(a|\u{1F600})',
  // and a `+` after a class or a brace, a run of `$` in the fast branch, a brace left open or with
  // an empty option, a brace's globstar beside text, three stars beside text, an extglob left open
  // after a backslash, a star before an extglob that may match nothing, a segment of only one, a
  // segment of `.*` (picomatch's fast paths `.*` and `**/.*` read it otherwise than its parse) or
  // opening with `\.*`, and a glob led by `!` (no fast path): two of them, or a `!(` left open.
  '[a]+',
  '{a,b}+',
  '$$',
  '{a,b*',
  '{,a}',
  'b{**,b}',
  'x/***..',
  '**/\\\\@(',
  '**/*!(a)',
  '**/*?(a|b)',
  'x/**/?(a|b)',
  'x/\\.*',
  '.*',
  '**/.*',
  'x/.*',
  '!**/.*',
  '!!*',
  '!x/!(',
  // 6177 and 6178 (appended): one glob of each family a full sweep of picomatch's syntax found the
  // reader reading otherwise, which it now hands to the port: a brace range, the reader's
  // private-use markers, an escaped letter (a regex escape, an escaped lone surrogate among them),
  // a double quote, a NUL, a `.` before a `*` in a brace or an extglob, a last segment after a
  // globstar that may match nothing, a star before an extglob, a `!` after `./`, an extglob inside
  // a brace (appended last). Texts holding a
  // line break are left out: they widen the decided answers of a brace option opening with a star
  // (`**/{*,b}` on `\na`, finding 6075); `glob.rs`' unit test holds them.
  '{a..c}',
  'x/{a..c}',
  'x/{1..3}.md',
  'x/{c..a}',
  '{a,b..c}',
  '\u{E000}/',
  '/\u{E000}',
  'x/*\\uDE00',
  'x/\\D',
  'x/\\d',
  'x/**/\\b',
  '"a"',
  'x/"*"',
  'a\0',
  '@(a.*)',
  '{a.*,b}',
  'x/**/!(a)',
  'x/**/@(a|*)',
  'x/**/***',
  '**/*@(|a)',
  './!a',
  '*?',
  'x/*?',
  '@(a|*)',
  '*.md',
  '!*?',
  '{!(a),b}',
  'x/{a,+(b)}',
]

const mutantPaths = [
  ...new Set([
    'x}/a', 'x}/b', 'x}/{a,b}', 'x/a', 'x/b', 'x/c', 'x/bd', 'x/cd', 'x/a,b', 'x/{a,{b,c}}',
    'a', 'b', 'c', 'd', '{a,b}', '{b,c}', 'a/c', 'a/d', 'b/c', 'b/d', 'a/b', 'a/c/e', 'a/d/e', 'a/e',
    '{q/a}/x,y', '{**/a}/x,y', 'q/a/x', '@(a', '(a', 'a(', '[)]', ')', '[', ']', '|', '||', 'a|b',
    'a\\|b', 'a\\', 'ab', 'ac', 'abc', 'bc', 'aac', 'a/c', 'b/e', 'x/aa', 'x/ab', 'x/c', 'x/a)c',
    'x/b)c', 'x/bc', '+(a|)', '+(a|)b', '+(a|)|)b', '!(*a).', 'ab.', 'xa.', 'ba.', 'ab.ts', 'a.ts',
    'b.ts', 'c.ts', '.ts', 'x\\', 'x', 'x/b*', 'x/b*/', 'x/b\\*', 'x/b\\\\*', 'x/bz', 'x/bz/',
    '!a', '!!a', 'x/a.ts', 'x/b.js', '.a', 'x/.b', '!(a', 'x/!(a', 'x/y', 'x/z', 'x\\/y', 'x/a/b',
    'a,q/r/x', 'a,q/x', 'a,/x', 'x/ya', 'ya', 'q', 'qa', 'x/*', 'x/?', 'x/a*]', '+(?)', '*(*)',
    'ab.ts', 'x/q', 'ba', 'x/a]', 'x/a]/', 'x/',
    // 4955 and 4956 (appended: the answers above keep their places)
    '.xa', 'x/.xa', 'x/.', 'x/..', '.', '..', 'x/.a.ts', 'x/.ba', '.b', 'x/.bb', 'src/.x.spec.ts',
    'src/x.spec.ts', 'src/.x.test.ts', '.x.spec.ts', 'src/a/.y.spec.ts', 'src/.d/x.spec.ts', ':a',
    '(:a', '(a.ts', ':a.ts', 'x/(a.ts', 'x/@(a.ts', 'x/b(:a/c', 'x/b:a/c', 'x/b(a/c', 'y/!(a',
    'y/(a', 'y/@(a', '!x\\', 'x/b\\', 'a.b\\', 'a.b', 'a\\', 'b\\', 'za\\', 'y/x\\',
    'y/x', 'x\\\\', '\\',
    // 5595
    'a/b/x.md', 'c/y.md', 'a/y.md', 'a/b/c/y.md', 'q/a/b/x.md', 'q/c/y.md', 'a/b/.x.md', '.a/b/x.md',
    'a/salad.feature', 'a/soup-x.feature', 'soup-x.feature', 'a/b/soup-x.feature', 'x/x', 'y/x/x',
    'a/c/c', 'a/b/c', 'a/bc', 'bbc', 'a/b/a/b', 'x/a/b', 'x/a/c', 'x/c/d', 'docs/a/b/x', 'docs/c',
    'docs/c/x.md', 'docs/a/x', '(a|b', '(a|bx', 'x/(:a', 'x/:ab', 'x/(:ab', 'x/(a', 'x/b.ts',
    'x/.b.ts', 'x/y/b.ts', 'x/b.ts.ts', 'x/y/z', '.ab', 'x/y/.ab', 'x/[ab', '([ab', '[ab',
    'x/@(a|[b)', 'x/a|[b', 'x\\\\\\', 'a\\b', 'a\\\\b', 'x/a\\\\\\', 'x/a\\', 'a\\\\\\',
    '(\\b+', '(b', '!(a.{b,c}', '(a.b', '(:a|b', '+(a*', '(a*', '(a|b', 'a/b/c/d.md',
    // 6160
    'x/a\u{1F600}.md', 'x/b\u{1F600}.md', 'x/c\u{1F600}.md', 'x/)\u{1F600}', 'x/b\u{1F600}',
    'x/a\u{1F600}', 'x/[a/b]\u{1F600}', 'y/[a/b]', 'y/[]', 'x/[]', 'y/]a', 'y/a', 'y/]', 'y/[]a]',
    'y/[ab]',
    // 6161 and 6162
    '\u{1F600}', 'a\u{1F600}', '\u{1F600}a', '\u{1F600}\u{1F600}', 'x/\u{1F600}', 'x/a\u{1F600}',
    '[\u{1F600}', 'a.md', 'x/y/a.md', '/x', '/a/x', '//x', '!b', '[]]', 'a\\.b', 'x/{a,b}',
    'a-', 'aa', 'x/ab', 'b)', '$', '{a,b', 'b/a', 'ba/c',
    // 6177 and 6178
    'x/2.md', 'x/{a..c}', '{a..c}', '\u{E000}', 'x/1', 'x/\u{1F600}', '"a"', 'x/"*"',
    'a\0', 'a.', 'x/a.', 'a.b', '!',
  ]),
]

function answersFor(globList, pathList, negations = false) {
  const cases = []
  for (const glob of globList) {
    for (const dot of [false, true]) {
      const isMatch = picomatch(glob, { dot })
      const negatable = negations && glob.startsWith('!') && !glob.startsWith('!(')
      cases.push({
        glob,
        dot,
        ...(negatable ? { negatable } : {}),
        answers: pathList.map((p) => (isMatch(p) ? '1' : '0')).join(''),
      })
    }
  }
  return cases
}

for (const [file, globList, pathList, negations] of [
  ['trailing-globstar.json', globs, paths],
  ['shapes.json', shapeGlobs, shapePaths],
  ['mutants.json', mutantGlobs, mutantPaths, true],
]) {
  const cases = answersFor(globList, pathList, negations)
  const out = join(here, file)
  writeFileSync(
    out,
    JSON.stringify(
      {
        schema: 'eess-picomatch-answers/1',
        recordedBy: 'crates/eess-kernel-native/tests/picomatch_pool/record.mjs',
        picomatch: version,
        paths: pathList,
        cases,
      },
      null,
      1,
    ) + '\n',
  )
  console.log(`${cases.length} cases x ${pathList.length} paths from picomatch ${version} -> ${out}`)
}
