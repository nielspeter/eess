// The 245 rules of the README's speed rows: modules, classes, slices, types, JSX, bodies and tsconfig,
// each written to find something, over the project whose tsconfig EESS_BENCH_TSCONFIG names (run.mjs
// sets it). A benchmark, not a gate: every run exits 1 with thousands of findings.
import {
  project,
  workspace,
  modules,
  classes,
  slices,
  jsxElements,
  types,
  tsconfig,
  not,
  and,
  or,
  call,
  access,
  newExpr,
  expression,
  property,
  comment,
  jsxElement,
  jsxText,
  typeAssertion,
  nonNullAssertion,
  isString,
  isNumber,
  isBoolean,
  isUnionOfLiterals,
  isStringLiteral,
  arrayOf,
  matching,
  exactly,
  havePathMatching,
  exportSymbolNamed,
  importFrom,
  predicateNotImportFrom,
  conditionNotImportFrom,
  onlyImportFrom,
  onlyHaveTypeImportsFrom,
  notHaveAliasedImports,
  dependOn,
  notHaveDefaultExport,
  haveDefaultExport,
  haveMaxExports,
  moduleContain,
  moduleNotContain,
  moduleUseInsteadOf,
  conditionResideInFile,
  conditionResideInFolder,
  extend,
  implement,
  haveDecorator,
  haveDecoratorMatching,
  areAbstract,
  classHaveMethodNamed,
  haveMethodMatching,
  havePropertyNamed,
  shouldExtend,
  shouldImplement,
  shouldHaveMethodNamed,
  shouldNotHaveMethodMatching,
  classContain,
  classNotContain,
  classUseInsteadOf,
  classNotHaveEmptyBody,
  haveNameMatching,
  haveNameStartingWith,
  haveNameEndingWith,
  areExported,
  areNotExported,
  beExported,
  notExist,
  conditionHaveNameMatching,
  areHtmlElements,
  areComponents,
  jsxWithAttribute,
  jsxWithAttributeMatching,
  jsxNotExist,
  jsxHaveAttribute,
  jsxNotHaveAttribute,
  jsxHaveAttributeMatching,
  jsxNotHaveAttributeMatching,
  areInterfaces,
  areTypeAliases,
  haveProperty,
  havePropertyOfType,
  extendType,
  havePropertyType,
  conditionHavePropertyNamed,
  conditionNotHavePropertyNamed,
  conditionHavePropertyMatching,
  conditionNotHavePropertyMatching,
  haveOnlyReadonlyProperties,
  maxProperties,
  classAcceptParameterOfType,
  classNotAcceptParameterOfType,
} from '@nielspeter/eess-ts'
const tsconfigPath = process.env.EESS_BENCH_TSCONFIG
if (!tsconfigPath)
  throw new Error('set EESS_BENCH_TSCONFIG to the tsconfig.json of the project to check')
const p = project(tsconfigPath)
const m = () => modules(p),
  c = () => classes(p),
  s = () => slices(p),
  j = () => jsxElements(p),
  t = () => types(p)
const BASES = [
  'Error',
  'HTTPError',
  'KyError',
  'Hono',
  'HTTPException',
  'ZodType',
  '$ZodType',
  'RuleBuilder',
  'TerminalBuilder',
  'BaseRepository',
  'BaseService',
  'AppError',
]
const FACES = [
  'Error',
  'Iterable',
  'Disposable',
  'Condition',
  'Predicate',
  'Router',
  'FetchEventLike',
  'ExecutionContext',
  'ParsePayload',
  'Logger',
  'Named',
  'Serializable',
]
export default [
  // ── modules(): predicates ────────────────────────────────────────────────
  m().that().havePathMatching('**/*.test.ts').should().notExist().rule({ id: 'm/p-path' }),
  m().that().havePathMatching('src/**').should().notExist().rule({ id: 'm/p-path-relative' }),
  m()
    .that()
    .haveNameMatching(/^[a-c].*\.tsx?$/)
    .should()
    .notExist()
    .rule({ id: 'm/p-name-regex' }),
  m().that().haveNameMatching('index').should().notExist().rule({ id: 'm/p-name-string' }),
  m().that().haveNameMatching(/INDEX/i).should().notExist().rule({ id: 'm/p-name-flags' }),
  m().that().exportSymbolNamed('default').should().notExist().rule({ id: 'm/p-export-default' }),
  m().that().exportSymbolNamed('Hono').should().notExist().rule({ id: 'm/p-export-hono' }),
  m()
    .that()
    .exportSymbolNamed('HTTPError')
    .should()
    .notExist()
    .rule({ id: 'm/p-export-httperror' }),
  m().that().exportSymbolNamed('z').should().notExist().rule({ id: 'm/p-export-z' }),
  m().that().exportSymbolNamed('project').should().notExist().rule({ id: 'm/p-export-project' }),
  m()
    .that()
    .exportSymbolNamed('createViolation')
    .should()
    .notExist()
    .rule({ id: 'm/p-export-createviolation' }),
  m()
    .that()
    .importFromWithOptions(['**'], { ignoreTypeImports: true })
    .should()
    .notExist()
    .rule({ id: 'm/p-import-options' }),
  m()
    .that()
    .notImportFromWithOptions(['**'], { ignoreTypeImports: true })
    .should()
    .notExist()
    .rule({ id: 'm/p-not-import-options' }),
  m()
    .that()
    .satisfy(havePathMatching('**/index.ts'))
    .should()
    .notExist()
    .rule({ id: 'm/p-satisfy-path' }),
  m()
    .that()
    .satisfy(exportSymbolNamed('default'))
    .and()
    .satisfy(not(importFrom('**/node_modules/**')))
    .should()
    .notExist()
    .rule({ id: 'm/p-satisfy-export-not-import' }),
  m()
    .that()
    .satisfy(or(havePathMatching('**/*.test.ts'), predicateNotImportFrom('**')))
    .should()
    .notExist()
    .rule({ id: 'm/p-or' }),
  m()
    .that()
    .satisfy(and(havePathMatching('**/*.ts'), importFrom('vitest')))
    .should()
    .notExist()
    .rule({ id: 'm/p-and' }),
  // ── modules(): conditions ────────────────────────────────────────────────
  m().should().onlyHaveTypeImportsFrom('**').rule({ id: 'm/type-imports-all' }),
  m()
    .should()
    .onlyHaveTypeImportsFrom('**/types/**', '**/types.ts', '**/src/**')
    .rule({ id: 'm/type-imports-some' }),
  m()
    .should()
    .satisfy(onlyHaveTypeImportsFrom('**/node_modules/**'))
    .rule({ id: 'm/type-imports-satisfy' }),
  m().should().notHaveAliasedImports().rule({ id: 'm/aliased' }),
  m().should().satisfy(notHaveAliasedImports()).rule({ id: 'm/aliased-satisfy' }),
  m().should().notHaveDefaultExport().rule({ id: 'm/no-default' }),
  m().should().haveDefaultExport().rule({ id: 'm/default' }),
  m()
    .should()
    .satisfy(notHaveDefaultExport())
    .andShould()
    .satisfy(haveDefaultExport())
    .rule({ id: 'm/default-satisfy' }),
  m().should().haveMaxExports(3).rule({ id: 'm/max-exports' }),
  m().should().satisfy(haveMaxExports(0)).rule({ id: 'm/max-exports-zero' }),
  m().should().notImportFrom('**/node_modules/**').rule({ id: 'm/not-import-cond' }),
  m()
    .should()
    .notImportFromWithOptions(['**'], { ignoreTypeImports: true })
    .rule({ id: 'm/not-import-cond-options' }),
  m()
    .should()
    .onlyImportFromWithOptions(['**/src/**'], { ignoreTypeImports: true })
    .rule({ id: 'm/only-import-options' }),
  m()
    .should()
    .notImportFromWithOptions(['**/src/**'], { ignoreTypeImports: true })
    .rule({ id: 'm/not-import-options-cond' }),
  m().should().satisfy(conditionNotImportFrom('**/src/**')).rule({ id: 'm/not-import-satisfy' }),
  m().should().satisfy(onlyImportFrom('**/src/**', 'vitest')).rule({ id: 'm/only-import-satisfy' }),
  m().should().satisfy(dependOn('vitest', '**/src/**')).rule({ id: 'm/depend-on-two' }),
  m()
    .should()
    .satisfy(dependOn(['vitest'], { ignoreTypeImports: true }))
    .rule({ id: 'm/depend-on-options' }),
  m().should().resideInFile('**/index.ts').rule({ id: 'm/c-reside-file' }),
  m().should().resideInFolder('**/src/**').rule({ id: 'm/c-reside-folder' }),
  m()
    .should()
    .satisfy(conditionResideInFile('**/*.ts'))
    .andShould()
    .satisfy(conditionResideInFolder('src/**'))
    .rule({ id: 'm/c-reside-satisfy' }),
  // ── modules(): body ──────────────────────────────────────────────────────
  m().should().contain(call('describe')).rule({ id: 'm/contain-call' }),
  m().should().notContain(call('expect')).rule({ id: 'm/not-contain-call' }),
  m()
    .should()
    .notContain(call(/^(expect|assert)\b/))
    .rule({ id: 'm/not-contain-call-regex' }),
  m().should().notContain(call('this.name.toString')).rule({ id: 'm/not-contain-call-optional' }),
  m().should().notContain(access('process.env')).rule({ id: 'm/not-contain-access' }),
  m()
    .should()
    .notContain(access(/\.length$/))
    .rule({ id: 'm/not-contain-access-regex' }),
  m()
    .should()
    .notContain(newExpr(/Error$/))
    .rule({ id: 'm/not-contain-new-regex' }),
  m().should().notContain(newExpr('Error')).rule({ id: 'm/not-contain-new' }),
  m().should().notContain(property('name')).rule({ id: 'm/not-contain-property' }),
  m()
    .should()
    .notContain(property(/^on[A-Z]/))
    .rule({ id: 'm/not-contain-property-regex' }),
  m().should().notContain(property('enabled', true)).rule({ id: 'm/not-contain-property-true' }),
  m().should().notContain(property(/./, false)).rule({ id: 'm/not-contain-property-false' }),
  m().should().notContain(property(/./, 0)).rule({ id: 'm/not-contain-property-number' }),
  m().should().notContain(property('method', 'GET')).rule({ id: 'm/not-contain-property-string' }),
  m()
    .should()
    .notContain(property(/./, /^['"]/))
    .rule({ id: 'm/not-contain-property-value-regex' }),
  m().should().notContain(expression('JSON.stringify')).rule({ id: 'm/not-contain-expression' }),
  m()
    .should()
    .notContain(expression(/^await\s+import/))
    .rule({ id: 'm/not-contain-expression-regex' }),
  m().should().notContain(comment('TODO')).rule({ id: 'm/not-contain-comment' }),
  m()
    .should()
    .notContain(comment(/eslint-disable|@ts-expect-error|biome-ignore/))
    .rule({ id: 'm/not-contain-comment-regex' }),
  m().should().notContain(jsxElement('div')).rule({ id: 'm/not-contain-jsx' }),
  m()
    .should()
    .notContain(jsxElement(/^[A-Z]/))
    .rule({ id: 'm/not-contain-jsx-regex' }),
  m().should().notContain(jsxText()).rule({ id: 'm/not-contain-jsx-text' }),
  m().should().notContain(typeAssertion()).rule({ id: 'm/not-contain-as' }),
  m()
    .should()
    .notContain(typeAssertion({ allowConst: false }))
    .rule({ id: 'm/not-contain-as-const' }),
  m().should().notContain(nonNullAssertion()).rule({ id: 'm/not-contain-non-null' }),
  m().should().useInsteadOf(call('parseInt'), call('Number')).rule({ id: 'm/use-instead' }),
  m()
    .should()
    .useInsteadOf(newExpr('Error'), call(/Error$/))
    .rule({ id: 'm/use-instead-new' }),
  m().should().contain(call('describe'), { scopeToModule: true }).rule({ id: 'm/contain-scoped' }),
  m().should().notContain(call(/./), { scopeToModule: true }).rule({ id: 'm/not-contain-scoped' }),
  m()
    .should()
    .notContain(access(/./), { scopeToModule: true })
    .rule({ id: 'm/not-contain-scoped-access' }),
  m()
    .should()
    .useInsteadOf(newExpr(/./), call('describe'), { scopeToModule: true })
    .rule({ id: 'm/use-instead-scoped' }),
  m()
    .should()
    .satisfy(moduleContain(call('it')))
    .rule({ id: 'm/contain-satisfy' }),
  m()
    .should()
    .satisfy(moduleNotContain(call('it')))
    .rule({ id: 'm/not-contain-satisfy' }),
  m()
    .should()
    .satisfy(moduleUseInsteadOf(call('it'), call('test')))
    .rule({ id: 'm/use-instead-satisfy' }),
  // ── classes(): predicates ────────────────────────────────────────────────
  ...BASES.map((b) =>
    c()
      .that()
      .extend(b)
      .should()
      .notExist()
      .rule({ id: 'c/p-extend-' + b }),
  ),
  ...FACES.map((b) =>
    c()
      .that()
      .implement(b)
      .should()
      .notExist()
      .rule({ id: 'c/p-implement-' + b }),
  ),
  c()
    .that()
    .haveNameMatching(/Error$/)
    .should()
    .notExist()
    .rule({ id: 'c/p-name-regex' }),
  c().that().haveNameMatching('Builder').should().notExist().rule({ id: 'c/p-name-string' }),
  c().that().haveNameStartingWith('H').should().notExist().rule({ id: 'c/p-name-start' }),
  c().that().haveNameEndingWith('Error').should().notExist().rule({ id: 'c/p-name-end' }),
  c().that().areExported().should().notExist().rule({ id: 'c/p-exported' }),
  c().that().areNotExported().should().notExist().rule({ id: 'c/p-not-exported' }),
  c().that().haveDecorator('Injectable').should().notExist().rule({ id: 'c/p-decorator' }),
  c().that().haveDecoratorMatching(/./).should().notExist().rule({ id: 'c/p-decorator-regex' }),
  c().that().areAbstract().should().notExist().rule({ id: 'c/p-abstract' }),
  c().that().haveMethodNamed('toString').should().notExist().rule({ id: 'c/p-method' }),
  c().that().haveMethodNamed('evaluate').should().notExist().rule({ id: 'c/p-method-evaluate' }),
  c()
    .that()
    .haveMethodMatching(/^(get|is|to)[A-Z]/)
    .should()
    .notExist()
    .rule({ id: 'c/p-method-regex' }),
  c().that().havePropertyNamed('name').should().notExist().rule({ id: 'c/p-property' }),
  c().that().resideInFile('**/*.test.ts').should().notExist().rule({ id: 'c/p-file' }),
  c().that().resideInFolder('**/src/**').should().notExist().rule({ id: 'c/p-folder' }),
  c()
    .that()
    .satisfy(not(extend('Error')))
    .and()
    .satisfy(
      or(
        areAbstract(),
        haveMethodMatching(/^_/),
        classHaveMethodNamed('json'),
        havePropertyNamed('status'),
        haveDecorator('x'),
        haveDecoratorMatching(/x/),
        implement('Error'),
        haveNameStartingWith('Z'),
        haveNameEndingWith('r'),
        areExported(),
      ),
    )
    .should()
    .notExist()
    .rule({ id: 'c/p-satisfy' }),
  c()
    .that()
    .satisfy(and(areNotExported(), haveNameMatching(/./)))
    .should()
    .notExist()
    .rule({ id: 'c/p-and' }),
  // ── classes(): conditions ────────────────────────────────────────────────
  c().should().extend('Error').rule({ id: 'c/extend' }),
  c().should().extend('HTTPError').rule({ id: 'c/should-extend' }),
  c().should().satisfy(shouldExtend('RuleBuilder')).rule({ id: 'c/extend-satisfy' }),
  c().should().implement('Error').rule({ id: 'c/implement' }),
  c().should().implement('Condition').rule({ id: 'c/should-implement' }),
  c().should().satisfy(shouldImplement('Iterable')).rule({ id: 'c/implement-satisfy' }),
  c()
    .should()
    .haveNameMatching(/Error$/)
    .rule({ id: 'c/name' }),
  c().should().haveNameMatching('Builder$').rule({ id: 'c/name-string' }),
  c()
    .should()
    .haveNameMatching(/^[A-M]/)
    .rule({ id: 'c/name-condition' }),
  c()
    .should()
    .satisfy(conditionHaveNameMatching(/^[N-Z]/))
    .rule({ id: 'c/name-satisfy' }),
  c().should().resideInFile('**/*.test.ts').rule({ id: 'c/file' }),
  c().should().resideInFolder('**/src/**').rule({ id: 'c/folder' }),
  c().should().resideInFile('**/errors/**').rule({ id: 'c/should-file' }),
  c().should().resideInFolder('**/errors').rule({ id: 'c/should-folder' }),
  c().should().beExported().rule({ id: 'c/exported' }),
  c().should().satisfy(beExported()).rule({ id: 'c/exported-satisfy' }),
  c().should().notExist().rule({ id: 'c/not-exist' }),
  c().should().satisfy(notExist()).rule({ id: 'c/not-exist-satisfy' }),
  c().should().haveMethodNamed('toString').rule({ id: 'c/method' }),
  c().should().haveMethodNamed('constructor').rule({ id: 'c/should-method' }),
  c().should().satisfy(shouldHaveMethodNamed('evaluate')).rule({ id: 'c/method-satisfy' }),
  c()
    .should()
    .shouldNotHaveMethodMatching(/^(get|set|is|to|_)/)
    .rule({ id: 'c/no-method-matching' }),
  c()
    .should()
    .satisfy(shouldNotHaveMethodMatching(/e/i))
    .rule({ id: 'c/no-method-matching-satisfy' }),
  c().should().contain(call('super')).rule({ id: 'c/contain' }),
  c()
    .should()
    .contain(access(/^this\./))
    .rule({ id: 'c/contain-access' }),
  c().should().notContain(call(/./)).rule({ id: 'c/not-contain' }),
  c()
    .should()
    .notContain(access(/^this\./))
    .rule({ id: 'c/not-contain-access' }),
  c().should().notContain(newExpr(/./)).rule({ id: 'c/not-contain-new' }),
  c().should().notContain(comment(/./)).rule({ id: 'c/not-contain-comment' }),
  c().should().notContain(expression('this')).rule({ id: 'c/not-contain-expression' }),
  c().should().notContain(property(/./)).rule({ id: 'c/not-contain-property' }),
  c()
    .should()
    .useInsteadOf(call(/^this\./), call('super'))
    .rule({ id: 'c/use-instead' }),
  c().should().notHaveEmptyBody().rule({ id: 'c/not-empty' }),
  c()
    .should()
    .satisfy(classContain(newExpr(/./)))
    .rule({ id: 'c/contain-satisfy' }),
  c().should().satisfy(classNotContain(typeAssertion())).rule({ id: 'c/not-contain-satisfy' }),
  c()
    .should()
    .satisfy(classUseInsteadOf(nonNullAssertion(), typeAssertion()))
    .rule({ id: 'c/use-instead-satisfy' }),
  c().should().satisfy(classNotHaveEmptyBody()).rule({ id: 'c/not-empty-satisfy' }),
  // classes(): conditions that read the type checker
  c().should().shouldHavePropertyNamed('name', 'message').rule({ id: 'ct/have-property' }),
  c()
    .should()
    .shouldNotHavePropertyNamed('name', 'message', 'status')
    .rule({ id: 'ct/not-have-property' }),
  c().should().havePropertyMatching(/^_/).rule({ id: 'ct/property-matching' }),
  c()
    .should()
    .notHavePropertyMatching(/^(_|get|is|to)/)
    .rule({ id: 'ct/not-property-matching' }),
  c().should().haveOnlyReadonlyProperties().rule({ id: 'ct/readonly' }),
  c().should().maxProperties(3).rule({ id: 'ct/max-properties' }),
  c().should().acceptParameterOfType(isString()).rule({ id: 'ct/accept-string' }),
  c().should().notAcceptParameterOfType(isString()).rule({ id: 'ct/not-accept-string' }),
  c().should().notAcceptParameterOfType(isNumber()).rule({ id: 'ct/not-accept-number' }),
  c().should().notAcceptParameterOfType(isBoolean()).rule({ id: 'ct/not-accept-boolean' }),
  c()
    .should()
    .notAcceptParameterOfType(arrayOf(isString()))
    .rule({ id: 'ct/not-accept-string-array' }),
  c().should().notAcceptParameterOfType(isUnionOfLiterals()).rule({ id: 'ct/not-accept-literals' }),
  c()
    .should()
    .notAcceptParameterOfType(isStringLiteral())
    .rule({ id: 'ct/not-accept-string-literal' }),
  c().should().notAcceptParameterOfType(matching(/./)).rule({ id: 'ct/not-accept-matching' }),
  c().should().notAcceptParameterOfType(exactly('string')).rule({ id: 'ct/not-accept-exactly' }),
  c().should().satisfy(classAcceptParameterOfType(isNumber())).rule({ id: 'ct/accept-satisfy' }),
  c()
    .should()
    .satisfy(classNotAcceptParameterOfType(matching(/Record|Map/)))
    .rule({ id: 'ct/not-accept-satisfy' }),
  // ── slices() ─────────────────────────────────────────────────────────────
  s().matching('src/*').should().beFreeOfCycles().rule({ id: 's/cycles-src' }),
  s()
    .matching('**/src/*/')
    .should()
    .beFreeOfCycles({ ignoreTypeImports: false })
    .rule({ id: 's/cycles-src-types' }),
  s().matching('source/*').should().beFreeOfCycles().rule({ id: 's/cycles-source' }),
  s().matching('packages/*').should().beFreeOfCycles().rule({ id: 's/cycles-packages' }),
  s()
    .matching('packages/*/src/*')
    .should()
    .beFreeOfCycles({ ignoreTypeImports: false })
    .rule({ id: 's/cycles-packages-src' }),
  s().matching('*').should().beFreeOfCycles().rule({ id: 's/no-prefix' }),
  s().matching('nowhere/at/all/*').should().beFreeOfCycles().rule({ id: 's/no-such-prefix' }),
  s()
    .matching('src/*')
    .should()
    .notDependOn('utils', 'types', 'helper', 'core', 'errors', 'shared', 'lib', 'services')
    .rule({ id: 's/not-depend-src' }),
  s()
    .matching('src/*')
    .should()
    .notDependOn(['utils', 'types', 'helper', 'core', 'errors', 'shared', 'lib', 'services'], {
      ignoreTypeImports: true,
    })
    .rule({ id: 's/not-depend-src-options' }),
  s()
    .matching('source/*')
    .should()
    .notDependOn('utils', 'types', 'core', 'errors')
    .rule({ id: 's/not-depend-source' }),
  s()
    .matching('packages/*/src/*')
    .should()
    .notDependOn('core', 'helpers', 'models')
    .rule({ id: 's/not-depend-packages' }),
  s()
    .matching('src/*')
    .should()
    .respectLayerOrder(
      'utils',
      'types',
      'helper',
      'core',
      'errors',
      'shared',
      'lib',
      'services',
      'routes',
      'middleware',
      'components',
      'hooks',
    )
    .rule({ id: 's/layers-src' }),
  s()
    .matching('src/*')
    .should()
    .respectLayerOrder(['routes', 'services', 'lib', 'shared', 'types', 'utils'], {
      ignoreTypeImports: true,
    })
    .rule({ id: 's/layers-src-options' }),
  s()
    .matching('packages/*/src/*')
    .should()
    .respectLayerOrder(
      'models',
      'helpers',
      'core',
      'conditions',
      'predicates',
      'builders',
      'rules',
      'cli',
    )
    .rule({ id: 's/layers-packages' }),
  s()
    .assignedFrom({
      tests: '**/{test,tests,__tests__}/**',
      specs: '**/*.{test,spec}.{ts,tsx}',
      types: '**/types/**',
      source: '**/{src,source}/**',
    })
    .should()
    .beFreeOfCycles()
    .rule({ id: 's/assigned-cycles' }),
  s()
    .assignedFrom({
      tests: '**/{test,tests,__tests__}/**',
      specs: '**/*.{test,spec}.{ts,tsx}',
      types: '**/types/**',
      source: '**/{src,source}/**',
    })
    .should()
    .notDependOn('tests', 'specs')
    .andShould()
    .respectLayerOrder('source', 'types', 'specs', 'tests')
    .rule({ id: 's/assigned-layers' }),
  s()
    .assignedFrom({ a: 'src/**', b: '**/nothing-here/**' })
    .should()
    .notDependOn('b')
    .rule({ id: 's/assigned-relative' }),
  s()
    .assignedFrom({ shared: 'nothing/**', other: './x/**' })
    .should()
    .beFreeOfCycles()
    .rule({ id: 's/assigned-empty' }),
  // ── jsxElements() ────────────────────────────────────────────────────────
  j()
    .that()
    .areHtmlElements('button', 'a', 'input')
    .should()
    .haveAttribute('type')
    .rule({ id: 'j/html-have-attribute' }),
  j()
    .that()
    .areHtmlElements('div', 'span', 'p', 'h1', 'h2', 'ul', 'li')
    .should()
    .notHaveAttribute('className')
    .rule({ id: 'j/html-not-have-attribute' }),
  j().that().areComponents().should().notExist().rule({ id: 'j/components-not-exist' }),
  j()
    .that()
    .areComponents('Button', 'Link')
    .should()
    .haveAttribute('onClick')
    .rule({ id: 'j/components-named' }),
  j().that().areComponents('Suspense').should().notExist().rule({ id: 'j/component-one' }),
  j().that().withAttribute('style').should().notExist().rule({ id: 'j/with-attribute' }),
  j()
    .that()
    .withAttributeMatching('type', 'button')
    .should()
    .notExist()
    .rule({ id: 'j/with-attribute-matching' }),
  j()
    .that()
    .withAttributeMatching('className', /flex|grid/)
    .should()
    .notExist()
    .rule({ id: 'j/with-attribute-matching-regex' }),
  j()
    .that()
    .haveNameMatching(/^h[1-6]$/)
    .should()
    .notExist()
    .rule({ id: 'j/name-regex' }),
  j().that().haveNameMatching('.').should().notExist().rule({ id: 'j/name-string' }),
  j().that().haveNameStartingWith('F').should().notExist().rule({ id: 'j/name-start' }),
  j().that().haveNameEndingWith('n').should().notExist().rule({ id: 'j/name-end' }),
  j().that().resideInFile('**/*.test.tsx').should().notExist().rule({ id: 'j/file' }),
  j().that().resideInFolder('**/components/**').should().notExist().rule({ id: 'j/folder' }),
  j().should().haveAttributeMatching('className', /./).rule({ id: 'j/have-attribute-matching' }),
  j()
    .should()
    .haveAttributeMatching('type', 'button')
    .rule({ id: 'j/have-attribute-matching-string' }),
  j()
    .should()
    .notHaveAttributeMatching('className', /flex|grid/)
    .rule({ id: 'j/not-have-attribute-matching' }),
  j()
    .should()
    .notHaveAttributeMatching('type', 'submit')
    .rule({ id: 'j/not-have-attribute-matching-string' }),
  j()
    .that()
    .satisfy(
      or(
        areHtmlElements('img'),
        areComponents('Image'),
        and(jsxWithAttribute('src'), not(jsxWithAttributeMatching('alt', /./))),
      ),
    )
    .should()
    .satisfy(jsxHaveAttribute('alt'))
    .rule({ id: 'j/satisfy' }),
  j()
    .should()
    .satisfy(jsxNotHaveAttribute('dangerouslySetInnerHTML'))
    .andShould()
    .satisfy(jsxHaveAttributeMatching('key', /./))
    .andShould()
    .satisfy(jsxNotHaveAttributeMatching('href', '#'))
    .rule({ id: 'j/satisfy-conditions' }),
  j()
    .that()
    .areHtmlElements('marquee')
    .should()
    .satisfy(jsxNotExist())
    .rule({ id: 'j/satisfy-not-exist' }),
  // ── types(): the type checker ────────────────────────────────────────────
  t().that().areInterfaces().should().notExist().rule({ id: 't/interfaces' }),
  t().that().areTypeAliases().should().notExist().rule({ id: 't/aliases' }),
  t()
    .that()
    .haveNameMatching(/Options$/)
    .should()
    .notExist()
    .rule({ id: 't/p-name' }),
  t().that().haveNameMatching('Props').should().notExist().rule({ id: 't/p-name-string' }),
  t().that().areExported().should().notExist().rule({ id: 't/p-exported' }),
  t().that().areNotExported().should().notExist().rule({ id: 't/p-not-exported' }),
  t().that().resideInFile('**/types.ts').should().notExist().rule({ id: 't/p-file' }),
  t().that().resideInFolder('**/types/**').should().notExist().rule({ id: 't/p-folder' }),
  t().should().beExported().rule({ id: 't/exported' }),
  t()
    .should()
    .haveNameMatching(/^[A-Z]/)
    .rule({ id: 't/name' }),
  t().should().haveNameMatching(/s$/).rule({ id: 't/name-condition' }),
  t().should().resideInFile('**/types.ts').rule({ id: 't/file' }),
  t().should().resideInFolder('**/types/**').rule({ id: 't/folder' }),
  t().that().haveProperty('name').should().notExist().rule({ id: 'tt/p-property-name' }),
  t().that().haveProperty('id').should().notExist().rule({ id: 'tt/p-property-id' }),
  t().that().haveProperty('length').should().notExist().rule({ id: 'tt/p-property-length' }),
  t()
    .that()
    .havePropertyOfType('name', isString())
    .should()
    .notExist()
    .rule({ id: 'tt/p-property-type' }),
  t().that().extendType('Error').should().notExist().rule({ id: 'tt/p-extend-error' }),
  t().that().extendType('Record').should().notExist().rule({ id: 'tt/p-extend-record' }),
  t().that().extendType('Options').should().notExist().rule({ id: 'tt/p-extend-options' }),
  t().that().extendType('Condition').should().notExist().rule({ id: 'tt/p-extend-condition' }),
  t().should().havePropertyType('name', isString()).rule({ id: 'tt/property-type-string' }),
  t().should().havePropertyType('id', isNumber()).rule({ id: 'tt/property-type-number' }),
  t().should().havePropertyType('type', isStringLiteral()).rule({ id: 'tt/property-type-literal' }),
  t()
    .should()
    .havePropertyType('status', isUnionOfLiterals())
    .rule({ id: 'tt/property-type-union' }),
  t()
    .should()
    .havePropertyType('message', exactly('number'))
    .rule({ id: 'tt/property-type-exactly' }),
  t()
    .should()
    .havePropertyType('options', matching(/^Partial/))
    .rule({ id: 'tt/property-type-matching' }),
  t()
    .should()
    .havePropertyType('errors', arrayOf(isString()))
    .rule({ id: 'tt/property-type-array' }),
  t().should().havePropertyType('enabled', isBoolean()).rule({ id: 'tt/property-type-boolean' }),
  t().should().havePropertyNamed('name').rule({ id: 'tt/have-property' }),
  t().should().notHavePropertyNamed('name', 'id', 'type').rule({ id: 'tt/not-have-property' }),
  t()
    .should()
    .havePropertyMatching(/^on[A-Z]/)
    .rule({ id: 'tt/property-matching' }),
  t()
    .should()
    .notHavePropertyMatching(/^(is|has|on)[A-Z]/)
    .rule({ id: 'tt/not-property-matching' }),
  t().should().haveOnlyReadonlyProperties().rule({ id: 'tt/readonly' }),
  t().should().maxProperties(5).rule({ id: 'tt/max-properties' }),
  t()
    .that()
    .satisfy(
      and(
        areInterfaces(),
        not(areTypeAliases()),
        or(haveProperty('name'), havePropertyOfType('id', isString()), extendType('Error')),
      ),
    )
    .should()
    .satisfy(havePropertyType('name', isString()))
    .andShould()
    .satisfy(conditionHavePropertyNamed('id'))
    .andShould()
    .satisfy(conditionNotHavePropertyNamed('id'))
    .andShould()
    .satisfy(conditionHavePropertyMatching(/^i/))
    .andShould()
    .satisfy(conditionNotHavePropertyMatching(/^i/))
    .andShould()
    .satisfy(haveOnlyReadonlyProperties())
    .andShould()
    .satisfy(maxProperties(1))
    .rule({ id: 'tt/satisfy' }),
  // ── tsconfig() ───────────────────────────────────────────────────────────
  tsconfig(p)
    .requires({
      strict: true,
      noImplicitAny: true,
      strictNullChecks: true,
      noUnusedLocals: true,
      noUnusedParameters: true,
      noImplicitReturns: true,
    })
    .rule({ id: 'ts/strict' }),
  tsconfig(p)
    .requires({
      strict: false,
      alwaysStrict: false,
      useUnknownInCatchVariables: true,
      noUncheckedIndexedAccess: true,
      exactOptionalPropertyTypes: true,
      verbatimModuleSyntax: true,
      isolatedModules: true,
      skipLibCheck: false,
      noEmit: true,
      declaration: false,
      sourceMap: true,
    })
    .rule({ id: 'ts/flags' }),
  tsconfig(p)
    .requires({
      target: 1,
      module: 1,
      moduleResolution: 2,
      jsx: 4,
      lib: ['lib.es5.d.ts'],
      types: ['node'],
      outDir: 'out',
      rootDir: '.',
      baseUrl: '.',
      paths: { '@/*': ['x/*'] },
    })
    .requires({ strict: true })
    .rule({ id: 'ts/values' }),
]
