// Records Node's `JSON.parse` over a pool of texts, most of them not JSON, for `json_parse.rs`: each
// text and what `JSON.parse` answered (`{"ok": true, "value"}`, or the `SyntaxError`'s message). The
// answers are Node's (findings 5292, 5322, 5341: eess reads a baseline with `JSON.parse` and lets its
// error through), never a hand's.
//   node record.mjs        (writes answers.json beside this file; the Node that runs it is named)
import { writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))

// Shapes named one by one: each way V8's parser stops, the sources it names whole, the three
// lengths of quoted context, line breaks before a stop, and characters past Latin-1 and the BMP.
const long = 'abcdefghijklmnopqrstuvwxyz'
const shapes = [
  '', ' ', '\n', '{', '[', '{"a"', '{"a":', '{"a":1', '[1', '[1,', '[1,]', '{"a":1,}', '{a:1}', "{'a':1}",
  '{"a" 1}', '{"a"}', '{"a",1}', '{,}', '[,]', '[1 2]', '{"a":1 "b":2}', '}', ']', ':', ',',
  't', 'tr', 'tru', 'trux', 'tRue', 'f', 'fals', 'falsy', 'n', 'nul', 'nulL', 'nulll', 'true false',
  '-', '-x', '--1', '01', '-01', '00', '1.', '1.e5', '.5', '1e', '1e+', '1E-x', '1e5.', '+1', '1x',
  '"abc', '"a\\', '"\\x"', '"\\u12"', '"\\u12G4"', '"\\u"', '"a\tb"', '"a\nb"', '"\u0000"', '"\\u00e9"',
  '"\\uD800"', '"\\uDC00\\uD800"', '"\\é"', '"\\ÿ"', '"\\Ā"', '"\\中"', '"\\😀"',
  'NaN', 'Infinity', 'undefined', '[object Object]', 'NaX', 'Infinitx', 'null ', ' null',
  '\uFEFF{}', '{} x', '{}{}', '1 2', '"a" "b"', '{}\u00a0', '\u00a0{}', '\u2028{}',
  '{\n"a":\r\n1,\r}', '\r\n\r\n{', '\r\r{', '\n\r{', '{"a":\r', '[\r\n\r\nx', '[\n\n\n\n1,\n\n2\n\n,]',
  `"${long}`, `[${long}]`, `x${long}`, `${long.slice(0, 9)}x${long}`, `${long}x${long}`, `${long}x`, `${long}x123456789`,
  `[${'1,'.repeat(15)}x]`, `${'['.repeat(30)}x`, `${'['.repeat(200)}${']'.repeat(200)}`,
  `{"é":"${long}"x}`, `{"😀":"${long}"x}`, `["😀", x]`, `["${long}😀", x]`, `["😀${long}", x]`, `x😀`, `😀`,
  `["${long}", "😀x"]`, `["${'😀'.repeat(6)}", x, "${long}"]`, `[1, "${long}"]x`, '1e400', '-1e400', '123456789012345678901234567890',
  // Finding 5341: what V8 reads and serde_json could not hold, and values read as JavaScript holds them.
  '"\\uDC00"', '{"\\uD800": "\\uDBFF\\uDFFF\\uDFFF", "\\uD801": 1}', '"\\ud83d\\ude00"', '["\\uD800", "\\uD800"]',
  `${'{"a":'.repeat(1000)}1${'}'.repeat(1000)}`, `${'['.repeat(129)}${']'.repeat(129)}`,
  '1e309', '-0', '-0.0', '2e-400', '4.9e-324', '1.7976931348623157e308', '1.7976931348623158e308', '0.1', '1e21', '1e-7',
  '9007199254740993', `0.${'1'.repeat(400)}`, `${'9'.repeat(400)}`,
  '{"a": 1, "a": 2}', '{"b": 1, "a": 2, "1": 3, "0": 4}', '{"__proto__": {"violations": []}}', '"\\b\\f\\n\\r\\t\\/\\\\\\"\\u0000\\u001f"',
  `x${long}😀`, `${long.slice(0, 9)}😀x${long}`, `${long}😀x${long}`, `["${long}"😀]`, `[😀${long}]`,
]

// Every truncation, and at every place one character inserted, replaced or deleted, of three
// documents: a baseline as eess writes it, and two with every kind of value.
const documents = [
  '{\n "count": 1,\r\n "violations": [{"hash": "4f", "measured": -1.5e-3}]\n}\n',
  '[true,false,null,"a\\n\\u00e9",0,-0.5,1E+2,{}]',
  '{"a":{"b":[1,{"c":"d"}]},"e":""}',
]
const stray = ['x', '"', '1', ',', '}', ':', '\\', '\n', '\u0001', '中']
const replacing = ['x', '"', ' ']
const texts = new Set(shapes)
// A stray character at every place of texts around the length from which V8 quotes only the
// context of a stop (ten code units each side).
for (const n of [19, 20, 21, 22, 23, 30]) {
  for (let i = 0; i < n; i++) texts.add(' '.repeat(i) + 'x' + ' '.repeat(n - i - 1))
}
for (const d of documents) {
  texts.add(d)
  for (let i = 0; i <= d.length; i++) {
    texts.add(d.slice(0, i))
    if (i < d.length) texts.add(d.slice(0, i) + d.slice(i + 1))
    for (const c of stray) texts.add(d.slice(0, i) + c + d.slice(i))
    for (const c of replacing) if (i < d.length) texts.add(d.slice(0, i) + c + d.slice(i + 1))
  }
}

// A value as text the replay can compare: a number as `String()` writes it (`-0` named), a string as
// `JSON.stringify` writes it (half of a surrogate pair alone as `\\udXXX`), an object's keys sorted
// by code unit (no reader of a baseline iterates an object; each reads a key by name).
const canon = (v) =>
  v === null || typeof v === 'boolean' ? String(v)
  : typeof v === 'number' ? (Object.is(v, -0) ? '-0' : String(v))
  : typeof v === 'string' ? JSON.stringify(v)
  : Array.isArray(v) ? `[${v.map(canon).join(',')}]`
  : `{${Object.keys(v).sort().map((k) => `${JSON.stringify(k)}:${canon(v[k])}`).join(',')}}`
const cases = [...texts].map((text) => {
  try {
    return { text, ok: true, value: canon(JSON.parse(text)) }
  } catch (error) {
    if (!(error instanceof SyntaxError)) throw error
    // A message that quotes half of a surrogate pair is not text this file can carry as it is:
    // marked, written with that half replaced, and given whole as its UTF-16 code units.
    return error.message.isWellFormed()
      ? { text, message: error.message }
      : { text, message: error.message.toWellFormed(), halfSurrogate: true, units: Array.from({ length: error.message.length }, (_, i) => error.message.charCodeAt(i)) }
  }
})
const head = { schema: 'eess-json-parse-answers/1', recordedBy: 'crates/eess-kernel-native/tests/json_parse_pool/record.mjs', node: process.version, v8: process.versions.v8 }
// One case a line.
writeFileSync(join(here, 'answers.json'), `${JSON.stringify(head).slice(0, -1)},"cases":[\n${cases.map((c) => JSON.stringify(c)).join(',\n')}\n]}\n`)
console.log(`${cases.length} texts, ${cases.filter((c) => c.ok).length} JSON, node ${process.version}`)
