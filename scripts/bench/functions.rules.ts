// The 110 function rules of the README's speed rows (functions(): predicates, conditions, the
// presets), each written to find something, over the project whose tsconfig EESS_BENCH_TSCONFIG names
// (run.mjs sets it). A benchmark, not a gate: every run exits 1 with thousands of findings.
import {
  project,
  workspace,
  functions,
  silent,
  not,
  or,
  and,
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
  areAsync,
  areExported,
  arePrivate,
  areOfKind,
  haveNameMatching,
  haveRestParameter,
  haveComplexity,
  haveMoreFunctionLinesThan,
  isString,
  matching,
  functionBeAsync,
  functionNotContain,
} from '@nielspeter/eess-ts'
import {
  functionNoEval,
  functionNoFunctionConstructor,
  functionNoProcessEnv,
  functionNoConsoleLog,
  functionNoConsole,
  functionNoJsonParse,
} from '@nielspeter/eess-ts/rules/security'
import {
  functionNoGenericErrors,
  functionNoTypeErrors,
  functionNoSilentCatch,
} from '@nielspeter/eess-ts/rules/errors'
import {
  functionNoTypeAssertions,
  functionNoNonNullAssertions,
} from '@nielspeter/eess-ts/rules/typescript'
import { noStubComments, noEmptyBodies } from '@nielspeter/eess-ts/rules/hygiene'
import { mustCall } from '@nielspeter/eess-ts/rules/architecture'
import {
  maxFunctionComplexity,
  maxFunctionLines,
  maxFunctionParameters,
} from '@nielspeter/eess-ts/rules/metrics'
const tsconfigPath = process.env.EESS_BENCH_TSCONFIG
if (!tsconfigPath)
  throw new Error('set EESS_BENCH_TSCONFIG to the tsconfig.json of the project to check')
const p = project(tsconfigPath)
const f = () => functions(p)
export default [
  f().should().notExist().rule({
    id: 'fn/001-model',
    because: 'reason of model',
    suggestion: 'do the other thing (1)',
    docs: 'docs/rules.md#model',
  }),
  functions(p, { includeMethods: false })
    .should()
    .notExist()
    .rule({ id: 'fn/002-model-no-methods' }),
  functions(p, { includeObjectLiteralFunctions: true })
    .should()
    .notExist()
    .because('rule 3 says why')
    .rule({ id: 'fn/003-model-literals' }),
  functions(p, { includeMethods: false, includeObjectLiteralFunctions: true })
    .should()
    .notExist()
    .rule({
      id: 'fn/004-model-literals-only',
      because: 'reason of model-literals-only',
      suggestion: 'do the other thing (4)',
      docs: 'docs/rules.md#model-literals-only',
    }),
  f().that().resideInFolder('**/src/**').should().notExist().rule({ id: 'fn/005-p-folder' }),
  f()
    .that()
    .resideInFile('**/index.ts')
    .should()
    .notExist()
    .because('rule 6 says why')
    .rule({ id: 'fn/006-p-file' }),
  f()
    .that()
    .haveNameMatching(/^(get|set|is|has)[A-Z]/)
    .should()
    .notExist()
    .rule({
      id: 'fn/007-p-name-regex',
      because: 'reason of p-name-regex',
      suggestion: 'do the other thing (7)',
      docs: 'docs/rules.md#p-name-regex',
    }),
  f().that().haveNameMatching('Error$').should().notExist().rule({ id: 'fn/008-p-name-string' }),
  f()
    .that()
    .haveNameMatching(/handler|parse/i)
    .should()
    .notExist()
    .because('rule 9 says why')
    .rule({ id: 'fn/009-p-name-regex-i' }),
  f().that().haveNameStartingWith('create').should().notExist().rule({
    id: 'fn/010-p-name-starts',
    because: 'reason of p-name-starts',
    suggestion: 'do the other thing (10)',
    docs: 'docs/rules.md#p-name-starts',
  }),
  f().that().haveNameEndingWith('s').should().notExist().rule({ id: 'fn/011-p-name-ends' }),
  f()
    .that()
    .areExported()
    .should()
    .notExist()
    .because('rule 12 says why')
    .rule({ id: 'fn/012-p-exported' }),
  f().that().areNotExported().should().notExist().rule({
    id: 'fn/013-p-not-exported',
    because: 'reason of p-not-exported',
    suggestion: 'do the other thing (13)',
    docs: 'docs/rules.md#p-not-exported',
  }),
  f().that().arePublic().should().notExist().rule({ id: 'fn/014-p-public' }),
  f()
    .that()
    .areProtected()
    .should()
    .notExist()
    .because('rule 15 says why')
    .rule({ id: 'fn/015-p-protected' }),
  f().that().arePrivate().should().notExist().rule({
    id: 'fn/016-p-private',
    because: 'reason of p-private',
    suggestion: 'do the other thing (16)',
    docs: 'docs/rules.md#p-private',
  }),
  f().that().areAsync().should().notExist().rule({ id: 'fn/017-p-async' }),
  f()
    .that()
    .areNotAsync()
    .should()
    .notExist()
    .because('rule 18 says why')
    .rule({ id: 'fn/018-p-not-async' }),
  f().that().areOfKind('method', 'constructor').should().notExist().rule({
    id: 'fn/019-p-kind-method-ctor',
    because: 'reason of p-kind-method-ctor',
    suggestion: 'do the other thing (19)',
    docs: 'docs/rules.md#p-kind-method-ctor',
  }),
  f()
    .that()
    .areOfKind('getter', 'setter')
    .should()
    .notExist()
    .rule({ id: 'fn/020-p-kind-accessors' }),
  f()
    .that()
    .areOfKind('property')
    .should()
    .notExist()
    .because('rule 21 says why')
    .rule({ id: 'fn/021-p-kind-property' }),
  f().that().areNotOfKind('function').should().notExist().rule({
    id: 'fn/022-p-not-kind-function',
    because: 'reason of p-not-kind-function',
    suggestion: 'do the other thing (22)',
    docs: 'docs/rules.md#p-not-kind-function',
  }),
  f().that().haveParameterCount(2).should().notExist().rule({ id: 'fn/023-p-param-count' }),
  f()
    .that()
    .haveParameterCount(1)
    .should()
    .notExist()
    .because('rule 24 says why')
    .rule({ id: 'fn/024-p-param-count-1' }),
  f().that().haveParameterCountGreaterThan(3).should().notExist().rule({
    id: 'fn/025-p-param-gt',
    because: 'reason of p-param-gt',
    suggestion: 'do the other thing (25)',
    docs: 'docs/rules.md#p-param-gt',
  }),
  f().that().haveParameterCountLessThan(1).should().notExist().rule({ id: 'fn/026-p-param-lt' }),
  f()
    .that()
    .haveParameterNamed('options')
    .should()
    .notExist()
    .because('rule 27 says why')
    .rule({ id: 'fn/027-p-param-named' }),
  f().that().haveRestParameter().should().notExist().rule({
    id: 'fn/028-p-rest',
    because: 'reason of p-rest',
    suggestion: 'do the other thing (28)',
    docs: 'docs/rules.md#p-rest',
  }),
  f().that().haveOptionalParameter().should().notExist().rule({ id: 'fn/029-p-optional' }),
  f()
    .that()
    .haveParameterNameMatching(/^_|^\{/)
    .should()
    .notExist()
    .because('rule 30 says why')
    .rule({ id: 'fn/030-p-param-name-regex' }),
  f().that().satisfy(not(areAsync())).should().notExist().rule({
    id: 'fn/031-p-not',
    because: 'reason of p-not',
    suggestion: 'do the other thing (31)',
    docs: 'docs/rules.md#p-not',
  }),
  f()
    .that()
    .satisfy(or(areAsync(), haveNameMatching(/^use/), areOfKind('getter')))
    .should()
    .notExist()
    .rule({ id: 'fn/032-p-or' }),
  f()
    .that()
    .satisfy(and(areExported(), haveRestParameter()))
    .should()
    .notExist()
    .because('rule 33 says why')
    .rule({ id: 'fn/033-p-and' }),
  f()
    .that()
    .satisfy(not(or(areExported(), arePrivate())))
    .should()
    .notExist()
    .rule({
      id: 'fn/034-p-not-or',
      because: 'reason of p-not-or',
      suggestion: 'do the other thing (34)',
      docs: 'docs/rules.md#p-not-or',
    }),
  f()
    .that()
    .satisfy(haveComplexity({ greaterThan: 4 }))
    .should()
    .notExist()
    .rule({ id: 'fn/035-p-complexity' }),
  f()
    .that()
    .satisfy(haveMoreFunctionLinesThan(25))
    .should()
    .notExist()
    .because('rule 36 says why')
    .rule({ id: 'fn/036-p-lines' }),
  f()
    .that()
    .areExported()
    .and()
    .areAsync()
    .and()
    .haveParameterCountGreaterThan(1)
    .should()
    .notExist()
    .rule({
      id: 'fn/037-p-chain',
      because: 'reason of p-chain',
      suggestion: 'do the other thing (37)',
      docs: 'docs/rules.md#p-chain',
    }),
  f()
    .that()
    .areOfKind('method', 'getter', 'setter')
    .should()
    .notExist()
    .rule({ id: 'fn/038-p-literal-kinds' }),
  functions(p, { includeObjectLiteralFunctions: true })
    .that()
    .areOfKind('function')
    .and()
    .areNotExported()
    .and()
    .haveNameMatching(/[.\[]/)
    .should()
    .notExist()
    .because('rule 39 says why')
    .rule({ id: 'fn/039-p-literals-method' }),
  f()
    .that()
    .areAsync()
    .should()
    .notExist()
    .excluding(
      /^[a-m]/,
      'run',
      silent(/never-matches-anything/, 'the bench measures an entry that matches nothing'),
    )
    .rule({
      id: 'fn/040-p-excluding',
      because: 'reason of p-excluding',
      suggestion: 'do the other thing (40)',
      docs: 'docs/rules.md#p-excluding',
    }),
  f()
    .that()
    .resideInFolder('**/src/**')
    .and()
    .haveNameMatching(/^[a-c]/)
    .expectNonEmpty()
    .should()
    .beExported()
    .rule({ id: 'fn/041-p-expect-non-empty' }),
  f().should().beExported().because('rule 42 says why').rule({ id: 'fn/042-c-be-exported' }),
  f()
    .that()
    .haveNameMatching(/^(get|load|fetch|read)/)
    .should()
    .beAsync()
    .rule({
      id: 'fn/043-c-be-async',
      because: 'reason of c-be-async',
      suggestion: 'do the other thing (43)',
      docs: 'docs/rules.md#c-be-async',
    }),
  f()
    .should()
    .haveNameMatching(/^[a-z_$]/)
    .rule({ id: 'fn/044-c-name' }),
  f()
    .that()
    .areExported()
    .should()
    .resideInFile('**/src/**')
    .because('rule 45 says why')
    .rule({ id: 'fn/045-c-in-file' }),
  f().that().areAsync().should().resideInFolder('**/src/*').rule({
    id: 'fn/046-c-in-folder',
    because: 'reason of c-in-folder',
    suggestion: 'do the other thing (46)',
    docs: 'docs/rules.md#c-in-folder',
  }),
  f().should().notHaveEmptyBody().rule({ id: 'fn/047-c-not-empty' }),
  f()
    .should()
    .satisfy(noEmptyBodies())
    .because('rule 48 says why')
    .rule({ id: 'fn/048-c-no-empty-bodies' }),
  f().should().satisfy(noStubComments()).rule({
    id: 'fn/049-c-stub',
    because: 'reason of c-stub',
    suggestion: 'do the other thing (49)',
    docs: 'docs/rules.md#c-stub',
  }),
  f()
    .should()
    .satisfy(noStubComments(/@ts-|eslint-disable|istanbul|c8 ignore/))
    .rule({ id: 'fn/050-c-stub-custom' }),
  f()
    .should()
    .notContain(comment(/NOTE|https?:/))
    .because('rule 51 says why')
    .rule({ id: 'fn/051-c-comment-regex' }),
  f().should().notContain(comment('@')).rule({
    id: 'fn/052-c-comment-string',
    because: 'reason of c-comment-string',
    suggestion: 'do the other thing (52)',
    docs: 'docs/rules.md#c-comment-string',
  }),
  f().that().areExported().should().contain(comment(/./)).rule({ id: 'fn/053-c-contain-comment' }),
  f()
    .should()
    .notContain(call('parseInt'))
    .because('rule 54 says why')
    .rule({ id: 'fn/054-c-call-string' }),
  f()
    .should()
    .notContain(call(/^(console|JSON|Object|Array|Promise)\./))
    .rule({
      id: 'fn/055-c-call-regex',
      because: 'reason of c-call-regex',
      suggestion: 'do the other thing (55)',
      docs: 'docs/rules.md#c-call-regex',
    }),
  f()
    .should()
    .notContain(call(/^this\.[a-z]+$/))
    .rule({ id: 'fn/056-c-call-this' }),
  f()
    .that()
    .areOfKind('method')
    .should()
    .contain(call(/./))
    .because('rule 57 says why')
    .rule({ id: 'fn/057-c-contain-call' }),
  f().should().notContain(access('process.env')).rule({
    id: 'fn/058-c-access-string',
    because: 'reason of c-access-string',
    suggestion: 'do the other thing (58)',
    docs: 'docs/rules.md#c-access-string',
  }),
  f()
    .should()
    .notContain(access(/^this\.[A-Za-z_]+$/))
    .rule({ id: 'fn/059-c-access-regex' }),
  f()
    .that()
    .areOfKind('method', 'getter', 'setter')
    .should()
    .contain(access(/^this\./))
    .because('rule 60 says why')
    .rule({ id: 'fn/060-c-contain-access' }),
  f().should().notContain(newExpr('Error')).rule({
    id: 'fn/061-c-new-string',
    because: 'reason of c-new-string',
    suggestion: 'do the other thing (61)',
    docs: 'docs/rules.md#c-new-string',
  }),
  f()
    .should()
    .notContain(newExpr(/Error$|^Map$|^Set$|Promise/))
    .rule({ id: 'fn/062-c-new-regex' }),
  f()
    .should()
    .notContain(property('type'))
    .because('rule 63 says why')
    .rule({ id: 'fn/063-c-property-name' }),
  f()
    .should()
    .notContain(property(/^(on[A-Z]|method|status|name)/))
    .rule({
      id: 'fn/064-c-property-regex',
      because: 'reason of c-property-regex',
      suggestion: 'do the other thing (64)',
      docs: 'docs/rules.md#c-property-regex',
    }),
  f().should().notContain(property(/./, true)).rule({ id: 'fn/065-c-property-true' }),
  f()
    .should()
    .notContain(property(/./, 0))
    .because('rule 66 says why')
    .rule({ id: 'fn/066-c-property-number' }),
  f().should().notContain(property('type', 'object')).rule({
    id: 'fn/067-c-property-string',
    because: 'reason of c-property-string',
    suggestion: 'do the other thing (67)',
    docs: 'docs/rules.md#c-property-string',
  }),
  f()
    .should()
    .notContain(property(/./, /^['"`]/))
    .rule({ id: 'fn/068-c-property-value-regex' }),
  f()
    .should()
    .notContain(jsxElement('div'))
    .because('rule 69 says why')
    .rule({ id: 'fn/069-c-jsx-element' }),
  f()
    .should()
    .notContain(jsxElement(/^[A-Z]/))
    .rule({
      id: 'fn/070-c-jsx-element-regex',
      because: 'reason of c-jsx-element-regex',
      suggestion: 'do the other thing (70)',
      docs: 'docs/rules.md#c-jsx-element-regex',
    }),
  f().should().notContain(jsxText()).rule({ id: 'fn/071-c-jsx-text' }),
  f()
    .should()
    .notContain(typeAssertion())
    .because('rule 72 says why')
    .rule({ id: 'fn/072-c-type-assertion' }),
  f()
    .should()
    .notContain(typeAssertion({ allowConst: false }))
    .rule({
      id: 'fn/073-c-type-assertion-const',
      because: 'reason of c-type-assertion-const',
      suggestion: 'do the other thing (73)',
      docs: 'docs/rules.md#c-type-assertion-const',
    }),
  f().should().notContain(nonNullAssertion()).rule({ id: 'fn/074-c-non-null' }),
  f()
    .that()
    .haveNameMatching(/parse|number|count/i)
    .should()
    .useInsteadOf(call('parseInt'), call(/^Number/))
    .because('rule 75 says why')
    .rule({ id: 'fn/075-c-use-instead' }),
  f().should().notContain(expression('JSON.parse')).rule({
    id: 'fn/076-c-expression-string',
    because: 'reason of c-expression-string',
    suggestion: 'do the other thing (76)',
    docs: 'docs/rules.md#c-expression-string',
  }),
  f()
    .should()
    .notContain(expression(/typeof \w+ === 'string'/))
    .rule({ id: 'fn/077-c-expression-regex' }),
  f()
    .should()
    .notContain(expression(/\bthis\.\w+\(/))
    .because('rule 78 says why')
    .rule({ id: 'fn/078-c-expression-this-call' }),
  f()
    .should()
    .notContain(expression(/\$\{[^}]*\}/))
    .rule({
      id: 'fn/079-c-expression-template',
      because: 'reason of c-expression-template',
      suggestion: 'do the other thing (79)',
      docs: 'docs/rules.md#c-expression-template',
    }),
  f()
    .should()
    .notContain(expression(/TODO|NOTE|eslint|@ts-/))
    .rule({ id: 'fn/080-c-expression-comment-text' }),
  f()
    .should()
    .notContain(expression('await '))
    .because('rule 81 says why')
    .rule({ id: 'fn/081-c-expression-await' }),
  f()
    .should()
    .notContain(expression(/return new \w+/))
    .rule({
      id: 'fn/082-c-expression-return-new',
      because: 'reason of c-expression-return-new',
      suggestion: 'do the other thing (82)',
      docs: 'docs/rules.md#c-expression-return-new',
    }),
  f().should().notContain(expression('typeof')).rule({ id: 'fn/083-c-expression-keyword' }),
  f()
    .should()
    .notContain(expression(/\b(SELECT|INSERT|UPDATE|DELETE)\b[^;]*\b(FROM|INTO|SET)\b/))
    .because('rule 84 says why')
    .rule({ id: 'fn/084-c-expression-sql' }),
  f()
    .that()
    .areOfKind('getter', 'method')
    .should()
    .contain(expression(/return/))
    .rule({
      id: 'fn/085-c-contain-expression',
      because: 'reason of c-contain-expression',
      suggestion: 'do the other thing (85)',
      docs: 'docs/rules.md#c-contain-expression',
    }),
  f().should().satisfy(functionNoEval()).rule({ id: 'fn/086-c-no-eval' }),
  f()
    .should()
    .satisfy(functionNoFunctionConstructor())
    .because('rule 87 says why')
    .rule({ id: 'fn/087-c-no-function-ctor' }),
  f().should().satisfy(functionNoProcessEnv()).rule({
    id: 'fn/088-c-no-process-env',
    because: 'reason of c-no-process-env',
    suggestion: 'do the other thing (88)',
    docs: 'docs/rules.md#c-no-process-env',
  }),
  f().should().satisfy(functionNoConsoleLog()).rule({ id: 'fn/089-c-no-console-log' }),
  f()
    .should()
    .satisfy(functionNoConsole())
    .because('rule 90 says why')
    .rule({ id: 'fn/090-c-no-console' }),
  f().should().satisfy(functionNoJsonParse()).rule({
    id: 'fn/091-c-no-json-parse',
    because: 'reason of c-no-json-parse',
    suggestion: 'do the other thing (91)',
    docs: 'docs/rules.md#c-no-json-parse',
  }),
  f().should().satisfy(functionNoGenericErrors()).rule({ id: 'fn/092-c-no-generic-errors' }),
  f()
    .should()
    .satisfy(functionNoTypeErrors())
    .because('rule 93 says why')
    .rule({ id: 'fn/093-c-no-type-errors' }),
  f().should().satisfy(functionNoSilentCatch()).rule({
    id: 'fn/094-c-no-silent-catch',
    because: 'reason of c-no-silent-catch',
    suggestion: 'do the other thing (94)',
    docs: 'docs/rules.md#c-no-silent-catch',
  }),
  f().should().satisfy(functionNoTypeAssertions()).rule({ id: 'fn/095-c-no-type-assertions' }),
  f()
    .should()
    .satisfy(functionNoNonNullAssertions())
    .because('rule 96 says why')
    .rule({ id: 'fn/096-c-no-non-null' }),
  f()
    .that()
    .areOfKind('method', 'constructor')
    .should()
    .satisfy(mustCall(/^(this|super)\b/))
    .rule({
      id: 'fn/097-c-must-call',
      because: 'reason of c-must-call',
      suggestion: 'do the other thing (97)',
      docs: 'docs/rules.md#c-must-call',
    }),
  f().should().satisfy(maxFunctionComplexity(3)).rule({ id: 'fn/098-c-max-complexity' }),
  f()
    .should()
    .satisfy(maxFunctionLines(10))
    .because('rule 99 says why')
    .rule({ id: 'fn/099-c-max-lines' }),
  f().should().satisfy(maxFunctionParameters(2)).rule({
    id: 'fn/100-c-max-parameters',
    because: 'reason of c-max-parameters',
    suggestion: 'do the other thing (100)',
    docs: 'docs/rules.md#c-max-parameters',
  }),
  f()
    .that()
    .areExported()
    .should()
    .withCondition(functionBeAsync())
    .rule({ id: 'fn/101-c-with-condition' }),
  f()
    .should()
    .satisfy(functionNotContain(newExpr('Promise')))
    .because('rule 102 says why')
    .rule({ id: 'fn/102-c-fn-not-contain' }),
  f()
    .that()
    .areNotOfKind('method', 'constructor', 'getter', 'setter', 'property')
    .should()
    .beExported()
    .andShould()
    .notContain(call('require'))
    .rule({
      id: 'fn/103-c-two-conditions',
      because: 'reason of c-two-conditions',
      suggestion: 'do the other thing (103)',
      docs: 'docs/rules.md#c-two-conditions',
    }),
  functions(p, { includeObjectLiteralFunctions: true })
    .that()
    .haveNameMatching(/[.\[]/)
    .should()
    .notContain(call(/./))
    .rule({ id: 'fn/104-c-literals-not-contain' }),
  functions(p, { includeObjectLiteralFunctions: true })
    .should()
    .satisfy(maxFunctionLines(3))
    .andShould()
    .satisfy(maxFunctionComplexity(1))
    .because('rule 105 says why')
    .rule({ id: 'fn/105-c-literals-metrics' }),
  f()
    .that()
    .haveReturnType(/Promise/)
    .should()
    .notExist()
    .rule({
      id: 'fn/106-p-return-type',
      because: 'reason of p-return-type',
      suggestion: 'do the other thing (106)',
      docs: 'docs/rules.md#p-return-type',
    }),
  f()
    .that()
    .haveParameterOfType(0, isString())
    .should()
    .notExist()
    .rule({ id: 'fn/107-p-param-of-type' }),
  f()
    .that()
    .areAsync()
    .should()
    .haveReturnTypeMatching(matching(/Promise/))
    .because('rule 108 says why')
    .rule({ id: 'fn/108-c-return-type-matching' }),
  f().that().haveParameterCountGreaterThan(0).should().acceptParameterOfType(isString()).rule({
    id: 'fn/109-c-accept-param',
    because: 'reason of c-accept-param',
    suggestion: 'do the other thing (109)',
    docs: 'docs/rules.md#c-accept-param',
  }),
  f().should().notAcceptParameterOfType(isString()).rule({ id: 'fn/110-c-not-accept-param' }),
]
