/**
 * What Python's builders say of a class, a step, a function and an option (plan 0686, task 82). A doc is TypeScript's,
 * whole, its names spelled as Python's (`pythonDoc`). Where TypeScript's own words do not read in Python, for they write
 * a call as TypeScript does, say what a TypeScript author does, or are none, the words are here, by the description's
 * name (`DocsRuleBuilder.haveSection`, `fields`, `LinkResolveOptions.tryIndex`). Words of Python's own say every
 * warning the ones they stand for do: what a passing rule does not say.
 *
 * Refused, each by name: an entry no builder shows, which is stale; a doc that is missing; one that keeps a form only
 * TypeScript has, or the number of a record; and one that names what Python does not have (`unknownIn`).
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
  /\b[a-z]+[A-Z]\w*|\b\w+RuleBuilder|\bRegExp\b|\{ |=>|\bundefined\b|\bnull\b|`true`|`false`|\{@link|[Cc]allback|`\/[^`]+\/[a-z]*`|\]\(|`throw`|\bprocess\.|\\\/|```|`\w+: (?:'|\[|true|false)/

/** What only TypeScript writes in code: in a sentence each is English. */
const IN_CODE = /[!=]==|\|\||&&|\bnew [A-Z]|\b(?:string|number|boolean|unknown)\b/

/** A record of this repository's, which an author does not have. */
const RECORD = String.raw`\b(?:ADR-|(?:[Bb]ug|[Ff]inding|[Pp]lan|[Pp]roposal|[Ss]pike)\s)\d+`

/** What a doc names in backticks that no package exports, each with what it is. */
export const NAMED = new Map([
  [
    'not_exist',
    'a step of each dialect whose rules may ask for an absence, which the kernel has not',
  ],
  [
    'select',
    "a step among the filters of each dialect's rules whose engine selects for a correspondence, which the kernel has not",
  ],
  ['pathlib', "Python's own"],
  ['Path', "`pathlib`'s"],
  ['is_dir', "`pathlib.Path`'s"],
  ['href', 'an attribute of HTML'],
  ['node_modules', 'a folder no corpus walks'],
  ['dist', 'as `node_modules`'],
  ['coverage', 'as `node_modules`'],
  [
    'calls',
    "eess-ts's own entry, of which an option every condition is told says that it is that one's",
  ],
])

/**
 * The names a doc has in backticks that Python has not, of `known`: a call and what it is called on, an option
 * (`depth=`), a type, a word with `_` in it, and a name that stands alone. A text in quotes and a path are none.
 * `used` is told of each of `NAMED` met.
 */
export function unknownIn(doc, known, used = new Set()) {
  const found = new Set()
  for (const [, code] of doc.matchAll(/`([^`]+)`/g)) {
    const bare = code.replace(/r?"[^"]*"/g, '""')
    for (const m of bare.matchAll(/(?<![\w/#*-])[A-Za-z_]\w*(?![\w./*-]*[/*-])/g)) {
      const [name] = m
      const after = bare.slice(m.index + name.length)
      const names =
        name === bare ||
        /^(?:\.\w+)*\(|^=/.test(after) ||
        name.includes('_') ||
        /^[A-Z][a-z]+[A-Z]/.test(name)
      if (!names || known.has(name)) continue
      if (NAMED.has(name)) used.add(name)
      else found.add(name)
    }
  }
  return [...found]
}

/**
 * A doc as Python's builder shows it, each paragraph on a line; `at` is the name its own words may stand under, `used`
 * is told of each that was, and `faults` of a doc no Python author reads. `known`: the names Python has.
 */
export function pythonDoc(at, doc, { names, known, used, faults }) {
  const own = WORDS.get(at)
  if (own !== undefined) used.add(at)
  if (!own && !doc) {
    faults.push(`${at} has no doc`)
    return undefined
  }
  const said = own ?? spelt(doc, names)
  const left =
    TYPESCRIPT.exec(said) ??
    new RegExp(RECORD).exec(said) ??
    [...said.matchAll(/`[^`]*`/g)].find(([code]) => IN_CODE.test(code))
  if (left) faults.push(`${at} says ${JSON.stringify(left[0])}: ${said}`)
  for (const name of unknownIn(said, known, used))
    faults.push(`${at} names \`${name}\`, which Python does not have: ${said}`)
  return said
}

/** TypeScript's doc in Python's spelling. */
const spelt = (doc, names) =>
  doc
    .split(/\n\s*\n/)
    .map((paragraph) =>
      inPython(
        paragraph
          .replace(/^(?:Dual-use|Plan \d+)(?: \([^)]*\))?(?::| —) (\w)/, (_, letter) =>
            letter.toUpperCase(),
          )
          .replaceAll('`RegExp`', '`pattern()`')
          .replaceAll('`true`', '`True`')
          .replaceAll('`false`', '`False`')
          // `**/` ends a comment in TypeScript, so its docs write it `**\/`.
          .replaceAll('*\\/', '*/')
          .replace(new RegExp(`\\s\\(${RECORD}[^()]*\\)`, 'g'), ''),
        names,
      ).replaceAll('\n', ' '),
    )
    .join('\n\n')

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
    'Waives the findings whose element, file or message is one of these texts, or holds one of these patterns (`pattern`), as the kernel matches them (a file by the absolute path a finding names); one that matches no finding of the rule fails it, for it would waive the next it matches, unless it is `silent(…, reason)`. To waive what is found in one file, write the end of its path as a pattern, `pattern(r"/docs/index\\.md$")`: a text is the whole of what it waives, and that of a file is its absolute path.',
  ],
  [
    'TerminalBuilder.expectEmpty',
    'Declares that the rule may select nothing. A rule declared so fails the day it selects something, so the declaration is taken away then.',
  ],
  [
    'TerminalBuilder.expectNonEmpty',
    'Declares that the rule selects something. On a rule that ends in `not_exist()` this can never pass, for what it selects is what it finds; a filter misspelt, which empties such a rule and passes, is caught by another rule beside it, over the same elements, that is not one of absence.',
  ],
  [
    'TerminalBuilder.expectAllExcluded',
    'Declares that every finding is waived. Without it, a rule whose exclusions leave none of its findings fails, for one that waives everything passes whatever the code does. A finding no exclusion matches still fails the rule.',
  ],
  [
    'correspondence',
    'Two selections held to each other: each element of one side has its counterpart on the other, by the key of each (what `identify` names it, where no key is given). Nothing is found until a check is asked: `be_complete()`, `preserve_relations()`. A function of yours here answers of every element it is asked about; what it raises, `CannotJudge` too, and an answer of another kind end the rule with an error that names the function, however the rule was to end: no element is passed over for it. What `identify` answers is what a finding says of an element, and eess holds nothing to compare it with.',
  ],
  ['Correspondence', 'A correspondence with no check yet: it asserts nothing until one is asked.'],
  ['CorrespondenceConditions', 'The checks of a correspondence.'],
  ['CorrespondenceRule', 'A correspondence with a check: a rule.'],
  [
    'CorrespondenceBuilder.should',
    'Begins the checks. It changes nothing: a check may follow the call itself.',
  ],
  ['CorrespondenceBuilder.andShould', 'Another check, which must hold too.'],
  [
    'CorrespondenceBuilder.beComplete',
    'No element lacks a counterpart on the other side. Two sides that hold nothing satisfy it, for none lacks one.',
  ],
  [
    'CorrespondenceBuilder.beComplete.direction',
    'Which side is held to the other: `"left-to-right"` asks only that each element of the left side has its counterpart, `"right-to-left"` the other way, and `"both"`, the default, both.',
  ],
  [
    'CorrespondenceBuilder.preserveRelations',
    'What an element of the left side is related to, its counterpart is related to as well: each name `left` answers of an element is among those `right` answers of its counterpart. Elements with no counterpart are not compared.',
  ],
  [
    'RelationSpec.left',
    'What an element of the left side is related to: a function of yours, answering a list of texts.',
  ],
  ['RelationSpec.right', 'What an element of the right side is related to: a list of texts.'],
  [
    'RelationSpec.direction',
    '`"right-to-left"` compares nothing, for only what the left side is related to is looked for; the other two compare alike.',
  ],
  [
    'CorrespondenceOptions.keyBy',
    'The key two elements correspond by: a function of yours, asked of each element of each side and answering a text, or a dict of one for each side. Left out, the key is the name `identify` answers.',
  ],
  [
    'CorrespondenceOptions.matchBy',
    'Whether two elements correspond, where no key says it: a function of yours, asked of each pair and answering `True` or `False`. An element that several match is reported.',
  ],
  [
    'CorrespondenceOptions.suggest',
    'What to do about an element with no counterpart, said with its finding.',
  ],
  [
    'CorrespondenceOptions.left',
    "One side: a selection (`SelectionDict`), which a dialect's `select()` makes of what its rule's filters admit, or which you write of a list of your own.",
  ],
  ['CorrespondenceOptions.right', 'The other side.'],
  [
    'CorrespondenceKeyBy',
    'A key for each side, where the two are told apart: a dict of two functions of yours.',
  ],
  ['CorrespondenceKeyBy.left', 'The key of an element of the left side: a text.'],
  ['CorrespondenceKeyBy.right', 'The key of an element of the right side: a text.'],
  [
    'CorrespondenceSuggest',
    'What to do about an element with no counterpart, said with its finding: a dict of a function of yours for a side, or for each.',
  ],
  [
    'CorrespondenceSuggest.left',
    'What to do about an element of the left side: a function of yours, handed what `identify` answered of it and the right side, and answering a text.',
  ],
  [
    'CorrespondenceSuggest.right',
    'What to do about an element of the right side: handed what `identify` answered of it and the left side.',
  ],
  ['RuleBuilder.that', 'Begins the filters: which elements are judged.'],
  [
    'RuleBuilder.select',
    'The elements the filters admit, as one side of a `correspondence()`: read as this is called, each a record of what its file writes. It judges nothing, and what a filter cannot judge of an element refuses it by name, for an element left out in silence would be a side that is short.',
  ],
  ['RuleBuilder.select.label', 'What a finding calls one of them: `"ADR row"`.'],
  [
    'RuleBuilder.select.identify',
    'How a finding names an element, and what it corresponds by where the correspondence has no `key_by`: a function of yours, handed each record and answering a dict of its `"name"` and, where it has them, its `"file"` and `"line"`.',
  ],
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
    'An exclusion that may waive nothing, and why: for one that is in use in some runs of the rule and not in others, such as a list that several projects share. Without the reason it declares nothing, and is judged as any other.',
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
    'A preset: a finished item of work is where finished items lie, has no box left open in silence, and does not say that nothing was deferred where something was. Placement is checked of every item; the boxes and what was deferred, of finished items alone. So a corpus in which it finds no finished item passes: where yours holds some, say so with a rule of your own, for a wrong `done_folders` or `states` would find none either.',
  ],
  [
    'haveTableRowsSatisfying',
    "The first table with these columns, in a section where one is named, has rows that hold: `row` is given each and answers what is wrong with it. A document with no such table passes: that the table is there is `have_table()`'s.",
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
    'The heading the table stands under. Default: `"Enforcement"`, in any letter case.',
  ],
  ...[
    'AdrEnforcementOptions',
    'HonestyAtCloseOptions',
    'ScenarioCitationsResolveOptions',
    'TableErAgreeOptions',
  ].flatMap((of) => [
    [
      `${of}.report`,
      'What is done with what it finds: `"raise"` (the default), `"warn"`, or `"return"`, which hands the findings back alone. What is handed back is yours to act on: `eess check` does not see it.',
    ],
    [
      `${of}.expectEmpty`,
      'Whether the corpus may hold none of what it judges yet. It is reported the day it holds one, so it is taken away then. It is no way to quiet a preset whose glob is wrong.',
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
    'A verdict for each text, in their order: `{"outcome": "valid"}`; `{"outcome": "invalid", "message": …, "line": …, "remedy": …}`; or `{"outcome": "unrecognised", "message": …, "remedy": …}` (`CodeBlockVerdict`). The canaries come first, as they are declared, then the blocks as the documents have them. Each verdict is checked, and one that is none is reported as a fault of the parser, never read as valid.',
  ],
  [
    'CorpusOptions.cwd',
    'The folder the globs and the pointers are read from: the one the process runs in, where it is left out.',
  ],
  [
    'CorpusOptions.frozen',
    'Globs of the folders whose documents are history: `frozen=["**/completed/**"]`. Their links are still checked; their code pointers are none of `are_live()`, and a link into one is none of `have_live_targets()`. A glob that can match no path, or marks no document, is refused as the corpus is loaded; a folder that holds none yet is named in `expect_empty_frozen` too, and not taken out: a record that lands there later would be read as live, and a rule about the frozen ones would never see it. Without it, no document is frozen.',
  ],
  [
    'CorpusOptions.ignore',
    'Globs of the files that are not loaded as documents. A link into one resolves, and its fragment is reported as not judged. The folders never walked are `node_modules`, `.git`, `dist`, `coverage`, `.output`, `.nuxt` and `.vercel`.',
  ],
  ...['FieldOptions', 'HaveFieldOptions', 'AgreeWithFolderField'].map((of) => [
    `${of}.region`,
    '`"header"` reads the document\'s header alone, the lines before its first heading of depth 2 or more that is no `## Label: value`. A label below it is neither read nor reported, so a rule of `fields()` says nothing of one written there; `have_field()` reports it. A dict, `{"section": "Status", "depth": 2}`, reads the sections of that name alone. Without it, the whole document is read.',
  ]),
  ...['FieldOptions', 'HaveFieldOptions', 'AgreeWithFolderField'].map((of) => [
    `${of}.value`,
    'Where the value ends and how it is cleaned, instead of what is done where none is given: its emphasis is stripped, as in `**Done**`, and the text trimmed.',
  ]),
  [
    'HonestyAtCloseOptions.terminalStates',
    'Which of the `states` say that an item is finished; bugs pass `["Fixed", "Rejected"]`. Each is a known state, listed in `states` or not. Default: `["Done", "Won\'t-do"]`.',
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
    'Every word a state may be; any other is reported. Default: `["Draft", "Ready", "Open", "Done", "Won\'t-do"]`. Give it with `terminal_states`, or neither: one alone is refused.',
  ],
  [
    'HonestyAtCloseOptions.expectEmptyHeaders',
    'Whether the corpus may hold no item yet. It is reported the day it holds one, so it is taken away then. A corpus that loaded no document at all is reported all the same.',
  ],
  [
    'LinkResolveOptions.resolveDirectories',
    'Whether a link to a folder resolves with no index file in it, as on github.com. On a static site it does not: give `try_index` there. A link meant for a file that is gone then resolves where a folder of its name is there: `./foo`, once `foo.md`.',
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
  [
    'HonestyAtCloseOptions.doneFolders',
    'The parts of a path that mark a document as finished, beside a state that says so. Default: `["/completed/", "/fixed/", "/wont-do/", "/delivered/", "/archived/"]`.',
  ],
  [
    'HonestyAtCloseOptions.boardFiles',
    'The files that are boards or indexes and no items, by name, which are never read. Default: `["ROADMAP.md", "BUGS.md", "REFINEMENT.md", "SUPPORT.md", "README.md"]`.',
  ],
  [
    'HonestyAtCloseOptions.label',
    'The label an item\'s state is written under. Default: `"State"`. A corpus that writes `**Status:** Done` passes `label="Status"`.',
  ],
  [
    'AdrEnforcementOptions.overrides',
    'A severity for a check by its id, `{"adr/citations-resolve": "warn"}`; `"off"` leaves it out. The checks: `"adr/enforcement-declared"` (the table is there), `"adr/valid-tiers"` (each clause has a tier) and `"adr/citations-resolve"` (each file cited is there).',
  ],
  [
    'AdrEnforcementColumns',
    "How the table's columns are told from each other: a pattern for each heading.",
  ],
  ['AdrEnforcementColumns.tier', 'The column of the tier. Default: `pattern("tier", "i")`.'],
  [
    'AdrEnforcementColumns.mechanism',
    'The column of what checks the clause. Default: `pattern("mechanism", "i")`.',
  ],
  ['AdrEnforcementColumns.status', 'The column of the status. Default: `pattern("status", "i")`.'],
  [
    'LinkResolveOptions.rootDir',
    'The folder a link that begins with `/` is read from, as a static site reads it: `root_dir="docs"` makes `/guide` mean `docs/guide`. The repository\'s root is tried first, so links from there still resolve.',
  ],
  [
    'PointerResolveOptions.externalRoots',
    'More folders to look in for what a pointer names, by their absolute paths, such as a checkout of another repository beside this one. A pointer is found there by its whole path alone. Where one of them is there, a pointer that is in none of them is a finding. Where none is there, such a pointer is passed over with no finding, and nothing says so: check that each folder is there, `pathlib.Path(root).is_dir()`, before the rule.',
  ],
  [
    'LinkRuleBuilder.areLabelled',
    'Links under a label: `label` as it is written before its colon, bold or plain, its letter case and all. A link is under a label where it stands in the block the label opens, in the lists nested in that block, or, for a label alone on its line, in the lists right after it. The nearest label decides.\n\nThe rule reports, over the whole corpus, what it cannot read: a label in bold that misses this one by its case or its spacing alone, another one inside what this one covers, this one where no block starts, and one in bold with nothing under it.',
  ],
  [
    'AgreeWithFolderOptions.groups',
    'Which values lie in which folders: `[{"values": ["Done"], "folders": ["work/completed/**"]}]`.',
  ],
  [
    'AgreeWithFolderOptions.direction',
    'What is asked. `"left-to-right"`: a document whose value is in a group lies in one of that group\'s folders. `"right-to-left"`: a document in a group\'s folders has one of that group\'s values. `"both"`: the two.',
  ],
  [
    'AgreeWithFolderField',
    'The value under a label that is held against the folder, read as `fields()` reads it.',
  ],
  [
    'SectionCodeBlockOptions.lang',
    'The language the block is tagged with, in any letter case. Without it, any block counts.',
  ],
  [
    'HaveTableRowsOptions.columns',
    'The columns, each named by a role of yours, `{"name": pattern("^Name$")}`: the table must have all of them.',
  ],
  [
    'HaveTableRowsOptions.row',
    'What is wrong with a row: a list of texts, one for each fault, and `[]` for a row that is as it should be. Any other answer (`None`, `False`, a text) refuses the rule.',
  ],
  [
    'RowMatchOptions.columns',
    'The columns, each named by a role of yours, `{"name": pattern("^Name$")}`. The rows are those of the tables that have all of them.',
  ],
  [
    'areSelfMentions',
    'Mentions of the document they stand in, such as a record\'s own number in its title. True where both keys are there and equal. A rule leaves them out with `not_()`: `.that().satisfy(not_(are_self_mentions(mention=…, document=…)))`. Bring the keys to one letter case: a pattern with the flag `"i"` finds `"ADR"` and `"adr"` alike.',
  ],
  [
    'githubAnchors',
    "The anchors github.com makes: a heading's text in small letters, its spaces as `-`, its punctuation left out, and a number after one that stands twice.",
  ],
  [
    'inSections',
    'Lifts a predicate of sections onto any element that stands on a line of its document: `task_items(c).that().satisfy(in_sections(sections_named("Acceptance criteria")))`. An element is in every section around its line, so a box under `### Detail` within `## Acceptance` is in both. It is selected where the predicate holds of one of them, and reported where it holds of none and cannot judge one.\n\nA scope that selects no section is named by a rule that asks for something. **A rule that ends in `not_exist()` passes then**: hold the section by a rule beside it, `docs(c).should().have_section("Acceptance criteria")`. A name in the predicate that misses a heading by its case or its spacing alone is reported, but not one within `not_()`, `and_()` or `or_()`.',
  ],
  [
    'links',
    "Rules over the corpus's links: in Markdown, inline or by a reference, and an `href` of an `<a>` or an `<area>` in HTML. A link in HTML that cannot be read is reported wherever the rule's filters reach it, and nothing waives that.",
  ],
  [
    'MentionOptions.pattern',
    'What a mention is, with its parts as named groups: `pattern(r"\\b(?<kind>bug|plan)\\s+(?<n>\\d{3})\\b", "i")`.',
  ],
  [
    'MentionOptions.resolve',
    'How the link a mention stands in resolves: the options of `links(c).should().resolve()`, so that in a corpus whose links have no extension each is not read as one that leads nowhere.',
  ],
  [
    'ParseCodeBlocksOptions.language',
    'The language the blocks are tagged with, letter for letter: `"mermaid"` reads no block tagged `"Mermaid"`.',
  ],
  [
    'ParseCodeBlocksOptions.parser',
    'What reads the blocks, a dict of yours: its `parse` is given their texts and answers a verdict for each.',
  ],
  [
    'ParseCodeBlocksOptions.budget',
    'How long the parser may take. One that takes longer is a finding.',
  ],
  [
    'sectionsWithLink',
    "Sections that hold a link, as `links()` reads one: inline, by a reference, or an `href` in HTML. A section whose only links are HTML that cannot be read is reported, never left out in silence. The predicate behind `sections(c).that().have_link()`.\n\nA section's lines include those of the sections in it, so a document's title section holds whatever any section of the document holds: within `in_sections()`, narrow with `sections_at_depth()`, or `not_(in_sections(…))` passes every element of a document that holds one anywhere.",
  ],
  [
    'SectionRuleBuilder.haveLink',
    'The section holds a link, as `links()` reads one: inline, by a reference, or an `href` in HTML. A section whose only links are HTML that cannot be read is reported, never taken for one that holds none.',
  ],
  ['MdDocument', 'A document of the corpus'],
  ['MdLink', 'A link'],
  ['MdMention', "A match of a rule's pattern in the text"],
  ['MdPointer', 'A code pointer, `path.ext:line`'],
  ['MdRow', 'A row of a table'],
  ['MdSectionElement', 'A section: a heading and the lines under it'],
  ['MdTaskItem', 'A box, `- [ ]`'],
  ['MdTerm', 'A value under a label'],
  ['ParsedCodeBlock', 'A code block, with the verdict of its parser'],
  ['MdLink.doc', 'The document it is in.'],
  [
    'MdLink.urlEnd',
    "Where the link's address ends in its line's text, counted as `url_start` is; `None` for a link that is HTML.",
  ],
  [
    'MdLink.sectionPath',
    'The sections that hold this link, outermost first, as `MdTable.section_path` has them: a heading in a list item or a blockquote starts no section, and is never among them.',
  ],
  ['MdMention.doc', 'The document it is in.'],
  ['MdPointer.doc', 'The document it is in.'],
  ['MdPointer.pathEnd', "Where the path ends in its line's text, counted as `path_start` is."],
  ['MdSectionElement.doc', 'The document it is in.'],
  [
    'MdTaskItem.state',
    'What the box\'s mark says: `"open"`, `"done"`, or `"unjudged"` for a mark the rule was told nothing of.',
  ],
  ['MdTaskItem.doc', 'The document it is in.'],
  ['MdTerm.doc', 'The document it is in.'],
  ['MdTerm.line', 'The line the value is on, the first line of the document being 1.'],
  ['ParsedCodeBlock.doc', 'The document it is in.'],
  ['ParsedCodeBlock.block', 'The code block: its language, its text and its line.'],
  [
    'ParsedCodeBlock.verdict',
    'What the parser said of the block; `None` where the parser answered nothing for it, which the rule reports.',
  ],
  ['MdLinkBlock.line', 'The line the block starts on, the first line of the document being 1.'],
  ['MdLinkBlock.text', "The block's text, as the document writes it."],
  ['MdMentionLink.url', 'The address the link writes.'],
  [
    'MdMentionLink.text',
    "The link's whole text, joined as a heading's is, so that it compares with a title: inline code keeps its backticks, an image adds nothing, the ends are trimmed. Not the `text` of an `MdLink`, which drops the backticks.",
  ],
  [
    'MdMentionLink.target',
    "Where the link leads, as `links()` resolves one, with the rule's own options for resolving.",
  ],
  ['MdMentionSpan.start', "Where the match starts in its line's text."],
  ['MdMentionSpan.end', "Where the match ends in its line's text."],
  [
    'MdCodeBlock.lang',
    'The language its fence names, in the letters the document writes; `None` where it names none.',
  ],
  [
    'ParsedCodeBlockVerdict.outcome',
    'What the parser said: `"valid"`, `"invalid"`, or `"unrecognised"` for a text it does not take as its language at all.',
  ],
  [
    'ParsedCodeBlockVerdict.message',
    'What the parser said is wrong; `None` of a block that is valid.',
  ],
  [
    'ParsedCodeBlockVerdict.line',
    "The line the parser names, the first line of the block's text being 1; `None` where it names none.",
  ],
  [
    'ParsedCodeBlockVerdict.remedy',
    'What to do about it, as the parser says; `None` of a block that is valid.',
  ],
  ['LinkTarget', 'Where a link leads, as one named case (`kind`), each with what is known of it.'],
  [
    'LinkTarget.kind',
    'Which case: `"external"`, an address outside the corpus\'s folder, which is not followed; `"self"`, the linking document; `"document"`, a document of the corpus; `"not-in-corpus"`, a file the corpus did not load; `"directory"`, a folder; `"missing"`, nothing.',
  ],
  [
    'LinkTarget.fragment',
    "What the link's `#fragment` found in its target; `None` where the address has none, or the case judges none.",
  ],
  [
    'LinkTarget.path',
    "The file or folder it leads to, from the corpus's root; `None` of the cases that name none.",
  ],
  ['LinkTarget.doc', 'The document it leads to, where `kind` is `"document"`.'],
  [
    'LinkTarget.reasons',
    'Why a file that is there is no document of the corpus, every reason that holds: `"not-markdown"`, `"ignored"`, `"outside-roots"`. Where `kind` is `"not-in-corpus"`.',
  ],
  ['LinkTarget.tried', 'Every path that was tried, in order, where `kind` is `"missing"`.'],
  [
    'FragmentVerdict',
    "What a link's fragment found in its target: an anchor, none, a text that does not decode, a line past the end, or nothing that could be judged.",
  ],
  [
    'FragmentVerdict.kind',
    'Which: `"found"`, `"absent"`, `"malformed"`, `"out-of-range"` or `"not-judged"`. Every other field is `None` where its case is another.',
  ],
  ['FragmentVerdict.fragment', 'The fragment as the link writes it, without its `#`.'],
  ['FragmentVerdict.column', "The column that is past its line's end, with that line's length."],
  ['FragmentVerdict.reason', 'Why the fragment was not judged.'],
  [
    'FragmentVerdictUncounted',
    "An element of HTML and its attribute that the fragment names, and that the renderer's rule does not count as an anchor.",
  ],
  ['FragmentVerdictUncounted.element', "The element's name."],
  ['FragmentVerdictUncounted.attribute', 'The attribute: `id` or `name`.'],
  ['FragmentVerdictColumn', 'A column past the end of its line.'],
  ['FragmentVerdictColumn.column', 'The column the fragment names.'],
  ['FragmentVerdictColumn.length', 'How long the line is.'],
  [
    'MdPointer.endLine',
    'The last line of code it points to: `start_line` where it names one line.',
  ],
  ['MdPointer.pathStart', "Where the path starts in the document's text, in characters."],
  [
    'MdMentionLink.offset',
    'Where the mention starts in `text`, in characters. `None` in three cases: the mention begins before the link; it sits in the link\'s title; or the link holds inline HTML or a hard line break, so that no place in `text` is known. `None` never means a place: read it as "not known to start in `text`".',
  ],
  ['ArchClass.name', "The class's name, as the diagram writes it."],
  [
    'ArchClass.stereotypes',
    'Its stereotypes, each without its angle brackets: `"service"` of `<<service>>`.',
  ],
  ['ArchClass.memberNames', 'The names of its attributes, in the order they are drawn.'],
  ['ArchClass.methodNames', 'The names of its methods, in the order they are drawn.'],
  ['ParsedCodeBlockVerdict', 'What a parser said of one code block.'],
  [
    'MdDocument.sections',
    'Its sections, in the order of the document: each heading that starts one, with its level and its line.',
  ],
  [
    'MdDocument.tables',
    'Its tables, in the order of the document, each with its header, its rows and the sections it stands in.',
  ],
  [
    'MdDocument.codeBlocks',
    'Its fenced code blocks at any depth, in the order of the document, one in a list item or a blockquote among them, whose `value` has the markers of what holds it taken off.',
  ],
  ['FieldRegion', 'The sections a value is read in.'],
  ['FieldRegion.section', 'The name of the section: a text exactly, or a `pattern()`.'],
  ['FieldRegion.depth', 'The level of its heading, where only one counts.'],
  [
    'AnchorRule.keepsHtmlAnchor',
    'Whether the renderer keeps an attribute of an element of HTML as an anchor. It is given the element\'s name and then the attribute\'s: `lambda element, attribute: attribute == "id"`.',
  ],
  ['CodeBlockCanary.text', 'A text the parser must not take.'],
  ['CodeBlockCanary.expect', 'The outcome it must give.'],
  ['CodeBlockParserParseOptions', 'What a parser is told beside the texts.'],
  ['CodeBlockParserParseOptions.budgetMs', 'How long it may take, in milliseconds.'],
  ['CodeBlockParser.name', 'Its name, as a finding says it.'],
  ['CodeBlockParser.version', 'Its version, said beside the name.'],
  [
    'CodeBlockVerdict',
    'What a parser says of one text: `outcome` says which of the three it is. A parser that cannot tell says so, and never `"valid"`.',
  ],
  ['CodeBlockVerdictValid', 'The text parses.'],
  ['CodeBlockVerdictValid.outcome', 'That it does.'],
  ['CodeBlockVerdictInvalid', 'The text does not parse.'],
  ['CodeBlockVerdictInvalid.outcome', 'That it does not.'],
  ['CodeBlockVerdictInvalid.message', 'What is wrong.'],
  [
    'CodeBlockVerdictInvalid.line',
    'The line of the text it is in, the first being 1; `None` where the parser cannot tell.',
  ],
  ['CodeBlockVerdictInvalid.remedy', 'What to do about it.'],
  ['CodeBlockVerdictUnrecognised', 'The parser does not know what the text is.'],
  ['CodeBlockVerdictUnrecognised.outcome', 'That it does not.'],
  ['CodeBlockVerdictUnrecognised.message', 'What it does not know.'],
  ['CodeBlockVerdictUnrecognised.remedy', 'What to do about it.'],
  ['CodeBlockBudget.startUpMs', 'For its start, in milliseconds. Default: 10,000.'],
  ['CodeBlockBudget.perBlockMs', 'For each text, in milliseconds. Default: 250.'],
  ['VocabularyFromHeadings', 'The headings that are terms.'],
  ['VocabularyFromHeadings.files', 'A glob of the documents they are read from.'],
  [
    'VocabularyFromHeadings.depth',
    'The level of the headings that count. Without it, every level does.',
  ],
  [
    'Selection',
    'Elements with a name for the lot: one side of a `correspondence()`, or what a mention of eess-md can name one of. A list of your own is one, written as this dict.',
  ],
  ['Selection.elements', 'The elements: whatever your functions read.'],
  ['Selection.label', 'What a finding calls them.'],
  ['Selection.identify', 'How a finding names one of them.'],
  ['ElementInfo', 'How a finding names an element.'],
  ['ElementInfo.name', 'Its name.'],
  ['ElementInfo.file', 'The file it is in.'],
  ['ElementInfo.line', 'Its line there.'],
  ['MentionFixKey', 'How a mention and a record are told to be the same.'],
  ['MentionFixKey.mention', 'The key a mention names, or `None`.'],
  ['MentionFixKey.record', 'The key a record is.'],
  // ─── eess-gherkin's ─────────────────────────────────────────────────────────────────────────────────────
  ['GherkinScenario', 'A scenario, or an outline, of a feature file'],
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
  // ─── eess-mermaid's ─────────────────────────────────────────────────────────────────────────────────────
  ['ArchClass', 'A class drawn in the diagram'],
  [
    'diagram',
    'A class diagram, by its file or by its text. It is read here, so that one that does not parse fails on this line, and again when a rule of it is judged.',
  ],
  ['classes', 'The classes drawn in the diagram, those that only a relationship names left out.'],
  ['ClassRuleBuilder.haveStereotype', 'The class carries the `<<name>>` stereotype.'],
  // ─── eess-crossvalidate's ───────────────────────────────────────────────────────────────────────────────
  [
    'scenarioCitationsResolve',
    'Each citation of a scenario in the corpus names one that is in the feature files: a path in backticks, and the title in quotes on the same line where one is given (`` `specs/jobs.feature` "Retry" ``). Reported are a path no feature file has, a path that several end in, and a title its file does not have. What a code block holds cites nothing. The corpus and the feature files are read again as it is called.',
  ],
  [
    'ScenarioCitationsResolveOptions.extract',
    'What reads the citations of one line, where yours are written otherwise: a function of yours, asked of each line of prose, once for each text, and answering `[]` for one that cites nothing. What it raises, and an answer that is no list of citations, end the call with an error that names it (an interrupt from the keyboard alone goes through): no line is passed over for it.',
  ],
  [
    'tableErAgree',
    'The table of properties in a document and the entity in its own ER diagram agree: the diagram has the entity, each attribute of it is a row of the table, and the types are the same where you name their column. A document with no ER diagram, or of which `entity` answers `None`, is passed over in silence: ask for the diagram by a rule beside it.',
  ],
  [
    'TableErAgreeOptions.table',
    'The table: the heading it stands under, and the columns of the name and, where it has one, of the type.',
  ],
  [
    'TableErAgreeOptions.entity',
    'The entity of the diagram that a document describes, or `None` where it describes none: a function of yours, asked of each document that `docs` names, which it is handed whole. What it raises, and an answer that is neither a text nor `None`, end the call with an error that names it (an interrupt from the keyboard alone goes through): no document is passed over for it.',
  ],
  ['ExtractedCitation', 'A citation of a feature file, or of a scenario in it.'],
  ['TableErAgreeTable', 'Where a document has its table of properties.'],
  ['TableErAgreeTable.section', 'The heading the table stands under.'],
  ['TableErAgreeTable.name', "The heading of the column that has each property's name."],
  ['TableErAgreeTable.type', "The heading of the column that has each property's type."],
])
