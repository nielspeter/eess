// What a change of the engine's JSDoc reading moves, asked of every comment that is at hand (bug 1132,
// whose first form refused an ordinary comment no recorded case held). A run by hand, before such a
// change is handed over; it is no job of CI's, since what is installed differs from day to day.
//
// A comment is each `/** … */` of the source files under the folders given (`.ts`, `.d.ts`, `.js`, `.mjs`,
// `.jsx` and their kin, a file over 12 MB and a comment over 20,000 characters left out), found by its
// marks alone, so one in a string is taken too. The same text is taken once. Each is asked of an engine
// as the comment of a function, in a file of its own: a view is built of a whole file or not at all, so
// in the file it came from one refused comment would hide the others. What is compared is the whole view
// (each node's kind, positions, parents, role and text), or the reason it is refused.
//
//   node ts-comments.mjs collect <comments.json> <folder>...
//   node ts-comments.mjs make <comments.json> [<count> [<seed>]]
//   node ts-comments.mjs ask <engine> <comments.json> <answers.json>
//   node ts-comments.mjs moved <comments.json> <before.json> <after.json> [<folder>]
//   node ts-comments.mjs judged <comments.json> <answers.json> <folder>
//
// `make`: comments made from JSDoc's grammar (`ts-comment-grammar.mjs`), 20,000 by seed 1 unless told
// otherwise: what nobody has written yet, or not here. `ask`: `<engine>` is a built library (`eess-binding.<platform>.node`, another branch's for the answers
// before), or this tree's `view_dump` (`cargo build -p eess-ts-native --example view_dump`). `moved`: how
// many comments went from judged to refused, from refused to judged, or are judged otherwise, each refused
// one named; the others are written to `<folder>`, a file for each. `judged` writes every comment an engine
// judged, a hundred to a file. Either folder is then compared with ts-morph's own answers:
//
//   node ../record/ts-view.mjs --out <cases.json> <folder>
//   EESS_VIEW_CASES=<cases.json> cargo test -p eess-ts-native --test view_cases -- --nocapture
//
// What depends on where in a file a comment stands is asked by `ts-files.mjs`, over whole files.
import { spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import { mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { join, resolve } from 'node:path'
import { createInterface } from 'node:readline'
import { scratch } from '../eess-root.mjs'
import { made } from './ts-comment-grammar.mjs'

const read = (file) => JSON.parse(readFileSync(file, 'utf8'))
const fileOf = (comment, name = 'f') => `${comment}\nexport function ${name}(label: string): string { return label }\n`
const refused = (answer) => answer.startsWith('refused')

function collect(out, ...folders) {
  const seen = new Map()
  let files = 0
  const walk = (dir) => {
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
      const path = join(dir, entry.name)
      if (entry.isDirectory()) walk(path)
      else if (entry.isFile() && /\.[cm]?[jt]sx?$/.test(entry.name) && statSync(path).size < 12e6) {
        files++
        const text = readFileSync(path, 'utf8')
        for (const m of text.matchAll(/\/\*\*(?![/*])[\s\S]*?\*\//g))
          if (m[0].length < 20_000 && !seen.has(m[0])) seen.set(m[0], `${path}:${text.slice(0, m.index).split('\n').length}`)
      }
    }
  }
  folders.forEach(walk)
  if (seen.size === 0) throw new Error(`no JSDoc comment in the ${files} source files of ${folders.join(', ')}`)
  writeFileSync(out, JSON.stringify([...seen].map(([comment, at]) => ({ at, comment }))))
  console.log(`ts-comments: ${seen.size} comments of ${files} files`)
}

const KEYS = ['kinds', 'k', 'pos', 'start', 'end', 'parent', 'walk', 'role', 'lit']
const answerOf = (view) => createHash('sha1').update(JSON.stringify(KEYS.map((key) => view[key]))).digest('hex')
const refusalOf = (reason) => `refused: ${String(reason).split('\n')[0]}`

async function ask(engine, input, out) {
  const comments = read(input)
  const answers = []
  if (engine.endsWith('.node')) {
    const { Engine } = createRequire(import.meta.url)(resolve(engine))
    const handle = new Engine()
    comments.forEach(({ comment }, i) => {
      const path = `/comment/f${i}.ts`
      const said = JSON.parse(
        handle.judge(
          JSON.stringify({
            version: 'eess-plan/1', dialect: 'eess-ts', cwd: '/', env: {}, op: 'rule', id: '(view)', plan: {},
            fileView: path, texts: { [path]: fileOf(comment) },
          }),
        ),
      )
      const line = said.stdout === undefined ? { reason: said.detail } : JSON.parse(said.stdout)
      answers.push(line.judged === true ? answerOf(line.files[0]) : refusalOf(line.reason))
    })
  } else {
    const cases = join(scratch(), `ts-comments-${process.pid}.json`)
    writeFileSync(cases, JSON.stringify({ files: comments.map(({ comment }) => ({ name: 'f.ts', text: fileOf(comment) })) }))
    const dump = spawn(engine, [cases], { stdio: ['ignore', 'pipe', 'inherit'] })
    for await (const line of createInterface({ input: dump.stdout })) {
      const view = JSON.parse(line)
      answers.push(view.declined === undefined ? answerOf(view) : refusalOf(view.declined))
    }
    rmSync(cases)
  }
  if (answers.length !== comments.length) throw new Error(`${answers.length} answers for ${comments.length} comments`)
  writeFileSync(out, JSON.stringify(answers))
  console.log(`ts-comments: ${answers.length} asked, ${answers.filter(refused).length} refused`)
}

function moved(input, beforeFile, afterFile, folder) {
  const [comments, before, after] = [read(input), read(beforeFile), read(afterFile)]
  if (comments.length === 0 || before.length !== comments.length || after.length !== comments.length)
    throw new Error(`nothing is compared: ${comments.length} comments, ${before.length} answers before and ${after.length} after`)
  console.log(`compared: ${comments.length} comments`)
  const groups = { 'judged before, refused now': [], 'refused before, judged now': [], 'judged otherwise': [], 'refused otherwise': [] }
  comments.forEach((_, i) => {
    if (before[i] === after[i]) return
    const [was, is] = [refused(before[i]), refused(after[i])]
    groups[is ? (was ? 'refused otherwise' : 'judged before, refused now') : was ? 'refused before, judged now' : 'judged otherwise'].push(i)
  })
  for (const [group, list] of Object.entries(groups)) {
    console.log(`${group}: ${list.length}`)
    if (group.includes('refused now') || group === 'refused otherwise') for (const i of list) console.log(`   ${comments[i].at}: ${after[i]}`)
  }
  const reasons = new Map()
  for (const answer of after.filter(refused)) reasons.set(answer, (reasons.get(answer) ?? 0) + 1)
  console.log(`refused now: ${after.filter(refused).length}`)
  for (const [reason, n] of [...reasons].sort((a, b) => b[1] - a[1])) console.log(`   ${n} ${reason}`)
  if (folder === undefined) return
  mkdirSync(folder, { recursive: true })
  for (const i of [...groups['refused before, judged now'], ...groups['judged otherwise']])
    writeFileSync(join(folder, `c${i}.ts`), fileOf(comments[i].comment))
}

function judged(input, answersFile, folder) {
  const answers = read(answersFile)
  const kept = read(input).filter((_, i) => !refused(answers[i]))
  mkdirSync(folder, { recursive: true })
  for (let i = 0; i < kept.length; i += 100)
    writeFileSync(join(folder, `c${i}.ts`), kept.slice(i, i + 100).map(({ comment }, j) => fileOf(comment, `f${j}`)).join(''))
  console.log(`ts-comments: ${kept.length} judged comments in ${folder}`)
}

function make(out, count = '20000', seed = '1') {
  for (const [what, given] of Object.entries({ count, seed }))
    if (!/^[1-9]\d{0,6}$/.test(given)) throw new Error(`the ${what} is a whole number from 1 to 9,999,999, not ${JSON.stringify(given)}`)
  writeFileSync(out, JSON.stringify(made(Number(count), Number(seed))))
  console.log(`ts-comments: ${count} comments made by seed ${seed}`)
}

const [how, ...args] = process.argv.slice(2)
const run = { collect: args.length >= 2 && collect, make: args.length >= 1 && make, ask: args.length === 3 && ask, moved: args.length >= 3 && moved, judged: args.length === 3 && judged }[how]
if (!run) {
  console.error('usage: ts-comments.mjs collect <comments.json> <folder>... | make <comments.json> [<count> [<seed>]] | ask <engine> <comments.json> <answers.json> | moved <comments.json> <before.json> <after.json> [<folder>] | judged <comments.json> <answers.json> <folder>')
  process.exit(2)
}
await run(...args)
