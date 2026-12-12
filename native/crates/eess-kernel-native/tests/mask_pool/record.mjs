// Records eess's answers for the texts `mask.rs`'s tests read from `answers.json`: each text through
// `maskNonCommentSpans`, `maskMarkdownCodeSpans` and `maskEverything` (packages/core's
// mask-non-comment.ts, as eess-main builds it). eess's tests call these through the waiver reader
// only, so no recorded kernel case pins them; the texts are the shapes the mutation run found
// unpinned (finding 4803): division against a regex literal, block comments, escapes, unterminated
// strings, templates and regexes, characters of two and four bytes. The answers come from eess,
// never from a hand. Not here: a string the text ends inside, right after a backslash (`'a\`):
// eess's mask of it is a character longer than the text (its `j += 2` runs past the end and
// `blank` pads it), native's is as long as the text: a difference, not an answer to pin.
//   node record.mjs [<eess root>]      (default: the repository's eess-main/)
import { writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))
const eess = resolve(process.argv[2] ?? join(here, '../../../../../native/eess-stock'))
const mask = await import(pathToFileURL(join(eess, 'packages/core/dist/mask-non-comment.js')).href)
const version = (await import(pathToFileURL(join(eess, 'packages/core/package.json')).href, { with: { type: 'json' } })).default.version

const code = [
  'x = a / b / c // eess-exclude r\n',
  'f( /re/ , 1) // c\n',
  '/re/.test(x) // c',
  '/ x /',
  'a = b\n  / c / d\n',
  'x = (a) / 2 / y\n',
  'x = arr] / 2 / y\n',
  '_ / 2 / $ / 3 / Z / 9',
  'x\t/ 2 /y\n',
  'x\r\n/ y/ // c',
  'return /x/ // c',
  '= /x/ // c',
  '/* block */ x // c\n',
  '/*/ x */ y // c',
  'y = 1 /* a */ z /* b */ w',
  'aaaaaaaaaa/* x */ y */ z',
  '/* unterminated\n// eess\n',
  "'a\\'b' // c",
  "'a' 'b' x // c",
  '"q" "r\\"s" // c',
  "'abc\n// eess-exclude r\n",
  '"abc\n// eess-exclude r\n',
  '`a\n// x\nb` // c',
  '`a\\`b` // c',
  'x = /re/ y // c',
  'x = /a\\/b/ // c',
  'x = /[/]/ // c',
  'x = /a[b/]c/ d // e',
  'x = /abc\n// c',
  'x = /abc',
  'x = /a\\',
  "x = 'a' + \"b\" + `c` // d",
  "'é' x 'ü\\é' // c",
  "'\\é",
  "'😀' // c",
  '/* 😀 é */ x',
  '/\\😀/ // c',
  'a // c \'quoted\' \n \'str\' // d',
  '',
  '//',
  '/',
]

const markdown = [
  'a `b` c\n',
  'a `b` c `` d ` e `` f\n',
  'x `y\n```\n// in fence\n```\nz\n',
  '~~~~\na\n~~~\nb\n~~~~\nc\n',
  '    indented\n\ttabbed\nplain `x` and `unclosed\n',
  '  ```ts\ncode\n  ```\nafter ``` `a` ```\n',
  '``` x ``` y ` z `\n``\n',
]

const everything = ['a\nbé😀\r\n', '', 'plain']

const answers = (fn, texts) => texts.map((text) => ({ text, masked: fn(text) }))
const out = join(here, 'answers.json')
writeFileSync(
  out,
  JSON.stringify(
    {
      schema: 'eess-mask-answers/1',
      recordedBy: 'crates/eess-kernel-native/tests/mask_pool/record.mjs',
      eessCore: version,
      maskNonCommentSpans: answers(mask.maskNonCommentSpans, code),
      maskMarkdownCodeSpans: answers(mask.maskMarkdownCodeSpans, markdown),
      maskEverything: answers(mask.maskEverything, everything),
    },
    null,
    1,
  ) + '\n',
)
console.log(`${code.length + markdown.length + everything.length} texts from eess core ${version} -> ${out}`)
