// Whether the engine reads the whole of every file it takes (bugs 1163, 1164 and 1169). The parser says that
// it gave up only where it hands back no program at all; it can also stop early, make a comment of code, or
// read code and drop it, some of it without a word. So TypeScript is asked which names and literals a file
// holds (its own tree of the text, no checker), and the engine which its program holds (`eess-ts-native
// words`): a file the engine takes holds every one of TypeScript's, or it is refused with its line.
//
//   node native/conformance/replay/whole-files.mjs forms                   the forms of whole-files.forms.jsonl
//   node native/conformance/replay/whole-files.mjs made <count> [<seed>]   files of node_modules, each broken at one place
//   node native/conformance/replay/whole-files.mjs files [<list>]          the files of node_modules, or those a file lists, one a line
//
// Fails (exit 1) on a file taken with a name or a literal missing, naming it, and on a form answered otherwise
// than its line says (`read`, `refused`). A file TypeScript has an error in itself is shown and fails nothing
// (but for a form): after its error it may take for a name what is none, a template's end for the start of one. BINARY names the engine (default: the debug build of `native/target`).
// The forms run in the crate's tests too (`reader/json/whole.rs`). About ten thousand files of node_modules
// take a minute, most of it TypeScript's; sixty thousand made ones half of that.
import { spawn } from 'node:child_process'
import { existsSync, readFileSync, readdirSync } from 'node:fs'
import { extname, join } from 'node:path'
import { createInterface } from 'node:readline'
import ts from 'typescript'

const [mode, first, second] = process.argv.slice(2)
const native = join(import.meta.dirname, '..', '..')
const binary = process.env.BINARY ?? join(native, 'target', 'debug', 'eess-ts-native')
const FORMS = join(import.meta.dirname, 'whole-files.forms.jsonl')
const SOURCE = /\.[cm]?[jt]sx?$/
if (!['forms', 'made', 'files'].includes(mode) || !existsSync(binary)) {
  console.error('usage: whole-files.mjs forms | made <count> [<seed>] | files [<list>]; build the engine first (`cargo build -p eess-ts-native`), or name it in BINARY')
  process.exit(2)
}

// What a broken file is broken with: characters no lexer knows, marks that open something, words that change
// what follows.
const PIECES = ['#', '@dec(run(9)) ', '<!-- run(9)\n', '\n--> run(9)\n', '\u0001', '\0', '\ufffd', '\ufeff', '\u0085', '\\', '`', "'", '"', '/', '/*', '*/', '//', '?', '!', '.', ',', ';', ':', '...', '=>', '=', '*', '&&=', '??', '?.', '++', '@', '~', '{', '}', '(', ')', '[', ']', '<', '>', '</', 'abstract ', 'declare ', 'async ', 'static ', 'export ', 'export default ', 'import ', 'readonly ', 'public ', 'override ', 'get ', 'set ', 'await ', 'yield ', 'new ', 'super', 'this', 'enum ', 'namespace ', 'type ', 'interface ', 'extends B, run(9) ', 'extends ', 'implements ', 'in ', 'of ', 'case ', 'default ', 'else ', 'catch ', 'finally ', 'break ', 'continue ', 'return ', 'let ', 'const ', 'using ', 'accessor ', '1a', '08', '0b2', '1_', '1n', '/x/gg', '#x ', 'const enum ', 'satisfies ', 'as ', 'is ', 'asserts ', 'infer ', 'unique ', 'out ', 'declare global ', 'import.meta', 'new.target', '#!x\n', '<<<<<<< HEAD\n']

function* folder(dir) {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name)
    if (entry.isDirectory()) yield* folder(path)
    else if (entry.isFile() && SOURCE.test(entry.name)) yield path
  }
}

const installed = () => [...folder(join(native, '..', 'node_modules'))].sort()

/** The kind TypeScript reads a file as, by its extension. */
function kindOf(path) {
  const extension = extname(path).toLowerCase()
  if (extension === '.tsx') return ts.ScriptKind.TSX
  if (extension === '.jsx') return ts.ScriptKind.JSX
  return /^\.[cm]?js$/.test(extension) ? ts.ScriptKind.JS : ts.ScriptKind.TS
}

const parsed = (path, text) => ts.createSourceFile(path, text, ts.ScriptTarget.Latest, false, kindOf(path))

/** A name that is a keyword in some place: the engine does not ask for one either (`is_word`). */
const isKeyword = (node) => ts.isIdentifier(node) && (ts.identifierToKeywordKind(node) !== undefined || ['meta', 'target', 'source', 'defer'].includes(node.text))

/** Where the names and the literals of a text stand, by TypeScript: each `[start, whether it is a template's]`. */
function words(path, text) {
  // The compiler takes a byte order mark off before it parses.
  const mark = text.startsWith('\ufeff') ? 1 : 0
  const file = parsed(path, text.slice(mark))
  const found = []
  const visit = (node) => {
    const template = ts.isTemplateHead(node) || ts.isNoSubstitutionTemplateLiteral(node)
    const word = template || ts.isIdentifier(node) || ts.isPrivateIdentifier(node) || ts.isStringLiteral(node) || ts.isNumericLiteral(node) || ts.isBigIntLiteral(node) || ts.isRegularExpressionLiteral(node)
    if (word && !isKeyword(node)) {
      const written = file.text.slice(node.getStart(file), node.end)
      // One TypeScript made up where it missed a name is empty, and one after a stray `\` starts at it.
      if (written !== '' && !written.startsWith('\\')) found.push([node.getStart(file) + mark, template])
    }
    ts.forEachChild(node, visit)
  }
  visit(file)
  return { found, broken: file.parseDiagnostics.length > 0 }
}

/** The offset in UTF-8 of each offset in `text`, where the two differ. */
function inBytes(text) {
  if (!/[^\x00-\x7f]/.test(text)) return (at) => at
  const places = new Uint32Array(text.length + 1)
  let bytes = 0
  let units = 0
  for (const character of text) {
    places[units] = bytes
    units += character.length
    bytes += Buffer.byteLength(character)
  }
  places[units] = bytes
  return (at) => places[at]
}

/** The words of `text` that no span of `held` covers, and whether TypeScript's parser has an error in it. */
function missing(path, text, held) {
  const at = inBytes(text)
  const covered = (place) => {
    let low = 0
    let high = held.length
    while (low < high) {
      const middle = (low + high) >> 1
      if (held[middle][0] <= place) low = middle + 1
      else high = middle
    }
    return low > 0 && (held[low - 1][0] === place || held[low - 1][1] > place)
  }
  const { found, broken } = words(path, text)
  const lost = found.filter(([start, template]) => !covered(at(start)) && !(template && covered(at(start) + 1)))
  return { lost: lost.map(([start]) => start), broken }
}

/** Files of node_modules of a page at most, each with one piece of it taken out, or one put in. */
function* made(count, seed) {
  let state = seed
  const random = (below) => {
    state = (state * 48271) % 2147483647
    return state % below
  }
  const small = installed().map((path) => ({ path, text: readFileSync(path, 'utf8') })).filter(({ text }) => text.length > 60 && text.length < 2500)
  const places = new Map()
  for (let n = 0; n < count; n++) {
    const { path, text } = small[random(small.length)]
    if (!places.has(path)) {
      const file = parsed(path, text)
      const at = []
      const visit = (node) => {
        at.push([node.getStart(file), node.end])
        ts.forEachChild(node, visit)
      }
      ts.forEachChild(file, visit)
      places.set(path, at.sort((a, b) => a[0] - b[0]))
    }
    const at = places.get(path)
    if (at.length === 0) continue
    const [start, end] = at[random(at.length)]
    const piece = PIECES[random(PIECES.length)]
    const other = PIECES[random(PIECES.length)]
    const broken = [text.slice(0, start) + text.slice(end), text.slice(0, start) + piece + text.slice(end), text.slice(0, end) + piece + text.slice(end), text.slice(0, start) + piece + text.slice(start), text.slice(0, start) + piece + other + text.slice(start)][random(5)]
    yield { path, text: broken }
  }
}

function* forms() {
  for (const line of readFileSync(FORMS, 'utf8').split('\n').filter(Boolean)) {
    const [expected, path, text] = JSON.parse(line)
    yield { path, text, expected }
  }
}

function* files() {
  const listed = first === undefined ? installed() : readFileSync(first, 'utf8').split('\n').filter(Boolean)
  for (const path of listed) yield { path, text: readFileSync(path, 'utf8') }
}

const engine = spawn(binary, ['words'], { stdio: ['pipe', 'pipe', 'inherit'] })
const answers = createInterface({ input: engine.stdout })[Symbol.asyncIterator]()
const started = performance.now()
const count = { files: 0, refused: 0 }
const wrong = []
const otherwise = []

async function judge(batch) {
  for (const { path, text } of batch) engine.stdin.write(`${JSON.stringify({ path, text })}\n`)
  for (const { path, text, expected } of batch) {
    const { value, done } = await answers.next()
    if (done) throw new Error(`the engine ended at ${path}`)
    const { held, refused } = JSON.parse(value)
    count.files++
    if (refused) count.refused++
    const answer = refused ? 'refused' : 'read'
    const { lost, broken } = held ? missing(path, text, held) : { lost: [], broken: false }
    const shown = expected === undefined ? path : JSON.stringify(text)
    const told = broken && expected === undefined ? otherwise : wrong
    if (lost.length > 0) told.push(`${shown}: ${lost.length} name(s) or literal(s) of it are in no program, the first at ${JSON.stringify(text.slice(Math.max(0, lost[0] - 30), lost[0] + 30))}`)
    if (expected !== undefined && answer !== expected) wrong.push(`${shown}: ${answer}, and its line says ${expected}${refused ? ` (line ${refused[0]}: ${refused[1]})` : ''}`)
  }
}

let batch = []
for (const file of mode === 'forms' ? forms() : mode === 'made' ? made(Number(first ?? 10_000), Number(second ?? 1)) : files()) {
  batch.push(file)
  // A pipe holds only so much: the engine's answers are read before it is asked much more.
  if (batch.length === 50) {
    await judge(batch)
    batch = []
  }
}
await judge(batch)
engine.stdin.end()

for (const line of wrong.slice(0, 40)) console.error(line)
if (wrong.length > 40) console.error(`and ${wrong.length - 40} more`)
for (const line of otherwise.slice(0, 10)) console.error(`TypeScript has an error in it too: ${line}`)
const verdict = wrong.length === 0 && count.files > 0 ? 'OK' : 'NOT OK'
console.log(`whole-files (${mode}): ${verdict}: ${count.files} files, ${count.refused} refused, ${count.files - count.refused} read, ${wrong.length} wrong, ${otherwise.length} read otherwise after TypeScript's own error (${((performance.now() - started) / 1000).toFixed(1)} s)`)
process.exit(verdict === 'OK' ? 0 : 1)
