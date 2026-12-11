// Records eess's answers for inputs eess-kernel-native's unit tests replay: one JSON file per kernel
// module beside this script, each read by that module's tests. eess's own tests reach these
// functions through paths the kernel cases cannot record as data (a function as an argument, module
// state set by other modules), so no recorded kernel case pins the shapes the mutation run found
// unpinned (finding 5081). The answers come from eess (packages/core as eess-main builds it), never
// from a hand.
//   node record.mjs [<eess root>]      (default: the repository's eess-main/)
import { execFileSync } from 'node:child_process'
import { writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))
// `ansi.ts` decides colour as it is imported: off, as the native tests read it (a session's
// `color` is false). The colour section runs its own processes with their own environments.
process.env.NO_COLOR = '1'
const eess = resolve(process.argv[2] ?? join(here, '../../../../../native/eess-stock'))
const core = (module) => import(pathToFileURL(join(eess, 'packages/core/dist', `${module}.js`)).href)
const commit = execFileSync('git', ['-C', eess, 'rev-parse', '--short', 'HEAD'], { encoding: 'utf8' }).trim()

const write = (name, answers) => {
  const out = join(here, `${name}.json`)
  const doc = { schema: 'eess-pool-answers/1', recordedBy: 'crates/eess-kernel-native/tests/eess_pool/record.mjs', eess: commit, ...answers }
  // One answer a line: the file is read by a test, and a line names the answer that changed.
  const field = ([k, v]) =>
    Array.isArray(v) ? ` ${JSON.stringify(k)}: [\n${v.map((e) => `  ${JSON.stringify(e)}`).join(',\n')}\n ]` : ` ${JSON.stringify(k)}: ${JSON.stringify(v)}`
  writeFileSync(out, `{\n${Object.entries(doc).map(field).join(',\n')}\n}\n`)
  console.log(`${name}: -> ${out}`)
}

// ---- unique-by.ts: `uniqueByCondition(...).evaluate`, elements written [key, name, at] ----
{
  const { uniqueByCondition } = await core('unique-by')
  const evaluate = (elements, what, why) =>
    uniqueByCondition({
      key: (e) => e[0],
      locate: (e) => ({ name: e[1], at: e[2] }),
      what,
      ...(why === undefined ? {} : { why }),
      toViolation: (e, message) => [elements.indexOf(e), message],
    }).evaluate(elements, {})
  // `byLocation` decides the order the others are listed in: each pair of these locations as the two
  // others of a group of three.
  const locations = [
    '', 'a', 'A.md', 'a.md', 'a.md:9', 'a.md:10', 'a.md:09', 'a.md:009', 'a.md:1:2', 'a2.md', 'a10.md',
    'a0', 'a00', 'a//', 'a1b', 'a01b', 'a1c', '1', '10', '//', 'é1', 'x2y3', 'x2y10', 'x02y3',
  ]
  const pairs = []
  for (const [i, a] of locations.entries()) for (const b of locations.slice(i + 1)) pairs.push(i % 2 ? [a, b] : [b, a])
  const groups = []
  // Group sizes and order: members alone, two, three, eleven (ten others) and twelve (one more),
  // groups in the order their key first appears, members interleaved.
  const sized = (key, n) => Array.from({ length: n }, (_, i) => [key, `${key}-${i}`, `${key}.md:${12 - i}`])
  const mixed = [...sized('k', 12), ...sized('j', 11), ['solo', 'solo-0', 'solo.md:1'], ...sized('i', 3), ...sized('h', 2)]
  const interleaved = []
  for (let i = 0; i < mixed.length; i++) interleaved.push(mixed[(i * 7) % mixed.length])
  groups.push({ elements: mixed, what: 'title', why: 'two pages may not share it' })
  groups.push({ elements: interleaved, what: 'record number' })
  groups.push({ elements: [['x', 'only', 'a.md:1']], what: 'title' })
  groups.push({ elements: [], what: 'title' })
  for (const [a, b] of pairs) groups.push({ elements: [['k', 'first', 'z'], ['k', 'second', a], ['k', 'third', b]], what: 'key' })
  write('unique_by', {
    uniqueBy: groups.map((g) => ({ ...g, answer: evaluate(g.elements, g.what, g.why) })),
  })
}

// ---- the run's state a Session holds: ansi.ts's colour, comment-suppression.ts, edge-coverage.ts,
// diff-disclosure.ts ----
{
  // `ansi.ts` decides colour once, as it is imported: each environment in a process of its own,
  // its stdout a pipe or (through script(1)) a terminal; the answer is what `bold('x')` writes.
  const ansi = pathToFileURL(join(eess, 'packages/core/dist/ansi.js')).href
  const { mkdtempSync, readFileSync, rmSync } = await import('node:fs')
  const { tmpdir } = await import('node:os')
  const scratch = mkdtempSync(join(tmpdir(), 'eess-pool-'))
  const colour = []
  for (const noColor of [undefined, '', '1'])
    for (const forceColor of [undefined, '', '0', '1', 'false'])
      for (const terminal of [false, true]) {
        const env = { PATH: process.env.PATH }
        if (noColor !== undefined) env.NO_COLOR = noColor
        if (forceColor !== undefined) env.FORCE_COLOR = forceColor
        const out = join(scratch, 'bold.json')
        const program = `import { bold } from '${ansi}'; import { writeFileSync } from 'node:fs'; writeFileSync(${JSON.stringify(out)}, JSON.stringify({ bold: bold('x'), terminal: process.stdout.isTTY === true }))`
        const node = [process.execPath, '--input-type=module', '-e', program]
        if (terminal) {
          const quoted = node.map((a) => `'${a.replaceAll("'", "'\\''")}'`).join(' ')
          execFileSync('script', ['-qec', quoted, '/dev/null'], { env, stdio: ['ignore', 'ignore', 'inherit'] })
        } else execFileSync(node[0], node.slice(1), { env, stdio: ['ignore', 'pipe', 'inherit'] })
        const seen = JSON.parse(readFileSync(out, 'utf8'))
        if (seen.terminal !== terminal) throw new Error(`stdout a terminal: wanted ${terminal}, got ${seen.terminal}`)
        colour.push({ env: Object.fromEntries(Object.entries(env).filter(([k]) => k !== 'PATH')), terminal, bold: seen.bold })
      }
  rmSync(scratch, { recursive: true })

  // `commentSuppressionNotice` after each list of `recordCommentSuppression(ruleId, file)` calls.
  const suppression = await core('comment-suppression')
  const suppressed = [
    [],
    [['a/rule', 'src/a.ts']],
    [['a/rule', '']],
    [['a/rule', 'src/a.ts'], ['a/rule', 'src/a.ts'], ['b/rule', 'src/a.ts'], ['a/rule', 'src/b.ts'], ['a/rule', 'src/a.ts']],
    Array.from({ length: 5 }, (_, i) => [`r${i}`, 'f.ts']),
    Array.from({ length: 6 }, (_, i) => [`r${i}`, 'f.ts']),
    [...Array.from({ length: 8 }, (_, i) => [`r${i % 7}`, 'f.ts']), ['r6', 'f.ts']],
  ].map((calls) => {
    suppression.resetCommentSuppression()
    for (const [ruleId, file] of calls) suppression.recordCommentSuppression(ruleId, file)
    return { calls, notice: suppression.commentSuppressionNotice() ?? null }
  })

  // `untestedRules` and `edgeCoverageNotice` after each list of `recordEdgeCoverage` calls.
  const coverage = await core('edge-coverage')
  const edges = [
    [],
    [['r', 3, 0, 'no-edges']],
    [['r', 1, 0, 'all-filtered']],
    [['r', 0, 0, 'none-matched']],
    [['r', 5, 0, 'no-edges'], ['r', 3, 0, 'all-filtered']],
    [['r', 3, 2, 'no-edges'], ['r', 3, 0, 'all-filtered']],
    [['r', 3, 0, 'none-matched'], ['r', 7, 4, 'no-edges']],
    [['r', 3, 2, 'no-edges'], ['r', 4, 2, 'none-matched']],
    [['r', 3, 2, 'no-edges'], ['r', 4, 1, 'none-matched'], ['r', 2, 0, 'all-filtered']],
    [['one', 2, 0, 'no-edges'], ['two', 1, 0, 'none-matched'], ['three', 4, 1, 'all-filtered']],
  ].map((calls) => {
    coverage.resetEdgeCoverage()
    for (const call of calls) coverage.recordEdgeCoverage(...call)
    return { calls, untested: coverage.untestedRules(), notice: coverage.edgeCoverageNotice() ?? null }
  })

  // `activeNotice` and `suppressionNotice`, each list of calls from a fresh run; `null` for an
  // argument left out.
  const diff = await core('diff-disclosure')
  const args = (call) => call.map((a) => (a === null ? undefined : a))
  const said = [
    [[1, null, null]],
    [[1, 1, null]],
    [[2, 0, 'main']],
    [[1, -1, 'main']],
    [[3, -2, null]],
    [[0, 2, 'main'], [1, 2, 'main'], [1, 2, 'main']],
  ].map((calls) => {
    diff.resetDiffDisclosureForTests()
    return calls.map((call) => ({ call, notice: diff.activeNotice(...args(call)) ?? null }))
  })
  const counted = [[0, 1, null], [1, null, null], [2, 1, 'main'], [1, 0, null], [5, -1, 'dev'], [4, 3, null]].map((call) => ({
    call,
    notice: diff.suppressionNotice(...args(call)) ?? null,
  }))
  write('session', { colour, suppressed, edges, said, counted })
}

// ---- applyFilters: the kernel's (packages/core) and eess-ts's own copy (packages/ts) ----
{
  const crate = resolve(here, '../..')
  process.chdir(crate)
  const kernel = await core('execute-rule')
  const dialect = await import(pathToFileURL(join(eess, 'packages/ts/dist/core/execute-rule.js')).href)
  const suppression = await core('comment-suppression')
  const roots = await core('source-roots')
  const KEY = Symbol.for('@nielspeter/eess/source-text')
  // `createViolation`'s keys, each written whatever its value, then what a finding has besides.
  const CREATED = ['rule', 'ruleId', 'element', 'file', 'line', 'message', 'because', 'suggestion', 'docs', 'codeFrame']
  const LATER = ['identity', 'severity', 'bypassFilters']
  const made = (v) => Object.fromEntries([...CREATED.map((k) => [k, v[k]]), ...LATER.filter((k) => k in v).map((k) => [k, v[k]])])
  const entries = (v) => Object.entries(v).map(([k, x]) => [k, x === undefined ? null : x])
  const finding = (element, extra = {}) => ({ rule: 'demo rule', element, file: '', line: 1, message: `${element} is wrong`, ...extra })
  const at = (file, line, element = `${file}:${line}`) => finding(element, { file, line })
  const waived = 'tests/eess_pool/files/waived.ts'
  const plain = 'tests/eess_pool/files/plain.ts'
  const claimed = '/eess-pool-claimed-root'
  const cycle = (element) => finding(element, { identity: `cycle-edge::${element}` })
  const config = finding('the rule', { bypassFilters: true, severity: 'error' })
  // [flavor, violations, ctx]; ctx's exclusions a text or { $regex, flags }, `silent` the
  // silentIndices, `registry` the texts claimed before the call ({ root, files }).
  const scenarios = []
  const both = (violations, ctx) => {
    scenarios.push(['kernel', violations, ctx], ['ts', violations, ctx])
  }
  // The stamp: nothing to stamp; each of the five alone; an empty id; a configuration finding.
  both([finding('a')], {})
  both([finding('a')], { reason: 'why' })
  for (const key of ['id', 'because', 'suggestion', 'docs']) both([finding('a')], { metadata: { [key]: `the ${key}` } })
  both([finding('a')], { metadata: { id: '' } })
  both([finding('a', { ruleId: 'own/id', because: 'own', suggestion: 'own fix' })], { reason: 'why', metadata: { id: 'r', because: 'b', suggestion: 's', docs: 'd' } })
  both([config, finding('a')], { metadata: { id: 'r', suggestion: 's', docs: 'd' } })
  both([finding('a'), finding('b')], { metadata: { id: 'r', because: 'b' } })
  // `.excluding()`: by text and by pattern, unused (said, or silent), matching a configuration
  // finding, and absorbing cycle edges (one, two, several patterns).
  both([finding('a'), finding('b'), finding('c')], { metadata: { id: 'r' }, exclusions: ['a', 'b is wrong', 'nothing', { $regex: '^c$', flags: '' }, { $regex: 'zz', flags: 'g' }] })
  both([finding('a')], { exclusions: ['nothing', 'never'], silent: [1] })
  both([finding('a')], { exclusions: ['nothing'], silent: [0] })
  both([config, finding('a')], { metadata: { id: 'r' }, exclusions: ['the rule', 'a'] })
  both([config], { exclusions: [{ $regex: 'rule', flags: '' }] })
  both([cycle('x -> y'), cycle('y -> x'), cycle('p -> q'), finding('a')], { metadata: { id: 'r' }, exclusions: [{ $regex: '[xy] ->', flags: '' }, { $regex: 'p', flags: '' }] })
  both([cycle('p -> q'), cycle('q -> r'), cycle('x -> y')], { exclusions: [{ $regex: 'x', flags: '' }, { $regex: '[pqr] ->', flags: '' }] })
  both([cycle('x -> y'), cycle('x -> y')], { exclusions: ['x -> y'] })
  both([finding('a1'), finding('a2'), finding('b')], { exclusions: [{ $regex: 'a', flags: '' }] })
  both([cycle('é -> a'), cycle('z -> a'), cycle('Z -> a')], { exclusions: [{ $regex: '->', flags: '' }] })
  // Waivers: none, documented, undocumented, another rule's, one that reaches nothing; with and
  // without an id; a description or reason that names the rule.
  both([at('', 1)], { metadata: { id: 'demo/rule' } })
  both([at(plain, 1)], { metadata: { id: 'demo/rule' } })
  both([at(waived, 2), at(waived, 4), at(waived, 6), at(plain, 1)], { metadata: { id: 'demo/rule' } })
  both([at(waived, 2), at(waived, 6)], { metadata: { id: 'other/rule' } })
  both([at(waived, 2)], {})
  both([at(waived, 2)], { reason: 'keep   "it"\n simple' })
  both([at(waived, 2)], { describe: 'unnamed', reason: 'the reason' })
  both([at(waived, 2)], { describe: 'files should  be "fine"' })
  both([at(waived, 2), config], { metadata: { id: 'demo/rule' }, exclusions: ['nothing'] })
  // Registered texts (the kernel's only): a claimed file's waivers, and one the texts do not hold.
  const registry = { root: claimed, files: { 'a.ts': '// eess-exclude demo/rule: registered\nline two\n', 'b.ts': 'plain\n' } }
  for (const ctx of [{ metadata: { id: 'demo/rule' } }, {}, { describe: 'files are fine' }, { describe: '' }]) {
    scenarios.push(['kernel', [at(`${claimed}/a.ts`, 2), at(`${claimed}/b.ts`, 1), at(`${claimed}/gone.ts`, 1)], { ...ctx, registry }])
  }

  const filters = scenarios.map(([flavor, violations, ctx]) => {
    const given = violations.map(made)
    const call = {
      ...(ctx.reason === undefined ? {} : { reason: ctx.reason }),
      ...(ctx.describe === undefined ? {} : { describe: () => ctx.describe }),
      ...(ctx.metadata === undefined ? {} : { metadata: ctx.metadata }),
      ...(ctx.exclusions === undefined ? {} : { exclusions: ctx.exclusions.map((x) => (typeof x === 'string' ? x : new RegExp(x.$regex, x.flags))) }),
      ...(ctx.silent === undefined ? {} : { silentIndices: new Set(ctx.silent) }),
    }
    delete globalThis[KEY]
    if (ctx.registry) roots.registerSourceText(ctx.registry.root, ctx.registry.files)
    suppression.resetCommentSuppression()
    const stderr = []
    const write = process.stderr.write
    process.stderr.write = (text) => (stderr.push(String(text)), true)
    let kept
    try {
      kept = (flavor === 'kernel' ? kernel : dialect).applyFilters(given, call)
    } finally {
      process.stderr.write = write
      delete globalThis[KEY]
    }
    return {
      flavor,
      violations,
      ctx,
      answer: { kept: kept.map(entries), same: kept === given, stderr, suppressions: suppression.commentSuppressions().map((s) => [s.ruleId, s.file]) },
    }
  })
  write('filters', { filters })
}

// ---- report.ts's withEvidenceGate (through finishPreset and reportViolations) and eess-ts's
// writeReport: what each returns, writes, throws and counts ----
{
  const crate = resolve(here, '../..')
  process.chdir(crate)
  const report = await core('report')
  const { collectResult, hasEvidence } = await core('collect-result')
  const dialect = await import(pathToFileURL(join(eess, 'packages/ts/dist/core/execute-rule.js')).href)
  const CREATED = ['rule', 'ruleId', 'element', 'file', 'line', 'message', 'because', 'suggestion', 'docs', 'codeFrame']
  const made = (v) => Object.fromEntries([...CREATED.map((k) => [k, v[k]]), ...['severity', 'bypassFilters'].filter((k) => k in v).map((k) => [k, v[k]])])
  const entries = (v) => Object.entries(v).map(([k, x]) => [k, x === undefined ? null : x])
  // The evidence as the native `Evidence` writes it: `examined`, and each other member that is set.
  const evidence = (r) =>
    hasEvidence(r)
      ? Object.fromEntries(
          [
            ['examined', r.examined],
            ['sourceEmpty', r.sourceEmpty === true || undefined],
            ['declaredEmpty', r.declaredEmpty === true || undefined],
            ['notRun', r.notRun === true || undefined],
            ['deadGlob', r.deadGlob],
            ['undecided', r.undecided || undefined],
          ].filter(([, x]) => x !== undefined),
        )
      : null
  const error = { rule: 'demo rule', element: 'a', file: 'src/none.ts', line: 3, message: 'a is wrong' }
  const warn = { ...error, element: 'w', message: 'w is a warning', severity: 'warn' }
  const config = { rule: 'demo rule', element: 'demo rule', file: '', line: 0, message: 'the rule selects nothing it can read', severity: 'error', bypassFilters: true }
  const lists = { none: [], error: [error], warn: [warn], both: [error, warn], config: [config] }
  const receipts = [
    ['none', null], ['error', null],
    ['none', { examined: 0 }], ['none', { examined: 3 }], ['error', { examined: 0 }], ['warn', { examined: 2 }], ['both', { examined: 2 }],
    ['none', { examined: 0, sourceEmpty: true }], ['none', { examined: 0, sourceEmpty: true, deadGlob: 'src/**', undecided: 1 }],
    ['none', { examined: 2, sourceEmpty: true }], ['warn', { examined: 0, sourceEmpty: true }],
    ['none', { examined: 2, declaredEmpty: true, sourceEmpty: true }], ['none', { examined: 0, declaredEmpty: true }],
    ['none', { examined: 0, notRun: true }], ['none', { examined: 1, notRun: true, sourceEmpty: true }], ['error', { examined: 0, notRun: true, sourceEmpty: true }],
    ['none', { examined: 0, undecided: 2 }], ['config', { examined: 1 }], ['config', null],
  ]
  const receipt = ([list, ev]) => {
    const violations = lists[list].map(made)
    return ev === null ? violations : collectResult(violations, ev)
  }
  const run = (call) => {
    const writes = []
    const [out, err] = [process.stdout.write, process.stderr.write]
    process.stdout.write = (t) => (writes.push(['stdout', String(t)]), true)
    process.stderr.write = (t) => (writes.push(['stderr', String(t)]), true)
    const counted = [report.violationsEmittedCount(), dialect.violationsWritten()]
    let value = null
    let thrown = null
    try {
      const r = call()
      value = r === undefined ? null : { violations: r.map(entries), evidence: evidence(r) }
    } catch (e) {
      thrown = { name: e.name, message: e.message, violations: e.violations.map(entries), evidence: evidence(e.violations) }
    } finally {
      process.stdout.write = out
      process.stderr.write = err
    }
    const counts = [report.violationsEmittedCount() - counted[0], dialect.violationsWritten() - counted[1]]
    return { value, thrown, writes, counted: counts }
  }
  // Every receipt through the gate alone (`report: 'return'`); a few written, thrown and counted.
  const shown = new Set([1, 3, 5, 6, 17, 18])
  const gate = []
  for (const [i, r] of receipts.entries()) {
    const modes = [['return', false], ['return', true]]
    if (shown.has(i)) modes.push(['throw', false, 'terminal'], ['throw', true, 'json'], ['warn', false, 'terminal'], ['warn', false, 'github'])
    for (const [report_, expectEmpty, format] of modes) {
      const options = { report: report_, expectEmpty, ...(format ? { format } : {}), reason: 'kept small' }
      gate.push({ call: 'finishPreset', receipt: r, options, answer: run(() => report.finishPreset(receipt(r), options)) })
    }
    if (!shown.has(i)) continue
    for (const format of ['terminal', 'json', 'github']) {
      const options = { format, reason: 'kept small' }
      gate.push({ call: 'reportViolations', receipt: r, options, answer: run(() => report.reportViolations(receipt(r), options)) })
    }
  }
  const untested = [{ rule: 'only imports', subjects: 2, edges: 0, reason: 'no-edges' }]
  const written = []
  for (const list of ['none', 'error', 'warn', 'both'])
    for (const format of ['terminal', 'json', 'github'])
      for (const u of [[], untested]) {
        if (u.length > 0 && format !== 'json') continue
        written.push({ list, format, untested: u, answer: run(() => dialect.writeReport(lists[list].map(made), format, 'kept small', u)) })
      }
  write('report', { cwd: crate, gate, written })
}

// ---- glob-syntax.ts and project-relative.ts: isAnchored, and globTextFault for each base ----
{
  const { isAnchored } = await core('project-relative')
  const { globTextFault } = await core('glob-syntax')
  const globs = [
    'C:/x', 'c:/x', 'z:/', '1:/x', '_:/x', 'é:/x', 'C:x', 'C/x', 'C:', 'C:\\x', 'CC:/x', ':/x', '**/x', '*/x', '/x', 'x', '',
    './x', 'a/./b', '../x', 'a/../b', '/', '//x',
  ]
  const bases = ['absolute', 'tsconfig-relative', 'normalized', 'repo-relative']
  const kinds = ['file-path', 'parent-dir', 'module-specifier']
  write('glob_syntax', {
    anchored: globs.map((glob) => [glob, isAnchored(glob)]),
    faults: globs.flatMap((glob) => bases.flatMap((base) => kinds.map((kind) => [glob, kind, base, globTextFault(glob, kind, base) ?? null]))),
  })
}

// ---- matching.ts: matchSelections, which strategy it takes, and by key what it leaves ----
{
  const { matchSelections } = await core('matching')
  const strategy = []
  for (const matchBy of [undefined, null, false, true])
    for (const leftKey of [undefined, true])
      for (const rightKey of [undefined, true]) {
        let used = 'none'
        const opts = {
          ...(matchBy === undefined ? {} : { matchBy: matchBy === true ? () => ((used = 'predicate'), false) : matchBy }),
          ...(leftKey ? { leftKey: (x) => ((used = 'keys'), x) } : {}),
          ...(rightKey ? { rightKey: (x) => ((used = 'keys'), x) } : {}),
        }
        let answer
        try {
          matchSelections(['a'], ['a'], opts)
          answer = used
        } catch (e) {
          answer = `${e.name}: ${e.message}`
        }
        strategy.push([matchBy === true || null, leftKey === true, rightKey === true, answer])
      }
  const lists = [
    [[], []], [['a'], []], [[], ['a']], [['a'], ['a']], [['a', 'b'], ['b', 'c']], [['a', 'a'], ['a']],
    [['a'], ['a', 'a']], [['a', 'b', 'a'], ['a', 'a', 'b', 'c', 'c']], [['x', 'y'], ['y', 'y', 'y', 'x']], [[''], ['', 'z']],
  ]
  const byKey = lists.map(([left, right]) => {
    // Indices of each answer's members (several equal keys: each member by its own place).
    const l = left.map((k, i) => ({ k, i }))
    const r = right.map((k, i) => ({ k, i }))
    const m = matchSelections(l, r, { leftKey: (x) => x.k, rightKey: (x) => x.k })
    return {
      left,
      right,
      leftUnmatched: m.leftUnmatched.map((x) => x.i),
      rightUnmatched: m.rightUnmatched.map((x) => x.i),
      leftAmbiguous: m.leftAmbiguous.map((x) => x.i),
    }
  })
  write('matching', { strategy, byKey })
}

// ---- apply-fixes.ts: applyFixes over copies of two files (what it answers and what it wrote), and
// the names and descriptions Node's fs gives the error numbers a read or write meets ----
{
  const { applyFixes } = await core('apply-fixes')
  const { mkdtempSync, readFileSync, rmSync, writeFileSync: put } = await import('node:fs')
  const { tmpdir } = await import('node:os')
  const util = await import('node:util')
  const texts = { 'a.md': '0123456789\né😀x\n', 'b.md': 'bbbb\n' }
  const fix = (file, start, end, replacement, describe = `${file} ${start}-${end}`) => ({ file, start, end, replacement, describe })
  const lists = [
    [],
    [fix('a.md', 0, 4, 'A'), fix('a.md', 4, 8, 'B')],
    [fix('a.md', 0, 4, 'A'), fix('a.md', 0, 6, 'A')],
    [fix('a.md', 0, 4, 'A'), fix('a.md', 2, 4, 'A')],
    [fix('a.md', 2, 4, 'X'), fix('a.md', 2, 4, 'Y')],
    [fix('a.md', 2, 4, 'X', 'first'), fix('a.md', 6, 7, 'Z'), fix('a.md', 2, 4, 'X', 'second')],
    [fix('a.md', 1, 5, 'P'), fix('a.md', 4, 9, 'Q'), fix('a.md', 10, 11, 'R')],
    [fix('a.md', 8, 9, 'h'), fix('b.md', 0, 1, 'B'), fix('a.md', 0, 1, 'a')],
    [fix('a.md', 12, 14, '!'), fix('a.md', 11, 12, '<')],
    [fix('a.md', 5, 100, 'E')],
    [fix('a.md', 3, 3, 'ins'), fix('a.md', 3, 3, 'ins'), fix('a.md', 3, 4, '')],
  ]
  const here0 = process.cwd()
  const fixes = lists.map((list) => {
    const scratch = mkdtempSync(join(tmpdir(), 'eess-pool-fix-'))
    for (const [name, text] of Object.entries(texts)) put(join(scratch, name), text)
    process.chdir(scratch)
    try {
      const answer = applyFixes(list.map((f) => ({ rule: 'r', element: 'e', file: f.file, line: 1, message: 'm', fix: f })), { write: true })
      const after = Object.fromEntries(Object.keys(texts).map((name) => [name, readFileSync(name, 'utf8')]))
      return { fixes: list, answer, after }
    } finally {
      process.chdir(here0)
      rmSync(scratch, { recursive: true })
    }
  })
  const errors = [...util.getSystemErrorMap()]
    .filter(([n]) => [1, 2, 5, 13, 20, 21, 24, 28, 30, 36].includes(-n))
    .map(([n, [name, description]]) => [-n, name, description])
  write('apply_fixes', { texts, fixes, errors, node: process.version, platform: process.platform })
}

// ---- violation.ts: disambiguateIdentities, the identities it gives and the collisions it records,
// over findings that carry every member a finding may have ----
{
  const violation = await core('violation')
  const CREATED = ['rule', 'ruleId', 'element', 'file', 'line', 'message', 'because', 'suggestion', 'docs', 'codeFrame']
  const LATER = ['relatedFiles', 'identity', 'measured', 'measuredUnit', 'severity', 'bypassFilters']
  const made = (v) => Object.fromEntries([...CREATED.map((k) => [k, v[k]]), ...LATER.filter((k) => k in v).map((k) => [k, v[k]])])
  const entries = (v) => Object.entries(v).map(([k, x]) => [k, x === undefined ? null : x])
  const f = (rule, element, extra = {}) => ({ rule, element, file: 'src/a.ts', line: 1, message: `${element} is wrong`, ...extra })
  const full = { codeFrame: '> 1 | x', relatedFiles: ['src/b.ts'], measured: 2.5, measuredUnit: 'ms', because: 'b', suggestion: 's', docs: 'd' }
  const sets = [
    [f('r', 'a'), f('r', 'b')],
    [f('r', 'a', full), f('r', 'a', full)],
    [f('r', 'a'), f('r', 'a'), f('r', 'a'), f('s', 'a'), f('s', 'b'), f('s', 'a')],
    [f('r', 'a'), f('r', 'a', { identity: 'a#1' }), f('r', 'a')],
    [f('r::x', 'a'), f('r::x', 'a')],
    [f('r', 'a', { identity: 'p::q' }), f('r', 'a', { identity: 'p::q' })],
    [f('', ''), f('', '')],
  ]
  const disambiguated = sets.map((set) => {
    violation.resetIdentityCollisions()
    const out = violation.disambiguateIdentities(set.map(made))
    // Each finding given as the host's object and its keys, in order (`from_host`'s input).
    const given = set.map(made).map((v) => ({ object: v, keys: Object.keys(v) }))
    return { given, out: out.map(entries), collisions: violation.identityCollisions().map((c) => ({ ...c })) }
  })
  write('violation', { disambiguated })
}

// ---- node:path (posix), as eess calls it: resolve, relative, dirname, basename, normalize, join ----
{
  const { posix, win32 } = await import('node:path')
  const paths = ['', '.', '..', '/', '//', '///', 'a', 'a/', 'a//', '/a', '/a/', '//a', 'a/b', 'a/b/', '/a/b', 'a/./b', 'a/../b', '../a', '../../a/b', 'a/..', 'a/../..', '/..', '/../a', './', './a/', 'a/b/../../..', '.a/b', 'a/.../b', 'a/b/c/../d/']
  const cwd = '/w/x'
  write('paths', {
    cwd,
    resolve: paths.map((p) => [p, posix.resolve(cwd, p)]),
    relative: paths.flatMap((from) => ['a/b', '/w', '/w/x/a', '..', ''].map((to) => [from, to, posix.relative(posix.resolve(cwd, from), posix.resolve(cwd, to))])),
    dirname: paths.map((p) => [p, posix.dirname(p)]),
    basename: paths.map((p) => [p, posix.basename(p)]),
    normalize: paths.map((p) => [p, posix.normalize(p)]),
    // `isAbsolute` as source-roots.ts reads it: posix's or win32's.
    absolute: ['/a', '\\a', '\\\\server\\x', 'C:/a', 'c:\\a', 'z:/', 'C:', 'C:a', '1:/a', '_:/a', 'é:/a', 'a', '', './a', ':/a'].map((p) => [p, posix.isAbsolute(p) || win32.isAbsolute(p)]),
    join: [[], [''], ['', ''], ['a', ''], ['', 'a'], ['a', 'b'], ['/a', 'b'], ['a', '/b'], ['a/', '/b/'], ['..', 'a'], ['/', '..'], ['a', '..', '..'], ['.', '.'], ['a', './b/']].map((parts) => [parts, posix.join(...parts)]),
  })
}

// ---- JavaScript itself, as eess's text depends on it: String(number), trim and trimEnd, what `.`
// will not match, readFileSync's decoding, and RegExp's test (with lastIndex) and String(regex) ----
{
  const { readFileSync } = await import('node:fs')
  const crate = resolve(here, '../..')
  const numbers = [Infinity, -Infinity, NaN, 0, -0, 1, -1.5, 0.1, 100, 123.456, 1e21, 1.5e21, 123e18, 999999999999999900000, 1e-6, 1e-7, 0.000001234, 1.234e-7, 2 ** 53, 2 ** 64, 1e300, -1e-300, 5e-324, 1.7976931348623157e308, 12345678901234567890, 0.5, -0.000001]
  const spaced = [' a ', '\t\n\u000b\u000c\r a', 'a         　﻿', 'a​', 'a᠎', '', '   ', 'a b  ']
  const chars = ['\n', '\r', ' ', ' ', '\u0085', '\t', 'a', '\u000b']
  const patterns = [
    ['a', '', ['a', 'b', 'xa', 'A']],
    ['a', 'i', ['A', 'b']],
    ['a', 'g', ['aa', 'aa', 'aa', 'b', 'a']],
    ['a', 'y', ['ab', 'ba', 'ab', 'xa', 'a']],
    ['a', 'gy', ['aab', 'aab', 'aab', 'aab']],
    ['a', 'd', ['a', 'b']],
    ['.', 'g', ['😀', '😀', '😀', 'x']],
    ['\\uD83D', '', ['😀', 'x']],
    ['😀', 'g', ['x😀', 'x😀', 'x😀']],
    ['$', 'g', ['ab', 'cd', 'c', 'c']],
    ['b', 'g', ['abc', 'a', 'abc']],
    ['', '', ['x']],
    ['a/b', 'g', ['a/b']],
    ['a', 'yg', ['a']],
  ]
  write('js', {
    // Each number as `toExponential()` writes it (every digit it needs), which a test reads back
    // exactly; JSON's own number would be read back by serde_json's faster, inexact parse.
    numbers: numbers.map((n) => [Object.is(n, -0) ? '-0' : Number.isFinite(n) ? n.toExponential() : String(n), String(n)]),
    trim: spaced.map((t) => [t, t.trim(), t.trimEnd(), t.replace(/\s+/g, ' ')]),
    terminators: chars.map((c) => [c, !/./.test(c)]),
    decoded: { file: 'tests/eess_pool/files/invalid-utf8.txt', text: readFileSync(join(crate, 'tests/eess_pool/files/invalid-utf8.txt'), 'utf8') },
    regexes: patterns.map(([source, flags, texts]) => {
      const re = new RegExp(source, flags)
      // A host hands a pattern over as its `source` and `flags` (`$regex`), as the kernel cases do.
      return { source: re.source, flags: re.flags, shown: String(re), tests: texts.map((t) => [t, re.test(t), re.lastIndex]) }
    }),
  })
}

// ---- the kernel's smaller modules: collect-result.ts's merge and withSourceEmpty, code-frame.ts,
// errors.ts's isArchConfigError, dedupe-config-findings.ts, diff-aware.ts's diffAware where git
// cannot answer (or cannot start), exclusion-comments.ts, path-suffix.ts, glob-site.ts's stampGlobs, undecided.ts's
// membership and refuseUndecided, vacuity-findings.ts ----
{
  const { mkdtempSync, rmSync } = await import('node:fs')
  const { tmpdir } = await import('node:os')
  const crate = resolve(here, '../..')
  process.chdir(crate)
  const { collectResult, mergeCollectResults, hasEvidence } = await core('collect-result')
  const { withSourceEmpty } = await core('source-empty')
  const { generateCodeFrame } = await core('code-frame')
  const errors = await core('errors')
  const { dedupeConfigFindings } = await core('dedupe-config-findings')
  const diff = await core('diff-aware')
  const { parseExclusionComments } = await core('exclusion-comments')
  const { pathSuffixIndex } = await core('path-suffix')
  const { stampGlobs } = await core('glob-site')
  const undecided = await core('undecided')
  const vacuity = await core('vacuity-findings')
  const CREATED = ['rule', 'ruleId', 'element', 'file', 'line', 'message', 'because', 'suggestion', 'docs', 'codeFrame']
  const made = (v) => Object.fromEntries([...CREATED.map((k) => [k, v[k]]), ...['severity', 'bypassFilters'].filter((k) => k in v).map((k) => [k, v[k]])])
  const entries = (v) => Object.entries(v).map(([k, x]) => [k, x === undefined ? null : x])
  const evidence = (r) =>
    hasEvidence(r)
      ? Object.fromEntries(
          [['examined', r.examined], ['sourceEmpty', r.sourceEmpty === true || undefined], ['declaredEmpty', r.declaredEmpty === true || undefined], ['notRun', r.notRun === true || undefined], ['deadGlob', r.deadGlob], ['undecided', r.undecided || undefined]].filter(([, x]) => x !== undefined),
        )
      : null
  const finding = { rule: 'r', element: 'a', file: 'src/a.ts', line: 1, message: 'a is wrong' }
  const receipt = ([n, ev]) => (ev === null ? Array.from({ length: n }, () => made(finding)) : collectResult(Array.from({ length: n }, () => made(finding)), ev))
  const shownReceipt = (r) => ({ violations: r.length, evidence: evidence(r) })
  const parts = [
    [[0, { examined: 0 }], [0, { examined: 2 }]],
    [[0, { examined: 0 }]],
    [[1, { examined: 0 }], [0, { examined: 0 }]],
    [[0, { examined: 0, sourceEmpty: true }], [0, { examined: 1 }]],
    [[0, { examined: 0, notRun: true }], [0, { examined: 0, declaredEmpty: true }]],
    [[0, { examined: 0, notRun: true }], [0, { examined: 0, notRun: true }]],
    [[0, { examined: 0, declaredEmpty: true }], [0, { examined: 0, sourceEmpty: true }]],
    [[2, null], [0, { examined: 3 }]],
    [[0, { examined: 2, sourceEmpty: true }]],
    [[1, { examined: 2, sourceEmpty: true }], [0, { examined: 1, declaredEmpty: true }]],
  ]
  const merged = parts.map((list) => ({ parts: list, answer: shownReceipt(mergeCollectResults(list.map(receipt))) }))
  const sourceEmpty = [
    [false, [1, { examined: 1 }]], [true, [0, { examined: 0, declaredEmpty: true, undecided: 2 }]], [true, [0, { examined: 0, notRun: true }]],
    [true, [1, { examined: 3 }]], [true, [0, null]], [true, [1, { examined: 0, deadGlob: 'x/**' }]],
  ].map(([loaded, r]) => ({ loadedNothing: loaded, receipt: r, answer: shownReceipt(withSourceEmpty(loaded, receipt(r))) }))
  const source = 'one\ntwo\nthree\nfour\nfive'
  const frames = [0, 1, 3, 5, 6, 99].map((line) => [line, generateCodeFrame(source, line)])
  const configErrors = [
    ['ArchConfigError', errors.isArchConfigError(new errors.ArchConfigError('report', 'bad'))],
    ['ArchRuleError', errors.isArchConfigError(new errors.ArchRuleError([]))],
    ['Error', errors.isArchConfigError(new Error('x'))],
  ]
  const config = (rule, element, extra = {}) => ({ rule, element, file: 'f.ts', line: 1, message: 'm', bypassFilters: true, severity: 'error', ...extra })
  const dedupe = [
    [config('', 'a'), config('', 'a')],
    [config('unnamed', 'a'), config('unnamed', 'a')],
    [config('r', ''), config('r', '')],
    [config('r', 'unnamed'), config('r', 'unnamed')],
    [config('r', 'a'), config('r', 'a'), config('s', 'a')],
    [config('x', 'a', { ruleId: '' }), config('y', 'a', { ruleId: '' })],
    [config('x', 'a', { ruleId: 'id' }), config('y', 'a', { ruleId: 'id' })],
  ].map((set) => ({ set: set.map(made), answer: dedupeConfigFindings(set.map(made)).map(entries) }))
  // diffAware where git cannot answer: a folder that does not exist, and one no repository holds.
  const notARepo = mkdtempSync(join(tmpdir(), 'eess-pool-norepo-'))
  const diffs = []
  const aFile = join(crate, 'Cargo.toml')
  // A repository whose HEAD changed two files since `base` (the same steps as the test's).
  const repo = mkdtempSync(join(tmpdir(), 'eess-pool-repo-'))
  const git = (...args) => execFileSync('git', ['-c', 'user.name=eess', '-c', 'user.email=eess@example.invalid', '-c', 'commit.gpgsign=false', ...args], { cwd: repo, stdio: 'pipe' })
  git('init', '-q', '-b', 'main')
  writeFileSync(join(repo, 'a.txt'), '1\n')
  git('add', '.')
  git('commit', '-q', '-m', 'one')
  git('branch', 'base')
  writeFileSync(join(repo, 'a.txt'), '2\n')
  writeFileSync(join(repo, 'b.txt'), 'b\n')
  git('add', '.')
  git('commit', '-q', '-m', 'two')
  for (const [cwd, base] of [['/eess-pool-no-such-folder', 'main'], [notARepo, 'dev'], [aFile, 'main'], [repo, 'base'], [repo, 'main']]) {
    const real = process.cwd
    process.cwd = () => cwd
    const writes = []
    const err = process.stderr.write
    process.stderr.write = (t) => (writes.push(String(t)), true)
    try {
      const filter = diff.diffAware(base)
      const named = { [notARepo]: '(a new temporary folder)', [aFile]: "(the crate's Cargo.toml)", [repo]: '(a new repository)' }
      diffs.push({ cwd: named[cwd] ?? cwd, base, size: filter.size, stderr: writes })
    } finally {
      process.cwd = real
      process.stderr.write = err
    }
  }
  rmSync(notARepo, { recursive: true })
  rmSync(repo, { recursive: true })
  const comments = ['// eess-exclude -start r: why\nx\n', '// eess-exclude -end r: why\nx\n', '// eess-exclude r -start: why\nx\n'].map((text) => [text, parseExclusionComments(text, 'a.ts')])
  const known = ['src/a.ts', 'lib/a.ts', 'a.ts', 'docs/x/b.md', 'b.md/c', 'src/a.ts']
  const suffixes = ['a.ts', 'src/a.ts', 'x/b.md', 'b.md', 'c', '', '/a.ts', 'z.ts', 'ts', 'b.md/c'].map((w) => [w, pathSuffixIndex(known).resolve(w)])
  const tree = { op: 'any', children: [{ glob: 'src/**', kind: 'file-path' }, { opaque: true }, { op: 'all', children: [{ glob: 'lib/*', kind: 'parent-dir', polarity: 'negative', base: 'absolute' }] }] }
  const stamped = stampGlobs(tree, 'condition', (g) => `from ${g.glob}`)
  // Predicates as tables: element -> 'yes', 'no' or the message of why it cannot be judged.
  const predicate = (answer) => ({
    test: () => answer === 'yes',
    ...(answer === 'yes' || answer === 'no' ? {} : { undecided: () => [{ file: 'f.ts', line: 2, element: 'e', message: answer }] }),
  })
  const answers = ['yes', 'no', 'cannot tell', 'cannot see']
  const memberships = []
  for (const op of ['all', 'any']) {
    memberships.push([op, [], undecided.membership([], op, 'e')])
    for (const a of answers) for (const b of answers) memberships.push([op, [a, b], undecided.membership([predicate(a), predicate(b)], op, 'e')])
  }
  const cause = (m) => ({ file: 'f.ts', line: 1, element: 'e', message: m })
  const refusals = [[[], 'pick()'], [[cause('one')], 'pick()'], [[cause('one'), cause('two'), cause('three')], { name: 'count()', remedy: 'or count by hand' }]].map(([list, door]) => {
    try {
      undecided.refuseUndecided(list, door)
      return { undecided: list, door, thrown: null }
    } catch (e) {
      return { undecided: list, door, thrown: e.message }
    }
  })
  const facts = (rule, id, reason) => ({ ruleClass: { name: 'RuleBuilder' }, reason, describeRule: () => ({ rule, id }) })
  const vacuities = []
  for (const f of [facts(undefined, undefined, undefined), facts('files are fine', undefined, 'why'), facts('files are fine', 'my/id', undefined)]) {
    const shown = { rule: f.describeRule().rule ?? null, id: f.describeRule().id ?? null, reason: f.reason ?? null }
    vacuities.push({ facts: shown, call: 'zeroExamined', answer: entries(vacuity.zeroExaminedViolation(f)) })
    vacuities.push({ facts: shown, call: 'cardinalitySelectorFault', answer: entries(vacuity.cardinalitySelectorFaultViolation(f, { origin: "'src/**'", cause: 'it matches nothing', remedy: 'fix the glob' })) })
  }
  write('rest', { merged, sourceEmpty, source, frames, configErrors, dedupe, diffs, comments, known, suffixes, tree, stamped, memberships, refusals, vacuities })
}

// ---- eess-ts's baseline (`packages/ts/src/helpers/baseline.ts`, as eess-main builds it): the
// findings `filterNew` makes about the baseline itself (a baseline that matched nothing, a rule whose
// description changed, an accepted measurement in a unit this run no longer gives), each as the
// object eess-ts builds, [key, value] in order (finding 5411). Each baseline is written by eess's own
// `generateBaseline`, its text kept (`text`, the folder written `<DIR>`), and read back with
// `withBaseline`; the findings are the same in the replay's folder but for `<DIR>` in a message. ----
{
  const { mkdtempSync, readFileSync, rmSync } = await import('node:fs')
  const { tmpdir } = await import('node:os')
  const { generateBaseline, withBaseline } = await import(pathToFileURL(join(eess, 'packages/ts/dist/helpers/baseline.js')).href)
  const entries = (v) => Object.entries(v).map(([k, x]) => [k, x === undefined ? null : x])
  const finding = (more) => ({ rule: 'methods should be short', element: 'A.m', file: 'src/a.ts', line: 3, message: 'A.m is long', ...more })
  const scenarios = [
    ['matched nothing', [finding({})], [finding({ element: 'B.n', message: 'B.n is long' })]],
    ['description changed', [finding({ rule: 'old' })], [finding({ rule: 'new' })]],
    ['measurement unit changed', [finding({ identity: 'src/a.ts::A.m::length', measured: 40, measuredUnit: 'lines' })], [finding({ identity: 'src/a.ts::A.m::length', measured: 40, measuredUnit: 'statements' })]],
  ]
  const said = []
  for (const [name, accepted, run] of scenarios) {
    const dir = mkdtempSync(join(tmpdir(), 'eess-pool-baseline-'))
    const file = join(dir, 'baseline.json')
    generateBaseline(accepted, file, { root: dir })
    const text = readFileSync(file, 'utf8').split(dir).join('<DIR>')
    const out = withBaseline(file).filterNew(run).map((v) => JSON.parse(JSON.stringify(entries(v)).split(dir).join('<DIR>')))
    said.push({ name, text, run, filtered: out })
    rmSync(dir, { recursive: true, force: true })
  }
  write('baseline', { said })
}
