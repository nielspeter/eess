// The calls of eess-ts's own tests whose inputs are the caller's own functions or objects (a rule
// object written by hand, a diff filter, a workspace changed in memory), which no data case can
// carry: each made here as the test makes it, of a built eess-ts package, so that stock eess's
// answer is recorded (`record/ts-host-cases.mjs`, into `cases/host/eess-ts.json`) and the native
// package's is compared with it (`replay/ts-host-cases.mjs`). Each scenario is `(pkg) => answer`,
// `pkg`: `{ ts, core, load(rel), Project, SyntaxKind, eess }`; what it writes on stderr and what it throws are
// part of the answer. Run with the working directory `<eess>/packages/ts`, as the tests are.
import path from 'node:path'

/** `fn()`'s value, what it wrote on stderr, and what it threw (`{ name, message }`), as data. */
function answered(fn) {
  const written = []
  const write = process.stderr.write
  process.stderr.write = (chunk) => {
    written.push(String(chunk))
    return true
  }
  let value
  let threw
  try {
    value = fn()
  } catch (error) {
    threw = { name: error?.name, message: error?.message }
  } finally {
    process.stderr.write = write
  }
  return JSON.parse(JSON.stringify({ value, stderr: written.join(''), threw }))
}

export const scenarios = {
  /**
   * `tests/cli/diff-disclosure.test.ts` › checkAll discloses too › names the count for the whole array
   * (finding 5272). Its files are relative to the package, so the report's paths do not depend on how
   * deep the eess clone lies (the test's `/a.ts` wrote one `../` per folder of the clone's path).
   */
  'checkAll-diff-notice-over-the-whole-array': ({ ts, core }) => {
    const v = (file) => ({ rule: 'test', element: 'Foo', file, line: 1, message: `violation in ${file}` })
    const plainFilter = (keep, changedFileCount = keep.length) => ({
      filterToChanged: (violations) => violations.filter((x) => keep.includes(x.file)),
      size: changedFileCount,
      baseBranch: 'main',
    })
    const rules = [
      { violations: () => core.collectResult([v('src/a.ts')], { examined: 1 }) },
      { violations: () => core.collectResult([v('src/b.ts'), v('src/c.ts')], { examined: 1 }) },
    ]
    return answered(() => ts.checkAll(rules, { diff: plainFilter(['src/a.ts'], 1) }))
  },

  /** `tests/core/assertion-gate.test.ts` › a duck-typed DiagnosableRule with no advice hook gets TerminalBuilder's text (findings 5272, 5252). */
  'diagnose-of-a-rule-object-written-by-hand': ({ ts, core }) => {
    const ducked = { assertsSomething: () => false, violations: () => core.collectResult([], { examined: 0 }) }
    return answered(() => ({
      findings: ts.diagnose([ducked]),
      advice: ts.TerminalBuilder.prototype.assertionAdvice.call(ducked),
    }))
  },

  /** `tests/core/evidence-at-every-seam.test.ts` › resolvers reports through diagnose(): the facts of a rule whose selection reads a type (finding 5252). */
  'facts-of-a-rule-that-reads-a-type': async ({ ts, load, eess }) => {
    const { resolvers } = await load('graphql/index.js')
    const rule = () =>
      resolvers(ts.project(path.join(eess, 'packages/ts/tests/fixtures/graphql/tsconfig.json')), '**/*.ts')
        .that()
        .resolveFieldReturning(/ZZZ_NOTHING_MATCHES/)
        .should()
        .contain(ts.call('nothing.atAll'))
    return answered(() => rule().assertsSomething())
  },

  /**
   * `assertionAdvice()` asked of rules that assert: eess-ts's builder's own text, which it gives
   * whether or not the rule asserts (`assertionAdviceOf`, `GraphQLRuleBuilder`'s override); found
   * beside finding 5252 (finding 5330).
   */
  'assertionAdvice-of-rules-that-assert': async ({ ts, load, eess }) => {
    const { resolvers } = await load('graphql/index.js')
    const graphql = ts.project(path.join(eess, 'packages/ts/tests/fixtures/graphql/tsconfig.json'))
    const poc = ts.project(path.join(eess, 'packages/ts/tests/fixtures/poc/tsconfig.json'))
    return answered(() => [
      resolvers(graphql, '**/*.ts').should().contain(ts.call('nothing.atAll')).assertionAdvice(),
      ts.functions(poc).should().notExist().assertionAdvice(),
      ts.classes(poc).should().beExported().assertionAdvice(),
    ])
  },

  /** `tests/helpers/comment-matcher-reports-every-hit.test.ts` › reports per-hit lines at function scope too (finding 5252). */
  'functionNotContain-of-a-comment-on-the-functions-selected': async ({ ts, load, Project, eess }) => {
    const { functionNotContain } = await load('conditions/body-analysis-function.js')
    const { comment } = await load('helpers/matchers.js')
    const tsconfigPath = path.join(eess, 'packages/ts/tests/fixtures/comments/tsconfig.json')
    const tsMorphProject = new Project({ tsConfigFilePath: tsconfigPath })
    const p = { tsConfigPath: tsconfigPath, _project: tsMorphProject, getSourceFiles: () => tsMorphProject.getSourceFiles() }
    return answered(() => {
      const fn = ts.functions(p).that().haveNameMatching(/^outer$/).subjects()
      return functionNotContain(comment('@ts-ignore')).evaluate([...fn], { rule: 'test rule' })
    })
  },

  /** `tests/predicates/module-workspace-roots.test.ts` › importFrom matches an importer whose target resolves relative to ITS OWN package root (finding 5252). */
  'importFrom-in-a-workspace-changed-in-memory': async ({ load, eess }) => {
    const { workspace } = await load('core/project.js')
    const { importFrom } = await load('predicates/module.js')
    const fixture = path.join(eess, 'packages/ts/tests/fixtures/workspace-roots')
    const ws = workspace([path.join(fixture, 'packages/alpha/tsconfig.json'), path.join(fixture, 'packages/beta/tsconfig.json')])
    const alphaConsumer = ws._project.createSourceFile(
      path.join(fixture, 'packages/alpha/src/consumer.ts'),
      "import { alphaApi } from './api/handler.js'\nconsole.log(alphaApi)\n",
      { overwrite: true },
    )
    const betaConsumer = ws._project.createSourceFile(
      path.join(fixture, 'packages/beta/src/consumer.ts'),
      "import { betaApi } from './api/handler.js'\nconsole.log(betaApi)\n",
      { overwrite: true },
    )
    return answered(() => [
      importFrom('src/api/**').test(alphaConsumer),
      importFrom('src/api/**').test(betaConsumer),
      importFrom('src/elsewhere/**').test(alphaConsumer),
    ])
  },

  /**
   * eess-ts's base `zeroSubjectsViolation(project)` and `zeroSubjectsAdvice()`, called through
   * `super` by a builder class written outside eess-ts that overrides them, and asked of one that
   * does not (finding 5324): its finding over a rule that examined nothing, each with its keys.
   */
  'zeroSubjects-base-methods-through-super': ({ ts, core, Project }) => {
    const loaded = (n) => {
      const p = new Project({ useInMemoryFileSystem: true })
      for (let i = 0; i < n; i++) p.createSourceFile(`/stub/f${i}.ts`, 'export const a = 1\n')
      return { tsConfigPath: '/stub/tsconfig.json', _project: p, getSourceFiles: () => p.getSourceFiles() }
    }
    class Mine extends ts.RuleBuilder {
      getElements() {
        return ['alpha', 'beta'].map((name) => ({ name, file: `src/${name}.ts`, line: 1 }))
      }
      withPredicate(p) {
        return this.addPredicate(p)
      }
      withCondition(c) {
        return this.addCondition(c)
      }
    }
    class Wrapped extends Mine {
      zeroSubjectsAdvice() {
        return `Mine says: ${super.zeroSubjectsAdvice()}`
      }
      zeroSubjectsViolation(project) {
        const v = super.zeroSubjectsViolation(project)
        return { ...v, message: `[mine] ${v.message}` }
      }
    }
    class Elsewhere extends Mine {
      zeroSubjectsViolation() {
        return super.zeroSubjectsViolation(loaded(0))
      }
    }
    class Terminal extends ts.TerminalBuilder {
      collectViolations() {
        return core.collectResult([], { examined: 0 })
      }
      zeroSubjectsViolation(project) {
        return { ...super.zeroSubjectsViolation(project), element: 'mine' }
      }
    }
    const none = { description: 'named z', test: (e) => e.name.startsWith('z') }
    const fail = {
      description: 'always fails',
      evaluate: (els, ctx) => els.map((e) => ({ rule: ctx.rule, element: e.name, file: e.file, line: e.line, message: 'violated' })),
    }
    const keyed = (r) => [...r].map((v) => ({ keys: Object.keys(v), ...v }))
    return answered(() => ({
      wrapped: keyed(new Wrapped(loaded(3)).withPredicate(none).should().withCondition(fail).violations()),
      named: keyed(new Wrapped(loaded(1)).withPredicate(none).should().withCondition(fail).rule({ id: 'mine/zero' }).violations()),
      elsewhere: keyed(new Elsewhere(loaded(2)).withPredicate(none).should().withCondition(fail).violations()),
      terminal: keyed(new Terminal().violations()),
      advice: new Mine(loaded(3)).withPredicate(none).should().withCondition(fail).zeroSubjectsAdvice(),
    }))
  },

  /** `select()` of `classes()` and `types()` builders whose plan reads a type, each through TypeScript's checker (finding 5501). */
  'select-of-rules-that-read-a-type': ({ ts, eess }) => selectedOf(ts, eess, (key) => !key.startsWith('functions')),

  /** `select()` of `functions()` builders whose plan reads a type (findings 5501, 5503). */
  'select-of-functions-rules-that-read-a-type': ({ ts, eess }) => selectedOf(ts, eess, (key) => key.startsWith('functions')),

  /** `subjects()` of the same builders (finding 5501). */
  'subjects-of-rules-that-read-a-type': ({ ts, eess }) => eachAnswered(typeReadingRules(ts, eess), (rule) => [...rule().subjects()].map((e) => e.getName())),

  /** `examinedUnits()` of the same builders (finding 5501). */
  'examinedUnits-of-rules-that-read-a-type': ({ ts, eess }) => eachAnswered(typeReadingRules(ts, eess), (rule) => rule().examinedUnits()),

  /**
   * `zeroSubjectsAdvice()` of builders that read a type and examine nothing, as the check gate asks
   * it (finding 5501; of a rule that examines something, `zeroSubjectsAdvice-of-rules-that-examine-something`).
   */
  'zeroSubjectsAdvice-of-empty-rules-that-read-a-type': ({ ts, eess }) => {
    const p = () => poc(ts, eess)
    const empty = {
      typesExtendType: () => ts.types(p()).that().extendType('Base').should().beExported(),
      typesReadonly: () => ts.types(p()).that().haveNameMatching(/^Nothing$/).should().haveOnlyReadonlyProperties(),
      classesMaxProperties: () => ts.classes(p()).that().haveNameMatching(/^Nothing$/).should().maxProperties(1),
      functionsHaveReturnType: () => ts.functions(p()).that().haveReturnType(/^NoSuchType$/).should().beExported(),
      functionsHaveReturnTypeMatching: () => ts.functions(p()).that().haveNameMatching(/^nothing$/).should().haveReturnTypeMatching(ts.isString()),
    }
    return eachAnswered(empty, (rule) => rule().zeroSubjectsAdvice())
  },

  /**
   * `zeroSubjectsAdvice()` of rules that examine something: the method is public, and stock gives
   * each family's words whatever the rule examined (finding 5502). Each family the words differ by:
   * its unit, whether it names a project, its narrowing, its declaration's spelling.
   */
  'zeroSubjectsAdvice-of-rules-that-examine-something': async ({ ts, load, eess }) => {
    const { resolvers, schemaFromSDL } = await load('graphql/index.js')
    const at = (rel) => ts.project(path.join(eess, 'packages/ts/tests/fixtures', rel, 'tsconfig.json'))
    const sdl = 'type Query { users(limit: Int): [String] }'
    const rules = {
      ...typeReadingRules(ts, eess),
      functions: () => ts.functions(poc(ts, eess)).should().beExported(),
      classes: () => ts.classes(poc(ts, eess)).should().beExported(),
      classesDeclared: () => ts.classes(poc(ts, eess)).should().beExported().rule({ id: 'mine/classes', declarationSpelling: 'overrides.classes.expectEmpty' }),
      modules: () => ts.modules(poc(ts, eess)).should().notImportFrom('**/nowhere/**'),
      calls: () => ts.calls(poc(ts, eess)).should().notExist(),
      duplicateBodies: () => ts.smells.duplicateBodies(at('smells/duplicate-bodies')),
      duplicateBodiesNarrowed: () => ts.smells.duplicateBodies(at('smells/duplicate-bodies')).minLines(3).ignoreTests(),
      inconsistentSiblings: () => ts.smells.inconsistentSiblings(at('smells/inconsistent-siblings')).forPattern(ts.call('this.extractCount')).minLines(2),
      crossLayer: () => ts.crossLayer(at('cross-layer')).layer('routes', '**/src/routes/**').layer('schemas', '**/src/schemas/**').mapping(() => true).forEachPair().should(ts.haveMatchingCounterpart()),
      slices: () => ts.slices(at('slices')).matching('src/(*)/**').should().beFreeOfCycles(),
      tsconfig: () => ts.tsconfig(poc(ts, eess)).requires({ strict: true }),
      crossProject: () => ts.crossProject(poc(ts, eess)).side('a', ['x', 'y']).side('b', ['x']).should().beComplete(),
      resolvers: () => resolvers(at('graphql'), '**/*.ts').should().contain(ts.call('nothing.atAll')),
      schema: () => schemaFromSDL(sdl).queries().should().acceptArgs('limit'),
    }
    return eachAnswered(rules, (rule) => rule().zeroSubjectsAdvice())
  },

  /**
   * `select()` of `functions()` builders that read no type, and of `within(…).functions()`: the
   * functions `subjects()` hands, with `sourceEmpty` (finding 5503); one with a predicate written by
   * hand, and one over a project that loaded nothing.
   */
  'select-of-functions-rules': ({ ts, eess }) => {
    const p = () => poc(ts, eess)
    const empty = () => ts.project(path.join(eess, 'packages/ts/tests/fixtures/empty-project/tsconfig.json'))
    const opts = { label: 'picked', identify: (e) => ({ name: e.getName(), file: 'f', line: 1 }) }
    const named = (sel) => ({ label: sel.label, names: [...sel.elements].map((e) => sel.identify(e).name), sourceEmpty: sel.sourceEmpty ?? null })
    const rules = {
      all: () => ts.functions(p()),
      byName: () => ts.functions(p()).that().haveNameMatching(/find|create/),
      exported: () => ts.functions(p()).that().areExported().should().haveNameMatching(/^[a-z]/),
      handWritten: () => ts.functions(p()).that().satisfy(ts.definePredicate('is long-named', (f) => (f.getName() ?? '').length > 8)),
      within: () => ts.within(ts.calls(ts.project(path.join(eess, 'packages/ts/tests/fixtures/calls/tsconfig.json')))).functions(),
      withinNamed: () => ts.within(ts.calls(ts.project(path.join(eess, 'packages/ts/tests/fixtures/calls/tsconfig.json')))).functions().that().haveNameMatching(/^handler$/),
      empty: () => ts.functions(empty()),
    }
    return eachAnswered(rules, (rule) => named(rule().select(opts)))
  },

  /**
   * `subjects()`, `select()` and `examinedUnits()` of selections that hold a selector glob that can
   * never match (findings 5851, 5852), and of the same selections with a condition, beside the rule
   * run: eess-ts reads each query off `filterElements()`, with no dead-selector gate (the gate is
   * the rule run's, `terminal-execution.ts`). Of `functions()` and `classes()` of the `poc` fixture
   * (each shape: {@link deadGlobQueries}), but those that ask a predicate written by hand before the
   * glob, and of `resolvers()` whose discovery glob can never match, beside a type read.
   */
  'queries-of-selections-whose-selector-glob-can-never-match': async ({ ts, load, eess }) => {
    const { resolvers } = await load('graphql/index.js')
    const p = () => poc(ts, eess)
    const out = deadGlobQueries(
      ts,
      {
        functions: [() => ts.functions(p()), (b) => (b === null ? ts.haveReturnType(/Promise/) : b.haveReturnType(/Promise/))],
        classes: [() => ts.classes(p())],
      },
      (shape) => !ASKED_BEFORE_THE_GLOB.includes(shape),
    )
    // `resolvers()` has no predicate written by hand: its discovery glob, beside a type read.
    const graphql = () => ts.project(path.join(eess, 'packages/ts/tests/fixtures/graphql/tsconfig.json'))
    const deadDiscovery = () => resolvers(graphql(), DEAD_GLOB).that().resolveFieldReturning(/Promise/)
    const contains = (b) => b.should().contain(ts.call('nothing.atAll'))
    const ofResolvers = {
      examinedUnits: (b) => b.examinedUnits(),
      examinedUnitsWithCondition: (b) => contains(b).examinedUnits(),
      violations: (b) => [...contains(b).violations()].map((v) => ({ element: v.element, message: v.message })),
    }
    for (const [query, ask] of Object.entries(ofResolvers)) {
      out[`resolvers-deadDiscoveryTypeRead-${query}`] = answered(() => ask(deadDiscovery()))
    }
    return out
  },

  /**
   * The same queries where a predicate written by hand stands before the glob that can never match
   * (findings 5852, 4431): eess-ts asks it of every element (`asked`), and its throw is the query's.
   */
  'queries-of-selections-asking-a-predicate-before-a-selector-glob-that-can-never-match': ({ ts, eess }) =>
    deadGlobQueries(
      ts,
      { functions: [() => ts.functions(poc(ts, eess))], classes: [() => ts.classes(poc(ts, eess))] },
      (shape) => ASKED_BEFORE_THE_GLOB.includes(shape),
    ),

  /** The same queries of `types()` selections, every shape (findings 5851, 5852; {@link deadGlobQueries}). */
  'queries-of-types-selections-whose-selector-glob-can-never-match': ({ ts, eess }) =>
    deadGlobQueries(ts, {
      types: [() => ts.types(poc(ts, eess)), (b) => (b === null ? ts.haveProperty('id') : b.haveProperty('id'))],
    }),

  /**
   * A predicate written by hand after a type read (finding 5876): eess-ts reads the selection's
   * predicates in order, element by element, so the predicate is asked only of the elements the
   * read kept, and its throw is the query's only there (`asked`: each element it was asked of, by
   * file, line and name, once; how often is not promised, ADR-025 amendment 2 clause 10). Of
   * `functions()` and `types()` of `poc`, the read before the predicate, under `not(…)` and beside
   * it in `or(…)`, and after it as the control; and of a held project whose program holds its
   * JavaScript file (`allowJs`, {@link heldWithJavaScript}).
   */
  'a-predicate-written-by-hand-after-a-type-read-is-asked-of-what-the-read-keeps': ({ ts, eess, Project }) => {
    const p = () => poc(ts, eess)
    const fns = {
      readThenLogged: (h) => ts.functions(p()).that().haveReturnType(/Promise/).satisfy(h.logged()),
      readKeepsNoneThenThrows: (h) => ts.functions(p()).that().haveReturnType(/NoSuchType/).satisfy(h.throws()),
      parameterReadThenLogged: (h) => ts.functions(p()).that().haveParameterOfType(0, ts.isString()).satisfy(h.logged()),
      notReadThenLogged: (h) => ts.functions(p()).that().satisfy(ts.not(ts.haveReturnType(/Promise/))).satisfy(h.logged()),
      readOrLogged: (h) => ts.functions(p()).that().satisfy(ts.or(ts.haveReturnType(/Promise/), h.logged())),
      loggedThenRead: (h) => ts.functions(p()).that().satisfy(h.logged()).haveReturnType(/Promise/),
      typesReadThenLogged: (h) => ts.types(p()).that().haveProperty('id').satisfy(h.logged()),
      typesReadKeepsNoneThenThrows: (h) => ts.types(p()).that().haveProperty('noSuchProperty').satisfy(h.throws()),
      typesNotReadThenLogged: (h) => ts.types(p()).that().satisfy(ts.not(ts.haveProperty('id'))).satisfy(h.logged()),
      ...heldWithJavaScript(ts, Project, 'allowJsBundler', { strict: true, allowJs: true, module: 99, moduleResolution: 100 }),
    }
    return askedOf(ts, fns)
  },

  /**
   * The same over a held project whose JavaScript file is outside TypeScript's program (findings
   * 5876, 5704; {@link heldWithJavaScript}): eess-ts's read throws at that file's function, so a
   * predicate written by hand is asked of the elements before it (after the read, of those the read
   * kept; before it, of each, and of that function), and the read's throw is the query's.
   */
  'a-predicate-written-by-hand-beside-a-type-read-of-a-held-javascript-file-outside-its-program': ({ ts, Project }) =>
    askedOf(ts, heldWithJavaScript(ts, Project, 'none', { strict: true })),

  /**
   * A predicate written by hand before a type read, over a held project of TypeScript files
   * between two JavaScript files outside its program (finding 5913; {@link heldBetweenJavaScript}):
   * where the predicate does not keep a JavaScript file's function, eess-ts's read is not asked of
   * it, nothing throws there, and the predicate is asked of the functions after it: kept by none,
   * by the first and not the second, throwing at a function after the first, and in `or(…)` before
   * the read.
   */
  'a-predicate-written-by-hand-asked-past-a-held-javascript-file-s-function-that-does-not-throw': ({ ts, Project }) => {
    const held = heldBetweenJavaScript(Project)
    const js = ['make', 'build']
    return askedOf(ts, {
      keepsNoJavaScriptThenRead: (h) => ts.functions(held()).that().satisfy(h.loggedBut(js)).haveReturnType(/number/),
      keepsTheSecondJavaScriptThenRead: (h) => ts.functions(held()).that().satisfy(h.loggedBut(['make'])).haveReturnType(/number/),
      keepsNoJavaScriptThrowsPastIt: (h) => ts.functions(held()).that().satisfy(h.throwsAt('last', js)).haveReturnType(/number/),
      loggedOrRead: (h) => ts.functions(held()).that().satisfy(ts.or(h.logged(), ts.haveReturnType(/number/))),
    })
  },

  /**
   * Two predicates written by hand, the second throwing (found fixing finding 5913): eess-ts reads
   * the selection element by element, so the second throws at the first element the first keeps,
   * and the first is asked of the elements up to it only. Of `poc`'s functions and classes.
   */
  'two-predicates-written-by-hand-the-second-throwing': ({ ts, eess }) =>
    askedOf(ts, {
      functions: (h) => ts.functions(poc(ts, eess)).that().satisfy(h.logged()).satisfy(h.throws()),
      classes: (h) => ts.classes(poc(ts, eess)).that().satisfy(h.logged()).satisfy(h.throws()),
    }),

  /**
   * `extend()` and `implement()` as predicates beside a predicate written by hand over a held
   * project whose JavaScript file is outside its program (finding 5914; {@link heldClassesWithJavaScript}):
   * eess-ts reads the selection element by element, so the read's throw at that file's class comes
   * after the predicate is asked of the classes before it, and a throw of the predicate's there is
   * the query's.
   */
  'a-predicate-written-by-hand-beside-a-heritage-read-of-a-held-javascript-file-outside-its-program': ({ ts, Project }) => {
    const held = heldClassesWithJavaScript(Project)
    return askedOf(ts, {
      extendThenLogged: (h) => ts.classes(held()).that().extend('Base').satisfy(h.logged()),
      extendThenThrows: (h) => ts.classes(held()).that().extend('Base').satisfy(h.throws()),
      loggedThenExtend: (h) => ts.classes(held()).that().satisfy(h.logged()).extend('Base'),
      keepsNoJavaScriptThenExtend: (h) => ts.classes(held()).that().satisfy(h.loggedBut(['Made'])).extend('Base'),
      implementThenThrows: (h) => ts.classes(held()).that().implement('Shape').satisfy(h.throws()),
      loggedThenImplement: (h) => ts.classes(held()).that().satisfy(h.logged()).implement('Shape'),
    })
  },

  /**
   * A condition's matcher written by hand over a selection that holds predicates written by hand
   * (finding 5877): eess-ts evaluates a rule's conditions over the elements its selection kept
   * (`filterElements()`, then each condition), so the matcher is asked only of nodes of those
   * (`asked`: each node, by file, line, kind and text, once): the rule run of each of
   * {@link matchersAfterPredicates}.
   */
  'a-condition-s-matcher-written-by-hand-is-asked-of-what-the-selection-keeps': ({ ts, eess, SyntaxKind }) =>
    askedOf(ts, matchersAfterPredicates(ts, eess, SyntaxKind), { queries: ['violations'] }),

  /**
   * `examinedUnits()` of the same rules (finding 5877's {@link matchersAfterPredicates}): eess-ts
   * reads it off `filterElements()`, so no condition's matcher is asked.
   */
  'examinedUnits-of-rules-whose-condition-asks-a-matcher-written-by-hand': ({ ts, eess, SyntaxKind }) =>
    askedOf(ts, matchersAfterPredicates(ts, eess, SyntaxKind), { queries: ['examinedUnits'] }),

  /**
   * `isAbstract()` of the native view's classes and their members, read by a function written by
   * hand (finding 5512): of `poc`'s classes, and of a project on disk with every form ts-morph
   * gives the method (an abstract class, default-exported and decorated; abstract members of each
   * kind; a class expression).
   */
  'isAbstract-of-classes-and-their-members': async ({ ts, eess }) => {
    const { mkdtempSync, writeFileSync, mkdirSync, rmSync } = await import('node:fs')
    const { tmpdir } = await import('node:os')
    const dir = mkdtempSync(path.join(tmpdir(), 'eess-host-abstract-'))
    mkdirSync(path.join(dir, 'src'))
    writeFileSync(path.join(dir, 'tsconfig.json'), JSON.stringify({ compilerOptions: { experimentalDecorators: true }, include: ['src'] }))
    writeFileSync(
      path.join(dir, 'src', 'shapes.ts'),
      [
        'declare function tag(): ClassDecorator',
        '/** A shape. */',
        'export abstract class Shape {',
        '  abstract area(): number',
        '  protected abstract readonly sides: number',
        '  abstract get name(): string',
        '  abstract set name(v: string)',
        '  describe(): string { return this.name }',
        '  static of(): void {}',
        '}',
        'export default abstract class Base {}',
        '@tag() abstract class Tagged {}',
        'export class Square extends Shape {',
        '  area(): number { return 1 }',
        '  protected readonly sides = 4',
        '  get name(): string { return "square" }',
        '  set name(v: string) {}',
        '}',
        'export const Anonymous = class { run(): void {} }',
        'export type Make = abstract new () => Shape',
        '',
      ].join('\n'),
    )
    const own = ts.project(path.join(dir, 'tsconfig.json'))
    const abstractOf = ts.definePredicate('is abstract', (c) => c.isAbstract())
    const names = (sel) => [...sel.elements].map((e) => sel.identify(e).name)
    const opts = { label: 'abstract', identify: (e) => ({ name: e.getName() ?? '<anonymous>', file: 'f', line: 1 }) }
    const members = []
    const record = ts.defineCondition('record each member', (classes) => {
      for (const cls of classes) for (const m of cls.getMembers()) members.push([cls.getName() ?? '<anonymous>', m.getKindName(), m.isAbstract()])
      return []
    })
    const answer = {
      poc: answered(() => names(ts.classes(poc(ts, eess)).that().satisfy(abstractOf).select(opts))),
      pocViolations: answered(() => [...ts.classes(poc(ts, eess)).that().satisfy(abstractOf).should().notExist().violations()].map((v) => ({ element: v.element, message: v.message }))),
      own: answered(() => names(ts.classes(own).that().satisfy(abstractOf).select(opts))),
      members: answered(() => {
        ts.classes(own).should().satisfy(record).violations()
        return members
      }),
    }
    rmSync(dir, { recursive: true, force: true })
    return answer
  },

  /** What each of the same builders says of itself, read off its plan (finding 5501). */
  'facts-of-rules-that-read-a-type-of-each-kind': ({ ts, eess }) =>
    eachAnswered(typeReadingRules(ts, eess), (rule) => ({
      describeRule: rule().rule({ id: 'mine/types' }).because('read through the checker').describeRule(),
      assertsSomething: rule().assertsSomething(),
      assertionAdvice: rule().assertionAdvice(),
      globs: rule().globs(),
    })),

  /** `diagnose(rules, project)` of the same builders, each read by its project (finding 5501). */
  'diagnose-of-rules-that-read-a-type-of-each-kind': ({ ts, eess }) => {
    const rules = typeReadingRules(ts, eess)
    return answered(() => ts.diagnose(Object.values(rules).map((rule) => rule()), poc(ts, eess)))
  },

  /** `violations()` of the same builders: a rule run through the host, as eess-ts's own tests run one (finding 5501). */
  'violations-of-rules-that-read-a-type-of-each-kind': ({ ts, eess }) =>
    eachAnswered(typeReadingRules(ts, eess), (rule) => [...rule().violations()].map((v) => ({ rule: v.rule, element: v.element, file: v.file, line: v.line, message: v.message }))),

  /** The tokens that read a type, asked outside a rule what they are, and one handed to a rule by `satisfy()` (finding 5501). */
  'tokens-that-read-a-type-outside-a-rule': ({ ts, eess }) => {
    const tokens = {
      haveProperty: () => ts.haveProperty('id'),
      havePropertyOfType: () => ts.havePropertyOfType('id', ts.isString()),
      extendType: () => ts.extendType('Base'),
      haveReturnType: () => ts.haveReturnType(/Promise/),
      haveParameterOfType: () => ts.haveParameterOfType(0, ts.isString()),
      havePropertyType: () => ts.havePropertyType('id', ts.isString()),
      haveOnlyReadonlyProperties: () => ts.haveOnlyReadonlyProperties(),
      maxProperties: () => ts.maxProperties(2),
      classAcceptParameterOfType: () => ts.classAcceptParameterOfType(ts.isString()),
      functionHaveReturnTypeMatching: () => ts.functionHaveReturnTypeMatching(ts.isString()),
      functionAcceptParameterOfType: () => ts.functionAcceptParameterOfType(ts.isString()),
    }
    const opts = { label: 'satisfied', identify: (e) => ({ name: e.getName(), file: 'f', line: 1 }) }
    return {
      descriptions: eachAnswered(tokens, (token) => token().description),
      satisfied: answered(() => [...ts.types(poc(ts, eess)).that().satisfy(ts.haveProperty('id')).select(opts).elements].map((e) => e.getName())),
    }
  },

  /**
   * eess-ts's tokens that read a class's or a type's types, asked by the caller of `subjects()`'
   * elements outside a rule, and by a condition written by hand inside one (finding 5550).
   */
  'element-reads-of-subjects-outside-a-rule': ({ ts, eess }) => {
    const classes = () => [...ts.classes(poc(ts, eess)).subjects()]
    const types = () => [...ts.types(poc(ts, eess)).subjects()]
    const ctx = { rule: 'held by the caller' }
    const shape = (vs) => vs.map((v) => ({ element: v.element, line: v.line, message: v.message }))
    const handWritten = ts.defineCondition('take no string', (cs, context) => ts.classNotAcceptParameterOfType(ts.isString()).evaluate(cs, context))
    return {
      classParameters: answered(() => shape(ts.classNotAcceptParameterOfType(ts.isString()).evaluate(classes(), ctx))),
      classAcceptParameters: answered(() => shape(ts.classAcceptParameterOfType(ts.isNumber()).evaluate(classes(), ctx))),
      readonly: answered(() => shape(ts.haveOnlyReadonlyProperties().evaluate(classes(), ctx))),
      heritage: answered(() => types().map((t) => [t.getName(), ts.extendType('Base').test(t)])),
      typeProperties: answered(() => types().map((t) => [t.getName(), ts.haveProperty('id').test(t)])),
      propertyType: answered(() => shape(ts.havePropertyType('id', ts.isNumber()).evaluate(types(), ctx))),
      inARule: answered(() => shape([...ts.classes(poc(ts, eess)).that().haveNameMatching(/Service/).should().satisfy(handWritten).violations()])),
    }
  },

  /**
   * A predicate written by hand that calls an eess-ts token on the elements the engine hands it (a
   * spread copy of a token, a function that asks one), over `modules()` and `classes()` (finding 5530).
   */
  'tokens-asked-inside-a-hand-written-function': ({ ts, eess }) => {
    const p = () => poc(ts, eess)
    const spread = { ...ts.or(ts.resideInFile('**/good-service.ts'), ts.resideInFolder('**/nowhere/**')), originLabel: 'spread' }
    const asked = ts.definePredicate('in a service file', (m) => ts.resideInFile('**/*service*.ts').test(m))
    const named = ts.definePredicate('named a service', (c) => ts.haveNameMatching(/Service$/).test(c))
    const opts = { label: 'picked', identify: (sf) => ({ name: sf.getBaseName(), file: 'f', line: 1 }) }
    const names = (sel) => [...sel.elements].map((e) => sel.identify(e).name).sort()
    const shape = (vs) => [...vs].map((v) => ({ element: v.element, message: v.message }))
    return {
      modulesSpread: answered(() => shape(ts.modules(p()).that().satisfy(spread).should().notExist().violations())),
      modulesAsked: answered(() => shape(ts.modules(p()).that().satisfy(asked).should().notExist().violations())),
      modulesSelected: answered(() => names(ts.modules(p()).that().satisfy(asked).select(opts))),
      classesAsked: answered(() => shape(ts.classes(p()).that().satisfy(named).should().notExist().violations())),
      classesSpread: answered(() => shape(ts.classes(p()).that().satisfy({ ...ts.resideInFile('**/bad-service.ts'), originLabel: 'spread' }).should().notExist().violations())),
    }
  },

  /**
   * The source files `project().getSourceFiles()` hands, walked outside any rule as a check script
   * walks them (`forEachDescendant`, `getLineAndColumnAtPos`), and given to eess-ts's exported
   * collectors (`collectFunctions`, `collectJsxElements`), over `poc` and a project of every form the
   * collectors read, written to disk here (finding 5551).
   */
  'source-files-walked-outside-a-rule': async ({ ts, eess }) => {
    const { mkdtempSync, writeFileSync, mkdirSync, rmSync } = await import('node:fs')
    const { tmpdir } = await import('node:os')
    const dir = mkdtempSync(path.join(tmpdir(), 'eess-host-walk-'))
    mkdirSync(path.join(dir, 'src'))
    writeFileSync(path.join(dir, 'tsconfig.json'), JSON.stringify({ compilerOptions: { jsx: 'preserve', experimentalDecorators: true, strict: true }, include: ['src'] }))
    writeFileSync(
      path.join(dir, 'src', 'forms.ts'),
      [
        '// a comment\r\nexport async function run(a: string, b = 1): Promise<void> {}',
        'function later(): void {}',
        'export { later }',
        'const arrow = async (x: number) => x, plain = function named() {}',
        'export const wrapped = ((y: string) => y) as (y: string) => string',
        'let notAFunction = 1',
        'export default class Store {',
        '  private readonly items: string[] = []',
        '  protected handler = () => {}',
        '  public constructor(private readonly name: string, readonly id?: number) {}',
        '  get size(): number { return 0 }',
        '  set size(v: number) {}',
        '  static async load(): Promise<void> {}',
        '  #secret(): void {}',
        '  over(a: string): void',
        '  over(a: unknown): void {}',
        '}',
        'export const Expr = class { m(): void {} get g(): number { return 1 } }',
        'namespace Outer.Inner { export function deep(): void {} const value = () => 1 }',
        'export namespace Plain { export class InNs { method(): void {} } function hidden(): void {} }',
        'declare namespace Ambient { function signature(): void }',
        'declare module "virtual:mod" { export function mg(): void }',
        'function inside(): void { namespace Local { export function lf(): void {} } }',
        'const routes = { GET: () => 1, "/x": { POST(): void {} }, get prop() { return 2 } }',
        'abstract class Shape { abstract area(): number; protected describe(): string { return "" } }',
        'for (const k of [1]) { void k }',
        '',
      ].join('\n'),
    )
    writeFileSync(path.join(dir, 'src', 'types.d.ts'), 'export declare function typed(): void\n')
    writeFileSync(
      path.join(dir, 'src', 'view.tsx'),
      ['declare const React: any', 'export const View = () => (', '  <div className="a" {...{ id: 1 }}>', '    <Card title="t" />', '    <>{[1].map((n) => <span key={n}>{n}</span>)}</>', '  </div>', ')', ''].join('\n'),
    )
    const byPath = (files) => [...files].sort((a, b) => (a.getFilePath() < b.getFilePath() ? -1 : 1))
    const walked = (sf) => {
      const kinds = []
      sf.forEachDescendant((n) => {
        kinds.push(n.getKindName())
      })
      const skipped = []
      sf.forEachDescendant((n, t) => {
        skipped.push(n.getKindName())
        if (n.getKindName() === 'ClassDeclaration' || n.getKindName() === 'FunctionDeclaration') t.skip()
      })
      const upped = []
      sf.forEachDescendant((n, t) => {
        upped.push(n.getKindName())
        if (n.getKindName() === 'Identifier') t.up()
      })
      let seen = 0
      const stopped = sf.forEachDescendant((n, t) => {
        seen++
        if (seen === 12) t.stop()
      })
      const returned = sf.forEachDescendant((n) => (n.getKindName() === 'CallExpression' || n.getKindName() === 'Block' ? n.getText().slice(0, 40) : undefined))
      const arrays = []
      sf.forEachDescendant(
        (n) => {
          arrays.push(n.getKindName())
        },
        (ns, t) => {
          arrays.push(`[${ns.map((n) => n.getKindName()).join(',')}]`)
          if (ns[0]?.getKindName() === 'Decorator') t.skip()
        },
      )
      const text = sf.getFullText()
      const at = [0, 1, 10, Math.floor(text.length / 2), text.length]
      return {
        file: sf.getBaseName(),
        kinds: kinds.join(' '),
        skipped: skipped.join(' '),
        upped: upped.join(' '),
        stopped: { seen, value: stopped ?? null },
        returned: returned ?? null,
        arrays: arrays.join(' '),
        lineAndColumn: at.map((pos) => sf.getLineAndColumnAtPos(pos)),
        outOfRange: answered(() => sf.getLineAndColumnAtPos(text.length + 1)),
        isDeclarationFile: sf.isDeclarationFile(),
      }
    }
    const fns = (sf, options) =>
      ts.collectFunctions(sf, options).map((f) => ({
        name: f.getName() ?? null,
        node: f.getNode().getKindName(),
        line: f.getStartLineNumber(),
        exported: f.isExported(),
        async: f.isAsync(),
        scope: f.getScope(),
        parameters: f.getParameters().map((p) => p.getName()),
        body: f.getBody()?.getKindName() ?? null,
      }))
    const jsx = (sf) => ts.collectJsxElements(sf).map((e) => ({ name: e.getName(), attributes: e.getAttributeNames(), children: e.hasChildren(), line: e.getStartLineNumber() }))
    const own = () => byPath(ts.project(path.join(dir, 'tsconfig.json')).getSourceFiles())
    const answer = {
      pocWalked: answered(() => byPath(poc(ts, eess).getSourceFiles()).map(walked)),
      pocFunctions: answered(() => byPath(poc(ts, eess).getSourceFiles()).map((sf) => ({ file: sf.getBaseName(), functions: fns(sf) }))),
      formsWalked: answered(() => own().map(walked)),
      formsFunctions: answered(() => own().map((sf) => ({ file: sf.getBaseName(), functions: fns(sf), withObjectLiterals: fns(sf, { includeObjectLiteralFunctions: true }), methodsLeftOut: fns(sf, { includeMethods: false }).length }))),
      formsJsx: answered(() => own().map((sf) => ({ file: sf.getBaseName(), elements: jsx(sf) }))),
    }
    rmSync(dir, { recursive: true, force: true })
    return answer
  },

  /**
   * The type reads of a project that resolves no `typescript` of its own (a folder under the
   * system's temporary one), whose types are read with the lib files ts-morph serves from memory
   * (finding 5573): by rules (predicates and conditions that read a class's, a type's or a
   * function's types), by a condition written by hand that asks classes' types inside a rule, and
   * by tokens asked of `subjects()` outside one.
   */
  'type-reads-of-a-project-with-no-typescript-of-its-own': async ({ ts }) => {
    const { mkdtempSync, writeFileSync, mkdirSync, rmSync } = await import('node:fs')
    const { tmpdir } = await import('node:os')
    const dir = mkdtempSync(path.join(tmpdir(), 'eess-host-no-typescript-'))
    mkdirSync(path.join(dir, 'src'))
    writeFileSync(path.join(dir, 'tsconfig.json'), JSON.stringify({ compilerOptions: { strict: true, target: 'ES2022', module: 'ESNext', moduleResolution: 'Bundler' }, include: ['src'] }))
    writeFileSync(
      path.join(dir, 'src', 'shapes.ts'),
      [
        'export type Name = string',
        'export type Names = string[]',
        'export type Pair = [string, number]',
        "export type Kind = 'a' | 'b'",
        'export interface Box { id: number; items: Names; when: Date }',
        'export interface Tagged extends Array<string> { tag: string }',
        'export class Store {',
        '  constructor(readonly names: Names) {}',
        '  add(name: Name, at: Date): Promise<void> { return Promise.resolve() }',
        '}',
        "export class List extends Array<string> { tag = '' }",
        'export async function load(): Promise<Names> { return [] }',
        'export function first(names: Names): Name | undefined { return names[0] }',
        '',
      ].join('\n'),
    )
    const p = () => ts.project(path.join(dir, 'tsconfig.json'))
    const opts = { label: 'picked', identify: (e) => ({ name: e.getName() ?? '<anonymous>', file: 'f', line: 1 }) }
    const names = (sel) => [...sel.elements].map((e) => sel.identify(e).name)
    const shape = (vs) => [...vs].map((v) => ({ element: v.element, message: v.message }))
    const ctx = { rule: 'held by the caller' }
    const read = []
    const record = ts.defineCondition('record each class', (els) => {
      // A unique symbol's property is named by the symbol's id, which depends on what the process asked before (finding 5450).
      for (const e of els) read.push([e.getName(), e.getType().getText(), e.getType().getProperties().map((s) => s.getName().replace(/^(__@\w+@)\d+$/, '$1<id>'))])
      return []
    })
    const answer = {
      withLength: answered(() => names(ts.types(p()).that().haveProperty('length').select(opts))),
      extendArray: answered(() => names(ts.types(p()).that().extendType('Array').select(opts))),
      maxProperties: answered(() => shape(ts.types(p()).should().maxProperties(3).violations())),
      dateAsString: answered(() => shape(ts.types(p()).that().haveNameMatching(/Box/).should().havePropertyType('when', ts.isString()).violations())),
      noStringParameter: answered(() => shape(ts.classes(p()).should().notAcceptParameterOfType(ts.isString()).violations())),
      returnsString: answered(() => shape(ts.functions(p()).should().haveReturnTypeMatching(ts.isString()).violations())),
      handWritten: answered(() => {
        ts.classes(p()).should().satisfy(record).violations()
        return read
      }),
      subjects: answered(() => [...ts.types(p()).subjects()].map((t) => [t.getName(), ts.haveProperty('push').test(t), ts.haveProperty('toFixed').test(t)])),
      subjectsOfClasses: answered(() => shape(ts.classAcceptParameterOfType(ts.isString()).evaluate([...ts.classes(p()).subjects()], ctx))),
    }
    rmSync(dir, { recursive: true, force: true })
    // The folder's name is new each run: a type printed as an import of it names it `<DIR>`.
    return JSON.parse(JSON.stringify(answer).replaceAll(dir, '<DIR>'))
  },

  /** A condition written by hand over `types()`, called with ts-morph's interfaces and type aliases (finding 5611). */
  'a-hand-written-condition-over-types': ({ ts, eess }) => {
    const p = () => poc(ts, eess)
    // A unique symbol's property is named by the symbol's id, which depends on what the process asked before (finding 5450).
    const named = (s) => s.getName().replace(/^(__@\w+@)\d+$/, '$1<id>')
    const read = []
    const many = ts.defineCondition('have at most two properties', (els, ctx) => {
      const out = []
      for (const e of els) {
        const props = e.getType().getProperties()
        read.push([e.getName(), e.getKindName(), e.getStartLineNumber(), e.getType().getText(), props.map(named)])
        if (props.length > 2) out.push({ rule: ctx.rule, ruleId: ctx.ruleId, element: e.getName(), file: e.getSourceFile().getFilePath(), line: e.getStartLineNumber(), message: `${e.getName()} has ${String(props.length)} properties` })
      }
      return out
    })
    const shape = (vs) => [...vs].map((v) => ({ element: v.element, file: v.file, line: v.line, message: v.message, ruleId: v.ruleId ?? null }))
    return {
      every: answered(() => shape(ts.types(p()).should().satisfy(many).rule({ id: 'by-hand/types' }).violations())),
      read: answered(() => read.splice(0)),
      interfaces: answered(() => shape(ts.types(p()).that().areInterfaces().should().satisfy(many).violations())),
      readInterfaces: answered(() => read.splice(0)),
      none: answered(() => shape(ts.types(p()).that().haveNameMatching(/^NoSuchType$/).should().satisfy(many).violations())),
      readNone: answered(() => read.splice(0)),
    }
  },

  /** A lib member's declaration, read by a function written by hand: ts-morph's lib file, served from memory (finding 5610). */
  'a-lib-declaration-read-by-hand': async ({ ts }) => {
    const { mkdtempSync, writeFileSync, mkdirSync, rmSync } = await import('node:fs')
    const { tmpdir } = await import('node:os')
    const dir = mkdtempSync(path.join(tmpdir(), 'eess-host-lib-declaration-'))
    mkdirSync(path.join(dir, 'src'))
    writeFileSync(path.join(dir, 'tsconfig.json'), JSON.stringify({ compilerOptions: { strict: true, target: 'ES2022', module: 'ESNext', moduleResolution: 'Bundler' }, include: ['src'] }))
    writeFileSync(
      path.join(dir, 'src', 'lists.ts'),
      ['export class List extends Array<string> { tag = \'\' }', 'export class Failure extends Error { code = 1 }', ''].join('\n'),
    )
    const p = () => ts.project(path.join(dir, 'tsconfig.json'))
    const declared = (e) => {
      const props = e.getType().getProperties()
      const found = props.find((s) => s.getName() === 'push' || s.getName() === 'message')
      const d = found?.getDeclarations()[0]
      return [e.getName(), props.length, d?.getKindName() ?? null, d?.getSourceFile().getFilePath() ?? null, d?.getText() ?? null, d?.getStartLineNumber() ?? null, e.getBaseClass()?.getName() ?? null]
    }
    const read = []
    const byHand = ts.defineCondition('read a lib declaration', (els) => {
      for (const e of els) read.push(declared(e))
      return []
    })
    const answer = {
      inRule: answered(() => {
        ts.classes(p()).should().satisfy(byHand).violations()
        return read
      }),
      outside: answered(() => [...ts.classes(p()).subjects()].map(declared)),
    }
    rmSync(dir, { recursive: true, force: true })
    return JSON.parse(JSON.stringify(answer).replaceAll(dir, '<DIR>'))
  },

  /**
   * Tokens asked by a function written by hand of the views a rule hands it (findings 5615, 5616,
   * 5617): a spread copy whose globs name folders `poc`'s tsconfig leaves out (the dead-selector
   * finding, with and without an `originLabel`); a spread copy and a predicate that asks a token,
   * over a project built by hand in memory and over the disk; a predicate and a condition that ask
   * a token whose recipe reads with matchers (`moduleContain(call(…))`, `call(…).matches(…)`).
   */
  'tokens-asked-of-the-views-a-rule-hands-out': ({ ts, eess, Project }) => {
    const tsconfig = path.join(eess, 'packages/ts/tests/fixtures/poc/tsconfig.json')
    const p = () => poc(ts, eess)
    const dead = () => ts.or(ts.resideInFile('**/native-*.ts'), ts.resideInFolder('**/presets/**'))
    const spread = () => ({ ...ts.or(ts.resideInFile('**/good-service.ts'), ts.resideInFolder('**/nowhere/**')), originLabel: 'spread' })
    const asked = () => ts.definePredicate('in a service file', (m) => ts.resideInFile('**/*service*.ts').test(m))
    const byHand = (memory) => {
      const disk = new Project({ tsConfigFilePath: tsconfig })
      if (!memory) return { tsConfigPath: tsconfig, _project: disk, getSourceFiles: () => disk.getSourceFiles() }
      const held = new Project({ useInMemoryFileSystem: true })
      for (const f of disk.getSourceFiles()) held.createSourceFile(f.getFilePath(), f.getFullText())
      return { tsConfigPath: tsconfig, _project: held, getSourceFiles: () => held.getSourceFiles() }
    }
    const parses = () => ts.definePredicate('parses JSON', (m) => ts.moduleContain(ts.call('JSON.parse')).evaluate([m], { rule: 'r' }).length === 0)
    const parsesNothing = ts.defineCondition('parses no JSON', (els, ctx) => els.flatMap((m) => ts.moduleNotContain(ts.call('JSON.parse')).evaluate([m], ctx)))
    const callsParse = ts.definePredicate('calls JSON.parse', (c) => ts.call('JSON.parse').matches(c.getNode()))
    const shape = (vs) => [...vs].map((v) => ({ element: v.element, file: v.file === '' ? '' : path.relative(eess, v.file), line: v.line, message: v.message }))
    const each = (rules) => Object.fromEntries(Object.entries(rules).map(([k, rule]) => [k, answered(() => shape(rule().violations()))]))
    return {
      ...each({
        deadLabelled: () => ts.modules(p()).that().satisfy({ ...dead(), originLabel: 'spread' }).should().notExist(),
        deadUnlabelled: () => ts.modules(p()).that().satisfy({ ...dead() }).should().notExist(),
        memorySpread: () => ts.modules(byHand(true)).that().satisfy(spread()).should().notExist(),
        memoryAsked: () => ts.modules(byHand(true)).that().satisfy(asked()).should().notExist(),
        diskSpread: () => ts.modules(byHand(false)).that().satisfy(spread()).should().notExist(),
        diskAsked: () => ts.modules(byHand(false)).that().satisfy(asked()).should().notExist(),
        memoryParses: () => ts.modules(byHand(true)).that().satisfy(parses()).should().notExist(),
        modulesParse: () => ts.modules(p()).that().satisfy(parses()).should().notExist(),
        modulesParseNothing: () => ts.modules(p()).should().satisfy(parsesNothing),
        callsParse: () => ts.calls(p()).that().satisfy(callsParse).should().notExist(),
      }),
    }
  },

  /**
   * The elements a rule over a project the caller built by hand hands its functions written by hand
   * (finding 5695): classes, functions, calls and JSX elements, each read through its node and
   * checked against the caller's own (`getSourceFile()` is the caller's source file), over the poc
   * fixture in memory and over the disk, and over JSX written in memory; and the same rule again
   * after the caller edited a file its frozen population was collected from. What each function
   * read is recorded once per element, sorted: how many times it is called is not promised (finding
   * 5664).
   */
  'own-nodes-a-rule-over-a-project-built-by-hand-hands-out': ({ ts, eess, Project }) => {
    const { byHand, jsx, once, preds, shape } = ownNodesKit(ts, eess, Project)
    const run = (kind, p) => {
      const violations = answered(() => shape(ts[kind](p).that().satisfy(preds[kind](p)).should().notExist().violations()))
      return { violations, read: once() }
    }
    const answer = {}
    for (const kind of ['classes', 'functions', 'calls']) {
      answer[`memory-${kind}`] = run(kind, byHand(true))
      answer[`disk-${kind}`] = run(kind, byHand(false))
    }
    answer['memory-jsxElements'] = run('jsxElements', jsx())
    // The caller edits a file after a rule froze its population: the next rule of the same kind
    // reads the population as it was collected.
    for (const kind of ['classes', 'functions', 'calls']) {
      const p = byHand(true)
      const first = run(kind, p)
      const sf = p._project.getSourceFiles().find((f) => f.getFilePath().endsWith('/members.ts'))
      sf.insertText(0, '// moved\n')
      // What the function read before the forgotten node's throw is not recorded: stock calls it
      // for the elements before that node, natively the throw comes first (finding 5664).
      answer[`edited-${kind}`] = { first, again: run(kind, p).violations }
    }
    return answer
  },

  /**
   * A rule over a project the caller built by hand, run inside a predicate of a rule over the same
   * project (finding 5696), in memory and over the disk: the outer rule's violations and what the
   * inner rule's predicate read, once per element.
   */
  'a-rule-over-a-project-built-by-hand-inside-a-predicate-of-a-rule-over-it': ({ ts, eess, Project }) => {
    const { byHand, once, preds, shape } = ownNodesKit(ts, eess, Project)
    const nested = (p) => ts.definePredicate('runs a rule', (m) => {
      const inner = ts.classes(p).that().satisfy(preds.classes(p)).should().notExist().violations()
      return inner.some((v) => v.file === m.getFilePath())
    })
    const answer = {}
    for (const memory of [true, false]) {
      const p = byHand(memory)
      const violations = answered(() => shape(ts.modules(p).that().satisfy(nested(p)).should().notExist().violations()))
      answer[memory ? 'memory' : 'disk'] = { violations, read: once() }
    }
    return answer
  },

  /**
   * eess-ts's model collectors and adapters over a project the caller built with ts-morph (finding
   * 5320): `collectFunctions()` three ways, `collectCalls()` and `collectJsxElements()` (each element's tag, HTML or
   * component, every attribute asked by name, children, line) of files written in memory, and
   * `fromFunctionInitializerDeclaration()` of variables holding a function behind each value wrapper,
   * and of one that holds none (its throw).
   */
  'collectors-of-a-project-built-by-hand': async ({ ts, load, Project }) => {
    const { collectCalls } = await load('models/arch-call.js')
    const project = new Project({ useInMemoryFileSystem: true, compilerOptions: { jsx: 1, strict: true } })
    const forms = project.createSourceFile(
      '/src/forms.ts',
      [
        '/** doc */\nexport async function run(a: string, b = 1): Promise<void> {}',
        'const arrow = async (x: number) => x, plain = function named() {}',
        'export const wrapped = ((y: string) => y) as (y: string) => string',
        'export const sat = ((z: number) => z) satisfies (z: number) => number',
        'export const bang = (function bangs() {})!',
        'export const angle = <() => void>(() => {})',
        'let notAFunction = 1',
        'export default class Store { private h = () => {}; constructor(readonly n: string) {} get s(): number { return 0 } set s(v: number) {} static async load(): Promise<void> {} }',
        'export const Expr = class { m(): void {} }',
        'namespace Outer.Inner { export function deep(): void {} }',
        'declare module "virtual:x" { export function mg(): void }',
        'const routes = { GET: () => 1, "/x": { POST(): void {} }, get prop() { return 2 } }',
        'export function été(): string { return "😀" }',
        'void import("./x").then((m) => m.go("/a", 1)?.done?.())',
        'app.get(`/b`, (req) => router.route.post("/c")(req))',
        '',
      ].join('\n'),
    )
    const view = project.createSourceFile(
      '/src/view.tsx',
      [
        'declare const React: any',
        'export const View = () => (',
        '  <div className="a" data-x={1} hidden {...{ id: 1 }}>',
        '    <Card title="t\\n" on={() => 2} />',
        '    <motion.div k="v" />',
        '    <>{[1].map((n) => <span key={n}>{n}</span>)}</>',
        '    <_lower />',
        '  </div>',
        ')',
        '',
      ].join('\n'),
    )
    const fns = (sf, options) =>
      ts.collectFunctions(sf, options).map((f) => ({
        name: f.getName() ?? null,
        node: f.getNode().getKindName(),
        start: f.getNode().getStart(),
        line: f.getStartLineNumber(),
        exported: f.isExported(),
        async: f.isAsync(),
        scope: f.getScope(),
        parameters: f.getParameters().map((p) => p.getName()),
        body: f.getBody()?.getKindName() ?? null,
        returns: f.getReturnType().getText(),
        file: f.getSourceFile().getBaseName(),
      }))
    const asked = ['className', 'data-x', 'hidden', 'title', 'on', 'k', 'key', 'nope']
    const jsx = (sf) =>
      ts.collectJsxElements(sf).map((e) => ({
        name: e.getName(),
        html: e.isHtmlElement(),
        component: e.isComponent(),
        attributes: e.getAttributeNames(),
        values: asked.map((a) => [a, e.hasAttribute(a), e.getAttribute(a) ?? null]),
        children: e.hasChildren(),
        node: e.getNode().getKindName(),
        line: e.getStartLineNumber(),
        file: e.getSourceFile().getBaseName(),
      }))
    const initializer = (name) =>
      answered(() => {
        const f = ts.fromFunctionInitializerDeclaration(forms.getVariableDeclarationOrThrow(name))
        return { name: f.getName(), node: f.getNode().getKindName(), body: f.getBody()?.getKindName() ?? null, parameters: f.getParameters().map((p) => p.getName()), async: f.isAsync() }
      })
    return {
      functions: answered(() => [forms, view].map((sf) => ({ file: sf.getBaseName(), functions: fns(sf), withObjectLiterals: fns(sf, { includeObjectLiteralFunctions: true }), methodsLeftOut: fns(sf, { includeMethods: false }).map((f) => f.name) }))),
      jsx: answered(() => [forms, view].map((sf) => ({ file: sf.getBaseName(), elements: jsx(sf) }))),
      calls: answered(() =>
        [forms, view].map((sf) => ({
          file: sf.getBaseName(),
          calls: collectCalls(sf).map((c) => [c.getName() ?? null, c.getObjectName() ?? null, c.getMethodName() ?? null, c.getName({ withArgument: 0 }) ?? null, c.getArguments().length, c.getNode().getStart(), c.getStartLineNumber()]),
        })),
      ),
      initializers: Object.fromEntries(['arrow', 'plain', 'wrapped', 'sat', 'bang', 'angle', 'notAFunction'].map((n) => [n, initializer(n)])),
    }
  },

  /**
   * `describeRule()` (what `eess-ts explain` prints) and `diagnose()` of `crossLayer()` rules, with
   * and without an id (finding 5562): stock's `PairFinalBuilder` keeps `TerminalBuilder`'s, so an
   * id-less one is `unnamed`.
   */
  'describeRule-of-crossLayer-rules': ({ ts, eess }) => {
    const p = ts.project(path.join(eess, 'packages/ts/tests/fixtures/cross-layer/tsconfig.json'))
    const rule = () =>
      ts
        .crossLayer(p)
        .layer('live', '**/src/schemas/**')
        .layer('routes', '**/src/routes/**')
        .mapping(() => true)
        .forEachPair()
        .should(ts.haveMatchingCounterpart())
    const ghost = () =>
      ts
        .crossLayer(p)
        .layer('live', '**/src/schemas/**')
        .layer('ghost', '**/src/nowhere-at-all/**')
        .mapping(() => true)
        .forEachPair()
        .should(ts.haveMatchingCounterpart())
    return {
      unnamed: answered(() => rule().describeRule()),
      because: answered(() => rule().because('each schema has a route').describeRule()),
      named: answered(() => rule().rule({ id: 'layers/paired', because: 'b', suggestion: 's' }).describeRule()),
      diagnosed: answered(() => ts.diagnose([ghost(), ghost().rule({ id: 'layers/ghost' })])),
    }
  },

  /**
   * What a view of `project().getSourceFiles()` and of a rule's elements answers when probed for a
   * method its kind of ts-morph node lacks (finding 5571): `undefined`, as ts-morph's node, where
   * the view answers it for other kinds; and a hand-written `identify` that probes so.
   */
  'views-probed-for-a-method-their-kind-lacks': ({ ts, eess }) => {
    const p = poc(ts, eess)
    const probes = ['getName', 'getExpression', 'isAbstract', 'isExported', 'getScope', 'getStatements', 'getBaseName', 'getParameters', 'isAsync', 'getClasses', 'noSuchMethod']
    const probed = (n) => Object.fromEntries(probes.map((m) => [m, typeof n[m]]))
    const files = () => [...p.getSourceFiles()].sort((a, b) => (a.getFilePath() < b.getFilePath() ? -1 : 1))
    const opts = { label: 'files', identify: (e) => ({ name: e.getName?.() ?? e.getBaseName(), file: 'f', line: 1 }) }
    return {
      file: answered(() => probed(files()[0])),
      optional: answered(() => files().map((sf) => sf.getName?.() ?? sf.getBaseName())),
      kinds: answered(() => {
        const out = {}
        files()[0].forEachDescendant((n) => {
          const k = n.getKindName()
          if (out[k] === undefined) out[k] = probed(n)
        })
        return out
      }),
      selected: answered(() => {
        const sel = ts.modules(p).that().resideInFile('**/*-service.ts').select(opts)
        return [...sel.elements].map((e) => sel.identify(e).name).sort()
      }),
    }
  },

  /**
   * The presets' discovery in their own bodies (finding 5320), handed back unrun (`report:
   * 'builders'`): `strictBoundaries`' boundary folders and `shared` globs (one matching, one dead)
   * and `agentGuardrails`' `ruleFiles` entries (one matching, one dead, one anchored), each rule's
   * id and each configuration finding's violations.
   */
  'presets-discovery-handed-back': async ({ ts, load, eess }) => {
    const presets = await load('presets/index.js')
    const fixture = (name) => ts.project(path.join(eess, `packages/ts/tests/fixtures/presets/${name}/tsconfig.json`))
    const handed = (builders) => builders.map((b) => (typeof b.describeRule === 'function' ? { id: b.describeRule().id ?? null } : { violations: [...b.violations()].map((v) => ({ rule: v.rule, ruleId: v.ruleId, element: v.element, message: v.message, suggestion: v.suggestion, bypassFilters: v.bypassFilters ?? null })), examined: b.violations().examined ?? null }))
    return {
      boundaries: answered(() => handed(presets.strictBoundaries(fixture('boundaries-folder-level'), { folders: '**/src/features/*', shared: ['**/src/shared/**', '**/src/no-such-dir/**'], isolateTests: true, report: 'builders' }))),
      deadFolders: answered(() => handed(presets.strictBoundaries(fixture('boundaries-folder-level'), { folders: '**/src/nowhere/*', report: 'builders' }))),
      guardrails: answered(() => handed(presets.agentGuardrails(fixture('no-verdict-outside-rules'), { src: '**/src/**', noVerdictOutsideRules: true, ruleFiles: ['**/scripts/**', 'gates/**', '**/no-such/**'], report: 'builders' }))),
    }
  },

  /**
   * A preset's configuration findings, whose text is the engine's expansion's (finding 6013), where
   * the call may not be data: `dataLayerIsolation` over a project built by hand (`constructs-nothing`,
   * returned; the plan names the project by reference, so the call is data and the finding the
   * expansion's), and `strictBoundaries` with an option holding a function (an unknown override key,
   * handed back and read): stock reports it; natively the call has no expansion and the finding is
   * declined by name (finding 6020).
   */
  'preset-configuration-findings-of-a-call-that-is-not-data': async ({ ts, load, eess, Project }) => {
    const presets = await load('presets/index.js')
    const tsconfig = (name) => path.join(eess, `packages/ts/tests/fixtures/presets/${name}/tsconfig.json`)
    const byHand = () => {
      const project = new Project({ tsConfigFilePath: tsconfig('data-layer') })
      return { tsConfigPath: tsconfig('data-layer'), _project: project, getSourceFiles: () => project.getSourceFiles() }
    }
    const receipt = (r) => ({ violations: [...r], examined: r.examined ?? null })
    return {
      byHand: answered(() => receipt(presets.dataLayerIsolation(byHand(), { repositories: '**/repositories/**', report: 'return' }))),
      withAFunction: answered(() => {
        const handed = presets.strictBoundaries(ts.project(tsconfig('boundaries')), { folders: '**/src/feature-*', overrides: { 'preset/boundaries/typo': 'warn' }, report: 'builders', hint: () => 'a function' })
        return receipt(handed[0].violations())
      }),
    }
  },

  /**
   * A preset whose options a getter answers differently from one read to the next: the preset reads
   * `overrides` (an unknown key) twice and then sees none. Stock reports what it read; natively the
   * expansion is of the options as the plan reads them, after, its configuration findings differ from
   * the ones the preset made, and the call is declined by that (finding 6020).
   */
  'preset-options-a-getter-answers-differently': async ({ ts, load, eess }) => {
    const presets = await load('presets/index.js')
    const p = ts.project(path.join(eess, 'packages/ts/tests/fixtures/presets/layered/tsconfig.json'))
    let reads = 0
    const options = {
      layers: { routes: '**/routes/**', services: '**/services/**', repositories: '**/repositories/**' },
      get overrides() {
        reads++
        return reads <= 2 ? { 'preset/layered/typo': 'warn' } : {}
      },
      report: 'return',
    }
    return answered(() => {
      const r = presets.layeredArchitecture(p, options)
      return { violations: [...r], examined: r.examined ?? null }
    })
  },

  /**
   * Builders a preset handed back (`report: 'builders'`), read after the caller changed the options
   * it was called with: each rule is judged, and each configuration finding written, as the call
   * made them (finding 6019): `layers` reversed at the call and put in order after it, with an
   * unknown override key; and `agentGuardrails`' unknown key, whose remedy lists the known ids, after
   * `noInlineLogic` was emptied.
   */
  'preset-builders-read-after-the-options-changed': async ({ ts, load, eess }) => {
    const presets = await load('presets/index.js')
    const fixture = (name) => ts.project(path.join(eess, `packages/ts/tests/fixtures/presets/${name}/tsconfig.json`))
    const read = (builders) => builders.map((b) => {
      const r = b.violations()
      return { violations: [...r], examined: r.examined ?? null }
    })
    return {
      layered: answered(() => {
        const options = {
          layers: { repositories: '**/repositories/**', services: '**/services/**', routes: '**/routes/**' },
          overrides: { 'preset/layered/typo': 'error' },
          report: 'builders',
        }
        const handed = presets.layeredArchitecture(fixture('layered'), options)
        options.layers = { routes: '**/routes/**', services: '**/services/**', repositories: '**/repositories/**' }
        return read(handed)
      }),
      guardrails: answered(() => {
        const options = { src: '**/mistakes.ts', noInlineLogic: ['parseInt', 'JSON.parse'], overrides: { 'preset/agent/typo': 'warn' }, report: 'builders' }
        const handed = presets.agentGuardrails(fixture('agent-guardrails'), options)
        options.noInlineLogic.length = 0
        return read(handed)
      }),
    }
  },

  /**
   * GraphQL schemas read from `.graphql` files (finding 5320): `loadSchemaFromGlob()`'s documents
   * and the types `graphql`'s schema holds, one glob matching nothing (its `ArchConfigError`), the
   * rules `schema(p, glob)` and `schema(root, glob)` make, judged (`violations()`), and the files
   * `resolvers(p, glob)` keeps.
   */
  'graphql-schemas-read-from-files': async ({ ts, load, eess }) => {
    const gql = await load('graphql/index.js')
    const root = path.join(eess, 'packages/ts/tests/fixtures/graphql')
    const p = ts.project(path.join(root, 'tsconfig.json'))
    const loaded = (glob) =>
      answered(() => {
        const l = gql.loadSchemaFromGlob(root, glob)
        return { documents: l.documents.map((d) => ({ filePath: d.filePath, length: d.sdl.length })), types: Object.keys(l.schema.getTypeMap()).filter((t) => !t.startsWith('__')).sort(), query: l.schema.getQueryType()?.name ?? null }
      })
    const shape = (r) => ({ violations: [...r].map((v) => ({ rule: v.rule, element: v.element, file: v.file, line: v.line, message: v.message })), examined: r.examined ?? null })
    return {
      all: loaded('schema/*.graphql'),
      deep: loaded('**/*.graphql'),
      one: loaded('schema/queries.graphql'),
      none: loaded('schema/*.gql'),
      rules: answered(() => [
        shape(gql.schema(p, 'schema/*.graphql').that().queries().should().acceptArgs('id').violations()),
        shape(gql.schema(p, 'schema/types.graphql').that().typesNamed(/^(User|Post)$/).should().haveFields('id', 'createdAt').violations()),
        shape(gql.schema(root, '**/*.graphql').that().typesNamed('User').should().haveFields('email').violations()),
      ]),
      noFiles: answered(() => gql.schema(p, 'nowhere/*.graphql')),
      resolverFiles: answered(() => gql.resolvers(p, 'src/*.resolver.ts').sourceFiles.map((sf) => sf.getBaseName()).sort()),
    }
  },

  /**
   * eess-ts's GraphQL tokens asked by their caller (finding 5960): each predicate's `description`
   * and `test()` of every element of a schema `loadSchemaFromSDL()` built (made as
   * `SchemaRuleBuilder.getElements()` makes them: a type, then each of its fields) and of elements
   * written by hand (no `filePath`, no `fieldName`, a `null` field); each condition's `description`
   * and `evaluate()` with a context in full and with its rule alone, and `acceptArgs()` over an input
   * type's field (stock's `TypeError`); `resolveFieldReturning()` asked of the resolvers' functions.
   */
  'graphql-tokens-asked-directly': async ({ ts, load, eess }) => {
    const gql = await load('graphql/index.js')
    const { collectFunctions } = await load('models/arch-function.js')
    const sdl = [
      'type Query { users(skip: Int, limit: Int): [User!]! user(id: ID!): User posts: [Post] }',
      'type Mutation { createUser(name: String!): User! }',
      'type User { id: ID! name: String! posts: [Post!]! }',
      'type Post { id: ID! title: String! author: User! }',
      'type UserCollection { total: Int! items: [User!]! }',
      'interface Node { id: ID! }',
      'input UserFilter { name: String limit: Int }',
      'enum Role { ADMIN USER }',
      'scalar Date',
    ].join('\n')
    const schema = gql.loadSchemaFromSDL(sdl, 'schema.graphql').schema
    const all = []
    for (const [typeName, objectType] of Object.entries(schema.getTypeMap())) {
      if (typeName.startsWith('__') || typeof objectType.getFields !== 'function') continue
      all.push({ typeName, objectType, filePath: 'schema.graphql' })
      for (const [fieldName, field] of Object.entries(objectType.getFields())) all.push({ typeName, fieldName, objectType, field, filePath: 'schema.graphql' })
    }
    const queryType = schema.getQueryType()
    const userType = schema.getType('User')
    const byHand = [
      { typeName: 'Query', objectType: queryType, field: queryType.getFields().users },
      { typeName: 'Query', fieldName: 'renamed', objectType: queryType, field: null },
      { typeName: 'User', objectType: userType },
    ]
    const elements = [...all, ...byHand]
    const noInput = elements.filter((e) => e.typeName !== 'UserFilter')
    const tested = (p) => answered(() => ({ description: p.description, tests: elements.map((e) => p.test(e)) }))
    const full = { rule: 'the rule', ruleId: 'graphql/rule', because: 'a reason', suggestion: 'a remedy', docs: 'https://example.com/docs' }
    const bare = { rule: 'the rule' }
    const evaluated = (c, of = noInput) => answered(() => ({ description: c.description, full: c.evaluate(of, full), bare: c.evaluate(of, bare) }))
    const texts = new Map([
      ['a.ts', 'export function users() {}\nexport const resolvers = { Query: { user: () => null } }'],
      ['b.ts', 'Mutation.createUser = 1\nPost.author = 2'],
    ])
    const p = ts.project(path.join(eess, 'packages/ts/tests/fixtures/graphql/tsconfig.json'))
    const fns = p
      .getSourceFiles()
      .filter((sf) => /(user|post)\.resolver\.ts$/.test(sf.getFilePath()))
      .flatMap((sf) => collectFunctions(sf))
    const returning = (pattern) => answered(() => {
      const r = gql.resolveFieldReturning(pattern)
      return { description: r.description, tests: fns.map((fn) => [fn.getName() ?? null, r.test(fn)]) }
    })
    return {
      elements: elements.map((e) => [e.typeName, e.fieldName ?? null, e.field === undefined ? 'none' : e.field === null ? 'null' : 'field']),
      queries: tested(gql.queries()),
      mutations: tested(gql.mutations()),
      typesNamedText: tested(gql.typesNamed('User')),
      typesNamedRegex: tested(gql.typesNamed(/Collection$/)),
      typesNamedIgnoringCase: tested(gql.typesNamed(/^u/i)),
      returnListOfText: tested(gql.returnListOf('User')),
      returnListOfRegex: tested(gql.returnListOf(/^Po/)),
      returnListOfNone: tested(gql.returnListOf('Nothing')),
      haveFields: evaluated(gql.haveFields('id', 'total')),
      haveFieldsOfNone: evaluated(gql.haveFields()),
      haveFieldsOfAll: evaluated(gql.haveFields('id'), elements),
      acceptArgs: evaluated(gql.acceptArgs('skip', 'limit')),
      acceptArgsOfNone: evaluated(gql.acceptArgs()),
      acceptArgsOfAnInputField: evaluated(gql.acceptArgs('limit'), elements),
      haveMatchingResolver: evaluated(gql.haveMatchingResolver(texts)),
      haveMatchingResolverOfNoText: evaluated(gql.haveMatchingResolver(new Map())),
      evaluatedOfNothing: answered(() => gql.haveFields('id').evaluate([], full)),
      resolveFieldReturningRegex: returning(/User/),
      resolveFieldReturningText: returning('Promise<User'),
    }
  },

  /**
   * The same GraphQL tokens inside the rules `schemaFromSDL()` and `resolvers()` make (finding
   * 5960): each judged (`violations()`), and a schema `graphql` refuses (an unknown type, a syntax
   * error), asked of `loadSchemaFromSDL()` and of a rule.
   */
  'graphql-tokens-inside-rules': async ({ ts, load, eess }) => {
    const gql = await load('graphql/index.js')
    const sdl = [
      'type Query { users(skip: Int, limit: Int): [User!]! user(id: ID!): User posts: [Post] }',
      'type Mutation { createUser(name: String!): User! }',
      'type User { id: ID! name: String! posts: [Post!]! }',
      'type Post { id: ID! title: String! author: User! }',
      'type UserCollection { total: Int! items: [User!]! }',
    ].join('\n')
    const shape = (r) => ({ violations: [...r].map((v) => ({ rule: v.rule, element: v.element, file: v.file, line: v.line, message: v.message, severity: v.severity })), examined: r.examined ?? null })
    const judged = (rule) => answered(() => shape(rule().violations()))
    const s = () => gql.schemaFromSDL(sdl, 'schema.graphql')
    const texts = new Map([['a.ts', 'export function users() {}\nMutation.createUser = 1']])
    const p = ts.project(path.join(eess, 'packages/ts/tests/fixtures/graphql/tsconfig.json'))
    return {
      queries: judged(() => s().that().queries().should().acceptArgs('skip', 'limit')),
      mutations: judged(() => s().that().mutations().should().acceptArgs('name')),
      typesNamedText: judged(() => s().that().typesNamed('User').should().haveFields('id', 'email')),
      typesNamedRegex: judged(() => s().that().typesNamed(/Collection$/).should().haveFields('total', 'skip')),
      returnListOf: judged(() => s().that().returnListOf('User').should().haveMatchingResolver(texts)),
      returnListOfRegex: judged(() => s().that().returnListOf(/^Po/).should().acceptArgs('first')),
      haveMatchingResolver: judged(() => s().that().queries().should().haveMatchingResolver(texts)),
      resolveFieldReturning: judged(() => gql.resolvers(p, 'src/*.resolver.ts').that().resolveFieldReturning(/User/).should().contain(ts.call('loader.load'))),
      resolveFieldReturningText: judged(() => gql.resolvers(p, 'src/*.resolver.ts').that().resolveFieldReturning('Promise').should().notContain(ts.call('loader.load'))),
      refusedLoad: answered(() => gql.loadSchemaFromSDL('type Query { a: Nope }', 'bad.graphql').schema.getTypeMap()),
      refusedSyntaxLoad: answered(() => gql.loadSchemaFromSDL('type Query {', 'bad.graphql').schema.getTypeMap()),
      refusedRule: judged(() => gql.schemaFromSDL('type Query { a: Nope }', 'bad.graphql').that().queries().should().acceptArgs('x')),
      refusedSyntaxRule: judged(() => gql.schemaFromSDL('type Query {', 'bad.graphql').should().haveFields('a')),
    }
  },

  /**
   * The advice of a deferred warning (`asSeverity('warn', { accepted })`, finding 5961), asked of
   * the rule (`deferredWarningAdvice()`) and of `diagnose()`, in each of its forms: none (an
   * advisory warning, a rule at `error`, every finding accepted), the plain advice (one finding and
   * several past the list, one accepted and several), an identity collision; a rule over a project
   * in a named repository on the disk (the portable subjects), in one with no name, and builder
   * classes written outside eess-ts: a finding whose identity spells the portable syntax (with and
   * without `.excluding()` of it, with a collision before it) and a builder that names no project.
   * The scratch folder is written `<TMP>`.
   */
  'deferred-warning-advice-of-each-form': async ({ ts, core, Project }) => {
    const { mkdtempSync, mkdirSync, writeFileSync, rmSync, realpathSync } = await import('node:fs')
    const { tmpdir } = await import('node:os')
    const base = realpathSync(mkdtempSync(path.join(tmpdir(), 'eess-host-deferred-')))
    const inMemory = (files, tsConfigPath = '/tsconfig.json') => {
      const tsm = new Project({ useInMemoryFileSystem: true })
      for (const [file, text] of Object.entries(files)) tsm.createSourceFile(file, text)
      return { tsConfigPath, _project: tsm, getSourceFiles: () => tsm.getSourceFiles() }
    }
    const four = inMemory({
      '/src/alpha.ts': 'export class AlphaBad {}',
      '/src/beta.ts': 'export class BetaBad {}',
      '/src/gamma.ts': 'export class GammaBad {}',
      '/src/delta.ts': 'export class DeltaService {}',
    })
    const named = () => ts.classes(four).that().resideInFolder('**/src/**').should().haveNameMatching(/Service$/).rule({ id: 'test/service-suffix' })
    const unnamed = () => ts.classes(four).that().resideInFolder('**/src/**').should().haveNameMatching(/Service$/)
    const twins = inMemory({ '/src/a.ts': 'export function parseConfig() {}', '/src/b.ts': 'export function parseConfig() {}' })
    const colliding = () => ts.functions(twins).that().areExported().should().haveNameMatching(/Handler$/).rule({ id: 'test/collision' })
    const subjectOf = (v) => v.identity ?? `${v.element}::${v.message}`
    const subjects = (rule) => rule.violations().map(subjectOf)
    const asked = (rule) => answered(() => ({ advice: rule.deferredWarningAdvice(), diagnosed: ts.diagnose([rule]) }))
    let layouts = 0
    const layout = (spec) => {
      const dir = path.join(base, `layout-${String(++layouts)}`)
      for (const [rel, [marker, name]] of Object.entries(spec)) {
        const at = path.join(dir, rel)
        mkdirSync(at, { recursive: true })
        if (marker === 'gitdir') mkdirSync(path.join(at, '.git'))
        const manifest = name === undefined ? {} : { name }
        if (marker === 'pkg' || name !== undefined) writeFileSync(path.join(at, 'package.json'), JSON.stringify(manifest))
      }
      return dir
    }
    const projectIn = (dir) => inMemory({ [path.join(dir, 'src/a.ts')]: "import { x as y } from './b'\nexport const a = y\n", [path.join(dir, 'src/b.ts')]: 'export const x = 1\n' }, path.join(dir, 'tsconfig.json'))
    const aliased = (p) => ts.modules(p).that().resideInFolder('**/src/**').should().notHaveAliasedImports().rule({ id: 'test/0389' })
    const repo = path.join(layout({ repo: ['gitdir', 'acme'] }), 'repo')
    const nameless = path.join(layout({ repo: ['gitdir'] }), 'repo')
    const inRepo = projectIn(repo)
    class ProjectBuilder extends ts.TerminalBuilder {
      constructor(project, findings) {
        super()
        this.project = project
        this.findings = findings
      }
      getProject() {
        return this.project
      }
      collectViolations() {
        return core.collectResult([...this.findings], { examined: this.findings.length })
      }
    }
    class NoProjectBuilder extends ts.TerminalBuilder {
      constructor(findings) {
        super()
        this.findings = findings
      }
      collectViolations() {
        return core.collectResult([...this.findings], { examined: this.findings.length })
      }
    }
    const [real] = aliased(inRepo).violations()
    const portable = subjectOf(real).split('::').map((t) => (t.startsWith(repo) ? `<root:acme>${t.slice(repo.length)}` : t)).join('::')
    const literal = { ...real, file: path.join(repo, 'src/other.ts'), identity: portable }
    const answer = {
      advisory: asked(named().asSeverity('warn')),
      error: asked(named().asSeverity('error')),
      allAccepted: asked(named().asSeverity('warn', { accepted: subjects(named()) })),
      oneAcceptedTwoPast: asked(named().asSeverity('warn', { accepted: subjects(named()).slice(0, 1) })),
      noneAcceptedThreePast: asked(named().asSeverity('warn', { accepted: [] })),
      twoAcceptedOnePast: asked(named().asSeverity('warn', { accepted: subjects(named()).slice(0, 2) })),
      unnamedRule: asked(unnamed().asSeverity('warn', { accepted: ['x::y'] })),
      collision: asked(colliding().asSeverity('warn', { accepted: subjects(colliding()) })),
      inANamedRepository: asked(aliased(inRepo).asSeverity('warn', { accepted: [] })),
      inARepositoryWithNoName: asked(aliased(projectIn(nameless)).asSeverity('warn', { accepted: [] })),
      portableAccepted: asked(aliased(inRepo).asSeverity('warn', { accepted: [portable] })),
      spellsThePortableSyntax: asked(new ProjectBuilder(inRepo, [literal, real]).asSeverity('warn', { accepted: [portable] })),
      spellsItNoneAccepted: asked(new ProjectBuilder(inRepo, [literal, real]).asSeverity('warn', { accepted: [] })),
      spellsItExcluded: asked(new ProjectBuilder(inRepo, [literal, real]).excluding(literal.file).asSeverity('warn', { accepted: [] })),
      collisionBeforeIt: asked(new ProjectBuilder(inRepo, [literal, literal, real]).asSeverity('warn', { accepted: [portable] })),
      outsideInARepository: asked(new ProjectBuilder(inRepo, [real]).asSeverity('warn', { accepted: [] })),
      noProject: asked(new NoProjectBuilder([real]).asSeverity('warn', { accepted: [] })),
      noProjectAccepted: asked(new NoProjectBuilder([real]).asSeverity('warn', { accepted: subjects(new NoProjectBuilder([real])) })),
    }
    rmSync(base, { recursive: true, force: true })
    return JSON.parse(JSON.stringify(answer).replaceAll(base, '<TMP>'))
  },

  /**
   * A project built by hand in memory resolves its imports as its compiler options say (findings
   * 5581, 5582, 5580): a JavaScript file with `allowJs` or `checkJs`, a `.tsx` file with `jsx`,
   * TypeScript's files before JavaScript under `node10` (written, or implied by `module` CommonJS or
   * by no option at all). `src/main.ts` imports `./s` (`s.js` and `s/index.ts`), `./only`
   * (`only.js`), `./v` (`v.tsx`) and `./w.jsx`; the rule selects it alone, the other files are its
   * ts-morph project's; the targets it imports, and the exports no file uses.
   */
  'a-project-built-by-hand-resolves-imports-as-its-options-say': ({ ts, Project }) => {
    const files = {
      '/w/src/main.ts': "import { s } from '../lib/s'\nimport { only } from '../lib/only'\nimport { v } from '../lib/v'\nimport { w } from '../lib/w.jsx'\nexport const all = [s, only, v, w]\n",
      '/w/lib/s.js': 'export const s = 1\nexport const sJs = 1\n',
      '/w/lib/s/index.ts': 'export const s = 1\nexport const sTs = 1\n',
      '/w/lib/only.js': 'export const only = 1\nexport const onlyJs = 1\n',
      '/w/lib/v.tsx': 'export const v = 1\nexport const vTsx = 1\n',
      '/w/lib/w.jsx': 'export const w = 1\nexport const wJsx = 1\n',
    }
    const held = (compilerOptions, selected) => {
      const p = new Project({ useInMemoryFileSystem: true, compilerOptions })
      for (const [file, text] of Object.entries(files)) p.createSourceFile(file, text)
      const pick = () => p.getSourceFiles().filter((f) => selected(f.getFilePath()))
      return { tsConfigPath: '/w/tsconfig.json', _project: p, getSourceFiles: pick }
    }
    const shape = (vs) => [...vs].map((v) => ({ element: v.element, file: v.file, line: v.line, message: v.message }))
    const both = (compilerOptions) => ({
      targets: answered(() => shape(ts.modules(held(compilerOptions, (f) => f === '/w/src/main.ts')).should().notImportFrom('**/lib/**').violations())),
      unused: answered(() => shape(ts.modules(held(compilerOptions, () => true)).should().satisfy(ts.noUnusedExports()).violations())),
    })
    // ModuleKind: CommonJS 1, ESNext 99; ModuleResolutionKind: Node10 2, Bundler 100; JsxEmit: Preserve 1.
    return {
      none: both({ strict: true }),
      allowJs: both({ strict: true, allowJs: true }),
      allowJsNode10: both({ strict: true, allowJs: true, module: 1, moduleResolution: 2 }),
      allowJsCommonJs: both({ strict: true, allowJs: true, module: 1 }),
      allowJsBundler: both({ strict: true, allowJs: true, module: 99, moduleResolution: 100 }),
      checkJsBundler: both({ strict: true, checkJs: true, module: 99, moduleResolution: 100 }),
      allowJsJsxBundler: both({ strict: true, allowJs: true, jsx: 1, module: 99, moduleResolution: 100 }),
      jsxBundler: both({ strict: true, jsx: 1, module: 99, moduleResolution: 100 }),
      bundler: both({ strict: true, module: 99, moduleResolution: 100 }),
    }
  },

  /**
   * A JavaScript file a project built by hand selects while its options take no JavaScript
   * (finding 5682): TypeScript's program does not hold it, so every answer the checker gives about
   * it is empty; what rules read of its imports, its classes and its functions, with `allowJs` as
   * the control.
   */
  'a-held-project-s-javascript-file-outside-its-program': ({ ts, Project }) => {
    const files = {
      '/w/src/main.ts': "import { a } from '../lib/a'\nimport { Base } from '../lib/base'\nexport class Main extends Base {}\nexport function main(): number { return a }\n",
      '/w/src/script.js': "import { b } from '../lib/b'\nimport { Base } from '../lib/base'\nexport class Child extends Base {}\nexport function make(x) { return b + x }\nexport const made = make(1)\n",
      '/w/lib/a.ts': 'export const a = 1\n',
      '/w/lib/b.ts': 'export const b = 1\n',
      '/w/lib/base.ts': 'export class Base {}\n',
    }
    const held = (compilerOptions) => {
      const p = new Project({ useInMemoryFileSystem: true, compilerOptions })
      for (const [file, text] of Object.entries(files)) p.createSourceFile(file, text)
      const pick = () => p.getSourceFiles().filter((f) => f.getFilePath().startsWith('/w/src/'))
      return { tsConfigPath: '/w/tsconfig.json', _project: p, getSourceFiles: pick }
    }
    const shape = (vs) => [...vs].map((v) => ({ element: v.element, file: v.file, line: v.line, message: v.message }))
    const all = (compilerOptions) => ({
      notImportFrom: answered(() => shape(ts.modules(held(compilerOptions)).should().notImportFrom('**/lib/**').violations())),
      importFrom: answered(() => shape(ts.modules(held(compilerOptions)).that().importFrom('**/lib/b*').should().notExist().violations())),
      onlyImportFrom: answered(() => shape(ts.modules(held(compilerOptions)).should().onlyImportFrom('**/src/**').violations())),
      beImported: answered(() => shape(ts.modules(held(compilerOptions)).should().beImported().violations())),
      classes: answered(() => shape(ts.classes(held(compilerOptions)).should().notExist().violations())),
      unused: answered(() => shape(ts.modules(held(compilerOptions)).should().satisfy(ts.noUnusedExports()).violations())),
    })
    // ModuleKind: ESNext 99; ModuleResolutionKind: Bundler 100.
    return {
      none: all({ strict: true }),
      bundler: all({ strict: true, module: 99, moduleResolution: 100 }),
      allowJsBundler: all({ strict: true, allowJs: true, module: 99, moduleResolution: 100 }),
    }
  },

  /**
   * The types a rule reads of a JavaScript file a project built by hand selects while its options
   * take no JavaScript (finding 5704): stock asks TypeScript's checker of a node its program does
   * not hold, and throws; with `allowJs` as the control.
   */
  'types-read-of-a-held-javascript-file-outside-its-program': ({ ts, Project }) => {
    const files = {
      '/w/src/main.ts': "import { a } from '../lib/a'\nimport { Base } from '../lib/base'\nexport class Main extends Base {}\nexport function main(): number { return a }\n",
      '/w/src/script.js': "import { b } from '../lib/b'\nimport { Base } from '../lib/base'\nexport class Child extends Base {}\nexport function make(x) { return b + x }\nexport const made = make(1)\n",
      '/w/lib/a.ts': 'export const a = 1\n',
      '/w/lib/b.ts': 'export const b = 1\n',
      '/w/lib/base.ts': 'export class Base {}\n',
    }
    const held = (compilerOptions) => {
      const p = new Project({ useInMemoryFileSystem: true, compilerOptions })
      for (const [file, text] of Object.entries(files)) p.createSourceFile(file, text)
      const pick = () => p.getSourceFiles().filter((f) => f.getFilePath().startsWith('/w/src/'))
      return { tsConfigPath: '/w/tsconfig.json', _project: p, getSourceFiles: pick }
    }
    const shape = (vs) => [...vs].map((v) => ({ element: v.element, file: v.file, line: v.line, message: v.message }))
    const all = (compilerOptions) => ({
      extend: answered(() => shape(ts.classes(held(compilerOptions)).that().extend('Base').should().notExist().violations())),
      returnType: answered(() => shape(ts.functions(held(compilerOptions)).that().haveReturnType(/number/).should().notExist().violations())),
    })
    // ModuleKind: ESNext 99; ModuleResolutionKind: Bundler 100.
    return {
      none: all({ strict: true }),
      allowJsBundler: all({ strict: true, allowJs: true, module: 99, moduleResolution: 100 }),
    }
  },

  /**
   * The same reads of a held JavaScript file outside its program in their other forms (finding
   * 5704): `implement()`, `extend()` as a condition, a class with no `extends`, a predicate before
   * the type read that leaves the JavaScript file's element out, and a typed condition. A parameter's
   * type is the next scenario's.
   */
  'types-read-of-a-held-javascript-file-outside-its-program-forms': ({ ts, Project }) => {
    const files = {
      '/w/src/main.ts': "import { Base } from '../lib/base'\nexport class Main extends Base {}\nexport function main(): number { return 1 }\n",
      '/w/src/script.js': "import { Base } from '../lib/base'\nexport class Child extends Base {}\nexport class Alone {}\nexport function make(x) { return x }\n",
      '/w/src/alone.js': 'export class Lone {}\n',
      '/w/lib/base.ts': 'export interface Shape {}\nexport class Base {}\n',
    }
    const held = (compilerOptions, under = '/w/src/') => {
      const p = new Project({ useInMemoryFileSystem: true, compilerOptions })
      for (const [file, text] of Object.entries(files)) p.createSourceFile(file, text)
      const pick = () => p.getSourceFiles().filter((f) => f.getFilePath().startsWith(under))
      return { tsConfigPath: '/w/tsconfig.json', _project: p, getSourceFiles: pick }
    }
    const shape = (vs) => [...vs].map((v) => ({ element: v.element, file: v.file, line: v.line, message: v.message }))
    const all = (compilerOptions) => ({
      implement: answered(() => shape(ts.classes(held(compilerOptions)).that().implement('Shape').should().notExist().violations())),
      shouldExtend: answered(() => shape(ts.classes(held(compilerOptions)).should().extend('Base').violations())),
      noExtends: answered(() => shape(ts.classes(held(compilerOptions)).that().haveNameMatching(/^(Main|Lone)$/).and().extend('Base').should().notExist().violations())),
      filteredFirst: answered(() => shape(ts.classes(held(compilerOptions)).that().haveNameMatching(/^Main$/).and().extend('Base').should().notExist().violations())),
      returnFilteredFirst: answered(() => shape(ts.functions(held(compilerOptions)).that().haveNameMatching(/^main$/).and().haveReturnType(/number/).should().notExist().violations())),
      returnAfter: answered(() => shape(ts.functions(held(compilerOptions)).that().haveReturnType(/number/).and().haveNameMatching(/^main$/).should().notExist().violations())),
      returnCondition: answered(() => shape(ts.functions(held(compilerOptions)).should().haveReturnTypeMatching(ts.isNumber()).violations())),
    })
    // ModuleKind: ESNext 99; ModuleResolutionKind: Bundler 100.
    return {
      none: all({ strict: true }),
      allowJsBundler: all({ strict: true, allowJs: true, module: 99, moduleResolution: 100 }),
    }
  },

  /**
   * A parameter's type read of a held JavaScript file outside its program (finding 5716): stock's
   * checker answers it without throwing.
   */
  'parameter-types-read-of-a-held-javascript-file-outside-its-program': ({ ts, Project }) => {
    const files = {
      '/w/src/main.ts': 'export function main(n: number): number { return n }\n',
      '/w/src/script.js': 'export function make(x) { return x }\n',
    }
    const held = (compilerOptions) => {
      const p = new Project({ useInMemoryFileSystem: true, compilerOptions })
      for (const [file, text] of Object.entries(files)) p.createSourceFile(file, text)
      const pick = () => p.getSourceFiles().filter((f) => f.getFilePath().startsWith('/w/src/'))
      return { tsConfigPath: '/w/tsconfig.json', _project: p, getSourceFiles: pick }
    }
    const shape = (vs) => [...vs].map((v) => ({ element: v.element, file: v.file, line: v.line, message: v.message }))
    const all = (compilerOptions) => ({
      parameterType: answered(() => shape(ts.functions(held(compilerOptions)).that().haveParameterOfType(0, ts.isNumber()).should().notExist().violations())),
    })
    // ModuleKind: ESNext 99; ModuleResolutionKind: Bundler 100.
    return {
      none: all({ strict: true }),
      allowJsBundler: all({ strict: true, allowJs: true, module: 99, moduleResolution: 100 }),
    }
  },

  /**
   * Which class members' parameters `acceptParameterOfType()` and `notAcceptParameterOfType()` read
   * (finding 5956's E16, the branch no case held): ts-morph's `getConstructors()`, `getMethods()`
   * and `getSetAccessors()`, whose overloads are left out but in an ambient context (a `declare`
   * class, a declaration file), an abstract method kept; each parameter by its member's name and
   * its own (a `this` parameter, a parameter property, a rest and a destructured one).
   */
  'class-parameters-of-ambient-overloaded-and-abstract-members': ({ ts, Project }) => {
    const files = {
      '/w/src/ambient.ts': 'export declare class Ambient {\n  constructor(n: number)\n  constructor(s: string, extra?: boolean)\n  m(a: number): void\n  m(b: string): void\n  set v(x: number)\n}\n',
      '/w/src/over.ts': 'export class Over {\n  constructor(n: number)\n  constructor(s: string)\n  constructor(x: number | string) {}\n  m(a: number): void\n  m(b: string): void\n  m(c: number | string): void {}\n  set v(x: number) {}\n  get v(): number { return 1 }\n}\nexport abstract class Abs {\n  abstract run(job: number): void\n  abstract stop(): void\n  constructor(private readonly id: string, { a }: { a: boolean }, ...rest: boolean[]) {}\n  ping(this: Abs, n?: number): void {}\n}\n',
      '/w/src/decl.d.ts': 'export class Decl {\n  constructor(n: number)\n  constructor(s: string)\n  m(this: Decl, q: number): void\n  m(r: string): void\n}\n',
    }
    const held = () => {
      const p = new Project({ useInMemoryFileSystem: true, compilerOptions: { strict: true } })
      for (const [file, text] of Object.entries(files)) p.createSourceFile(file, text)
      return { tsConfigPath: '/w/tsconfig.json', _project: p, getSourceFiles: () => p.getSourceFiles() }
    }
    const shape = (vs) => [...vs].map((v) => ({ element: v.element, file: v.file, line: v.line, message: v.message }))
    return {
      every: answered(() => shape(ts.classes(held()).should().notAcceptParameterOfType(ts.matching(/./)).violations())),
      strings: answered(() => shape(ts.classes(held()).should().notAcceptParameterOfType(ts.isString()).violations())),
      acceptString: answered(() => shape(ts.classes(held()).should().acceptParameterOfType(ts.isString()).violations())),
      acceptBoolean: answered(() => shape(ts.classes(held()).should().acceptParameterOfType(ts.isBoolean()).violations())),
    }
  },

  /**
   * The view-path twin of `class-parameters-of-ambient-overloaded-and-abstract-members` (finding
   * 5983): a class's or a function's parameters and a class's properties read of the views the
   * caller holds (`subjects()`, handed to a token's `evaluate()` or `test()`, or read by a function
   * written by hand), and of a rule's own elements; an abstract method, overloads, a `declare` class,
   * a declaration file, a parameter property, a destructured, a rest and a `this` parameter.
   */
  'class-and-function-parameters-and-properties-of-held-views': async ({ ts, Project, load }) => {
    const { noAnyProperties } = await load('rules/typescript.js')
    const { mkdtempSync, writeFileSync, mkdirSync, rmSync } = await import('node:fs')
    const { tmpdir } = await import('node:os')
    const files = {
      'ambient.ts': 'export declare class Ambient {\n  constructor(n: number)\n  constructor(s: string, extra?: boolean)\n  m(a: number): void\n  m(b: string): void\n  set v(x: number)\n  p: any\n  q: string\n}\n',
      'over.ts': 'export class Over {\n  constructor(n: number)\n  constructor(s: string)\n  constructor(x: number | string) {}\n  m(a: number): void\n  m(b: string): void\n  m(c: number | string): void {}\n  set v(x: number) {}\n  get v(): number { return 1 }\n}\nexport abstract class Abs {\n  abstract run(job: number): void\n  abstract stop(): void\n  constructor(private readonly id: string, { a }: { a: boolean }, ...rest: boolean[]) {}\n  ping(this: Abs, n?: number): void {}\n}\n',
      'decl.d.ts': 'export class Decl {\n  constructor(n: number)\n  constructor(s: string)\n  m(this: Decl, q: number): void\n  m(r: string): void\n  r: any\n}\nexport declare function df(this: Decl, q: string, ...more: number[]): void\n',
      'props.ts': 'declare function make(): any\nexport class Props {\n  a: any\n  b = make()\n  c = 1\n  static d: any = 2\n  #e: any\n  f!: unknown\n  constructor(public g: any, h: string) {}\n  get k(): any { return 1 }\n}\n',
      'fns.ts': 'export function f(this: Window, { a, b }: { a: string; b: number }, ...rest: string[]): void {}\nexport function o(a: string): void\nexport function o(a: number): void\nexport function o(a: string | number): void {}\nexport declare function d(x: string, [y]: number[]): void\nexport const g = (s: string, n = 1): string => s\nexport class K {\n  run(job: boolean, ...more: string[]): void {}\n  set w(v: string) {}\n}\n',
    }
    // Built by hand in memory, the caller's own ts-morph nodes; on the disk, the native views.
    const inMemory = () => {
      const p = new Project({ useInMemoryFileSystem: true, compilerOptions: { strict: true } })
      for (const [file, text] of Object.entries(files)) p.createSourceFile(`/w/src/${file}`, text)
      return { tsConfigPath: '/w/tsconfig.json', _project: p, getSourceFiles: () => p.getSourceFiles() }
    }
    const dir = mkdtempSync(path.join(tmpdir(), 'eess-host-held-parameters-'))
    mkdirSync(path.join(dir, 'src'))
    writeFileSync(path.join(dir, 'tsconfig.json'), JSON.stringify({ compilerOptions: { strict: true, target: 'ES2022', module: 'ESNext', moduleResolution: 'Bundler', lib: ['ES2022', 'DOM'] }, include: ['src'] }))
    for (const [file, text] of Object.entries(files)) writeFileSync(path.join(dir, 'src', file), text)
    const onDisk = () => ts.project(path.join(dir, 'tsconfig.json'))
    const shape = (vs) => [...vs].map((v) => ({ element: v.element, file: v.file, line: v.line, message: v.message }))
    const ctx = { rule: 'held by the caller' }
    const params = (m) => m.getParameters().map((p) => [p.getName(), p.getType().getText()])
    const takesString = ts.definePredicate('takes a string', (c) => ts.classAcceptParameterOfType(ts.isString()).evaluate([c], ctx).length === 0)
    const takesNothingString = ts.defineCondition('take no string', (cs, context) => ts.classNotAcceptParameterOfType(ts.isString()).evaluate(cs, context))
    const fnTakesString = ts.definePredicate('a function that takes a string', (f) => ts.functionAcceptParameterOfType(ts.isString()).evaluate([f], ctx).length === 0)
    const all = (held) => {
      const classes = () => [...ts.classes(held()).subjects()]
      const functions = () => [...ts.functions(held()).subjects()]
      return {
        every: answered(() => shape(ts.classNotAcceptParameterOfType(ts.matching(/./)).evaluate(classes(), ctx))),
        strings: answered(() => shape(ts.classNotAcceptParameterOfType(ts.isString()).evaluate(classes(), ctx))),
        acceptString: answered(() => shape(ts.classAcceptParameterOfType(ts.isString()).evaluate(classes(), ctx))),
        acceptBoolean: answered(() => shape(ts.classAcceptParameterOfType(ts.isBoolean()).evaluate(classes(), ctx))),
        predicate: answered(() => classes().map((c) => [c.getName(), takesString.test(c)])),
        inARule: answered(() => shape(ts.classes(held()).should().satisfy(takesNothingString).violations())),
        selected: answered(() => [...ts.classes(held()).that().satisfy(takesString).select({ label: 'picked', identify: (c) => ({ name: c.getName(), file: 'f', line: 1 }) }).elements].map((c) => c.getName())),
        members: answered(() =>
          classes().map((c) => ({
            name: c.getName(),
            constructors: c.getConstructors().map(params),
            methods: c.getMethods().map((m) => [m.getName(), m.isAbstract(), params(m)]),
            setters: c.getSetAccessors().map((s) => [s.getName(), params(s)]),
            properties: c.getProperties().map((p) => [p.getName(), p.getType().getText()]),
          })),
        ),
        noAnyHeld: answered(() => shape(noAnyProperties().evaluate(classes(), ctx))),
        noAnyRule: answered(() => shape(ts.classes(held()).should().satisfy(noAnyProperties()).violations())),
        functionEvery: answered(() => shape(ts.functionNotAcceptParameterOfType(ts.matching(/./)).evaluate(functions(), ctx))),
        functionAcceptString: answered(() => shape(ts.functionAcceptParameterOfType(ts.isString()).evaluate(functions(), ctx))),
        functionPredicate: answered(() => functions().map((f) => [f.getName() ?? '<anonymous>', fnTakesString.test(f)])),
        functionParameters: answered(() => functions().map((f) => [f.getName() ?? '<anonymous>', params(f)])),
        functionRule: answered(() => shape(ts.functions(held()).should().notAcceptParameterOfType(ts.matching(/./)).violations())),
        functionRuleStrings: answered(() => shape(ts.functions(held()).should().acceptParameterOfType(ts.isString()).violations())),
      }
    }
    const answer = { inMemory: all(inMemory), onDisk: all(onDisk) }
    rmSync(dir, { recursive: true, force: true })
    // The folder's name is new each run: a path or a type printed as an import of it names it `<DIR>`.
    return JSON.parse(JSON.stringify(answer).replaceAll(dir, '<DIR>'))
  },

  /**
   * A parameter's type read of a held JavaScript file outside its program in its other forms
   * (finding 5716): the checker gives each parameter its error type, `any`, whatever is written
   * there; `haveParameterOfType()` under `not()` and past the first parameter, the two conditions,
   * a destructured, a defaulted and a rest parameter, an arrow function and a method.
   */
  'parameter-types-read-of-a-held-javascript-file-outside-its-program-forms': ({ ts, Project }) => {
    const files = {
      '/w/src/main.ts': 'export function main(n: number, s: string): number { return n }\n',
      '/w/src/script.js': 'export function make(x, { a } = {}, ...rest) { return x }\nexport const arrow = (q) => q\nexport class K { m(p) { return p } }\nexport function none() {}\n',
    }
    const held = (compilerOptions) => {
      const p = new Project({ useInMemoryFileSystem: true, compilerOptions })
      for (const [file, text] of Object.entries(files)) p.createSourceFile(file, text)
      const pick = () => p.getSourceFiles().filter((f) => f.getFilePath().startsWith('/w/src/'))
      return { tsConfigPath: '/w/tsconfig.json', _project: p, getSourceFiles: pick }
    }
    const shape = (vs) => [...vs].map((v) => ({ element: v.element, file: v.file, line: v.line, message: v.message }))
    const all = (compilerOptions) => ({
      notNumber: answered(() => shape(ts.functions(held(compilerOptions)).that().haveParameterOfType(0, ts.not(ts.isNumber())).should().notExist().violations())),
      second: answered(() => shape(ts.functions(held(compilerOptions)).that().haveParameterOfType(1, ts.matching(/^any$/)).should().notExist().violations())),
      negated: answered(() => shape(ts.functions(held(compilerOptions)).that().satisfy(ts.not(ts.haveParameterOfType(0, ts.isNumber()))).should().notExist().violations())),
      accept: answered(() => shape(ts.functions(held(compilerOptions)).should().acceptParameterOfType(ts.isNumber()).violations())),
      notAccept: answered(() => shape(ts.functions(held(compilerOptions)).should().notAcceptParameterOfType(ts.exactly('any')).violations())),
    })
    // ModuleKind: ESNext 99; ModuleResolutionKind: Bundler 100.
    return {
      none: all({ strict: true }),
      allowJsBundler: all({ strict: true, allowJs: true, module: 99, moduleResolution: 100 }),
    }
  },

  /**
   * `followPattern()`'s read of a return type of a held JavaScript file outside its program
   * (finding 5740): stock reads `getReturnType()`, as `haveReturnTypeMatching()` does.
   */
  'return-shape-read-of-a-held-javascript-file-outside-its-program': ({ ts, Project }) => {
    const files = {
      '/w/src/main.ts': 'export function main(): { a: string } { return { a: "" } }\n',
      '/w/src/script.js': 'export function make() { return { a: 1 } }\n',
    }
    const held = (compilerOptions) => {
      const p = new Project({ useInMemoryFileSystem: true, compilerOptions })
      for (const [file, text] of Object.entries(files)) p.createSourceFile(file, text)
      const pick = () => p.getSourceFiles().filter((f) => f.getFilePath().startsWith('/w/src/'))
      return { tsConfigPath: '/w/tsconfig.json', _project: p, getSourceFiles: pick }
    }
    const shape = (vs) => [...vs].map((v) => ({ element: v.element, file: v.file, line: v.line, message: v.message }))
    const all = (compilerOptions) => ({
      followPattern: answered(() => shape(ts.functions(held(compilerOptions)).should().followPattern(ts.definePattern('shaped', { returnShape: { a: 'string' } })).violations())),
    })
    // ModuleKind: ESNext 99; ModuleResolutionKind: Bundler 100.
    return {
      none: all({ strict: true }),
      allowJsBundler: all({ strict: true, allowJs: true, module: 99, moduleResolution: 100 }),
    }
  },

  /**
   * `followPattern()` over a held JavaScript file outside its program in its other forms (finding
   * 5740): an empty `returnShape`, a selection that leaves the JavaScript file's function out, one
   * that keeps it alone.
   */
  'return-shape-read-of-a-held-javascript-file-outside-its-program-forms': ({ ts, Project }) => {
    const files = {
      '/w/src/main.ts': 'export function main(): { a: string } { return { a: "" } }\n',
      '/w/src/script.js': 'export function make() { return { a: 1 } }\n',
    }
    const held = (compilerOptions) => {
      const p = new Project({ useInMemoryFileSystem: true, compilerOptions })
      for (const [file, text] of Object.entries(files)) p.createSourceFile(file, text)
      const pick = () => p.getSourceFiles().filter((f) => f.getFilePath().startsWith('/w/src/'))
      return { tsConfigPath: '/w/tsconfig.json', _project: p, getSourceFiles: pick }
    }
    const shape = (vs) => [...vs].map((v) => ({ element: v.element, file: v.file, line: v.line, message: v.message }))
    const shaped = ts.definePattern('shaped', { returnShape: { a: 'string' } })
    const all = (compilerOptions) => ({
      empty: answered(() => shape(ts.functions(held(compilerOptions)).should().followPattern(ts.definePattern('empty', { returnShape: {} })).violations())),
      mainOnly: answered(() => shape(ts.functions(held(compilerOptions)).that().haveNameMatching(/^main$/).should().followPattern(shaped).violations())),
      makeOnly: answered(() => shape(ts.functions(held(compilerOptions)).that().haveNameMatching(/^make$/).should().followPattern(shaped).violations())),
    })
    // ModuleKind: ESNext 99; ModuleResolutionKind: Bundler 100.
    return {
      none: all({ strict: true }),
      allowJsBundler: all({ strict: true, allowJs: true, module: 99, moduleResolution: 100 }),
    }
  },

  /**
   * A project built by hand under `classic` module resolution with `typeRoots` (finding 5700): a bare
   * name found in no ancestor folder and no `@types` is looked for in each type root. The files are
   * saved to the project's file system, where the program looks for its type roots' folders.
   */
  'a-project-built-by-hand-resolves-classic-names-in-its-type-roots': ({ ts, Project }) => {
    const files = {
      '/w/src/main.ts': "import { foo } from 'foo'\nimport { bar } from 'bar'\nimport { near } from 'near'\nexport const all = [foo, bar, near]\n",
      '/w/near.ts': 'export const near = 1\nexport const nearOnly = 1\n',
      '/w/types/near.d.ts': 'export declare const near: number\n',
      '/w/types/foo.d.ts': 'export declare const foo: number\nexport declare const fooOnly: number\n',
      '/w/types/bar/index.d.ts': 'export declare const bar: number\nexport declare const barOnly: number\n',
    }
    const held = (compilerOptions, selected) => {
      const p = new Project({ useInMemoryFileSystem: true, compilerOptions })
      for (const [file, text] of Object.entries(files)) p.createSourceFile(file, text)
      p.saveSync()
      const pick = () => p.getSourceFiles().filter((f) => selected(f.getFilePath()))
      return { tsConfigPath: '/w/tsconfig.json', _project: p, getSourceFiles: pick }
    }
    const shape = (vs) => [...vs].map((v) => ({ element: v.element, file: v.file, line: v.line, message: v.message }))
    const both = (compilerOptions) => ({
      targets: answered(() => shape(ts.modules(held(compilerOptions, (f) => f === '/w/src/main.ts')).should().notImportFrom('/w/**').violations())),
      unused: answered(() => shape(ts.modules(held(compilerOptions, () => true)).should().satisfy(ts.noUnusedExports()).violations())),
    })
    // ModuleKind: ESNext 99.
    return { classic: both({ strict: true, module: 99, typeRoots: ['/w/types'] }) }
  },

  /**
   * A project built by hand under `node10` module resolution with `typeRoots` (finding 5717): a bare
   * name found in no `node_modules` is looked for in each type root, as under `classic`. The files are
   * saved to the project's file system, where the program looks for its type roots' folders.
   */
  'a-project-built-by-hand-resolves-node10-names-in-its-type-roots': ({ ts, Project }) => {
    const files = {
      '/w/src/main.ts': "import { foo } from 'foo'\nimport { bar } from 'bar'\nimport { near } from 'near'\nexport const all = [foo, bar, near]\n",
      '/w/near.ts': 'export const near = 1\nexport const nearOnly = 1\n',
      '/w/types/near.d.ts': 'export declare const near: number\n',
      '/w/types/foo.d.ts': 'export declare const foo: number\nexport declare const fooOnly: number\n',
      '/w/types/bar/index.d.ts': 'export declare const bar: number\nexport declare const barOnly: number\n',
    }
    const held = (compilerOptions, selected) => {
      const p = new Project({ useInMemoryFileSystem: true, compilerOptions })
      for (const [file, text] of Object.entries(files)) p.createSourceFile(file, text)
      p.saveSync()
      const pick = () => p.getSourceFiles().filter((f) => selected(f.getFilePath()))
      return { tsConfigPath: '/w/tsconfig.json', _project: p, getSourceFiles: pick }
    }
    const shape = (vs) => [...vs].map((v) => ({ element: v.element, file: v.file, line: v.line, message: v.message }))
    const both = (compilerOptions) => ({
      targets: answered(() => shape(ts.modules(held(compilerOptions, (f) => f === '/w/src/main.ts')).should().notImportFrom('/w/**').violations())),
      unused: answered(() => shape(ts.modules(held(compilerOptions, () => true)).should().satisfy(ts.noUnusedExports()).violations())),
    })
    // ModuleKind: CommonJS 1.
    return { node10: both({ strict: true, module: 1, typeRoots: ['/w/types'] }) }
  },

  /**
   * The same under `bundler` and `nodenext`, and where a package's JavaScript has the name (finding
   * 5717): `node10` looks in the type roots before it, the others only where they find nothing.
   */
  'a-project-built-by-hand-resolves-node-names-in-its-type-roots-forms': ({ ts, Project }) => {
    const files = {
      '/w/src/main.ts': "import { foo } from 'foo'\nimport { bar } from 'bar'\nimport { near } from 'near'\nimport { nmjs } from 'nmjs'\nexport const all = [foo, bar, near, nmjs]\n",
      '/w/near.ts': 'export const near = 1\nexport const nearOnly = 1\n',
      '/w/types/near.d.ts': 'export declare const near: number\n',
      '/w/types/foo.d.ts': 'export declare const foo: number\nexport declare const fooOnly: number\n',
      '/w/types/bar/index.d.ts': 'export declare const bar: number\nexport declare const barOnly: number\n',
      '/w/types/nmjs.d.ts': 'export declare const nmjs: number\nexport declare const nmjsOnly: number\n',
      '/w/node_modules/nmjs/package.json': '{ "name": "nmjs", "main": "index.js" }\n',
      '/w/node_modules/nmjs/index.js': 'exports.nmjs = 1\n',
    }
    const held = (compilerOptions, selected) => {
      const p = new Project({ useInMemoryFileSystem: true, compilerOptions })
      for (const [file, text] of Object.entries(files)) p.createSourceFile(file, text)
      p.saveSync()
      const pick = () => p.getSourceFiles().filter((f) => selected(f.getFilePath()))
      return { tsConfigPath: '/w/tsconfig.json', _project: p, getSourceFiles: pick }
    }
    const shape = (vs) => [...vs].map((v) => ({ element: v.element, file: v.file, line: v.line, message: v.message }))
    const both = (compilerOptions) => ({
      targets: answered(() => shape(ts.modules(held(compilerOptions, (f) => f === '/w/src/main.ts')).should().notImportFrom('/w/**').violations())),
      unused: answered(() => shape(ts.modules(held(compilerOptions, (f) => !f.includes('/node_modules/'))).should().satisfy(ts.noUnusedExports()).violations())),
    })
    // ModuleKind: CommonJS 1, ESNext 99, NodeNext 199; ModuleResolutionKind: NodeNext 99, Bundler 100.
    return {
      node10: both({ strict: true, module: 1, typeRoots: ['/w/types'] }),
      bundler: both({ strict: true, module: 99, moduleResolution: 100, typeRoots: ['/w/types'] }),
      nodenext: both({ strict: true, module: 199, moduleResolution: 99, typeRoots: ['/w/types'] }),
    }
  },

  /**
   * A project built by hand under `node16` and `nodenext` resolves an `import()` call in ES module
   * mode (finding 5741): no extension added and no folder's `index` (a relative name, a type root's,
   * `@types/tp` and `pnopj` without a `package.json`), a package's `exports` and `imports` under
   * `import`; its other imports as CommonJS would. The `package.json` files are among the texts the
   * host sends.
   */
  'a-project-built-by-hand-resolves-an-import-call-as-an-es-module': ({ ts, Project }) => {
    const names = ['./rel', './rel.js', './dir', 'foo', 'foo.js', 'tp', 'tq', 'pnopj', 'pexp', '#i']
    const files = {
      '/w/package.json': '{ "name": "w", "imports": { "#i": { "import": "./lib/i-esm.js", "require": "./lib/i-cjs.js" } } }\n',
      '/w/src/main.ts': `import { rel } from './rel'\nexport async function load(): Promise<unknown[]> { return [rel, ${names.map((n) => `await import('${n}')`).join(', ')}] }\n`,
      '/w/src/rel.ts': 'export const rel = 1\nexport const relOnly = 1\n',
      '/w/src/dir/index.ts': 'export const dir = 1\n',
      '/w/lib/i-esm.ts': 'export const iesm = 1\n',
      '/w/lib/i-cjs.ts': 'export const icjs = 1\n',
      '/w/types/foo.d.ts': 'export declare const foo: number\n',
      '/w/node_modules/@types/tp/index.d.ts': 'export declare const tp: number\n',
      '/w/node_modules/@types/tq/package.json': '{ "name": "@types/tq" }\n',
      '/w/node_modules/@types/tq/index.d.ts': 'export declare const tq: number\n',
      '/w/node_modules/pnopj/index.d.ts': 'export declare const pnopj: number\n',
      '/w/node_modules/pexp/package.json': '{ "name": "pexp", "exports": { ".": { "import": { "types": "./esm.d.ts" }, "require": { "types": "./cjs.d.ts" } } } }\n',
      '/w/node_modules/pexp/esm.d.ts': 'export declare const pexpesm: number\n',
      '/w/node_modules/pexp/cjs.d.ts': 'export declare const pexpcjs: number\n',
    }
    const held = (compilerOptions, selected) => {
      const p = new Project({ useInMemoryFileSystem: true, compilerOptions })
      for (const [file, text] of Object.entries(files)) p.createSourceFile(file, text)
      p.saveSync()
      const pick = () => p.getSourceFiles().filter((f) => selected(f.getFilePath()))
      return { tsConfigPath: '/w/tsconfig.json', _project: p, getSourceFiles: pick }
    }
    const shape = (vs) => [...vs].map((v) => ({ element: v.element, file: v.file, line: v.line, message: v.message }))
    const both = (compilerOptions) => ({
      targets: answered(() => shape(ts.modules(held(compilerOptions, (f) => f === '/w/src/main.ts')).should().notImportFrom('/w/**').violations())),
      unused: answered(() => shape(ts.modules(held(compilerOptions, (f) => f.endsWith('.ts') && !f.includes('/node_modules/'))).should().satisfy(ts.noUnusedExports()).violations())),
    })
    // ModuleKind: Node16 100, NodeNext 199; ModuleResolutionKind: Node16 3, NodeNext 99.
    return {
      node16: both({ strict: true, module: 100, moduleResolution: 3, typeRoots: ['/w/types'] }),
      nodenext: both({ strict: true, module: 199, moduleResolution: 99, typeRoots: ['/w/types'] }),
    }
  },

  /**
   * A project built by hand reads a package's `exports` under each import's conditions (finding
   * 5748): under `bundler` `import` for an import and `require` for `import x = require()`; under
   * `node16` `types`, `require` and `node` for both, as a project read from its tsconfig does.
   */
  'a-project-built-by-hand-reads-exports-under-each-imports-conditions': ({ ts, Project }) => {
    const files = {
      '/w/src/main.ts': "import { a } from 'pexp'\nimport r = require('pexp')\nexport const all = [a, r]\n",
      '/w/node_modules/pexp/package.json': '{ "name": "pexp", "exports": { ".": { "import": { "types": "./esm.d.ts" }, "require": { "types": "./cjs.d.ts" }, "default": "./def.d.ts" } } }\n',
      '/w/node_modules/pexp/esm.d.ts': 'export declare const a: number\n',
      '/w/node_modules/pexp/cjs.d.ts': 'export declare const a: number\n',
      '/w/node_modules/pexp/def.d.ts': 'export declare const a: number\n',
    }
    const targets = (compilerOptions) => {
      const p = new Project({ useInMemoryFileSystem: true, compilerOptions })
      for (const [file, text] of Object.entries(files)) p.createSourceFile(file, text)
      p.saveSync()
      const held = { tsConfigPath: '/w/tsconfig.json', _project: p, getSourceFiles: () => p.getSourceFiles().filter((f) => f.getFilePath() === '/w/src/main.ts') }
      return answered(() => [...ts.modules(held).should().notImportFrom('/w/**').violations()].map((v) => ({ file: v.file, line: v.line, message: v.message })))
    }
    // ModuleKind: ESNext 99, Node16 100; ModuleResolutionKind: Node16 3, Bundler 100.
    return {
      bundler: targets({ strict: true, module: 99, moduleResolution: 100 }),
      node16: targets({ strict: true, module: 100, moduleResolution: 3 }),
    }
  },

  /**
   * A project built by hand resolves an import type, and an exclusively type-only import or
   * export, in the mode its `resolution-mode` attribute names (finding 5749).
   */
  'a-project-built-by-hand-resolves-an-import-in-the-mode-its-resolution-mode-names': ({ ts, Project }) => {
    const files = {
      '/w/src/main.ts': [
        "export type A = typeof import('./rel', { with: { 'resolution-mode': 'import' } })",
        "export type B = typeof import('pexp', { with: { 'resolution-mode': 'require' } })",
        "import type { a } from 'pexp' with { 'resolution-mode': 'import' }",
        "import { type a as b } from 'pexp' with { 'resolution-mode': 'import' }",
        "export type { a as c } from 'pexp' with { 'resolution-mode': 'require' }",
        'export type C = [typeof a, typeof b]',
        '',
      ].join('\n'),
      '/w/src/rel.ts': 'export const rel = 1\n',
      '/w/node_modules/pexp/package.json': '{ "name": "pexp", "exports": { ".": { "import": { "types": "./esm.d.ts" }, "require": { "types": "./cjs.d.ts" } } } }\n',
      '/w/node_modules/pexp/esm.d.ts': 'export declare const a: number\n',
      '/w/node_modules/pexp/cjs.d.ts': 'export declare const a: number\n',
    }
    const targets = (compilerOptions) => {
      const p = new Project({ useInMemoryFileSystem: true, compilerOptions })
      for (const [file, text] of Object.entries(files)) p.createSourceFile(file, text)
      p.saveSync()
      const held = { tsConfigPath: '/w/tsconfig.json', _project: p, getSourceFiles: () => p.getSourceFiles().filter((f) => f.getFilePath() === '/w/src/main.ts') }
      return answered(() => [...ts.modules(held).should().notImportFrom('/w/**').violations()].map((v) => ({ file: v.file, line: v.line, message: v.message })))
    }
    return {
      nodenext: targets({ strict: true, module: 199, moduleResolution: 99 }),
      bundler: targets({ strict: true, module: 99, moduleResolution: 100 }),
    }
  },

  /**
   * A project built by hand whose file names one specifier by an import and by an `import()` call
   * resolves each in its own mode, for the unused exports too (finding 5747): the package's own
   * name is `x-cjs.ts` to the import and `x-esm.ts` to the call, `./rel` nothing to the call.
   */
  'a-project-built-by-hand-resolves-a-specifier-in-each-uses-mode': ({ ts, Project }) => {
    const files = {
      '/w/package.json': '{ "name": "w", "exports": { "./x": { "import": "./lib/x-esm.js", "require": "./lib/x-cjs.js" } } }\n',
      '/w/lib/x-cjs.ts': 'export const c = 1\nexport const e = 2\n',
      '/w/lib/x-esm.ts': 'export const c = 1\nexport const e = 2\n',
      '/w/src/main.ts': "import { c } from 'w/x'\nimport { r1 } from './rel'\nexport async function f(): Promise<unknown[]> {\n  const m = await import('w/x')\n  const n = await import('./rel')\n  return [c, m.e, r1, n.r2]\n}\n",
      '/w/src/rel.ts': 'export const r1 = 1\nexport const r2 = 2\n',
    }
    const p = new Project({ useInMemoryFileSystem: true, compilerOptions: { strict: true, module: 199, moduleResolution: 99 } })
    for (const [file, text] of Object.entries(files)) p.createSourceFile(file, text)
    p.saveSync()
    const held = { tsConfigPath: '/w/tsconfig.json', _project: p, getSourceFiles: () => p.getSourceFiles().filter((f) => f.getFilePath().endsWith('.ts')) }
    const shape = (vs) => [...vs].map((v) => ({ element: v.element, file: v.file, line: v.line, message: v.message }))
    return {
      targets: answered(() => shape(ts.modules(held).should().notImportFrom('/w/lib/**').violations())),
      unused: answered(() => shape(ts.modules(held).should().satisfy(ts.noUnusedExports()).violations())),
    }
  },

  /**
   * A project built by hand whose nested package imports the outer package's own name (finding
   * 5746): resolved through the program's module resolution cache, to what a file of the outer
   * package resolved it to by that name, as the program reads that file first. The files are made
   * in the order the project lists them.
   */
  'a-project-built-by-hand-answers-a-package-s-own-name-through-the-cache': ({ ts, Project }) => {
    const files = {
      '/w/package.json': '{ "name": "w", "exports": { "./x": { "import": "./lib/x-esm.js", "require": "./lib/x-cjs.js" } } }\n',
      '/w/a/main.ts': "export const a = import('w/x')\nimport b = require('w/x')\nexport const c = b\n",
      '/w/lib/x-cjs.ts': 'export const x = 1\n',
      '/w/lib/x-esm.ts': 'export const x = 1\n',
      '/w/z/main.ts': "export const a = import('w/x')\nimport { x } from 'w/x'\nimport b = require('w/x')\nexport const c = [x, b]\n",
      '/w/z/package.json': '{ "type": "module" }\n',
    }
    const p = new Project({ useInMemoryFileSystem: true, compilerOptions: { strict: true, module: 199, moduleResolution: 99 } })
    for (const [file, text] of Object.entries(files)) p.createSourceFile(file, text)
    p.saveSync()
    const held = { tsConfigPath: '/w/tsconfig.json', _project: p, getSourceFiles: () => p.getSourceFiles().filter((f) => f.getFilePath().endsWith('.ts')) }
    return answered(() => [...ts.modules(held).should().notImportFrom('/w/lib/**').violations()].map((v) => ({ file: v.file, line: v.line, message: v.message })))
  },

  /**
   * A project built by hand goes on to the `node_modules` walk where its package's own `exports`
   * lack the subpath it names (finding 5762), an import and an `import()` call alike, under
   * `nodenext` and `bundler`; under `node10` an import with no mode reads no `exports` at all
   * (finding 5763): `both` by its `types`, `pexp` (only `exports`) and `#i` (only `imports`) to
   * nothing.
   */
  'a-project-built-by-hand-goes-past-an-own-name-its-exports-lack': ({ ts, Project }) => {
    const own = {
      '/w/p/src/main.ts': "import { z } from 'selfpkg/z'\nimport { x } from 'selfpkg/x'\nexport const a = [z, x, import('selfpkg/z')]\n",
      '/w/p/x.ts': 'export const x = 1\n',
      '/w/p/package.json': '{ "name": "selfpkg", "exports": { "./x": "./x.js" } }\n',
      '/w/node_modules/selfpkg/package.json': '{ "name": "selfpkg", "exports": { "./z": { "types": "./z.d.ts" } } }\n',
      '/w/node_modules/selfpkg/z.d.ts': 'export declare const z: number\n',
    }
    const node10 = {
      '/w/p/src/main.ts': "import { a } from 'both'\nimport { b } from 'pexp'\nimport { i } from '#i'\nexport type M = typeof import('both', { with: { 'resolution-mode': 'require' } })\nexport const all = [a, b, i]\n",
      '/w/p/package.json': '{ "name": "own", "imports": { "#i": "./lib/i.js" } }\n',
      '/w/p/lib/i.ts': 'export const i = 1\n',
      '/w/node_modules/both/package.json': '{ "name": "both", "types": "./main.d.ts", "exports": { ".": { "types": "./exp.d.ts" } } }\n',
      '/w/node_modules/both/main.d.ts': 'export declare const a: number\n',
      '/w/node_modules/both/exp.d.ts': 'export declare const a: number\n',
      '/w/node_modules/pexp/package.json': '{ "name": "pexp", "exports": { ".": { "types": "./cjs.d.ts" } } }\n',
      '/w/node_modules/pexp/cjs.d.ts': 'export declare const b: number\n',
    }
    const targets = (files, compilerOptions) => {
      const p = new Project({ useInMemoryFileSystem: true, compilerOptions })
      for (const [file, text] of Object.entries(files)) p.createSourceFile(file, text)
      p.saveSync()
      const held = { tsConfigPath: '/w/p/tsconfig.json', _project: p, getSourceFiles: () => p.getSourceFiles().filter((f) => f.getFilePath() === '/w/p/src/main.ts') }
      return answered(() => [...ts.modules(held).should().notImportFrom('/w/**').violations()].map((v) => ({ file: v.file, line: v.line, message: v.message })))
    }
    // ModuleKind: CommonJS 1, ESNext 99, NodeNext 199; ModuleResolutionKind: Node10 2, NodeNext 99, Bundler 100.
    return {
      nodenext: targets(own, { strict: true, module: 199, moduleResolution: 99 }),
      bundler: targets(own, { strict: true, module: 99, moduleResolution: 100 }),
      node10: targets(node10, { strict: true, module: 1, moduleResolution: 2 }),
    }
  },

  /**
   * A project built by hand keeps a `customConditions` that names `import` or `require` in every
   * import's conditions, and its module resolution cache keeps an answer the program takes no file
   * from (finding 5765): `selfpkg/x` is `/w/p/x.js` by the package's own name, which the nested
   * package `/w/p/zz` then reads from the cache, holding no file.
   */
  'a-project-built-by-hand-keeps-written-conditions-and-answers-it-takes-no-file-from': ({ ts, Project }) => {
    const pexp = (first) => ({
      '/w/node_modules/pexp/package.json': `{ "name": "pexp", "exports": { ".": { "${first}": { "types": "./${first === 'import' ? 'esm' : 'cjs'}.d.ts" }, "${first === 'import' ? 'require' : 'import'}": { "types": "./${first === 'import' ? 'cjs' : 'esm'}.d.ts" } } } }\n`,
      '/w/node_modules/pexp/esm.d.ts': 'export declare const a: number\n',
      '/w/node_modules/pexp/cjs.d.ts': 'export declare const a: number\n',
    })
    const targets = (files, compilerOptions, selected) => {
      const p = new Project({ useInMemoryFileSystem: true, compilerOptions })
      for (const [file, text] of Object.entries(files)) p.createSourceFile(file, text)
      p.saveSync()
      const held = { tsConfigPath: '/w/p/tsconfig.json', _project: p, getSourceFiles: () => p.getSourceFiles().filter((f) => selected.includes(f.getFilePath())) }
      return answered(() => [...ts.modules(held).should().notImportFrom('/w/**').violations()].map((v) => ({ file: v.file, line: v.line, message: v.message })))
    }
    const main = "import r = require('pexp')\nexport const a = [r, import('pexp')]\n"
    return {
      bundlerImport: targets({ '/w/p/src/main.ts': main, ...pexp('import') }, { strict: true, module: 99, moduleResolution: 100, customConditions: ['import'] }, ['/w/p/src/main.ts']),
      nodenextRequire: targets({ '/w/p/src/main.ts': main, ...pexp('require') }, { strict: true, module: 199, moduleResolution: 99, customConditions: ['require'] }, ['/w/p/src/main.ts']),
      notTaken: targets(
        {
          '/w/p/src/main.mts': "export const a = import('selfpkg/x')\n",
          '/w/p/zz/main.ts': "export const a = import('selfpkg/x')\n",
          '/w/p/zz/package.json': '{ "type": "module" }\n',
          '/w/p/package.json': '{ "name": "selfpkg", "exports": { "./x": "./x.js" } }\n',
          '/w/p/x.js': 'exports.x = 1\n',
          '/w/node_modules/selfpkg/package.json': '{ "name": "selfpkg", "exports": { "./x": { "types": "./x.d.ts" } } }\n',
          '/w/node_modules/selfpkg/x.d.ts': 'export declare const x: number\n',
        },
        { strict: true, module: 199, moduleResolution: 99 },
        // Made in the order `getSourceFiles()` lists them (by folder), which the host sends
        // (finding 5794).
        ['/w/p/src/main.mts', '/w/p/zz/main.ts'],
      ),
    }
  },

  /**
   * `noUnusedExports()` over a project built by hand follows a name re-exported from a package's
   * declaration file (finding 5764), credits a member read through `import x = require()` (finding
   * 5766) and reads through a module an object, a function or an imported alias keeps (finding
   * 5778), as stock does.
   */
  'a-project-built-by-hand-follows-unused-exports-through-packages-and-holders': ({ ts, Project }) => {
    const exports = (names) => names.map((n) => `export function ${n}(): number { return 1 }\n`).join('')
    const files = {
      '/w/src/main.ts': "export type { a as E } from 'pk'\nexport { a as V } from 'pk'\nexport { w as W } from 'pk'\nimport r = require('./x')\nexport const v = r.a\n",
      '/w/src/user.ts': "import { w } from 'pk'\nexport const u = w\n",
      '/w/src/x.ts': 'export const a = 1\nexport const b = 2\n',
      '/w/src/a.ts': exports(['viaObjectProp', 'viaReturned', 'viaAlias', 'notNamed']),
      '/w/src/types.ts': "export type Exported = typeof import('./a')\n",
      '/w/src/c.ts': "import type { Exported } from './types'\nexport function exported(m: Exported): number { return m.viaAlias() }\n",
      '/w/src/b.ts': "export async function run(): Promise<number> {\n  const mods = { a: await import('./a') }\n  const lazy = () => import('./a')\n  return mods.a.viaObjectProp() + (await lazy()).viaReturned()\n}\n",
      '/w/node_modules/pk/package.json': '{ "name": "pk", "types": "./i.d.ts" }\n',
      '/w/node_modules/pk/i.d.ts': 'export declare const a: number\nexport declare const w: number\n',
    }
    const p = new Project({ useInMemoryFileSystem: true, compilerOptions: { strict: true, module: 99, moduleResolution: 100 } })
    for (const [file, text] of Object.entries(files)) p.createSourceFile(file, text)
    p.saveSync()
    const held = { tsConfigPath: '/w/tsconfig.json', _project: p, getSourceFiles: () => p.getSourceFiles().filter((f) => f.getFilePath().startsWith('/w/src/')) }
    return answered(() => [...ts.modules(held).should().satisfy(ts.noUnusedExports()).violations()].map((v) => ({ file: v.file, line: v.line, message: v.message })))
  },

  /**
   * A project built by hand with `allowJs` reads a JavaScript file's JSDoc import types as its
   * imports, where TypeScript attaches the comment (finding 5777), and credits what they name.
   */
  'a-project-built-by-hand-reads-a-javascript-file-s-jsdoc-imports': ({ ts, Project }) => {
    const files = {
      '/w/src/main.js': "/** @param {import('../lib/t').T} x */\nexport function main(x) { return x }\nexport function f() { /** @type {import('../lib/inner').I} */ }\n/** @import { U } from '../lib/u' */\n",
      '/w/lib/t.ts': 'export type T = number\nexport const t = 1\n',
      '/w/lib/u.ts': 'export type U = number\nexport const u = 1\n',
      '/w/lib/inner.ts': 'export type I = number\n',
    }
    const p = new Project({ useInMemoryFileSystem: true, compilerOptions: { strict: true, module: 99, moduleResolution: 100, allowJs: true } })
    for (const [file, text] of Object.entries(files)) p.createSourceFile(file, text)
    p.saveSync()
    const held = { tsConfigPath: '/w/tsconfig.json', _project: p, getSourceFiles: () => p.getSourceFiles() }
    const shape = (vs) => [...vs].map((v) => ({ file: v.file, line: v.line, message: v.message }))
    return {
      targets: answered(() => shape(ts.modules(held).should().notImportFrom('/w/lib/**').violations())),
      unused: answered(() => shape(ts.modules(held).should().satisfy(ts.noUnusedExports()).violations())),
    }
  },

  /**
   * A project built by hand whose options imply `classic` module resolution (finding 5683): a name
   * is only ever a file, beside the importer or in an ancestor folder, never a folder's index.
   */
  'a-project-built-by-hand-resolves-imports-as-classic-does': ({ ts, Project }) => {
    const files = {
      '/w/src/main.ts': "import { s } from '../lib/s'\nimport { t } from '../lib/t'\nimport { near } from 'near'\nimport { far } from 'far'\nexport const all = [s, t, near, far]\n",
      '/w/src/near.ts': 'export const near = 1\nexport const nearOnly = 1\n',
      '/w/far.ts': 'export const far = 1\nexport const farOnly = 1\n',
      '/w/lib/s/index.ts': 'export const s = 1\nexport const sOnly = 1\n',
      '/w/lib/t.ts': 'export const t = 1\nexport const tOnly = 1\n',
    }
    const held = (compilerOptions, selected) => {
      const p = new Project({ useInMemoryFileSystem: true, compilerOptions })
      for (const [file, text] of Object.entries(files)) p.createSourceFile(file, text)
      const pick = () => p.getSourceFiles().filter((f) => selected(f.getFilePath()))
      return { tsConfigPath: '/w/tsconfig.json', _project: p, getSourceFiles: pick }
    }
    const shape = (vs) => [...vs].map((v) => ({ element: v.element, file: v.file, line: v.line, message: v.message }))
    const both = (compilerOptions) => ({
      targets: answered(() => shape(ts.modules(held(compilerOptions, (f) => f === '/w/src/main.ts')).should().notImportFrom('/w/**').violations())),
      unused: answered(() => shape(ts.modules(held(compilerOptions, () => true)).should().satisfy(ts.noUnusedExports()).violations())),
    })
    // ModuleKind: ESNext 99, CommonJS 1; ModuleResolutionKind: Classic 1; ScriptTarget: ES2020 7.
    return {
      esnext: both({ strict: true, module: 99 }),
      target: both({ strict: true, target: 7 }),
      written: both({ strict: true, module: 1, moduleResolution: 1 }),
      node10: both({ strict: true, module: 1 }),
    }
  },

  /**
   * The model adapters a caller calls on a node of its own (finding 5630): `fromFunctionDeclaration`,
   * `fromFunctionInitializerDeclaration`, `fromMethodDeclaration`, `fromCallExpression`,
   * `fromJsxElement`, `fromJsxSelfClosingElement`, and the callbacks `extractCallbacks` wraps, each
   * member asked, over every node of its kind of a project built by hand (a `.ts`, a `.tsx` and a
   * `.js` file with JSX).
   */
  'model-adapters-over-a-callers-nodes': async ({ ts, load, Project }) => {
    const jsxModel = await load('models/arch-jsx-element.js')
    const { extractCallbacks } = await load('helpers/callback-extractor.js')
    const project = new Project({ useInMemoryFileSystem: true, compilerOptions: { jsx: 1, strict: true, allowJs: true, experimentalDecorators: true } })
    const forms = project.createSourceFile(
      '/src/forms.ts',
      [
        'declare const dec: any, app: any, router: any, obj: any, g: any',
        'export function top(): void {}',
        'export default function (): void {}',
        'async function listed(): Promise<void> { function inner(): void {} }',
        'export { listed }',
        'export function over(a: string): void',
        'export function over(a: unknown): void {}',
        'declare function declared(): void',
        'namespace Space { export function inSpace(): void {} function hidden(): void {} }',
        'export const arrow = async (x: number) => x, plain = function named() {}',
        'const wrapped = ((y: string) => y) as (y: string) => string',
        'let notAFunction = 1',
        'export class Store {',
        '  @dec public async decorated(): Promise<void> {}',
        '  protected guarded(): void {}',
        '  private static hidden(): void {}',
        '  #own(): void {}',
        '  [Symbol.iterator](): void {}',
        "  'quoted-name'(): void {}",
        '  static Inner = class { innerMethod(): void {} }',
        '  get value(): number { return 1 }',
        '  set value(v: number) {}',
        '}',
        'class Listed { m(): void {} }',
        'export { Listed }',
        'export default class {}',
        'export const Expr = class { exprMethod(): void {} }',
        'const Paren = (class { parenMethod(): void {} })',
        'const holder = { async om(): Promise<void> {}, K: class { km(): void {} }, "str key": class { sm(): void {} }, [String(1)]: class { cm(): void {} }, get acc() { return 1 } }',
        'function outer(): void { class Local { localMethod(): void {} } }',
        "app.get('/x', async function handler() {}, (req: unknown) => req, { GET: async () => {}, 'a-b': { c() {} } })",
        "router.route.post(`/t`, 'x'.repeat(1))",
        "obj?.call('" + 'a'.repeat(90) + "', 2)",
        "g('📦" + 'b'.repeat(85) + "')",
        'void import("./x")',
        ';(g as any)(1)',
        "obj['k']()",
        'g()()',
        '',
      ].join('\n'),
    )
    const view = project.createSourceFile(
      '/src/view.tsx',
      ['declare const React: any', 'export const V = () => (', '  <div className="a" data-x={1} hidden {...{ id: 1 }}>', "    <Card title='t' on={() => 2} />", '    <motion.div k="v" />', '    <my-el />', '  </div>', ')', ''].join('\n'),
    )
    const script = project.createSourceFile('/src/script.js', ['export const S = () => <section id="s"><b /></section>', ''].join('\n'))
    const fn = (f) => ({ name: f.getName() ?? null, exported: f.isExported(), async: f.isAsync(), scope: f.getScope(), line: f.getStartLineNumber(), node: f.getNode().getKindName() })
    const each = (nodes, wrap) => nodes.map((n) => answered(() => fn(wrap(n))))
    const call = (c) => ({
      name: c.getName() ?? null,
      object: c.getObjectName() ?? null,
      method: c.getMethodName() ?? null,
      withArgument: [0, 1, 2, -1].map((i) => [c.getName({ withArgument: i }) ?? null, c.getName({ withArgument: i, elide: true }) ?? null]),
      arguments: c.getArguments().length,
      line: c.getStartLineNumber(),
    })
    const asked = ['className', 'data-x', 'hidden', 'title', 'on', 'k', 'id', 'nope']
    const jsx = (e) => ({ name: e.getName(), html: e.isHtmlElement(), component: e.isComponent(), attributes: e.getAttributeNames(), values: asked.map((a) => [a, e.hasAttribute(a), e.getAttribute(a) ?? null]), children: e.hasChildren(), line: e.getStartLineNumber() })
    const ofKind = (sf, kind) => sf.getDescendants().filter((d) => d.getKindName() === kind)
    return {
      functionDeclarations: each(ofKind(forms, 'FunctionDeclaration'), ts.fromFunctionDeclaration),
      initializers: each(ofKind(forms, 'VariableDeclaration'), ts.fromFunctionInitializerDeclaration),
      methods: each(ofKind(forms, 'MethodDeclaration'), ts.fromMethodDeclaration),
      calls: ofKind(forms, 'CallExpression').map((c) => answered(() => call(ts.fromCallExpression(c)))),
      jsx: [view, script].map((sf) => ({
        elements: ofKind(sf, 'JsxElement').map((e) => answered(() => jsx(jsxModel.fromJsxElement(e)))),
        selfClosing: ofKind(sf, 'JsxSelfClosingElement').map((e) => answered(() => jsx(jsxModel.fromJsxSelfClosingElement(e)))),
      })),
      callbacks: ofKind(forms, 'CallExpression').map((c) => answered(() => extractCallbacks(c).map((cb) => ({ argIndex: cb.argIndex, ...fn(cb.fn) })))),
    }
  },

  /**
   * A rule's calls and JSX elements as eess-ts's `ArchCall` and `ArchJsxElement` hand them to the
   * caller, `subjects()` and a predicate written by hand (finding 5630): each member asked.
   */
  'calls-and-jsx-elements-a-rule-hands-out': ({ ts, eess }) => {
    const calls = ts.project(path.join(eess, 'packages/ts/tests/fixtures/calls/tsconfig.json'))
    const jsxProject = ts.project(path.join(eess, 'packages/ts/tests/fixtures/jsx-on-disk/tsconfig.json'))
    const call = (c) => ({
      name: c.getName() ?? null,
      object: c.getObjectName() ?? null,
      method: c.getMethodName() ?? null,
      withArgument: [0, 1].map((i) => [c.getName({ withArgument: i }) ?? null, c.getName({ withArgument: i, elide: true }) ?? null]),
      file: path.basename(c.getSourceFile().getFilePath()),
      line: c.getStartLineNumber(),
    })
    const jsx = (e) => ({ name: e.getName(), html: e.isHtmlElement(), attributes: e.getAttributeNames(), values: e.getAttributeNames().map((a) => [a, e.getAttribute(a) ?? null]), children: e.hasChildren(), line: e.getStartLineNumber() })
    // Each element the predicate was asked of, once: how many times stock asks it is finding 5664's.
    const seen = []
    const seenJsx = []
    const once = (list, v) => {
      if (!list.some((x) => JSON.stringify(x) === JSON.stringify(v))) list.push(v)
    }
    return {
      subjects: answered(() => ts.calls(calls).subjects().map(call)),
      jsxSubjects: answered(() => ts.jsxElements(jsxProject).subjects().map(jsx)),
      predicate: answered(() => {
        const v = ts.calls(calls).that().satisfy(ts.definePredicate('asked by hand', (c) => (once(seen, call(c)), (c.getMethodName() ?? '').length > 3))).should().notExist().violations()
        return { violations: [...v].map((x) => [x.element, x.line]), seen }
      }),
      jsxPredicate: answered(() => {
        const v = ts.jsxElements(jsxProject).that().satisfy(ts.definePredicate('asked by hand', (e) => (once(seenJsx, jsx(e)), e.isHtmlElement()))).should().notExist().violations()
        return { violations: [...v].map((x) => [x.element, x.line]), seen: seenJsx }
      }),
    }
  },

  /**
   * `rule.globs()` of a spread copy of a token with its own `originLabel`, and of the same copy
   * without one: each site named by the label, as stock's `declaredGlobsOf` names it (finding 5645).
   */
  'globs-of-a-spread-copy-with-its-origin-label': ({ ts, eess }) => {
    const rule = (labelled) =>
      ts
        .modules(poc(ts, eess))
        .that()
        .satisfy({ ...ts.or(ts.resideInFile('**/native-*.ts'), ts.resideInFolder('**/presets/**')), ...(labelled ? { originLabel: 'spread' } : {}) })
        .should()
        .notExist()
    return { labelled: answered(() => rule(true).globs()), unlabelled: answered(() => rule(false).globs()) }
  },

  /**
   * A schema rule with the `graphql` package not installed, and installed but broken: stock's own
   * error at `schema()` and `schemaFromSDL()`, thrown by `requireGraphQL()` (finding 5631). Run in a
   * process of its own, the package's `graphql` loader replaced there (`setGraphQLLoaderForTests`),
   * so no other scenario's load of `graphql` is cached.
   */
  'schema-rules-without-graphql': ({ dir, eess }) => {
    const { spawnSync } = process.getBuiltinModule('node:child_process')
    const { pathToFileURL } = process.getBuiltinModule('node:url')
    const at = (rel) => JSON.stringify(pathToFileURL(path.join(dir, 'dist', rel)).href)
    const fixture = JSON.stringify(path.join(eess, 'packages/ts/tests/fixtures/graphql'))
    const child = [
      `const { setGraphQLLoaderForTests } = await import(${at('graphql/schema-loader.js')})`,
      `const gql = await import(${at('graphql/index.js')})`,
      `const ts = await import(${at('index.js')})`,
      'const asked = (fn) => { try { fn(); return { threw: null } } catch (e) { return { threw: { name: e?.name, message: e?.message, cause: e?.cause?.message ?? null } } } }',
      'const all = () => ({',
      "  sdl: asked(() => gql.schemaFromSDL('type Query { hello: String }')),",
      "  sdlUnread: asked(() => gql.schemaFromSDL('type Query {')),",
      `  files: asked(() => gql.schema(ts.project(${fixture} + '/tsconfig.json'), 'schema/*.graphql')),`,
      `  root: asked(() => gql.schema(${fixture}, '**/*.graphql')),`,
      `  noFiles: asked(() => gql.schema(${fixture}, 'nowhere/*.graphql')),`,
      "  loaded: asked(() => gql.loadSchemaFromSDL('type Query { hello: String }')),",
      '})',
      "setGraphQLLoaderForTests(() => { throw Object.assign(new Error(\"Cannot find module 'graphql'\"), { code: 'MODULE_NOT_FOUND' }) })",
      'const missing = all()',
      "setGraphQLLoaderForTests(() => { throw new Error('graphql/index.js: a broken install') })",
      'const broken = all()',
      'process.stdout.write(JSON.stringify({ missing, broken }))',
    ].join('\n')
    const ran = spawnSync(process.execPath, ['--input-type=module', '-e', child], { encoding: 'utf8' })
    return { status: ran.status, answer: ran.stdout === '' ? null : JSON.parse(ran.stdout), stderr: ran.stderr }
  },

  /**
   * `noUnusedExports()` over a project built by hand credits a member of a module's namespace read
   * by a destructuring (an exported one used where its member is declared), by a key written as a
   * literal, and through `import M = s.N` and `import Q = r` (finding 5791), as stock does.
   */
  'a-project-built-by-hand-credits-namespace-members-by-pattern-key-and-alias': ({ ts, Project }) => {
    const called = (n) => `export const ${n} = Number('${n}')\n`
    const files = {
      '/w/src/x.ts': ['a', 'b', 'c', 'd', 'e', 'h', 'k'].map(called).join(''),
      '/w/src/y.ts': "export * as N from './x'\n",
      '/w/src/main.ts': "import * as r from './x'\nexport const { c, d: dd } = r\nexport const t = r[`e`]\nimport s = require('./y')\nimport M = s.N\nexport const v = M.h\nimport Q = r\nexport const q = Q.k\n",
    }
    const p = new Project({ useInMemoryFileSystem: true, compilerOptions: { strict: true, module: 99, moduleResolution: 100 } })
    for (const [file, text] of Object.entries(files)) p.createSourceFile(file, text)
    p.saveSync()
    const held = { tsConfigPath: '/w/tsconfig.json', _project: p, getSourceFiles: () => p.getSourceFiles() }
    return answered(() => [...ts.modules(held).should().satisfy(ts.noUnusedExports()).violations()].map((v) => ({ file: v.file, line: v.line, message: v.message })))
  },

  /**
   * In a project built by hand an import of a file TypeScript reads as no module (a script) names
   * no file, by a relative name and by its package's own name, as stock's edge names none (finding
   * 5790); a module names its file.
   */
  'a-project-built-by-hand-names-no-file-for-an-import-of-a-script': ({ ts, Project }) => {
    const files = {
      '/w/p/package.json': '{ "name": "selfpkg", "exports": { "./s": "./lib/s.js" } }\n',
      '/w/p/lib/rel.d.ts': 'declare const rel: number\n',
      '/w/p/lib/rels.ts': 'const rels = 1\n',
      '/w/p/lib/s.ts': 'const s = 1\n',
      '/w/p/lib/mod.ts': 'export const mod = 1\n',
      '/w/p/lib/meta.ts': 'const u = import.meta.url\n',
      '/w/p/src/main.ts': "import '../lib/rel'\nimport '../lib/rels'\nimport 'selfpkg/s'\nimport '../lib/mod'\nimport '../lib/meta'\nexport const a = [import('../lib/rels.js'), import('selfpkg/s')]\n",
    }
    const p = new Project({ useInMemoryFileSystem: true, compilerOptions: { strict: true, module: 199, moduleResolution: 99 } })
    for (const [file, text] of Object.entries(files)) p.createSourceFile(file, text)
    p.saveSync()
    const held = { tsConfigPath: '/w/p/tsconfig.json', _project: p, getSourceFiles: () => p.getSourceFiles().filter((f) => f.getFilePath() === '/w/p/src/main.ts') }
    return answered(() => [...ts.modules(held).should().notImportFrom('/w/**').violations()].map((v) => ({ file: v.file, line: v.line, message: v.message })))
  },

  /**
   * `noUnusedExports()` over a project built by hand judges an export of a whole module by the
   * references at the module's first token, and a module that is `export =` of a namespace exports
   * its members, credited by a member read and not by an import of the name (finding 5792).
   */
  'a-project-built-by-hand-judges-an-export-of-a-whole-module-as-stock-does': ({ ts, Project }) => {
    const files = {
      '/w/src/x.ts': 'export const a = 1\n',
      '/w/src/w.ts': 'export function w() { return 1 }\n',
      '/w/src/k.ts': 'const k = 1\nexport { k }\n',
      '/w/src/y.ts': 'declare namespace m {\n  const q: number\n  const r: number\n}\nexport = m\n',
      '/w/src/main.ts': "import * as ns from './x'\nexport { ns }\nexport * as N from './w'\nexport * as K from './k'\nexport { q } from './y'\n",
      '/w/src/user.ts': "import { a } from './x'\nimport { w } from './w'\nimport { q } from './y'\nimport m = require('./y')\nexport const u = [a, w, q, m.r]\n",
    }
    const p = new Project({ useInMemoryFileSystem: true, compilerOptions: { strict: true, module: 99, moduleResolution: 100 } })
    for (const [file, text] of Object.entries(files)) p.createSourceFile(file, text)
    p.saveSync()
    const held = { tsConfigPath: '/w/tsconfig.json', _project: p, getSourceFiles: () => p.getSourceFiles() }
    return answered(() => [...ts.modules(held).should().satisfy(ts.noUnusedExports()).violations()].map((v) => ({ file: v.file, line: v.line, message: v.message })))
  },

  /**
   * A project built by hand with `allowJs` reads a JavaScript module's JSDoc `@typedef` and
   * `@callback` as exports, and a JSDoc import type's `resolution-mode` (finding 5793).
   */
  'a-project-built-by-hand-reads-a-javascript-module-s-typedefs': ({ ts, Project }) => {
    const files = {
      '/w/src/main.js': "/** @typedef {number} Used */\n/**\n * @callback Cb\n * @param {number} x\n */\nexport const d = 1\n/** @typedef {string} Late */\nexport function f() { /** @typedef {number} Inner */ return 1 }\n/** @type {import('pexp', { with: { 'resolution-mode': 'import' } }).E} */\nexport const e = 1\n",
      '/w/src/user.ts': "import type { Used } from './main.js'\nexport type X = Used\n",
      '/w/src/script.js': '/** @typedef {number} ST */\nconst s = 1\n',
      '/w/node_modules/pexp/package.json': '{ "name": "pexp", "exports": { ".": { "import": { "types": "./esm.d.ts" }, "require": { "types": "./cjs.d.ts" } } } }\n',
      '/w/node_modules/pexp/esm.d.ts': 'export type E = number\n',
      '/w/node_modules/pexp/cjs.d.ts': 'export type C = number\n',
    }
    const p = new Project({ useInMemoryFileSystem: true, compilerOptions: { strict: true, module: 199, moduleResolution: 99, allowJs: true } })
    for (const [file, text] of Object.entries(files)) p.createSourceFile(file, text)
    p.saveSync()
    const held = { tsConfigPath: '/w/tsconfig.json', _project: p, getSourceFiles: () => p.getSourceFiles().filter((f) => f.getFilePath().startsWith('/w/src/')) }
    const shape = (vs) => [...vs].map((v) => ({ file: v.file, line: v.line, message: v.message }))
    return {
      unused: answered(() => shape(ts.modules(held).should().satisfy(ts.noUnusedExports()).violations())),
      targets: answered(() => shape(ts.modules(held).should().notImportFrom('/w/node_modules/pexp/esm.d.ts').violations())),
    }
  },

  /**
   * A project built by hand is resolved in the order its ts-morph project made its files, which are
   * its program's roots, not the order `getSourceFiles()` lists them (by folder), and the program
   * resolves a package's declaration file's imports in that order too (finding 5794). `made`:
   * `zz/main.ts`, made first, resolves `selfpkg/x` to nothing and keeps that for `/p` and up, though
   * `src/main.mts` comes first by folder. `package`: `dep`'s `typeof import('selfpkg/x', { with: {
   * 'resolution-mode': 'import' } })`, reached from `src/a.ts`, made first, does the same for
   * `esm/main.ts`.
   */
  'a-project-built-by-hand-resolves-in-the-order-it-made-its-files': ({ ts, Project }) => {
    const own = {
      '/p/package.json': '{ "name": "selfpkg", "exports": { "./x": { "import": "./lib/x-esm.js", "require": "./lib/x-cjs.js" } } }\n',
      '/p/lib/x-esm.ts': 'export const xesm = 1\n',
      '/p/lib/x-cjs.ts': 'export const xcjs = 1\n',
    }
    const made = {
      '/p/zz/main.ts': "export const a = import('selfpkg/x')\n",
      '/p/zz/package.json': '{ "type": "module" }\n',
      '/p/src/main.mts': "export const a = import('selfpkg/x')\n",
      ...own,
    }
    const pkg = {
      '/p/src/a.ts': "import { d } from 'dep'\nexport const a = d\n",
      '/p/src/main.mts': "export const a = import('selfpkg/x')\n",
      '/p/esm/main.ts': "export const a = import('selfpkg/x')\n",
      '/p/esm/package.json': '{ "type": "module" }\n',
      ...own,
      '/p/node_modules/dep/package.json': '{ "name": "dep", "types": "./index.d.ts" }\n',
      '/p/node_modules/dep/index.d.ts': "export declare const d: number\nexport type X = typeof import('selfpkg/x', { with: { 'resolution-mode': 'import' } })\n",
    }
    const targets = (files) => {
      const p = new Project({ useInMemoryFileSystem: true, compilerOptions: { strict: true, module: 199, moduleResolution: 99 } })
      for (const [file, text] of Object.entries(files)) p.createSourceFile(file, text)
      p.saveSync()
      const held = { tsConfigPath: '/p/tsconfig.json', _project: p, getSourceFiles: () => p.getSourceFiles().filter((f) => !f.getFilePath().includes('/node_modules/')) }
      return answered(() => [...ts.modules(held).should().notImportFrom('/p/lib/**').violations()].map((v) => ({ file: v.file, line: v.line, message: v.message })))
    }
    return { made: targets(made), package: targets(pkg) }
  },

  ...valueScenarios(),

  /**
   * What a caller reads off eess-ts's builders it built, as eess-ts's own code leaves it on them
   * (finding 5941): every own property of a builder of each kind, after the calls that set it
   * (`slices().matching()`'s `_discovery`, a condition's `description`, `tsconfig().requires()`'s
   * `_requirements`, a smell's `_folders`, an element rule's `_predicates`), the project written as
   * such, a ts-morph node by its kind. What the engine derives from the project (a slice's files, a
   * cross-layer rule's layers and pairs, a resolver's selection) is the next scenario's.
   */
  'builder-state-a-caller-reads': async ({ ts, load, eess }) => {
    const { schema, resolvers } = await load('graphql/index.js')
    const p = poc(ts, eess)
    const graphql = ts.project(path.join(eess, 'packages/ts/tests/fixtures/graphql/tsconfig.json'))
    return eachAnswered(builderKinds(ts, p, graphql, schema, resolvers), (b) => builderState(b(), [p, graphql], ENGINE_DERIVED))
  },

  /**
   * `describeRule()` of a rule of each kind that says its instruction itself (`.rule({ imperative })`):
   * the instruction `explain` gives an agent; natively the slice, smell, tsconfig and crossProject
   * builders dropped it for their reason (finding 5941).
   */
  'describeRule-of-each-kind-with-an-imperative': async ({ ts, eess }) => {
    const p = poc(ts, eess)
    const meta = { id: 'k/1', because: 'the reason', imperative: 'Never do the thing.' }
    return eachAnswered(
      {
        slices: () => ts.slices(p).assignedFrom({ a: 'src/bad-*.ts', b: 'src/base-*.ts' }).should().beFreeOfCycles().rule(meta),
        slicesNoId: () => ts.slices(p).matching('src/*/').should().beFreeOfCycles().rule({ because: 'r', imperative: 'Never cycle.' }),
        duplicateBodies: () => ts.smells.duplicateBodies(p).inFolder('src/**').rule(meta),
        inconsistentSiblings: () => ts.smells.inconsistentSiblings(p).forPattern(ts.call('console.log')).rule(meta),
        tsconfig: () => ts.tsconfig(p).requires({ strict: true }).rule(meta),
        crossProject: () => ts.crossProject(p).side('a', ts.classes(p), ts.byName).side('b', ['x']).should().beComplete().rule(meta),
        classes: () => ts.classes(p).should().notExist().rule(meta),
        slicesNoImperative: () => ts.slices(p).assignedFrom({ a: 'src/bad-*.ts' }).should().beFreeOfCycles().rule({ id: 'k/2', because: 'the reason' }),
      },
      (b) => b().describeRule(),
    )
  },

  /** What of a builder's own properties the engine derives from the project (finding 5950). */
  'builder-state-the-engine-derives': async ({ ts, load, eess }) => {
    const { schema, resolvers } = await load('graphql/index.js')
    const p = poc(ts, eess)
    const graphql = ts.project(path.join(eess, 'packages/ts/tests/fixtures/graphql/tsconfig.json'))
    return eachAnswered(builderKinds(ts, p, graphql, schema, resolvers), (b) => {
      const built = b()
      return Object.fromEntries(ENGINE_DERIVED.filter((k) => k in built).map((k) => [k, stateOf(built[k], [p, graphql])]))
    })
  },

  /**
   * One `expression()` matcher of each form, a string and a pattern, that two rules share: eess-ts
   * warns that a matcher is broad the first time that matcher object is asked, once in the
   * process, and writes a string's with its quotes (finding 5957).
   */
  'a-broad-matcher-of-each-form-that-two-rules-share': ({ ts, eess }) => {
    const p = poc(ts, eess)
    const text = ts.expression('Order')
    const pattern = ts.expression(/Order/)
    const rule = (m) => ts.functions(p).that().haveNameMatching(/^parseFooOrder$/).should().notContain(m)
    return answered(() => [text, pattern, text, pattern].map((m) => rule(m).violations().length))
  },

  /**
   * The colour of a check's report when the environment changes after the package loaded: stock
   * reads `FORCE_COLOR` and `NO_COLOR` once, when its `ansi.ts` loads, so a change after, before
   * the first check or between two, changes nothing (finding 5958). Each run in a process of its
   * own, started with the environment it names, so its first check is its first request.
   */
  'the-colour-of-a-check-when-the-environment-changes-after-the-package-loaded': ({ dir, eess }) => {
    const { spawnSync } = process.getBuiltinModule('node:child_process')
    const { pathToFileURL } = process.getBuiltinModule('node:url')
    const tsconfig = JSON.stringify(path.join(eess, 'packages/ts/tests/fixtures/poc/tsconfig.json'))
    const child = [
      `const ts = await import(${JSON.stringify(pathToFileURL(path.join(dir, 'dist', 'index.js')).href)})`,
      `const p = ts.project(${tsconfig})`,
      'const out = []',
      'for (const step of JSON.parse(process.argv[1])) {',
      '  for (const [name, value] of Object.entries(step)) {',
      '    if (value === null) delete process.env[name]',
      '    else process.env[name] = value',
      '  }',
      '  const written = []',
      '  const write = process.stderr.write',
      '  process.stderr.write = (chunk) => { written.push(String(chunk)); return true }',
      '  let threw = null',
      '  try { ts.functions(p).that().haveNameMatching(/^parseFooOrder$/).should().notExist().check() } catch (e) { threw = { name: e?.name, message: e?.message } }',
      '  finally { process.stderr.write = write }',
      '  out.push({ step, stderr: written.join(""), threw })',
      '}',
      'process.stdout.write(JSON.stringify(out))',
    ].join('\n')
    const run = (started, steps) => {
      const env = { ...process.env }
      for (const name of ['FORCE_COLOR', 'NO_COLOR', 'GITHUB_ACTIONS']) delete env[name]
      const ran = spawnSync(process.execPath, ['--input-type=module', '-e', child, JSON.stringify(steps)], { encoding: 'utf8', env: { ...env, ...started } })
      return { started, status: ran.status, answer: ran.stdout === '' ? null : JSON.parse(ran.stdout), stderr: ran.stderr }
    }
    return [
      run({}, [{ FORCE_COLOR: '1' }, { FORCE_COLOR: null }, { FORCE_COLOR: '1' }]),
      run({ FORCE_COLOR: '1' }, [{}, { NO_COLOR: '1' }, { FORCE_COLOR: null, NO_COLOR: null }]),
    ]
  },

  /**
   * Finding 5967: `check({ format: 'auto' })` and `warn({ format: 'auto' })` of a failing rule with
   * `GITHUB_ACTIONS=true`: stock's report reads any format but `json` and `github` as the terminal
   * report, on stderr; `auto` is resolved by `detectFormat()` only on the command lines.
   */
  'check-and-warn-format-auto-under-github-actions': ({ ts, eess }) =>
    underGithubActions(() =>
      ['check', 'warn'].map((t) => streamed(() => ts.functions(poc(ts, eess)).that().haveNameMatching(/^parseFooOrder$/).should().notExist()[t]({ format: 'auto' }))),
    ),

  /**
   * Finding 5967's last form: a preset's own `format: 'auto'` with `GITHUB_ACTIONS=true`, outside a
   * command line (no caller aggregates): stock's report writes the terminal report on stderr, in
   * the default mode and in `warn`.
   */
  'preset-format-auto-under-github-actions': async ({ ts, load, eess }) => {
    const { recommended } = await load('presets/index.js')
    return underGithubActions(() =>
      [{ format: 'auto' }, { format: 'auto', report: 'warn' }].map((o) => streamed(() => recommended(poc(ts, eess), o).length)),
    )
  },

  /**
   * `checkAll()`'s end of a run (finding 5956, D2): the gate, one option one finding, the baseline
   * and the diff a caller wrote, the report in each format and what a caller that aggregates leaves
   * to its own report (the errors, which ride the throw). Each answer: what was written on stdout
   * and stderr, and what was thrown with its findings.
   */
  'checkAll-end-of-a-run': async ({ ts, core, load }) => {
    const { withCallerAggregating } = await load('core/execute-rule.js')
    const v = (file, severity, extra = {}) => ({ rule: 'r', element: 'E', file, line: 2, message: `in ${file}`, ...(severity ? { severity } : {}), ...extra })
    const option = { rule: 'preset option', ruleId: 'preset/recommended/no-such-option', element: 'recommended', file: 'src/p.ts', line: 1, message: 'no such option', bypassFilters: true }
    const rule = (...found) => ({ violations: () => core.collectResult(found, { examined: 1 }) })
    const mixed = () => [rule(v('src/a.ts', 'error')), rule(v('src/b.ts', 'warn'), v('src/c.ts'))]
    const thrown = (fn) =>
      streamed(() => {
        try {
          fn()
          return null
        } catch (e) {
          return { name: e?.name, message: e?.message, violations: e?.violations?.map((x) => [x.ruleId ?? x.rule, x.message, x.file, x.line, x.severity ?? null]) }
        }
      })
    const known = { filterNew: (vs) => [{ ...option, ruleId: 'baseline/stale', message: 'stale' }, ...vs.filter((x) => x.file !== 'src/a.ts')] }
    const changed = (keep) => ({ filterToChanged: (vs) => vs.filter((x) => keep.includes(x.file)), size: keep.length, baseBranch: 'main' })
    const out = {}
    for (const format of [undefined, 'terminal', 'json', 'github', 'auto']) out[`mixed-${format}`] = thrown(() => ts.checkAll(mixed(), { format }))
    out['clean-json'] = thrown(() => ts.checkAll([rule()], { format: 'json' }))
    out['clean-terminal'] = thrown(() => ts.checkAll([rule()]))
    out['an-option-fanned-out'] = thrown(() => ts.checkAll([rule(option), rule({ ...option }), rule(v('src/d.ts', 'warn'))]))
    out['a-dead-member'] = thrown(() => ts.checkAll([rule(v('src/a.ts')), { violations: () => core.collectResult([], { examined: 0 }) }], { format: 'json' }))
    out['baseline-written-by-hand'] = thrown(() => ts.checkAll(mixed(), { baseline: known }))
    out['diff-written-by-hand-json'] = thrown(() => ts.checkAll(mixed(), { diff: changed(['src/b.ts']), format: 'json' }))
    out['diff-written-by-hand-github'] = thrown(() => ts.checkAll(mixed(), { diff: changed(['src/a.ts', 'src/c.ts']), format: 'github' }))
    for (const format of ['terminal', 'json']) {
      out[`aggregated-mixed-${format}`] = await withCallerAggregating(async () => thrown(() => ts.checkAll(mixed(), { format })))
      out[`aggregated-clean-${format}`] = await withCallerAggregating(async () => thrown(() => ts.checkAll([rule()], { format })))
    }
    return out
  },
  /**
   * The end of each command line's run other than `check`'s report (finding 5988): `check --fix`
   * dry and applied, `baseline`, `doctor` and `explain` in each format, over rule files of every
   * shape a command tells apart: findings with fixes (identical, overlapping, none), a receipt with
   * no evidence, a rule file that exports no rules, one whose load throws an `Error`, an
   * `ArchConfigError` (with and without a cause), an `ArchRuleError` (a terminal run at import), a
   * value that is no `Error`, a test runner imported (dynamically, and type-only), a builder whose
   * `violations()` throws; and `check` itself over the same load failures with a baseline and
   * `--changed`; and eess-mermaid's `explain` in both its formats. Each run's value, stdout, stderr,
   * what it threw and the exit code it set, and each file a run writes. The scratch folder is
   * written `<TMP>`, `generatedAt` `<T>`, the summary line's time `<time>`.
   */
  'cli-commands-end-of-a-run': async ({ ts, core, load, dir }) => {
    const fs = await import('node:fs')
    const { pathToFileURL } = await import('node:url')
    const { tmpdir } = await import('node:os')
    const base = fs.realpathSync(fs.mkdtempSync(path.join(tmpdir(), 'eess-host-cli-')))
    const { runCheck } = await load('cli/commands/check.js')
    const { runBaseline } = await load('cli/commands/baseline.js')
    const { runDoctor } = await load('cli/commands/doctor.js')
    const { runExplain } = await load('cli/commands/explain.js')
    const mermaid = await import(pathToFileURL(path.join(dir, '..', 'mermaid', 'dist', 'cli', 'commands', 'explain.js')).href)
    const cwd = process.cwd()
    const write = (rel, text) => {
      fs.mkdirSync(path.dirname(path.join(base, rel)), { recursive: true })
      fs.writeFileSync(path.join(base, rel), text)
    }
    write('tsconfig.json', JSON.stringify({ compilerOptions: { strict: true }, include: ['src'] }))
    write('src/a.ts', "import { b } from './b'\nexport function a() {\n  console.log(b)\n}\n")
    write('src/b.ts', '// eess-exclude no-such-rule: nothing declares it\nexport const b = 1\n')
    const p = ts.project(path.join(base, 'tsconfig.json'))
    const made = (globalThis.__eessCliCase = {})
    let n = 0
    /** A rule file whose default export is `make()`'s value, or whose load throws what it throws. */
    const ruleFile = (make, { ext = 'mjs', head = '' } = {}) => {
      const k = `r${String(++n)}`
      made[k] = make
      const rel = `rules/${k}.${ext}`
      write(rel, `${head}export default globalThis.__eessCliCase.${k}()\n`)
      return rel
    }
    const v = (file, extra = {}) => ({ rule: 'r', element: 'E', file, line: 2, message: `in ${file}\nsecond line`, ...extra })
    const rule = (...found) => ({ violations: () => core.collectResult(found, { examined: 1 }) })
    write('docs/a.md', 'hello world, hello moon\n')
    write('docs/b.md', 'one two three\n')
    const docA = path.join(base, 'docs/a.md')
    const docB = path.join(base, 'docs/b.md')
    const fix = (file, start, end, replacement, describe) => ({ file, start, end, replacement, describe })
    const fixable = () => [
      rule(
        v('docs/a.md', { fix: fix(docA, 0, 5, 'HELLO', 'upper the first hello') }),
        v('docs/a.md', { fix: fix(docA, 0, 5, 'HELLO', 'upper the first hello') }),
        v('docs/a.md', { fix: fix(docA, 13, 18, 'HELLO', 'upper the second hello') }),
        v('docs/a.md', { fix: fix(docA, 15, 20, 'X', 'overlaps the second hello') }),
        v('docs/b.md', { fix: fix(docB, 4, 7, 'TWO', 'upper two') }),
        v('src/a.ts', { line: 3 }),
      ),
      rule(v('', { rule: 'about the rule', bypassFilters: true, ruleId: 'preset/x/option' })),
    ]
    const error = (make) => () => {
      throw make()
    }
    const files = {
      fixable: ruleFile(fixable),
      clean: ruleFile(() => [rule()]),
      bare: ruleFile(() => [{ violations: () => [v('src/a.ts')] }, rule(v('src/b.ts'))]),
      empty: ruleFile(() => []),
      error: ruleFile(error(() => new Error('boom'))),
      errorDot: ruleFile(error(() => new Error('it failed.  \n'))),
      config: ruleFile(error(() => new core.ArchConfigError('modules()', 'needs a project'))),
      configCause: ruleFile(error(() => new core.ArchConfigError('side()', 'wrong sides', { cause: new Error('two expected') }))),
      configCauseInside: ruleFile(error(() => new core.ArchConfigError('side()', 'wrong sides: two expected', { cause: new Error('two expected') }))),
      ruleError: ruleFile(error(() => new core.ArchRuleError([v('src/a.ts'), v('', { bypassFilters: true })], 'at import'))),
      ruleErrorQuiet: ruleFile(error(() => new core.ArchRuleError([v('', { bypassFilters: true })]))),
      value: ruleFile(error(() => 'a plain string')),
      object: ruleFile(error(() => ({ toString: () => 'an object' }))),
      runner: ruleFile(() => [], { head: "await import('vitest')\n" }),
      typeOnly: ruleFile(error(() => new Error('typed')), { ext: 'ts', head: "import type { TestAPI } from 'vitest'\nexport type T = TestAPI\n" }),
      throwing: ruleFile(() => [rule(v('src/a.ts')), { violations: () => { throw new Error('collect failed') } }, { violations: () => { throw new core.ArchConfigError('x()', 'bad x') } }]),
      terminal: ruleFile(() => {
        ts.calls(p).that().onObject('console').withMethod('log').should().notExist().rule({ id: 'host/no-log' }).check()
        return []
      }),
      warned: ruleFile(() => {
        ts.calls(p).that().onObject('console').withMethod('log').should().notExist().rule({ id: 'host/no-log' }).warn()
        throw new core.ArchRuleError([v('src/a.ts')])
      }),
      healthy: ruleFile(() => [ts.modules(p).that().resideInFolder('**/src/**').should().notImportFrom('**/nothing/**').rule({ id: 'host/healthy', because: 'b', suggestion: 's', imperative: 'Keep it.' })]),
      dead: ruleFile(() => [ts.modules(p).that().resideInFolder('**/nope/**').should().notImportFrom('**/x/**').rule({ id: 'host/dead' }), ts.classes(p).should().notExist()]),
      described: ruleFile(() => [
        { violations: () => core.collectResult([], { examined: 1 }), describeRule: () => ({ rule: 'first', id: 'écrire/a', imperative: 'Do the first.' }) },
        { violations: () => core.collectResult([], { examined: 1 }), describeRule: () => ({ rule: '', id: null, because: 'why', suggestion: 'how' }) },
        { violations: () => core.collectResult([], { examined: 1 }), describeRule: () => ({ rule: 'third', id: '𐐨x/b', docs: 'd' }) },
        { violations: () => core.collectResult([], { examined: 1 }), describeRule: () => ({ rule: 'fourth', id: 'écrire/c', imperative: 'Do the first.' }) },
        { violations: () => core.collectResult([], { examined: 1 }), describeRule: () => ({ rule: 'fifth', id: '', extra: [1, 2.5, { k: true }] }) },
        { violations: () => core.collectResult([], { examined: 1 }) },
      ]),
      many: ruleFile(() => [rule(...Array.from({ length: 260 }, (_, i) => v(`src/m${String(i)}.ts`)))]),
    }
    const tmp = (s) => (typeof s === 'string' ? s.split(base).join('<TMP>') : s)
    const read = (rel) => (fs.existsSync(path.join(base, rel)) ? tmp(fs.readFileSync(path.join(base, rel), 'utf8')).replace(/"generatedAt": "[^"]*"/g, '"generatedAt": "<T>"') : null)
    /** `fn()`'s value, its writes, what it threw and the exit code it set, as data. */
    const ran = async (fn) => {
      const out = []
      const err = []
      const [ow, ew] = [process.stdout.write, process.stderr.write]
      process.stdout.write = (c) => (out.push(String(c)), true)
      process.stderr.write = (c) => (err.push(String(c)), true)
      process.exitCode = undefined
      let value
      let threw
      try {
        value = await fn()
      } catch (e) {
        threw = { name: e?.name, message: tmp(e?.message), code: e?.code }
      } finally {
        process.stdout.write = ow
        process.stderr.write = ew
      }
      const exitCode = process.exitCode
      process.exitCode = undefined
      const blank = (s) =>
        tmp(s)
          .replace(/"generatedAt": "[^"]*"/g, '"generatedAt": "<T>"')
          .replace(/( · (?:0 failing|\d+ violations?)(?: · \d+ warnings?)?) \((?:\d+ms|\d+\.\d\ds)\)\n/g, '$1 (<time>)\n')
      return { value: value ?? null, threw: threw ?? null, exitCode: exitCode ?? null, stdout: blank(out.join('')), stderr: blank(err.join('')) }
    }
    const restore = () => {
      write('docs/a.md', 'hello world, hello moon\n')
      write('docs/b.md', 'one two three\n')
    }
    const out = {}
    const loadFailures = ['empty', 'error', 'errorDot', 'config', 'configCause', 'configCauseInside', 'ruleError', 'ruleErrorQuiet', 'value', 'object', 'throwing']
    process.chdir(base)
    try {
      const fixOf = (names, apply, format = 'terminal') => runCheck({ ruleFiles: names.map((k) => files[k]), changed: false, base: 'main', format, fix: true, apply, fresh: true })
      out['fix-dry'] = await ran(() => fixOf(['fixable'], false))
      out['fix-dry-files'] = [read('docs/a.md'), read('docs/b.md')]
      out['fix-apply'] = await ran(() => fixOf(['fixable'], true))
      out['fix-apply-files'] = [read('docs/a.md'), read('docs/b.md')]
      restore()
      out['fix-clean'] = await ran(() => fixOf(['clean'], false, 'json'))
      out['fix-blocked'] = await ran(() => fixOf(['fixable', 'bare', ...loadFailures], true))
      out['fix-blocked-files'] = [read('docs/a.md'), read('docs/b.md')]
      restore()
      out['fix-many'] = await ran(() => fixOf(['many'], false))
      out['fix-unwritable'] = await ran(() => {
        fs.chmodSync(docB, 0o444)
        return fixOf(['fixable'], true)
      })
      fs.chmodSync(docB, 0o644)
      out['fix-unwritable-files'] = [read('docs/a.md'), read('docs/b.md')]
      restore()
      const baselineOf = (names, output) => runBaseline({ ruleFiles: names.map((k) => files[k]), output })
      out['baseline-written'] = await ran(() => baselineOf(['fixable', 'clean'], 'out/first.json'))
      out['baseline-written-file'] = read('out/first.json')
      out['baseline-again'] = await ran(() => baselineOf(['fixable', 'many'], 'out/first.json'))
      out['baseline-refused'] = await ran(() => baselineOf(['fixable', 'bare', ...loadFailures], 'out/refused.json'))
      out['baseline-refused-file'] = read('out/refused.json')
      fs.mkdirSync(path.join(base, 'out/dir.json'), { recursive: true })
      out['baseline-unwritable'] = await ran(() => baselineOf(['fixable'], 'out/dir.json'))
      fs.writeFileSync(path.join(base, 'out/known.json'), '{"generatedAt":"x","count":0,"violations":[]}')
      const checkOf = (names, extra = {}) => runCheck({ ruleFiles: names.map((k) => files[k]), changed: false, base: 'main', format: 'terminal', fresh: true, ...extra })
      out['check-load-failures'] = await ran(() => checkOf(['clean', ...loadFailures, 'runner', 'typeOnly']))
      out['check-load-failures-json'] = await ran(() => checkOf(['clean', ...loadFailures], { format: 'json' }))
      out['check-at-import-baseline'] = await ran(() => checkOf(['terminal', 'warned', 'ruleErrorQuiet'], { baseline: 'out/known.json' }))
      out['check-at-import-changed'] = await ran(() => checkOf(['terminal', 'warned', 'ruleError'], { changed: true, base: 'no-such-branch-w3b' }))
      out['check-at-import-both'] = await ran(() => checkOf(['warned'], { baseline: 'out/known.json', changed: true, base: 'no-such-branch-w3b' }))
      out['check-at-import-plain'] = await ran(() => checkOf(['terminal', 'warned']))
      const doctorOf = (names, format) => runDoctor({ ruleFiles: names.map((k) => files[k]), format })
      for (const format of ['terminal', 'json']) {
        out[`doctor-${format}`] = await ran(() => doctorOf(['healthy', 'dead', 'error', 'ruleError', 'runner', 'typeOnly'], format))
        out[`doctor-healthy-${format}`] = await ran(() => doctorOf(['healthy'], format))
        out[`doctor-failed-${format}`] = await ran(() => doctorOf(['error', 'healthy'], format))
        out[`doctor-only-failures-${format}`] = await ran(() => doctorOf(['error', 'config', 'value'], format))
        out[`doctor-empty-${format}`] = await ran(() => doctorOf(['empty'], format))
        out[`doctor-none-${format}`] = await ran(() => doctorOf([], format))
      }
      const explainOf = (names, args = {}) => runExplain({ ruleFiles: names.map((k) => files[k]), ...args })
      for (const args of [{}, { format: 'json' }, { format: 'markdown' }, { markdown: true }, { format: 'agent' }, { markdown: true, format: 'agent' }]) {
        const key = JSON.stringify(args)
        out[`explain-${key}`] = await ran(() => explainOf(['healthy', 'dead', 'described', 'clean'], args))
        out[`explain-empty-${key}`] = await ran(() => explainOf(['clean', 'empty'], args))
      }
      for (const markdown of [false, true]) {
        out[`mermaid-explain-${String(markdown)}`] = await ran(() => mermaid.runExplain({ ruleFiles: [files.described, files.clean], markdown }))
        out[`mermaid-explain-empty-${String(markdown)}`] = await ran(() => mermaid.runExplain({ ruleFiles: [files.clean], markdown }))
      }
      out['explain-failed'] = await ran(() => explainOf(['healthy', 'error'], { format: 'agent' }))
      out['explain-failed-value'] = await ran(() => explainOf(['value', 'healthy']))
    } finally {
      process.chdir(cwd)
      delete globalThis.__eessCliCase
      fs.rmSync(base, { recursive: true, force: true })
    }
    return out
  },

  /**
   * The selection a `selectionMemo` keeps per builder object (step 10a of finding 5956):
   * `duplicateBodies` and `inconsistentSiblings`, each over a project built by hand in memory,
   * asked, then the caller adds a file: the same builder asked again (`again`), a builder made
   * before the edit and first asked after it (`madeBefore`), and a builder made after it (`fresh`).
   */
  'frozen-selection-memo-builders-across-an-edit': async (pkg) => memoAcrossAnEdit(pkg, ['duplicateBodies', 'inconsistentSiblings']),

  /**
   * The same of `crossProject`, whose side is `classes(p)` (finding 6017): a `classes(p)` rule after
   * the edit is asked too (`classesAfter`).
   */
  'frozen-crossProject-side-across-an-edit': async (pkg) => memoAcrossAnEdit(pkg, ['crossProject']),

  /** The same of `resolvers(p, glob)` (finding 6018). */
  'frozen-resolvers-across-an-edit': async (pkg) => memoAcrossAnEdit(pkg, ['resolvers']),

  /**
   * `zeroSubjectsAdvice()` after the caller added a file to a project built by hand whose
   * populations a rule froze (step 10a of finding 5956): stock reads the project as it is now (the files it
   * loaded), of the rule asked before the edit and of one made after it.
   */
  'frozen-zeroSubjectsAdvice-after-an-edit': ({ ts, eess, Project }) => {
    const { inMemory, addFile } = frozenKit(eess, Project)
    const out = {}
    for (const kind of ['classes', 'functions', 'modules']) {
      const p = inMemory('poc')
      const rule = () => ts[kind](p).that().haveNameMatching(/^Nothing$/).should().notExist()
      const asked = rule()
      const before = answered(() => [asked.violations().examined ?? null, asked.zeroSubjectsAdvice()])
      addFile(p, 'poc/src/zed.ts', 'export class Zed {}\nexport function zed(): void {}\n')
      out[kind] = { before, after: answered(() => asked.zeroSubjectsAdvice()), fresh: answered(() => rule().zeroSubjectsAdvice()) }
    }
    return out
  },

  /**
   * One project built by hand, one kind's population frozen, then the caller adds a file and edits
   * another, and each kind is asked (step 10a of finding 5956): the frozen kind as collected, each kind first
   * asked after the edit as the project is now.
   */
  'frozen-one-kind-and-another-first-asked-after-an-edit': ({ ts, eess, Project }) => {
    const { inMemory, addFile, names } = frozenKit(eess, Project)
    const out = {}
    for (const frozen of ['classes', 'functions', 'modules', 'calls']) {
      const p = inMemory('poc')
      const before = answered(() => names(ts[frozen](p).subjects()))
      addFile(p, 'poc/src/zed.ts', 'export class Zed {}\nexport function zed(): void {\n  zed()\n}\n')
      const after = {}
      for (const kind of ['classes', 'functions', 'modules', 'calls']) after[kind] = answered(() => names(ts[kind](p).subjects()))
      out[frozen] = { before, after }
    }
    return out
  },

  /**
   * What a builder over a project built by hand says of itself off its declaration (`describeRule()`,
   * `globs()`, `assertsCardinality()`, `declaresEmpty()`), then the caller adds a file, then the same
   * kind's subjects (finding 6030): eess-ts collects no element for those facts, so its element cache
   * first collects the population after the edit.
   */
  'facts-off-the-declaration-freeze-no-population-before-an-edit': ({ ts, eess, Project }) => {
    const { inMemory, addFile, names } = frozenKit(eess, Project)
    const rules = {
      modules: (p) => ts.modules(p).should().notImportFrom('**/db/**').rule({ id: 'facts/modules' }),
      classes: (p) => ts.classes(p).should().haveNameMatching(/^[A-Z]/).rule({ id: 'facts/classes' }),
      functions: (p) => ts.functions(p).should().haveNameMatching(/^[a-z]/).rule({ id: 'facts/functions' }),
    }
    const out = {}
    for (const [kind, rule] of Object.entries(rules)) {
      for (const fact of ['describeRule', 'globs', 'assertsCardinality', 'declaresEmpty']) {
        const p = inMemory('poc')
        const said = answered(() => rule(p)[fact]())
        addFile(p, 'poc/src/zed.ts', 'export class Zed {}\nexport function zed(): void {}\n')
        out[`${kind} ${fact}`] = { said, after: answered(() => names(ts[kind](p).subjects())) }
      }
    }
    return out
  },

  /**
   * `types()` and `jsxElements()` populations of a project built by hand across an edit (finding
   * 6016): a file added (the population as collected) and an existing file edited, whose nodes the
   * caller's project forgets (ts-morph's error, as the `edited-*` rows of
   * `own-nodes-a-rule-over-a-project-built-by-hand-hands-out` have it for the other kinds).
   */
  'frozen-types-and-jsxElements-across-an-edit': ({ ts, eess, Project }) => {
    const { inMemory, addFile, jsx, shape, names } = frozenKit(eess, Project)
    const rules = {
      types: (p) => ts.types(p).that().haveNameMatching(/./).should().notExist(),
      jsxElements: (p) => ts.jsxElements(p).that().haveNameMatching(/./).should().notExist(),
    }
    const made = { types: () => inMemory('poc'), jsxElements: () => jsx() }
    const added = {
      types: (p) => addFile(p, 'poc/src/zed.ts', 'export interface Zed { id: string }\nexport type Zee = number\n'),
      jsxElements: (p) => p._project.createSourceFile('/x/src/zed.tsx', 'export function Zed() {\n  return <section id="z" />\n}\n'),
    }
    const out = {}
    for (const kind of ['types', 'jsxElements']) {
      const p = made[kind]()
      const first = answered(() => shape(rules[kind](p).violations()))
      added[kind](p)
      const afterAdd = answered(() => shape(rules[kind](p).violations()))
      const subjects = answered(() => names(ts[kind](p).subjects()))
      const q = made[kind]()
      answered(() => rules[kind](q).violations())
      const edited = q._project.getSourceFiles().find((f) => /\/(domain|page)\.tsx?$/.test(f.getFilePath()))
      edited.insertText(0, '// moved\n')
      out[kind] = { first, afterAdd, subjects, afterEdit: answered(() => shape(rules[kind](q).violations())) }
    }
    return out
  },

  /**
   * `within(calls(p)).functions()` asked first, then an edit that makes the caller's project forget
   * the nodes of a file, then `calls(p)` (finding 6016, finding 6012's form 5): which population
   * `calls(p)` reads, and whether it throws ts-morph's error; and the same with `calls(p)` asked
   * first.
   */
  'frozen-within-calls-then-an-edit-then-calls': ({ ts, eess, Project }) => {
    const { inMemory, shape } = frozenKit(eess, Project)
    const out = {}
    for (const order of ['within-first', 'calls-first']) {
      const p = inMemory('poc')
      const within = () => answered(() => shape(ts.within(ts.calls(p)).functions().should().notExist().violations()))
      const calls = () => answered(() => shape(ts.calls(p).should().notExist().violations()))
      const first = order === 'within-first' ? within() : calls()
      const sf = p._project.getSourceFiles().find((f) => f.getFilePath().endsWith('/routes.ts'))
      sf.insertText(0, '// moved\n')
      out[order] = { first, calls: calls(), within: within() }
    }
    return out
  },

  /**
   * eess-ts's own `tests/core/element-cache.test.ts` (step 10a of finding 5956): the same subjects asked twice,
   * elementwise; a fresh array each time; functions' populations by their collection options; a
   * `within()` population apart from `functions()`'; `modules()` asked twice; a population frozen
   * at first collection over a project built by hand, and `resetProjectCache()` the way out; a
   * `project()` after it a new object. Last of the scenarios: it resets eess-ts's caches.
   */
  'element-cache-behaviours': ({ ts, eess, Project }) => {
    const tsconfig = path.join(eess, 'packages/ts/tests/fixtures/calls/tsconfig.json')
    const load = () => {
      const t = new Project({ tsConfigFilePath: tsconfig })
      return { tsConfigPath: tsconfig, _project: t, getSourceFiles: () => t.getSourceFiles() }
    }
    const at = (c) => `${c.getName()}@${String(c.getSourceFile().getFilePath())}`
    const held = () => {
      const t = new Project({ useInMemoryFileSystem: true })
      t.createSourceFile('/one.ts', 'export class One {}')
      return { tsConfigPath: '/tsconfig.json', _project: t, getSourceFiles: () => t.getSourceFiles() }
    }
    const out = {}
    out.elementwise = answered(() => {
      const p = load()
      return [ts.calls(p).subjects(), ts.calls(p).subjects()].map((s) => s.map(at))
    })
    out.freshArray = answered(() => {
      const p = load()
      return [ts.calls(p).subjects() !== ts.calls(p).subjects(), ts.functions(p).subjects() !== ts.functions(p).subjects()]
    })
    out.options = answered(() => {
      const p = load()
      const narrow = ts.functions(p).subjects().length
      const wide = ts.functions(p, { includeObjectLiteralFunctions: true }).subjects().length
      const q = load()
      const wideFirst = ts.functions(q, { includeObjectLiteralFunctions: true }).subjects().length
      const narrowSecond = ts.functions(q).subjects().length
      const r = load()
      const withMethods = ts.functions(r, { includeMethods: true }).subjects().length
      const withBoth = ts.functions(r, { includeMethods: true, includeObjectLiteralFunctions: true }).subjects().length
      const reordered = ts.functions(r, { includeObjectLiteralFunctions: true, includeMethods: true }).subjects().length
      return { narrow, wide, wideFirst, narrowSecond, withMethods, withBoth, reordered }
    })
    out.within = answered(() => {
      const p = load()
      return { all: ts.functions(p).subjects().length, scoped: ts.within(ts.calls(p)).functions().subjects().length }
    })
    out.modulesTwice = answered(() => {
      const p = load()
      const names = (s) => s.map((m) => m.getFilePath())
      return [names(ts.modules(p).subjects()), names(ts.modules(p).subjects())]
    })
    out.frozen = answered(() => {
      const p = held()
      const first = ts.classes(p).subjects().map((c) => c.getName())
      p._project.createSourceFile('/two.ts', 'export class Two {}')
      return [first, ts.classes(p).subjects().map((c) => c.getName())]
    })
    out.reset = answered(() => {
      const p = held()
      const first = ts.classes(p).subjects().length
      p._project.createSourceFile('/two.ts', 'export class Two {}')
      ts.resetProjectCache()
      return [first, ts.classes(p).subjects().map((c) => c.getName())]
    })
    out.projectAfterReset = answered(() => {
      const first = ts.project(tsconfig)
      const before = ts.calls(first).subjects().length
      ts.resetProjectCache()
      const second = ts.project(tsconfig)
      return [second !== first, before, ts.calls(second).subjects().length]
    })
    return out
  },
}

/** The own properties of a builder the engine derives from the project: the next scenario's. */
const ENGINE_DERIVED = ['_slices', 'layers', 'pairs', 'selectionOf']

/** A builder of each kind of eess-ts, each a function so each answer builds its own. */
function builderKinds(ts, p, graphql, schema, resolvers) {
  const opts = { ignoreTypeImports: true }
  return {
    slicesMatching: () => ts.slices(p).matching('src/*/').should().beFreeOfCycles().rule({ id: 'a/b', because: 'c', suggestion: 'd' }).excluding('x', /y/),
    slicesAssignedFrom: () => ts.slices(p).assignedFrom({ a: 'src/bad-*.ts', b: 'src/base-*.ts' }).should().respectLayerOrder('a', 'b').andShould().notDependOn('b').andShould().beFreeOfCycles({ ignoreTypeImports: false }),
    slicesWithOptions: () => ts.slices(p).assignedFrom({ a: 'src/bad-*.ts' }).should().respectLayerOrder(['a', 'b'], opts).notDependOn(['b'], opts),
    slicesBare: () => ts.slices(p),
    tsconfig: () => ts.tsconfig(p).requires({ strict: true, noImplicitAny: true }).requires({ noUncheckedIndexedAccess: true }).excluding('strict').rule({ id: 't/1' }),
    tsconfigBare: () => ts.tsconfig(p),
    duplicateBodies: () => ts.smells.duplicateBodies(p).inFolder('src/**').inFolder('lib/**').minLines(7).ignoreTests().ignorePaths('a/**', 'b/**').groupByFolder().withMinSimilarity(0.9).minDistinctVocabulary(5),
    duplicateBodiesBare: () => ts.smells.duplicateBodies(p),
    inconsistentSiblings: () => ts.smells.inconsistentSiblings(p).inFolder('src/**').forPattern(ts.call('console.log')).minLines(3),
    crossLayer: () => ts.crossLayer(p).layer('a', 'src/bad-*.ts').layer('b', 'src/base-*.ts').mapping(() => true),
    crossProject: () => ts.crossProject(p).side('cls', ts.classes(p), ts.byName).side('keys', { keys: () => ['x'] }).should().beComplete().haveNoOrphans().distinctKeysOn('cls').expectEmpty('keys'),
    crossProjectBijective: () => ts.crossProject(p).side('a', ts.functions(p), ts.byName).side('b', ts.functions(p), ts.byName).should().beBijective().expectEmpty('a'),
    classes: () => ts.classes(p).that().haveNameMatching(/Serv/).and().areExported().and().extend('BaseService').should().notContain(ts.call('console.log')).andShould().haveMethodNamed('run').because('r').excluding('Service').rule({ id: 'c/1' }),
    classesMisplaced: () => ts.classes(p).should().notExist().that().areAbstract(),
    functions: () => ts.functions(p).that().haveNameMatching('help').and().resideInFolder('src/**').and().areAsync().should().notContain(ts.call('eval')).andShould().haveNameMatching(/x/).andShould().beExported(),
    functionsWithOptions: () => ts.functions(p, { includeObjectLiteralMethods: true }).that().haveParameterCount(2).should().notExist(),
    modules: () => ts.modules(p).that().resideInFolder('src/**').should().onlyImportFrom('src/**', 'lib/**').andShould().notImportFrom('src/features/**'),
    calls: () => ts.calls(p).that().onObject('console').withMethod('log').withArgMatching(0, /x/).identifiedByArg(0).should().notExist(),
    types: () => ts.types(p).that().haveNameMatching(/Shape/).should().havePropertyNamed('kind').andShould().haveOnlyReadonlyProperties(),
    jsx: () => ts.jsxElements(p).that().areHtmlElements('div').and().withAttribute('onClick').should().notHaveAttribute('style'),
    jsxNoTag: () => ts.jsxElements(p).that().areHtmlElements(),
    within: () => ts.within(ts.calls(p).that().onObject('router').withMethod('get')).functions().should().notContain(ts.call('eval')),
    metadata: () => ts.modules(p).should().notImportFrom('x/**').rule({ id: 'm/1', because: 'b', suggestion: 's', docs: 'https://d' }).because('why'),
    warned: () => ts.classes(p).that().areExported().should().notExist().asSeverity('warn', { accepted: ['x'] }),
    schema: () => schema(graphql, '**/*.graphql').that().queries().and().typesNamed('Query').should().haveFields('a'),
    resolvers: () => resolvers(graphql, '**/*.ts').that().resolveFieldReturning(/A/).should().notContain(ts.call('eval')),
  }
}

/** A builder's own properties (`skip` left out), each as {@link stateOf} writes it. */
function builderState(b, projects, skip) {
  if (b === null || typeof b !== 'object') return b
  const own = Object.getOwnPropertyNames(b).filter((k) => !skip.includes(k)).sort()
  return { class: b.constructor?.name, own: Object.fromEntries(own.map((k) => [k, stateOf(b[k], projects)])) }
}

/**
 * A value as a caller reading it sees it, as data: a project the scenario made written as such, a
 * ts-morph node by its kind, a function by its name, a `Set` or a `Map` by its entries, an object
 * by its own properties and its `description` (a getter on a native token), to a depth of four. A
 * member of such an object that reads `undefined` is left out, as JSON leaves it out: whether a
 * token holds a `globs` that reads `undefined` or none is the token's shape, not the builder's
 * (finding 5950).
 */
function stateOf(v, projects, depth = 0, seen = new Set()) {
  if (v === undefined) return { undefined: true }
  if (v === null || typeof v === 'string' || typeof v === 'number' || typeof v === 'boolean') return v
  if (typeof v === 'function') return { function: v.name }
  if (typeof v !== 'object') return { [typeof v]: String(v) }
  if (v instanceof RegExp) return { regex: String(v) }
  if (projects.includes(v)) return { project: projects.indexOf(v) }
  if (typeof v.getKindName === 'function') return { node: v.getKindName() }
  if (seen.has(v)) return { cycle: true }
  if (depth > 4) return { deep: true }
  const next = new Set(seen).add(v)
  const at = (x) => stateOf(x, projects, depth + 1, next)
  if (Array.isArray(v)) return v.map(at)
  if (v instanceof Set) return { set: [...v].map(at) }
  if (v instanceof Map) return { map: [...v].map(([k, x]) => [at(k), at(x)]) }
  const keys = new Set(Object.getOwnPropertyNames(v))
  if ('description' in v) keys.add('description')
  const out = {}
  for (const k of [...keys].sort()) {
    let x
    try {
      x = v[k]
    } catch (error) {
      x = { threw: error?.message }
    }
    if (x !== undefined) out[k] = at(x)
  }
  return out
}

/**
 * A hand-written predicate whose `test` (or `undecided`) answers a value that is not a boolean, in
 * eess-ts (findings 5712, 5711, 5713, 5714): stock reads it by its truthiness where a selection is
 * two-valued (no predicate has `undecided`: `partition`'s `every`, `not`'s `!`), and spreads it into
 * the causes where it is three-valued (`membership`'s `causes.push(...m)`, which throws on a value
 * that is not iterable); eess-ts's door refuses a subject with causes, naming the first
 * (`matchingElements`, `refuseUndecided`). Each value over `classes()` and `functions()` of the `poc`
 * fixture, two- and three-valued (beside a predicate whose `undecided` answers `[]`), under `and()`,
 * `or()` and `not()`, through `select()`, and over a builder class written outside eess-ts; each
 * kind of `undecided`; and a value whose iteration runs the caller's code.
 */
function valueScenarios() {
  const cause = { file: 'src/x.ts', line: 1, element: 'e', message: 'm' }
  const VALUES = {
    ab: 'ab',
    empty: '',
    zero: 0,
    nan: Number.NaN,
    null: null,
    undefined,
    object: {},
    true: true,
    false: false,
    'numbers-and-text': [1, 'x'],
    'empty-array': [],
    cause: [cause],
    'cause-of-other-members': [{ file: 'src/x.ts', line: 'two', element: 7, message: undefined }],
    'null-cause': [null],
    'undefined-cause': [undefined],
    'undefined-then-cause': [undefined, cause],
    'cause-then-null': [cause, null],
    set: new Set(['s']),
  }
  const ABLE = { description: 'able', test: () => true, undecided: () => [] }
  const valued = (value) => ({ description: 'valued', test: () => value })
  const names = (found) => ({ elements: [...found].map((v) => v.element).sort(), count: found.length })
  const classes = (ts, eess) => ts.classes(poc(ts, eess)).that()
  const notExist = (b) => names(b.should().notExist().violations())
  const opts = { label: 'picked', identify: (e) => ({ name: e.getName(), file: 'f', line: 1 }) }
  /** A builder class written outside eess-ts over three named elements (`native-stranger.ts`). */
  const stranger = (ts, Project) => {
    class Mine extends ts.RuleBuilder {
      getElements() {
        return ['alpha', 'beta', 'gamma'].map((name) => ({ name, file: `src/${name}.ts`, line: 1 }))
      }
      withPredicate(p) {
        return this.addPredicate(p)
      }
      withCondition(c) {
        return this.addCondition(c)
      }
    }
    const p = new Project({ useInMemoryFileSystem: true })
    p.createSourceFile('/stub/f.ts', 'export const a = 1\n')
    return new Mine({ tsConfigPath: '/stub/tsconfig.json', _project: p, getSourceFiles: () => p.getSourceFiles() })
  }
  const fail = {
    description: 'always fails',
    evaluate: (els, ctx) => els.map((e) => ({ rule: ctx.rule, element: e.name, file: e.file, line: e.line, message: 'violated' })),
  }
  const out = {}
  for (const [name, value] of Object.entries(VALUES)) {
    out[`ts-predicate-test-${name}-two-valued`] = ({ ts, eess }) => answered(() => notExist(classes(ts, eess).satisfy(valued(value))))
    out[`ts-predicate-test-${name}-three-valued`] = ({ ts, eess }) => answered(() => notExist(classes(ts, eess).satisfy(valued(value)).satisfy(ABLE)))
    out[`ts-predicate-test-${name}-functions-three-valued`] = ({ ts, eess }) => answered(() => notExist(ts.functions(poc(ts, eess)).that().satisfy(ABLE).satisfy(valued(value))))
    out[`ts-predicate-undecided-${name}`] = ({ ts, eess }) => answered(() => notExist(classes(ts, eess).satisfy({ description: 'undecided', test: () => true, undecided: () => value })))
    out[`ts-predicate-test-${name}-outside`] = ({ ts, Project }) => answered(() => names(stranger(ts, Project).withPredicate(valued(value)).withPredicate(ABLE).should().withCondition(fail).violations()))
  }
  for (const name of ['ab', 'empty', 'zero', 'cause']) {
    const value = VALUES[name]
    out[`ts-predicate-test-${name}-and-two-valued`] = ({ ts, eess }) => answered(() => notExist(classes(ts, eess).satisfy(ts.and(valued(value), { description: 'yes', test: () => true }))))
    out[`ts-predicate-test-${name}-and-three-valued`] = ({ ts, eess }) => answered(() => notExist(classes(ts, eess).satisfy(ts.and(valued(value), ABLE))))
    out[`ts-predicate-test-${name}-or-three-valued`] = ({ ts, eess }) => answered(() => notExist(classes(ts, eess).satisfy(ts.or({ description: 'no', test: () => false }, valued(value), ABLE))))
    out[`ts-predicate-test-${name}-not-three-valued`] = ({ ts, eess }) => answered(() => notExist(classes(ts, eess).satisfy(ts.not(valued(value))).satisfy(ABLE)))
    out[`ts-predicate-test-${name}-select`] = ({ ts, eess }) =>
      answered(() => [...classes(ts, eess).satisfy(valued(value)).satisfy(ABLE).should().notExist().select(opts).elements].map((e) => e.getName()).sort())
    out[`ts-predicate-test-${name}-outside-two-valued`] = ({ ts, Project }) => answered(() => names(stranger(ts, Project).withPredicate(valued(value)).should().withCondition(fail).violations()))
  }
  // Finding 5737: a cause whose members are of any kind: eess-ts's door names its first cause's
  // `element` and `message` as a template literal writes them (an object's own `toString`, a
  // function's text; a symbol throws), whatever its `file` and `line` are.
  const MEMBER_CAUSES = {
    'element-object': { ...cause, element: { a: 1 } },
    'element-array': { ...cause, element: ['x', 'y'] },
    'message-to-string': { ...cause, message: { toString: () => 'said' } },
    'element-function': { ...cause, element: function named() { return 1 } },
    'element-symbol': { ...cause, element: Symbol('s') },
    'message-symbol': { ...cause, message: Symbol('m') },
    'line-object': { ...cause, line: { n: 2 } },
    'file-symbol': { ...cause, file: Symbol('f') },
    'element-bigint': { ...cause, element: 5n },
  }
  for (const [name, c] of Object.entries(MEMBER_CAUSES)) {
    out[`ts-predicate-cause-${name}-three-valued`] = ({ ts, eess }) => answered(() => notExist(classes(ts, eess).satisfy(valued([c])).satisfy(ABLE)))
    out[`ts-predicate-cause-${name}-select`] = ({ ts, eess }) =>
      answered(() => [...classes(ts, eess).satisfy(valued([c])).satisfy(ABLE).should().notExist().select(opts).elements].map((e) => e.getName()).sort())
    out[`ts-predicate-cause-${name}-outside`] = ({ ts, Project }) => answered(() => names(stranger(ts, Project).withPredicate(valued([c])).withPredicate(ABLE).should().withCondition(fail).violations()))
  }
  // Finding 5714: each kind of `undecided`, beside a predicate that has one, alone, and under `not()` and `and()`.
  for (const [name, u] of Object.entries({ true: true, false: false, null: null, text: 'x', zero: 0, undefined })) {
    const kind = () => ({ description: 'kind', test: () => true, undecided: u })
    out[`ts-predicate-undecided-kind-${name}-two-valued`] = ({ ts, eess }) => answered(() => notExist(classes(ts, eess).satisfy(kind())))
    out[`ts-predicate-undecided-kind-${name}-three-valued`] = ({ ts, eess }) => answered(() => notExist(classes(ts, eess).satisfy(kind()).satisfy(ABLE)))
    out[`ts-predicate-undecided-kind-${name}-not-three-valued`] = ({ ts, eess }) => answered(() => notExist(classes(ts, eess).satisfy(ts.not(kind())).satisfy(ABLE)))
    out[`ts-predicate-undecided-kind-${name}-and`] = ({ ts, eess }) => answered(() => notExist(classes(ts, eess).satisfy(ts.and(kind(), ABLE))))
    out[`ts-predicate-undecided-kind-${name}-outside`] = ({ ts, Project }) => answered(() => names(stranger(ts, Project).withPredicate(kind()).withPredicate(ABLE).should().withCondition(fail).violations()))
  }
  // Finding 5713: a value whose iteration runs the caller's code, and a spread that throws before the caller's next call does.
  for (const [name, three] of [['two-valued', false], ['three-valued', true]]) {
    out[`ts-predicate-test-iterable-${name}`] = ({ ts, eess }) => {
      let iterated = 0
      const iterable = {
        *[Symbol.iterator]() {
          iterated += 1
          yield cause
        },
      }
      const said = answered(() => {
        const b = classes(ts, eess).satisfy({ description: 'iterable', test: () => iterable })
        return notExist(three ? b.satisfy(ABLE) : b)
      })
      return { ...said, iterated }
    }
    out[`ts-predicate-test-spread-throws-before-a-later-throw-${name}`] = ({ ts, eess }) => {
      let calls = 0
      const p = {
        description: 'first zero, then throws',
        test: () => {
          calls += 1
          if (calls > 1) throw new Error(`the caller's own error, call ${String(calls)}`)
          return 0
        },
      }
      return answered(() => {
        const b = classes(ts, eess).satisfy(p)
        return notExist(three ? b.satisfy(ABLE) : b)
      })
    }
  }
  // Finding 5975: eess-ts's `and()` and `not()` (core's `combine` and `negation`) over a value that
  // is not a predicate, or one whose `test` or `undecided` is not a function, asked by the
  // combination's own `test()` and `undecided()`: what JavaScript throws names the call as stock's
  // code is written there (`p.test`, `input.test`, `input.undecided`, `predicate.undecided`).
  const NOT_PREDICATES = {
    'no-test': () => ({ description: 'no test' }),
    number: () => 5,
    'undecided-text': () => ({ description: 'undecided text', test: () => true, undecided: 'x' }),
  }
  const undecidedOf = (p) => (p.undecided === undefined ? 'no undecided' : p.undecided('e'))
  const FORMS = {
    'and-test': (ts, x) => ts.and(x, { description: 'yes', test: () => true }).test('e'),
    'not-test': (ts, x) => ts.not(x).test('e'),
    'and-three-valued-test': (ts, x) => ts.and(x, ABLE).test('e'),
    'not-undecided': (ts, x) => undecidedOf(ts.not(x)),
    'and-of-not-three-valued-test': (ts, x) => ts.and(ts.not(x), ABLE).test('e'),
  }
  for (const [value, made] of Object.entries(NOT_PREDICATES)) {
    for (const [form, ask] of Object.entries(FORMS)) out[`ts-combinator-name-${value}-${form}`] = ({ ts }) => answered(() => ask(ts, made()))
  }
  return out
}

/** Each of `fns`' answers by its key, each with what it wrote and threw on its own (`answered`). */
function eachAnswered(fns, ask) {
  return Object.fromEntries(Object.entries(fns).map(([key, fn]) => [key, answered(() => ask(fn))]))
}

/** A selector glob that matches no file of any fixture. */
const DEAD_GLOB = '**/nowhere/**'

/** The shapes of {@link deadGlobQueries} that stand a predicate written by hand before the glob. */
const ASKED_BEFORE_THE_GLOB = ['deadAfterCounted', 'deadAfterThrows']

/**
 * `subjects()`, `select()`, `examinedUnits()` (with no condition and with one) and the rule run of
 * each builder `heads` names (`[head, typeRead]`: the builder, and how it reads a type, as a
 * method of a selection or, given `null`, as a token), with {@link DEAD_GLOB} after and before a
 * predicate written by hand that counts its calls (`asked`), one that throws and one that is
 * undecided; under `or(…)` beside the counting one and beside the type read. A rule run's `asked`
 * is not kept: how often it asks a function is not promised (ADR-025 amendment 2, clause 10;
 * eess-ts asks each element twice, once for `evaluate()` and once for `examinedUnits()`). `pick`
 * keeps the shapes by their names.
 */
function deadGlobQueries(ts, heads, pick = () => true) {
  const cause = { file: 'src/x.ts', line: 1, element: 'e', message: 'm' }
  let asked = 0
  const counted = () => ts.definePredicate('counted', () => ((asked += 1), true))
  const throws = () =>
    ts.definePredicate('throws', () => {
      throw new Error("the caller's own error")
    })
  const undecided = () => ({ description: 'undecided', test: () => true, undecided: () => [cause] })
  const name = (e) => e.getName?.() ?? null
  const opts = { label: 'picked', identify: (e) => ({ name: name(e), file: 'f', line: 1 }) }
  const queries = {
    subjects: (b) => [...b.subjects()].map(name).sort(),
    select: (b) => [...b.select(opts).elements].map(name).sort(),
    examinedUnits: (b) => b.examinedUnits(),
    examinedUnitsWithCondition: (b) => b.should().haveNameMatching(/^[A-Za-z]/).examinedUnits(),
    violations: (b) => [...b.should().haveNameMatching(/^ZZZ/).violations()].map((v) => ({ element: v.element, message: v.message })),
  }
  const selections = (head, typeRead) => ({
    deadAfterCounted: () => head().that().satisfy(counted()).resideInFile(DEAD_GLOB),
    deadBeforeCounted: () => head().that().resideInFile(DEAD_GLOB).satisfy(counted()),
    deadAfterThrows: () => head().that().satisfy(throws()).resideInFile(DEAD_GLOB),
    deadAfterUndecided: () => head().that().satisfy(undecided()).resideInFile(DEAD_GLOB),
    deadOrCounted: () => head().that().satisfy(ts.or(ts.resideInFile(DEAD_GLOB), counted())),
    ...(typeRead === undefined
      ? {}
      : {
          deadAfterTypeRead: () => typeRead(head().that()).resideInFile(DEAD_GLOB),
          deadOrTypeRead: () => head().that().satisfy(ts.or(ts.resideInFile(DEAD_GLOB), typeRead(null))),
        }),
  })
  const out = {}
  for (const [head, [builder, typeRead]] of Object.entries(heads)) {
    for (const [shape, selection] of Object.entries(selections(builder, typeRead)).filter(([shape]) => pick(shape))) {
      for (const [query, ask] of Object.entries(queries)) {
        asked = 0
        const said = answered(() => ask(selection()))
        out[`${head}-${shape}-${query}`] = query === 'violations' ? said : { ...said, asked }
      }
    }
  }
  return out
}

/**
 * Rules whose condition asks a matcher written by hand after predicates written by hand (finding
 * 5877), each `(h) => builder` for {@link askedOf}: `calls()`' argument conditions, `classes()`'
 * body conditions and `modules()`' `notContain`, with one predicate and with two; with a matcher
 * that throws where the predicates keep nothing.
 */
function matchersAfterPredicates(ts, eess, SyntaxKind) {
  const p = () => poc(ts, eess)
  const called = (name) => ts.definePredicate(`calls ${name}`, (c) => c.getNode().getExpression().getText() === name)
  const named = (re) => ts.definePredicate(`named ${String(re)}`, (e) => re.test(e.getName?.() ?? ''))
  const inFile = (base) => ts.definePredicate(`in ${base}`, (m) => path.basename(m.getFilePath()) === base)
  const none = () => ts.definePredicate('keeps none', () => false)
  const kinds = [SyntaxKind.Identifier, SyntaxKind.StringLiteral]
  return {
    callsArgument: (h) => ts.calls(p()).that().satisfy(called('JSON.parse')).should().haveArgumentContaining(h.matcher(kinds)),
    callsNotArgument: (h) => ts.calls(p()).that().satisfy(called('parseInt')).should().notHaveArgumentContaining(h.matcher(kinds)),
    callsTwoPredicates: (h) => ts.calls(p()).that().satisfy(called('parseInt')).satisfy(ts.definePredicate('two arguments', (c) => c.getNode().getArguments().length === 2)).should().notHaveArgumentContaining(h.matcher(kinds)),
    callsKeepNoneThenThrows: (h) => ts.calls(p()).that().satisfy(none()).should().haveArgumentContaining(h.throwing(kinds)),
    classesContain: (h) => ts.classes(p()).that().satisfy(named(/^Order/)).should().satisfy(ts.classContain(h.matcher(kinds))),
    classesNotContain: (h) => ts.classes(p()).that().satisfy(named(/^Product/)).should().satisfy(ts.classNotContain(h.matcher(kinds))),
    classesKeepNoneThenThrows: (h) => ts.classes(p()).that().satisfy(none()).should().satisfy(ts.classNotContain(h.throwing(kinds))),
    modulesNotContain: (h) => ts.modules(p()).that().satisfy(inFile('routes.ts')).should().notContain(h.matcher(kinds)),
    modulesKeepNoneThenThrows: (h) => ts.modules(p()).that().satisfy(none()).should().notContain(h.throwing(kinds)),
  }
}

/**
 * A predicate written by hand after and before `haveReturnType` over a held project of a
 * TypeScript file, a JavaScript file and another TypeScript file, in that order, each `(h) =>
 * builder` for {@link askedOf} by `held-<key>-…`, the project built with `compilerOptions`
 * (ModuleKind: ESNext 99; ModuleResolutionKind: Bundler 100).
 */
function heldWithJavaScript(ts, Project, key, compilerOptions) {
  const files = {
    '/w/src/a.ts': "export function first(): number { return 1 }\nexport function other(): string { return '' }\n",
    '/w/src/b.js': 'export function make(x) { return x }\n',
    '/w/src/c.ts': 'export function last(): number { return 2 }\n',
  }
  const held = () => {
    const project = new Project({ useInMemoryFileSystem: true, compilerOptions })
    for (const [file, text] of Object.entries(files)) project.createSourceFile(file, text)
    return { tsConfigPath: '/w/tsconfig.json', _project: project, getSourceFiles: () => project.getSourceFiles() }
  }
  return {
    [`held-${key}-readThenLogged`]: (h) => ts.functions(held()).that().haveReturnType(/number/).satisfy(h.logged()),
    [`held-${key}-loggedThenRead`]: (h) => ts.functions(held()).that().satisfy(h.logged()).haveReturnType(/number/),
  }
}

/**
 * A held project built with no options (its JavaScript files outside TypeScript's program, finding
 * 5704) of a TypeScript file, a JavaScript file, a TypeScript file, a JavaScript file and a
 * TypeScript file, in that order: `() => project` for `functions()`.
 */
function heldBetweenJavaScript(Project) {
  const files = {
    '/w/src/a.ts': "export function first(): number { return 1 }\nexport function other(): string { return '' }\n",
    '/w/src/b.js': 'export function make(x) { return x }\n',
    '/w/src/c.ts': 'export function last(): number { return 2 }\n',
    '/w/src/d.js': 'export function build(x) { return x }\n',
    '/w/src/e.ts': 'export function end(): number { return 3 }\n',
  }
  return () => {
    const project = new Project({ useInMemoryFileSystem: true, compilerOptions: { strict: true } })
    for (const [file, text] of Object.entries(files)) project.createSourceFile(file, text)
    return { tsConfigPath: '/w/tsconfig.json', _project: project, getSourceFiles: () => project.getSourceFiles() }
  }
}

/**
 * A held project built with no options of classes in a TypeScript file, a JavaScript file (outside
 * TypeScript's program) and a TypeScript file under `src/`, the base class and interface they read
 * in `lib/`, which the project's files leave out: `() => project` for `classes()`.
 */
function heldClassesWithJavaScript(Project) {
  const files = {
    '/w/src/a.ts': "import { Base, Shape } from '../lib/base'\nexport class First extends Base implements Shape {}\nexport class Other {}\n",
    '/w/src/b.js': "import { Base } from '../lib/base'\nexport class Made extends Base {}\n",
    '/w/src/c.ts': "import { Base, Shape } from '../lib/base'\nexport class Last extends Base implements Shape {}\n",
    '/w/lib/base.ts': 'export class Base {}\nexport interface Shape {}\n',
  }
  return () => {
    const project = new Project({ useInMemoryFileSystem: true, compilerOptions: { strict: true } })
    for (const [file, text] of Object.entries(files)) project.createSourceFile(file, text)
    const pick = () => project.getSourceFiles().filter((f) => f.getFilePath().startsWith('/w/src/'))
    return { tsConfigPath: '/w/tsconfig.json', _project: project, getSourceFiles: pick }
  }
}

/**
 * Each query of each builder `fns` names (`(h) => builder`, `h` the functions written by hand it
 * may use), with `asked`: every element a predicate written by hand was asked of, and every node a
 * matcher written by hand was asked of, each once and sorted (how often is not promised, ADR-025
 * amendment 2 clause 10; which elements, and so whose throw is the query's, is the answer). A
 * builder of a selection is asked `subjects()`, `select()`, `examinedUnits()` with no condition and
 * with one, and the rule run; one with its condition (`queries` names which), `examinedUnits()`
 * and the rule run (`violations`).
 */
function askedOf(ts, fns, { queries: only } = {}) {
  const asked = new Set()
  const at = (node) => `${path.basename(node.getSourceFile().getFilePath())}:${node.getStartLineNumber()}`
  const element = (e) => `${at(typeof e.getNode === 'function' ? e.getNode() : e)}:${e.getName?.() ?? null}`
  const node = (n) => `${at(n)}:${n.getKindName()}:${n.getText()}`
  const h = {
    logged: () => ts.definePredicate('logged', (e) => (asked.add(element(e)), true)),
    // Logged, and false for the elements named `names`.
    loggedBut: (names) => ts.definePredicate('logged but', (e) => (asked.add(element(e)), !names.includes(name(e)))),
    // Logged, throwing at the element named `at`, false for those named `names`.
    throwsAt: (at, names) =>
      ts.definePredicate('throws at', (e) => {
        asked.add(element(e))
        if (name(e) === at) throw new Error("the caller's own error")
        return !names.includes(name(e))
      }),
    throws: () =>
      ts.definePredicate('throws', (e) => {
        asked.add(element(e))
        throw new Error("the caller's own error")
      }),
    matcher: (syntaxKinds) => ({ description: 'a logged node', syntaxKinds, matches: (n) => (asked.add(node(n)), false) }),
    throwing: (syntaxKinds) => ({
      description: 'a throwing node',
      syntaxKinds,
      matches: (n) => {
        asked.add(node(n))
        throw new Error("the caller's own error")
      },
    }),
  }
  const name = (e) => e.getName?.() ?? null
  const opts = { label: 'picked', identify: (e) => ({ name: name(e), file: 'f', line: 1 }) }
  const run = (b) => [...b.violations()].map((v) => ({ element: v.element, line: v.line, message: v.message }))
  const queries = only
    ? Object.fromEntries(Object.entries({ examinedUnits: (b) => b.examinedUnits(), violations: run }).filter(([q]) => only.includes(q)))
    : {
        subjects: (b) => [...b.subjects()].map(name).sort(),
        select: (b) => [...b.select(opts).elements].map(name).sort(),
        examinedUnits: (b) => b.examinedUnits(),
        examinedUnitsWithCondition: (b) => b.should().haveNameMatching(/^[A-Za-z]/).examinedUnits(),
        violations: (b) => run(b.should().haveNameMatching(/^ZZZ/)),
      }
  const out = {}
  for (const [shape, builder] of Object.entries(fns)) {
    for (const [query, ask] of Object.entries(queries)) {
      asked.clear()
      const said = answered(() => ask(builder(h)))
      out[`${shape}-${query}`] = { ...said, asked: [...asked].sort() }
    }
  }
  return out
}

/** `select()` of each of {@link typeReadingRules} whose key `pick` keeps: its label, its elements' names and `sourceEmpty`. */
function selectedOf(ts, eess, pick) {
  const opts = { label: 'picked', identify: (e) => ({ name: e.getName(), file: 'f', line: 1 }) }
  const named = (sel) => ({ label: sel.label, names: [...sel.elements].map((e) => sel.identify(e).name), sourceEmpty: sel.sourceEmpty ?? null })
  const rules = Object.fromEntries(Object.entries(typeReadingRules(ts, eess)).filter(([key]) => pick(key)))
  return eachAnswered(rules, (rule) => named(rule().select(opts)))
}

/** eess-ts's `poc` fixture project. */
/**
 * What the scenarios of rules over a project built by hand read (findings 5695, 5696): the poc
 * fixture built by hand in memory or over the disk, JSX written in memory, a predicate per builder
 * that reads each element through its node and records it (`read`, taken once per element by
 * `once`), and a violation's shape.
 */
function ownNodesKit(ts, eess, Project) {
  const tsconfig = path.join(eess, 'packages/ts/tests/fixtures/poc/tsconfig.json')
  const byHand = (memory) => {
    const disk = new Project({ tsConfigFilePath: tsconfig })
    if (!memory) return { tsConfigPath: tsconfig, _project: disk, getSourceFiles: () => disk.getSourceFiles() }
    const held = new Project({ useInMemoryFileSystem: true })
    for (const f of disk.getSourceFiles()) held.createSourceFile(f.getFilePath(), f.getFullText())
    return { tsConfigPath: tsconfig, _project: held, getSourceFiles: () => held.getSourceFiles() }
  }
  const jsx = () => {
    const held = new Project({ useInMemoryFileSystem: true, compilerOptions: { jsx: 1 } })
    held.createSourceFile('/x/src/ui.tsx', 'export const Row = (p: any) => null\nexport const Box = (p: any) => null\n')
    held.createSourceFile('/x/src/page.tsx', "import { Row, Box } from './ui'\nexport function Page() {\n  return (\n    <Box id=\"p\">\n      <span className=\"t\">{1}</span>\n      <Row w=\"12\" label={'a'} />\n      <Row w=\"3\" />\n    </Box>\n  )\n}\n")
    return { tsConfigPath: '/x/tsconfig.json', _project: held, getSourceFiles: () => held.getSourceFiles() }
  }
  const read = []
  const own = (p, node) => node.getSourceFile() === p._project.getSourceFile(node.getSourceFile().getFilePath())
  const rel = (f) => (f.startsWith(eess) ? path.relative(eess, f) : f)
  const preds = {
    classes: (p) => ts.definePredicate('read a class', (c) => {
      read.push([own(p, c), c.getName() ?? null, c.getMethods().length, c.getStartLineNumber()])
      return c.getMethods().length > 1
    }),
    functions: (p) => ts.definePredicate('read a function', (f) => {
      read.push([own(p, f.getNode()), f.getName() ?? null, f.getNode().getKindName(), f.getBody()?.getKindName() ?? null, f.isExported(), f.getStartLineNumber()])
      return (f.getName() ?? '').startsWith('get')
    }),
    calls: (p) => ts.definePredicate('read a call', (c) => {
      read.push([own(p, c.getNode()), c.getNode().getExpression().getText(), c.getNode().getArguments().length, c.getStartLineNumber()])
      return c.getNode().getArguments().length > 0
    }),
    jsxElements: (p) => ts.definePredicate('read a JSX element', (j) => {
      read.push([own(p, j.getNode()), j.getName(), j.getNode().getKindName(), j.getAttributeNames(), j.getStartLineNumber()])
      return j.getName() === 'Row'
    }),
  }
  const once = () => [...new Set(read.splice(0).map((r) => JSON.stringify(r)))].sort().map((r) => JSON.parse(r))
  const shape = (vs) => [...vs].map((v) => ({ element: v.element, file: rel(v.file), line: v.line, message: v.message }))
  return { byHand, jsx, once, preds, shape }
}

function poc(ts, eess) {
  return ts.project(path.join(eess, 'packages/ts/tests/fixtures/poc/tsconfig.json'))
}

/**
 * Builders whose plan reads a type through TypeScript's checker, of each kind: a predicate of
 * `types()` and of `functions()`, and a condition of `classes()`, `types()` and `functions()` (findings
 * 4680, 4682, 5501). Each a function, so that each use builds its own.
 */
function typeReadingRules(ts, eess) {
  const p = () => poc(ts, eess)
  return {
    typesHaveProperty: () => ts.types(p()).that().haveProperty('id').should().beExported(),
    typesHavePropertyOfType: () => ts.types(p()).that().havePropertyOfType('id', ts.isString()).should().haveNameMatching(/^[A-Z]/),
    typesExtendType: () => ts.types(p()).that().extendType('Base').should().beExported(),
    typesHavePropertyType: () => ts.types(p()).that().haveProperty('id').should().havePropertyType('id', ts.isString()),
    typesReadonly: () => ts.types(p()).that().haveNameMatching(/Readonly|Mutable/).should().haveOnlyReadonlyProperties(),
    classesReadonly: () => ts.classes(p()).that().haveNameMatching(/Class$/).should().haveOnlyReadonlyProperties(),
    classesMaxProperties: () => ts.classes(p()).that().haveNameMatching(/Service/).should().maxProperties(1),
    classesNotAcceptParameterOfType: () => ts.classes(p()).that().haveNameMatching(/Service/).should().notAcceptParameterOfType(ts.isString()),
    functionsHaveReturnType: () => ts.functions(p()).that().haveReturnType(/Promise/).should().beExported(),
    functionsHaveParameterOfType: () => ts.functions(p()).that().haveParameterOfType(0, ts.isString()).should().haveNameMatching(/^[a-z]/),
    functionsHaveReturnTypeMatching: () => ts.functions(p()).that().haveNameMatching(/find/).should().haveReturnTypeMatching(ts.isString()),
  }
}

/**
 * A built eess-ts package (its folder) as the scenarios take it: its entry, eess's core as the
 * package resolves it, a module of its `dist`, its ts-morph's `Project` and `SyntaxKind`, and the eess clone.
 */
export async function packageAt(dir, eess) {
  const { pathToFileURL } = await import('node:url')
  const { createRequire } = await import('node:module')
  const load = (rel) => import(pathToFileURL(path.join(dir, 'dist', rel)).href)
  // Where the package's `@nielspeter/eess` lies: the first node_modules above it that holds it (its
  // map exports no `require`, nor its package.json).
  const { existsSync } = await import('node:fs')
  const above = createRequire(path.join(dir, 'package.json')).resolve.paths('@nielspeter/eess') ?? []
  const coreDir = above.map((m) => path.join(m, '@nielspeter', 'eess')).find((d) => existsSync(path.join(d, 'package.json')))
  if (coreDir === undefined) throw new Error(`no @nielspeter/eess above ${dir}`)
  return {
    ts: await load('index.js'),
    core: await import(pathToFileURL(path.join(coreDir, 'dist', 'index.js')).href),
    load,
    dir,
    ...(({ Project, SyntaxKind }) => ({ Project, SyntaxKind }))(await import(pathToFileURL(createRequire(path.join(dir, 'package.json')).resolve('ts-morph')).href)),
    eess,
  }
}

/** Every scenario's answer, in the order of `scenarios`, with the clone's folder written `<EESS>`. */
export async function answersOf(pkg) {
  const out = {}
  const cwd = process.cwd()
  process.chdir(path.join(pkg.eess, 'packages', 'ts'))
  try {
    for (const [name, scenario] of Object.entries(scenarios)) {
      out[name] = JSON.parse(JSON.stringify(await scenario(pkg)).replaceAll(pkg.eess, '<EESS>'))
    }
  } finally {
    process.chdir(cwd)
  }
  return out
}

/** `fn()` with `GITHUB_ACTIONS=true` in this process's environment, as it was put back after. */
function underGithubActions(fn) {
  const had = process.env.GITHUB_ACTIONS
  process.env.GITHUB_ACTIONS = 'true'
  try {
    return fn()
  } finally {
    if (had === undefined) delete process.env.GITHUB_ACTIONS
    else process.env.GITHUB_ACTIONS = had
  }
}

/** `fn()`'s value, what it wrote on stdout and on stderr, and what it threw, as data. */
function streamed(fn) {
  const out = []
  const write = process.stdout.write
  process.stdout.write = (chunk) => {
    out.push(String(chunk))
    return true
  }
  try {
    return { ...answered(fn), stdout: out.join('') }
  } finally {
    process.stdout.write = write
  }
}

/**
 * What the scenarios of a population frozen across an edit read (step 10a of finding 5956): an eess-ts fixture
 * built by hand in memory from its tsconfig's files, a file the caller adds to it, JSX written in
 * memory, a receipt's findings and examined count, and the names and lines of a builder's subjects.
 */
function frozenKit(eess, Project) {
  const fixtures = path.join(eess, 'packages/ts/tests/fixtures')
  const inMemory = (fixture) => {
    const tsconfig = path.join(fixtures, fixture, 'tsconfig.json')
    const disk = new Project({ tsConfigFilePath: tsconfig })
    const held = new Project({ useInMemoryFileSystem: true })
    for (const f of disk.getSourceFiles()) held.createSourceFile(f.getFilePath(), f.getFullText())
    return { tsConfigPath: tsconfig, _project: held, getSourceFiles: () => held.getSourceFiles() }
  }
  const addFile = (p, rel, text) => p._project.createSourceFile(path.join(fixtures, rel), text)
  const jsx = () => {
    const held = new Project({ useInMemoryFileSystem: true, compilerOptions: { jsx: 1 } })
    held.createSourceFile('/x/src/ui.tsx', 'export const Row = (p: any) => null\nexport const Box = (p: any) => null\n')
    held.createSourceFile('/x/src/page.tsx', "import { Row, Box } from './ui'\nexport function Page() {\n  return (\n    <Box id=\"p\">\n      <Row w=\"12\" />\n    </Box>\n  )\n}\n")
    return { tsConfigPath: '/x/tsconfig.json', _project: held, getSourceFiles: () => held.getSourceFiles() }
  }
  const shape = (r) => ({ violations: [...r].map((v) => ({ element: v.element, file: v.file, line: v.line, message: v.message })), examined: r.examined ?? null })
  const names = (s) => [...s].map((e) => [typeof e.getName === 'function' ? (e.getName() ?? null) : String(e.getFilePath()), e.getStartLineNumber()])
  return { inMemory, addFile, jsx, shape, names }
}

/**
 * {@link frozenKit}'s `selectionMemo` builders (findings 6017, 6018, step 10a of finding 5956), each
 * of `names` over a project built by hand in memory: asked, then the caller adds a file, then the
 * same builder asked again, one made before the edit and first asked after it, and one made after.
 */
async function memoAcrossAnEdit({ ts, load, eess, Project }, names) {
  const { resolvers } = await load('graphql/index.js')
  const { inMemory, shape, addFile } = frozenKit(eess, Project)
  const each = {
    duplicateBodies: {
      fixture: 'smells/duplicate-bodies',
      rule: (p) => ts.smells.duplicateBodies(p).minLines(3),
      edit: (p) => addFile(p, 'smells/duplicate-bodies/file-d.ts', p._project.getSourceFiles()[0].getFullText()),
    },
    inconsistentSiblings: {
      fixture: 'smells/inconsistent-siblings',
      rule: (p) => ts.smells.inconsistentSiblings(p).forPattern(ts.call('this.extractCount')).minLines(2),
      edit: (p) => addFile(p, 'smells/inconsistent-siblings/repositories/z-repo.ts', 'export class ZedRepository {\n  private db: Record<string, unknown>[] = []\n\n  getCount(): number {\n    const raw = String(this.db.length)\n    return parseInt(raw, 10)\n  }\n}\n'),
    },
    crossProject: {
      fixture: 'poc',
      rule: (p) => ts.crossProject(p).side('a', ts.classes(p), ts.byName()).side('b', ['UserService']).should().beComplete(),
      edit: (p) => addFile(p, 'poc/src/zed.ts', 'export class Zed {}\n'),
    },
    resolvers: {
      fixture: 'graphql',
      rule: (p) => resolvers(p, 'src/*.resolver.ts').should().contain(ts.call('nothing.atAll')),
      edit: (p) => addFile(p, 'graphql/src/zed.resolver.ts', "export const zedResolver = {\n  Query: {\n    zed: () => 'zed',\n  },\n}\n"),
    },
  }
  const out = {}
  for (const name of names) {
    const { fixture, rule, edit } = each[name]
    const p = inMemory(fixture)
    const asked = rule(p)
    const made = rule(p)
    const first = answered(() => shape(asked.violations()))
    edit(p)
    out[name] = {
      first,
      again: answered(() => shape(asked.violations())),
      madeBefore: answered(() => shape(made.violations())),
      fresh: answered(() => shape(rule(p).violations())),
      ...(name === 'crossProject' ? { classesAfter: answered(() => shape(ts.classes(p).that().haveNameMatching(/^Zed$/).should().notExist().violations())) } : {}),
    }
  }
  return out
}
