/**
 * Architecture rules for the eess monorepo — the framework validating itself.
 *
 * Run with the eess-ts CLI: `npx eess-ts check arch.rules.ts` (or
 * `npm run check:arch`). Complements `scripts/check-workspace-integrity.mjs`
 * (package.json declarations); this checks the actual import graph via the AST.
 *
 *  - Kernel purity: @nielspeter/eess imports no ts-morph / picomatch / dialect.
 *  - Dialect isolation: eess-ts / eess-mermaid / eess-md / eess-gherkin never
 *    import each other (siblings on the kernel; only eess-crossvalidate bridges
 *    them).
 */
import {
  workspace,
  project,
  modules,
  not,
  dependOn,
  resideInFile,
  type ExpressionMatcher,
} from '@nielspeter/eess-ts'

const p = workspace([
  'packages/core/tsconfig.build.json',
  'packages/ts/tsconfig.build.json',
  'packages/mermaid/tsconfig.build.json',
  'packages/md/tsconfig.build.json',
  'packages/gherkin/tsconfig.build.json',
  'packages/crossvalidate/tsconfig.build.json',
])

/**
 * ADR-022 clause 3. The md root, and the one edge `honestyAtClose`'s module takes past it: the
 * native engine answers `findState` and `ledgerStats` (ADR-025), asked through eess-md's
 * `native-functions.ts`. The three model edges the debt once held (`label`, `prose`, `task-items`)
 * are paid: those readings are the engine's now, and `ledger.ts` imports none of the three modules.
 * The exclusion matches the edge's message by its module.
 */
const MD_ROOT = '**/packages/md/src/index.ts'
const LEDGER_ENGINE_EDGE = /^ledger\.ts imports "[^"]*\/packages\/md\/src\/native-functions\.ts"/

const only = (pkg: string): string => `**/packages/${pkg}/src/**`
const inPkg = (pkg: string): string => `**/packages/${pkg}/**`

/**
 * ADR-019: a fence's language tag is compared in one place, eess-md's `tagIsLanguage`. This matches
 * a comparison made anywhere else, in three spellings: `x.lang` (or anything built on it) on one side
 * of `===`, `!==`, `==` or `!=`; a method called on `x.lang` (`.toLowerCase()`, `.startsWith(…)`);
 * and `switch (x.lang)`. Asking whether there is a tag at all (`x.lang === null`) is not a comparison
 * of one, so it passes. It reads node kinds by name because the root does not depend on ts-morph.
 *
 * It matches text, not types: any property named `lang` counts, an HTML `document…lang` included,
 * and so does an equality around a call that already delegates (`tagIsLanguage(b.lang, x) === true`).
 * Both go red rather than green, and none exists in any package source today.
 */
const LANG = /\.lang\b/
const NO_TAG = new Set(['null', 'undefined'])
const EQUALITY = new Set(['===', '!==', '==', '!='])
const langTagComparison: ExpressionMatcher = {
  description: 'a comparison of a code block tag (`.lang`) outside tagIsLanguage',
  matches(node) {
    const kind = node.getKindName()
    if (kind !== 'BinaryExpression' && kind !== 'CallExpression' && kind !== 'SwitchStatement') {
      return false
    }
    const parts = node.getChildren().map((c) => c.getText())
    if (kind === 'BinaryExpression') {
      const [left = '', op = '', right = ''] = parts
      if (!EQUALITY.has(op)) return false
      return (LANG.test(left) && !NO_TAG.has(right)) || (LANG.test(right) && !NO_TAG.has(left))
    }
    if (kind === 'CallExpression') return /\.lang[?!]?\.\w+$/.test(parts[0] ?? '')
    if (kind === 'SwitchStatement') return LANG.test(parts[2] ?? '')
    return false
  },
}

/**
 * Plan 0580 D10: eess-md reads HTML tags and attributes in one place, `model/html-attributes.ts`.
 * This matches a regular-expression literal whose source text names an attribute or a link tag
 * (`href`, `src`, `<a`, `<\/a`), any case. What it cannot see (ADR-016 rule 7): a pattern built from
 * a string (`new RegExp('href')`), a search that is no pattern (`includes('href')`), and a pattern
 * that spells the word another way (`h\x72ef`, `[h]ref`, or the owner's own `<(?:a|area)`). A Tier-1 check on the spelled pattern.
 */
const HTML_READ = /href|src|<a|<\\\/a/i
const htmlAttributeRead: ExpressionMatcher = {
  description: 'a regular expression over HTML tags or attributes outside the one HTML reader',
  matches(node) {
    return node.getKindName() === 'RegularExpressionLiteral' && HTML_READ.test(node.getText())
  },
}
// The owner holds no literal HTML_READ matches today (its start pattern is spelled `<(?:a|area)`), so
// this exclusion is not exercised: dropping it stays green until the owner gains such a literal, and
// then the rule reds on the owner itself, loudly, which is the safe direction.
const HTML_READER = '**/packages/md/src/model/html-attributes.ts'

/**
 * Plan 0458 — the document-shape examples under `examples/md/` are built from eess-md's public blocks
 * only (proposal 017, decision 3). Three rules hold it, at Tier 1: what they cannot see is recorded
 * in the plan ("What the rules do not catch") and held by review.
 */
const examples = project('examples/tsconfig.json')
const EXAMPLES_MD = '**/examples/md/**'
const FIXTURE_HELPER = '**/examples/md/fixture.ts'
const blocksOnly =
  'a document-shape example proves the blocks are enough (proposal 017, decision 3); ' +
  'a kernel, dialect-internal, subpath or package-source import is a block eess-md does not offer'

const MEMBER_KINDS = new Set([
  'PropertyAssignment',
  'ShorthandPropertyAssignment',
  'MethodDeclaration',
  'GetAccessor',
  'SetAccessor',
])
const NAME_KINDS = new Set([
  'Identifier',
  'StringLiteral',
  'NoSubstitutionTemplateLiteral',
  'ComputedPropertyName',
])
const RULE_MEMBER = /^(test|evaluate)$/
const ASSIGNMENT = new Set(['=', '??=', '||=', '&&='])

/** A member's name as written, quotes, backticks and computed brackets stripped. Found by kind. */
function memberName(member: {
  getChildren(): readonly {
    getKindName(): string
    getText(): string
    getChildren(): readonly { getText(): string }[]
  }[]
}): string {
  const nameNode = member.getChildren().find((c) => NAME_KINDS.has(c.getKindName()))
  const raw =
    nameNode?.getKindName() === 'ComputedPropertyName'
      ? (nameNode.getChildren()[1]?.getText() ?? '')
      : (nameNode?.getText() ?? '')
  return raw.replace(/^['"`]|['"`]$/g, '')
}

const handBuiltRule: ExpressionMatcher = {
  description:
    'a hand-built predicate, condition or builder (a `test`/`evaluate` member, a class, or a dynamic import)',
  matches(node) {
    const kind = node.getKindName()
    if (kind === 'ClassDeclaration' || kind === 'ClassExpression') return true
    if (kind === 'CallExpression') return node.getChildren()[0]?.getKindName() === 'ImportKeyword'
    if (MEMBER_KINDS.has(kind)) return RULE_MEMBER.test(memberName(node))
    if (kind === 'BinaryExpression') {
      const [left, op] = node.getChildren()
      return (
        ASSIGNMENT.has(op?.getText() ?? '') &&
        /(\.(test|evaluate)|\[['"`](test|evaluate)['"`]\])$/.test(left?.getText() ?? '')
      )
    }
    return false
  },
}

const RULE_CONSTRUCTORS = new Set([
  'definePredicate',
  'defineCondition',
  'createRequire',
  'collectResult',
  'mergeCollectResults',
  'finishPreset',
  'dispatchRule',
  // Module loads that bypass rule 1's import graph through an allowed module (vitest) or none.
  'importActual',
  'importMock',
  'getBuiltinModule',
  'binding',
  'dlopen',
])
const ruleConstructor: ExpressionMatcher = {
  description:
    'a rule constructor, verdict-assembly seam or bypassing module load (definePredicate, defineCondition, createRequire, collectResult, mergeCollectResults, finishPreset, dispatchRule, importActual, importMock, getBuiltinModule)',
  matches(node) {
    const kind = node.getKindName()
    // A banned name as an identifier, or spelled as a string key (`md['collectResult']`).
    if (kind === 'Identifier') return RULE_CONSTRUCTORS.has(node.getText())
    if (kind === 'StringLiteral' || kind === 'NoSubstitutionTemplateLiteral') {
      return RULE_CONSTRUCTORS.has(node.getText().slice(1, -1))
    }
    return false
  },
}

export default [
  // Plan 0458, rule 1 (two halves, one id): an example imports eess-md's root, vitest and the
  // fixture helper, nothing else; only the helper may import Node's modules.
  modules(examples)
    .that()
    .resideInFolder(EXAMPLES_MD)
    .satisfy(not(resideInFile(FIXTURE_HELPER)))
    .should()
    .onlyImportFrom('@nielspeter/eess-md', 'vitest', FIXTURE_HELPER)
    .rule({ id: 'eess/examples-md-public-blocks-only', because: blocksOnly }),
  modules(examples)
    .that()
    .resideInFile(FIXTURE_HELPER)
    .should()
    .onlyImportFrom('node:{*,*/*}')
    .rule({ id: 'eess/examples-md-public-blocks-only', because: blocksOnly }),
  // Rule 1's complement: an example that imports no block at all judges by other means.
  modules(examples)
    .that()
    .resideInFolder(EXAMPLES_MD)
    .satisfy(not(resideInFile(FIXTURE_HELPER)))
    .notImportFromWithOptions(['@nielspeter/eess-md'], { ignoreTypeImports: true })
    .should()
    .notExist()
    .rule({
      id: 'eess/examples-md-uses-a-block',
      because:
        'an example that imports no value from eess-md cannot prove the blocks are enough (a type-only import does not count)',
    }),
  // Rule 2: no predicate, condition or builder built by hand, which needs no import at all.
  modules(examples).that().resideInFolder(EXAMPLES_MD).should().notContain(handBuiltRule).rule({
    id: 'eess/examples-md-no-hand-built-rules',
    because:
      'an example composes blocks; a hand-built predicate or condition proves nothing about them (proposal 017, decision 3)',
  }),
  // Rule 3: the rule constructors and verdict-assembly seams, banned by name whatever their import.
  modules(examples).that().resideInFolder(EXAMPLES_MD).should().notContain(ruleConstructor).rule({
    id: 'eess/examples-md-no-rule-constructors',
    because:
      'decision 3 bans constructing a predicate or condition, and a verdict assembled by hand bypasses the blocks',
  }),

  // Kernel purity — @nielspeter/eess depends on nothing dialect-specific.
  modules(p)
    .that()
    .resideInFolder(only('core'))
    .should()
    .notImportFrom('**/ts-morph/**', '**/picomatch/**')
    .rule({
      id: 'eess/kernel-no-engine-deps',
      because: 'the kernel must stay dialect-independent',
    }),

  // ADR-002 — all AST work goes through ts-morph; never the raw compiler API.
  modules(p)
    .that()
    .resideInFolder('**/packages/*/src/**')
    .should()
    .notImportFrom('**/node_modules/typescript/**')
    .rule({
      id: 'eess/adr002-no-raw-typescript',
      because: 'ADR-002: ts-morph is the sole AST engine; the raw typescript API is banned',
    }),
  modules(p)
    .that()
    .resideInFolder(only('core'))
    .should()
    .notImportFrom(
      inPkg('ts'),
      inPkg('mermaid'),
      inPkg('md'),
      inPkg('gherkin'),
      inPkg('crossvalidate'),
    )
    .rule({ id: 'eess/kernel-no-dialects', because: 'the kernel must not depend on any dialect' }),

  // Dialect isolation — siblings never import each other.
  modules(p)
    .that()
    .resideInFolder(only('ts'))
    .should()
    .notImportFrom(inPkg('mermaid'), inPkg('md'), inPkg('gherkin'))
    .rule({ id: 'eess/ts-isolated', because: 'dialects are siblings, not cross-dependent' }),
  modules(p)
    .that()
    .resideInFolder(only('mermaid'))
    .should()
    .notImportFrom(inPkg('ts'), inPkg('md'), inPkg('gherkin'))
    .rule({ id: 'eess/mermaid-isolated', because: 'dialects are siblings, not cross-dependent' }),
  modules(p)
    .that()
    .resideInFolder(only('md'))
    .should()
    .notImportFrom(inPkg('ts'), inPkg('mermaid'), inPkg('gherkin'))
    .rule({ id: 'eess/md-isolated', because: 'dialects are siblings, not cross-dependent' }),
  modules(p)
    .that()
    .resideInFolder(only('gherkin'))
    .should()
    .notImportFrom(inPkg('ts'), inPkg('mermaid'), inPkg('md'))
    .rule({ id: 'eess/gherkin-isolated', because: 'dialects are siblings, not cross-dependent' }),

  // Plan 0404 — eess-md's link conditions and predicates resolve links through
  // resolveLink, not with path arithmetic of their own. A condition or predicate
  // module that imports from `model/resolve-link.ts` is selected, and must not
  // also import a `path` module, under any of its spellings. Plan 0406 widened
  // it to predicates/, and plan 0549 to builders/: the importers today are
  // conditions/resolve.ts, conditions/linked-back.ts, predicates/live-target.ts
  // and builders/mentions.ts. Only if all four stop importing it does the
  // selection empty, and the rule fail with the zero-examined finding.
  //
  // What it cannot see, stated rather than implied (ADR-016 rule 7):
  //  - a module that re-implements resolution and never imports resolve-link.ts
  //    is not selected at all — the case proposal 013's survey found in a
  //    consumer's custom rule; nothing structural catches that;
  //  - a type re-export from resolve-link.ts keeps a file selected even if it
  //    stops calling resolveLink, so such a file is guarded only by the ban;
  //  - a copy written with string operations instead of a `path` module passes.
  // It is a Tier-1 check on the conditions' imports, not proof that only one
  // resolver exists.
  modules(p)
    .that()
    .resideInFile('**/packages/md/src/{conditions,predicates,builders}/*.ts')
    .and()
    .importFrom('**/packages/md/src/model/resolve-link.ts')
    .should()
    .notImportFrom('node:path', 'path', 'node:path/posix', 'path/posix')
    .rule({
      id: 'eess/md-one-link-resolver',
      because:
        'a link condition doing its own path arithmetic is a second resolver, and two resolvers disagree about where a link points',
      suggestion:
        'resolve the link with resolveLink() from model/resolve-link.ts, and keep path arithmetic there',
    }),

  // Plan 0624 — one reading of a document's field. `haveField`'s predicate and condition, the public
  // `resolveFieldValue` (re-exported by src/index.ts) and `agreeWithFolder` all decide through one
  // verdict. That verdict, and the resolver of a field's occurrences beneath it, are the native
  // engine's now (eess-md-native's `field_reading`, ADR-025): `resolveFieldValue` is one engine call
  // in `native-functions.ts`, and model/field-verdict.ts holds only the reading's types. The rule that
  // held the JavaScript resolver's import edges, `eess/md-one-field-resolver`, went with
  // model/field-resolve.ts: no module of the package resolves a field, so there is no edge to hold.
  // The rule below still holds the verdict's module to its importers.
  //
  // It selects its guarded file by path, so it stays selected when every importer goes: a file
  // nobody imports passes `onlyBeImportedVia` (bug 0015's disclosure, not a failure), so it also
  // asserts `beImported()`, and an orphaned or bypassed copy reds. A renamed file empties the
  // selection, and the zero-examined finding says so. A type-only import counts as an importer, so a
  // new builder that only names `FieldVerdict` reds too: the safe direction.
  //
  // What it cannot see, stated rather than implied (ADR-016 rule 7):
  //  - a second reading that never imports the file;
  //  - an importer outside the build tsconfigs this workspace reads (tests, scripts).
  // Tier 1, on imports; that the readings agree is Tier 2, the agreement test in
  // packages/md/tests/builders/resolve-field-value.test.ts.
  modules(p)
    .that()
    .resideInFile('**/packages/md/src/model/field-verdict.ts')
    .should()
    .onlyBeImportedVia(
      '**/packages/md/src/builders/have-field.ts',
      '**/packages/md/src/conditions/agree-with-folder.ts',
      '**/packages/md/src/index.ts',
    )
    .andShould()
    .beImported()
    .rule({
      id: 'eess/md-one-field-verdict',
      because:
        "every reader of a document's field decides through one verdict, so a view and the gate cannot disagree",
      suggestion:
        'import resolveFieldValue from the eess-md root, or decide inside haveField; add a new importer here only with a reason',
    }),

  // PR #252's architect review — eess-md's layers run model → predicates → conditions → builders.
  // A model or predicate module that imports a condition or a builder inverts that, which is how a
  // predicate came to import `titleFault` from conditions/structure.ts before this rule existed.
  modules(p)
    .that()
    .resideInFile('**/packages/md/src/{model,predicates}/*.ts')
    .should()
    .notImportFrom('**/packages/md/src/conditions/**', '**/packages/md/src/builders/**')
    .rule({
      id: 'eess/md-layers-point-down',
      because:
        "eess-md's model and predicates sit below its conditions and builders; an import upward makes the layers a cycle",
      suggestion: 'move what both layers need into packages/md/src/model, and import it from there',
    }),

  // ADR-022 clause 3 — eess-md's presets are built from the md root and the kernel root only, the
  // blocks an adopter has. Any other import is an edge into eess-md's own modules or the kernel's
  // `/internal`, which an adopter is not promised. Type imports count: a type the root does not
  // export is a block it does not offer. Third-party packages and Node builtins are refused too:
  // the root names the parsed tree (`MdDocument['root']`), and a preset reads the disk through
  // `corpus()`, so neither is needed, and none is imported today.
  //
  // One part of the kernel's `/internal` is allowed: the seam's recorder (ADR-025), `nativeCalled`
  // and `nativeEnginePreset` (which records a preset's call and finishes the engine's receipt). Each
  // preset records its own call where it is defined, as the kernel's exported functions record
  // theirs, so the engine judges it however it is imported. It is no block a preset is built from,
  // and every other `/internal` import is plumbing all the same; that the recorder is the only part
  // used is held by review, since the rule sees the module and not the symbol.
  //
  // `honestyAtClose`'s debt is paid: its three model edges (`label`, `prose`, `task-items`) went
  // with the JavaScript readings they reached, so their exclusions and the three pins that kept the
  // exclusions current are deleted. One edge stays, matched by its exact module so any other edge
  // from ledger.ts still reds: `findState` and `ledgerStats` are the engine's answers, asked through
  // eess-md's `native-functions.ts`. A stale exclusion prints an "Unused exclusion" warning and does
  // not red (ADR-018 is Proposed), so the rule after this one pins the edge: once it goes, the pin
  // reds, and the pin and its exclusion go together.
  //
  // What it cannot see (ADR-016 rule 7): a dynamic import of a computed string
  // (`const s = '../model/x.js'; import(s)`) is no edge to eess-ts, here or in any edge rule.
  modules(p)
    .that()
    .resideInFolder('**/packages/md/src/rules/**')
    .should()
    .onlyImportFrom(MD_ROOT, '@nielspeter/eess', '@nielspeter/eess/internal')
    .excluding(LEDGER_ENGINE_EDGE)
    .expectAllExcluded()
    .rule({
      id: 'md/rules-import-only-the-root',
      because:
        "ADR-022: a preset under rules/* is built from eess-md's public root, as an adopter's rule is; an internal import is a block the root does not offer (the kernel's /internal is allowed for the seam's recorder alone, ADR-025)",
      suggestion:
        "import it from '../index.js', or build it from root blocks; if the root lacks a block, add one whose every value the caller names (ADR-022 clause 1), never plumbing",
    }),
  modules(p)
    .that()
    .resideInFile('**/packages/md/src/rules/ledger.ts')
    .should()
    .satisfy(dependOn('**/packages/md/src/native-functions.ts'))
    .rule({
      id: 'md/rules-ledger-engine-edge-is-current',
      because:
        "ADR-022: ledger.ts's import of native-functions.ts is excluded from md/rules-import-only-the-root; once it is gone the exclusion would let it back silently",
      suggestion:
        "delete LEDGER_ENGINE_EDGE in arch.rules.ts, with this pin and the rule's exclusion, together",
    }),

  // ADR-019 C3 — one owner of the tag comparison. What it cannot see, stated rather than implied
  // (ADR-016 rule 7): the tag passed as an argument, or used as an operand of anything but an
  // equality (`/^mermaid$/i.test(b.lang ?? '')`, `tags.includes(b.lang)`, `map.get(b.lang)`,
  // `b.lang in TAGS`); the tag read into a variable first (`const { lang } = b`) and compared there;
  // and `b['lang']`. A Tier-1 check on the spelled comparison, not proof that only one exists.
  modules(p)
    .that()
    .resideInFolder('**/packages/*/src/**')
    .should()
    .notContain(langTagComparison)
    .rule({
      id: 'eess/one-code-block-tag-comparison',
      because:
        'ADR-019: a language tag is compared in any letter case and nothing else, in one place, so two readers never answer "is this mermaid?" differently',
      suggestion:
        'call tagIsLanguage(block.lang, language) from @nielspeter/eess-md/internal (inside eess-md, from model/code-block-tag.js)',
    }),

  // Plan 0580 D10 — one reader of HTML tags and attributes in eess-md (matcher and blind spots above).
  modules(p)
    .that()
    .resideInFolder('**/packages/md/src/**')
    .and()
    .satisfy(not(resideInFile(HTML_READER)))
    .should()
    .notContain(htmlAttributeRead)
    .rule({
      id: 'md/one-html-attribute-reader',
      because:
        'plan 0580: an HTML tag is read in one place, so mentions() and links() never disagree about what an <a href> is (bug 0593 was a second reader that did)',
      suggestion:
        'read the tag with readHtmlNode() and attributeOf() from model/html-attributes.js, and add what is missing there',
    }),
]
