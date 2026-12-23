/**
 * What Python's builders say of a step, a function and an option where TypeScript's own words do not read in Python
 * (plan 0686, task 82): one that writes a call as TypeScript does, or says what a TypeScript author does. Every other
 * doc is TypeScript's first paragraph, its names spelled as Python's (`pythonDoc`). An entry here is by the
 * description's name (`DocsRuleBuilder.haveSection`, `fields`, `LinkResolveOptions.tryIndex`).
 *
 * An entry no builder shows is stale, and a doc that keeps a word of TypeScript's, or the number of a record, is refused,
 * both by name.
 */

/** The names in a doc as Python spells them, of `names`, each to its Python name: within backticks alone, for `check` is also a word. */
export const inPython = (text, names) =>
  text.replace(/`[^`]*`/g, (code) =>
    // `and`, `not` and `is` are English unless they are called.
    code.replace(/([A-Za-z]+)(\()?/g, (found, word, call) =>
      call || !names.get(word)?.endsWith('_') ? (names.get(word) ?? word) + (call ?? '') : found,
    ),
  )

/** What only TypeScript writes. */
const TYPESCRIPT =
  /\b[a-z]+[A-Z]\w*|\b\w+RuleBuilder|\bRegExp\b|\{ |=>|\bundefined\b|\bnull\b|`true`|`false`|\{@link|[Cc]allback|`\/[^`]+\/[a-z]*`|\]\(|`throw`|`\w+: ['"[{]|\bprocess\.|\\\//

/** A record of this repository's, which an author does not have. */
const RECORD = String.raw`\b(?:ADR-|(?:bug|finding|plan|proposal|spike)\s)\d+`

/** A doc as Python's builder shows it; `at` is the name its own words may stand under, `used` is told of each that was, and `faults` of a doc no Python author reads. */
export function pythonDoc(at, doc, names, used, faults) {
  const own = WORDS.get(at)
  if (own !== undefined) {
    used.add(at)
    return own
  }
  if (!doc) return undefined
  const [first] = doc.split(/\n\s*\n/)
  const spelt = inPython(
    first
      .replace(/^(?:Dual-use|Plan \d+)(?: \([^)]*\))?: (\w)/, (_, letter) => letter.toUpperCase())
      .replaceAll('`RegExp`', '`pattern()`')
      .replaceAll('`true`', '`True`')
      .replaceAll('`false`', '`False`')
      // `**/` ends a comment in TypeScript, so its docs write it `**\/`.
      .replaceAll('*\\/', '*/')
      .replace(new RegExp(`\\s\\(${RECORD}[^()]*\\)`, 'g'), ''),
    names,
  )
    .replaceAll('\n', ' ')
    // An option with its value: `rootDir: 'docs'` is `root_dir="docs"`.
    .replace(/`(\w+): '([^'`]*)'`/g, '`$1="$2"`')
  const left = TYPESCRIPT.exec(spelt) ?? new RegExp(RECORD).exec(spelt)
  if (left) faults.push(`${at} says ${JSON.stringify(left[0])}: ${spelt}`)
  return spelt
}

export const WORDS = new Map([
  // ─── The kernel's ───────────────────────────────────────────────────────────────────────────────────────
  [
    'Rule',
    "What every rule writes after its first condition: the kernel's steps; and the terminals, `check()`, `warn()` and `violations()`, which are the runtime's: a chain with no condition has none.",
  ],
  ['TerminalBuilder.because', 'Why the rule holds, said with each finding.'],
  [
    'TerminalBuilder.rule',
    "The rule's id, why it holds, what to do instead, where it is documented, and the line an agent is told (`imperative`).",
  ],
  [
    'TerminalBuilder.excluding',
    'Waives the findings whose element, file or message is one of these texts, or holds one of these patterns (`pattern`), as the kernel matches them (a file by the absolute path a finding names); one that waives nothing is noted, `Unused exclusion`, as in every dialect, unless it is `silent()`.',
  ],
  [
    'TerminalBuilder.expectEmpty',
    'Declares that the rule may select nothing. A rule declared so fails the day it selects something, so the declaration is taken away then.',
  ],
  [
    'TerminalBuilder.expectNonEmpty',
    'Declares that the rule selects something. On a rule that ends in `not_exist()` this can never pass: what it selects is what it finds.',
  ],
  [
    'TerminalBuilder.expectAllExcluded',
    'Declares that every finding is waived. Without it, a rule whose exclusions leave none of its findings fails, for one that waives everything passes whatever the code does.',
  ],
  ['RuleBuilder.that', 'Begins the filters: which elements are judged.'],
  ['RuleBuilder.and', 'Another filter: an element is judged where every one holds.'],
  ['RuleBuilder.should', 'Begins the conditions: what must hold of each element judged.'],
  ['RuleBuilder.andShould', 'Another condition, which must hold too.'],
  [
    'RuleBuilder.satisfy (Predicate)',
    "A filter made by a function: one of the dialect's, or your own (`define_predicate()`).",
  ],
  [
    'RuleBuilder.satisfy (Condition)',
    "A condition made by a function: one of the dialect's, or your own (`define_condition()`).",
  ],
  ['and', 'A predicate that holds where every one of these does.'],
  ['or', 'A predicate that holds where one of these does.'],
  ['not', 'A predicate that holds where this one does not.'],
  [
    'silent',
    'An exclusion that may waive nothing without a notice, for one that is broad on purpose.',
  ],
  ['RuleMetadata.id', 'What a report, a waiver and a baseline name the rule by: `app/no-raw-sql`.'],
  ['RuleMetadata.because', 'Why the rule holds.'],
  ['RuleMetadata.suggestion', 'What to do instead.'],
  ['RuleMetadata.docs', 'Where the rule is documented: a link.'],
  [
    'RuleMetadata.imperative',
    'The line an agent is told, such as `Do not import the database in the domain`.',
  ],
  ['ConditionContext', 'What a condition of your own is told of its rule.'],
  ['ConditionContext.rule', "The rule's sentence."],
  ['ConditionContext.because', 'Why the rule holds, where it says so.'],
  ['ConditionContext.ruleId', "The rule's id, where it has one."],
  ['ConditionContext.suggestion', 'What to do instead, where the rule says so.'],
  ['ConditionContext.docs', 'Where the rule is documented, where it says so.'],
  [
    'ConditionContext.identifyByArgument',
    "eess-ts's `calls()` alone: the argument a finding names a call by.",
  ],
  ['Selection.sourceEmpty', 'Whether what the elements were selected from loaded nothing at all.'],

  // ─── eess-md's ──────────────────────────────────────────────────────────────────────────────────────────
  [
    'DocsRuleBuilder.haveSection',
    'The document has a section of this name: a text exactly, or a `pattern()`. With `depth` only a heading at that level counts, and a heading of the name at another level is named in the finding. With `satisfying`, one section of the name at least must satisfy a predicate of sections, such as `sections_with_code_pointer()`; a section it cannot judge is reported at its own line.',
  ],
  [
    'DocsRuleBuilder.haveField',
    'The document has a value under this label, and one of `one_of` where that is given. The value is read as `fields()` reads it: structured forms beat plain prose, and two structured values conflict. A value that cannot be read is a finding either way, never a document left out in silence. A readable value outside `one_of` is, among the filters, a document not judged: pair the rule with `fields(…).should().resolve_against(…)` to find a misspelling.',
  ],
  [
    'DocsRuleBuilder.haveTitle',
    "The document's title is its first heading, at depth 1, and this name where one is given: a text exactly, or a `pattern()`. Among the conditions, a document with no heading, a first heading at another depth, and a title that does not match are each a finding that says which.",
  ],
  [
    'LinkRuleBuilder.areInSection',
    'Links under a heading of this name, a text exactly or a `pattern()`, at any depth beneath it. A heading that misses the text by its case or its spacing alone is reported.',
  ],
  [
    'LinkRuleBuilder.resolve',
    'Each internal link resolves to a file that is there. For a static site, whose links have no extension: `resolve(try_extensions=[".md"], try_index="index.md")`.',
  ],
  [
    'PointerRuleBuilder.resolve',
    'Each pointer resolves to a file that is there, its line within it. A pointer names a file by the end of its path, where one file alone ends so (`admin/index.vue`); `paths="exact"` asks for the whole path from the repository\'s root.',
  ],
  [
    'SectionRuleBuilder.haveSubsection',
    'The section holds a section of this name; with `depth`, one at that level.',
  ],
  [
    'SectionRuleBuilder.haveTable',
    'Each section holds a table with these columns, where `docs(…).should().have_table(section=…)` asks for one in any section of the name.',
  ],
  [
    'TaskItemRuleBuilder.haveTextMatching',
    "The box's text matches: all of its own content, the boxes nested in it left out. Among the conditions, one that does not is a finding that quotes it.",
  ],
  [
    'adrEnforcement',
    "A preset: each decision record of the corpus has its `## Enforcement` table, each clause in it a tier, and, unless `verify_citations` is `False`, each file it cites is there. A tier that says no machine checks the clause passes. Each check has an id, which `overrides` turns down or off. It resolves a backticked path to a file and nothing else: a test's title, a rule's id or a job's name is not resolved.",
  ],
  [
    'corpus',
    'The Markdown your rules judge: every document the `roots` match, read as this is called. A rule judges the documents as they were then, so a file changed since is seen by a corpus made after it. The files beside them are known by name, which is what a link or a pointer resolves to.',
  ],
  [
    'codeBlocks',
    'Rules over the code blocks one call of `parse_code_blocks()` parsed: `code_blocks(parsed).should().parse()`.',
  ],
  [
    'fields',
    'Rules over the values under a label, read in the forms you name: `fields(c, label="Status", forms=["bold", "heading"]).should().resolve_against(states)`. A label written with markup the rule does not read is reported; plain prose is not.',
  ],
  [
    'honestyAtClose',
    'A preset: a finished item of work is where finished items lie, has no box left open in silence, and does not say that nothing was deferred where something was.',
  ],
  [
    'haveTableRowsSatisfying',
    "The first table with these columns, in a section where one is named, has rows that hold: `row` is given each and answers what is wrong with it, a text for each fault. That the table is there is `have_table()`'s.",
  ],
  [
    'areInTitleLinks',
    "Mentions in a link whose text is its target's title, as a row of a board has it: it names another record because the title does. The link must reach a document of the corpus, its text must be that document's title once `link_prefix` and `title_prefix` are taken off, and the mention must stand in what is left.",
  ],
  [
    'TitleLinkOptions.linkPrefix',
    'Taken once from the start of the link\'s text before it is compared: `pattern(r"^\\d{4} — ")`.',
  ],
  [
    'TitleLinkOptions.titlePrefix',
    'Taken once from the start of the target\'s title before it is compared: `pattern(r"^Bug \\d{4}: ")`.',
  ],
  [
    'TermsOptions.label',
    'The label a term stands after on its line: `pattern("Bounded Context:")`.',
  ],
  [
    'AdrEnforcementOptions.section',
    'The heading the table stands under. Default: `Enforcement`, in any letter case.',
  ],
  ...['AdrEnforcementOptions', 'HonestyAtCloseOptions'].flatMap((of) => [
    [
      `${of}.report`,
      'What is done with what it finds: `"raise"` (the default), `"warn"`, or `"return"`, which hands the findings back alone.',
    ],
    [
      `${of}.expectEmpty`,
      'Whether the corpus may hold none of what it judges yet. It is reported the day it holds one, so it is taken away then.',
    ],
  ]),
  [
    'mentions',
    'Rules over every match of `pattern` in the text of the corpus: `mentions(c, pattern=pattern(r"\\b(?<kind>bug|plan)\\s+(?<n>\\d{3})\\b", "i")).should().be_linked()`.',
  ],
  [
    'parseCodeBlocks',
    "The code blocks of one language, each with your parser's verdict: the engine selects them, and your `parser` reads them.",
  ],
  [
    'predicateHaveTextMatching',
    "Elements whose text matches: a box's, all of its own content, and that of any other element that has one.",
  ],
  [
    'rows',
    'Rules over the rows of the tables that have these columns, each named by a role of yours: `rows(c, section=pattern("^Packages$"), columns={"name": pattern("^Package$"), "status": pattern("^Status$")})`.',
  ],
  [
    'taskItems',
    'Rules over the corpus\'s boxes. A mark beside `[ ]` and `[x]` is declared in `marks`, as open, done or unjudged: `task_items(c, marks={"~": "open", "?": "unjudged"})`.',
  ],
  [
    'AdrEnforcementOptions.verifyCitations',
    'Whether each file a mechanism cites is looked up. A cited title of a test is not.',
  ],
  [
    'AnchorRule',
    "How a renderer makes the anchors a link's fragment can reach. A link is judged by the renderer of the document it stands in. `github_anchors()` is github.com's, and the one a rule takes where none is given.",
  ],
  [
    'CodeBlockParser.parse',
    'A verdict for each text, in their order. The canaries come first, as they are declared, then the blocks as the documents have them. Each verdict is checked, and one that is none is reported as a fault of the parser, never read as valid.',
  ],
  [
    'CorpusOptions.cwd',
    'The folder the globs and the pointers are read from: the one the process runs in, where it is left out.',
  ],
  [
    'CorpusOptions.frozen',
    'Globs of the folders whose documents are history: `frozen=["**/completed/**"]`. Their links are still checked; their code pointers are none of `are_live()`, and a link into one is none of `have_live_targets()`. A glob that can match no path, or marks no document, is refused as the corpus is loaded; a folder that holds none yet is named in `expect_empty_frozen` too.',
  ],
  [
    'CorpusOptions.ignore',
    'Globs of the files that are not loaded as documents. A link into one resolves, and its fragment is reported as not judged. The folders never walked are `node_modules`, `.git`, `dist`, `coverage`, `.output`, `.nuxt` and `.vercel`.',
  ],
  ...['FieldOptions', 'HaveFieldOptions', 'AgreeWithFolderField'].map((of) => [
    `${of}.region`,
    '`"header"` reads the document\'s header alone, the lines before its first heading of depth 2 or more that is no `## Label: value`. A dict, `{"section": "Status", "depth": 2}`, reads the sections of that name alone. Without it, the whole document is read.',
  ]),
  [
    'HonestyAtCloseOptions.terminalStates',
    'Which of the `states` say that an item is finished; bugs pass `["Fixed", "Rejected"]`. Each is a known state, listed in `states` or not.',
  ],
  [
    'HonestyAtCloseOptions.aliases',
    'Other labels read as the state, beside `label`: `["Status"]`.',
  ],
  [
    'HonestyAtCloseOptions.closeInPlace',
    'Whether a finished item stays where it is, so that no folder is asked of it.',
  ],
  [
    'HonestyAtCloseOptions.states',
    'Every word a state may be, such as `["Draft", "Ready", "Done"]`; any other is reported. Give it with `terminal_states`, or neither, for the plans\' own.',
  ],
  [
    'HonestyAtCloseOptions.expectEmptyHeaders',
    'Whether the corpus may hold no item yet. It is reported the day it holds one, so it is taken away then.',
  ],
  [
    'LinkResolveOptions.resolveDirectories',
    'Whether a link to a folder resolves with no index file in it, as on github.com. On a static site it does not: give `try_index` there.',
  ],
  [
    'LinkResolveOptions.anchorRule',
    "How the renderer that publishes the corpus makes its anchors, by which a link's `#fragment` is judged. `github_anchors()` where none is given.",
  ],
  [
    'MentionFix.foreign',
    'How this corpus names a record of another project, read in the text around a mention: a mention it matches is not fixed. One that never names another gives a pattern that matches nothing, `pattern(r"(?!)")`.',
  ],
  [
    'MentionFix.key',
    'The key a mention names, or `None`, and the key a record is, which are compared as texts.',
  ],
  [
    'MentionOptions.keepBackticks',
    'Whether the pattern is matched with the backticks of inline code kept in the text.',
  ],
  ['SelfMentionKeys.mention', 'The key a mention names, or `None`.'],
  ['SelfMentionKeys.document', 'The key a document is, or `None` where it is no record.'],
  // ─── eess-gherkin's ─────────────────────────────────────────────────────────────────────────────────────
  [
    'features',
    'The `.feature` files under `roots`. They are read here, so that a folder that is not there fails on this line, and again when a rule of them is judged. A line that starts a feature, a scenario or its tags is read, and no step or table.',
  ],
  [
    'FeaturesOptions.cwd',
    'The folder the globs are read from: the one the process runs in, where it is left out.',
  ],
  ['scenarios', 'The scenarios of the set, scenario outlines and examples among them.'],
  [
    'ScenarioRuleBuilder.haveTag',
    "Filter to scenarios with the tag, written without its `@`. Only a scenario's own tags count, not its feature's.",
  ],
  [
    'ScenarioRuleBuilder.haveUniqueTitles',
    'Each title stands once in its feature file, so that what cites it names one scenario.',
  ],
])
