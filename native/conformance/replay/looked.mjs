// What a run says of how much each rule looked at (plan 1285), taken out of its JSON report before a replay compares it: no
// oracle of a recorded answer said it, nor does a decided answer, whose record decided something else. The kernel's own replay of
// recorded runs leaves it out where the run is made (`Check::begin`); a run of the command that ships has it, so it is taken out
// here, for the recorded and the decided answers alike.
//
// Nothing else is taken out. What a rule declares missing was in `rules` before, and stays; and a report that is not written as
// the kernel writes one is left whole, for the replay to find. Whether what is taken out here is right is not asked here: the
// tests of the command do (plan 1285, "What the replay no longer shows, and what does").

/** The members that plan 1285 gave an entry of `rules`. */
const GIVEN = new Set(['of', 'unit', 'sides', 'project'])

/** What the note begins with, of a run of several rules; of one rule it begins with the rule's name. */
const BEGINS = [
  'what each rule looked at',
  'the rules that looked at least, of ',
  'every rule looked at everything',
  'no rule looked at a part only',
]

const isObject = (value) => typeof value === 'object' && value !== null && !Array.isArray(value)

/** The report `text` without it; `text` as it is where it is no report, or says nothing of it. */
export function withoutLooked(text) {
  let report
  try {
    report = JSON.parse(text)
  } catch {
    return text
  }
  const written = (value) => `${JSON.stringify(value, null, 2)}\n`
  if (!isObject(report) || !Array.isArray(report.rules) || written(report) !== text) return text
  const looked = report.rules.filter((rule) => isObject(rule) && typeof rule.unit === 'string')
  const begins = [...BEGINS, ...looked.map((rule) => `\`${rule.ruleId ?? rule.rule}\` looked at `)]
  const says = (note) => note?.warns === false && begins.some((one) => String(note.text).startsWith(one))
  const before = (rule) =>
    looked.includes(rule)
      ? Object.fromEntries(Object.entries(rule).filter(([member]) => !GIVEN.has(member)))
      : rule
  const left = {
    notes: (report.notes ?? []).filter((note) => !says(note)),
    rules: report.rules.filter((rule) => !looked.includes(rule) || rule.declaredMissing).map(before),
  }
  const members = Object.entries(report).flatMap(([member, value]) => {
    if (!(member in left)) return [[member, value]]
    return left[member].length > 0 ? [[member, left[member]]] : []
  })
  return written(Object.fromEntries(members))
}

/** The lines of it that a run ends with for a person: after its summary on the terminal, and alone in GitHub's log. */
const LINES = new RegExp(`(?<=^|\\n) {2}(?:\`[^\\n]*\` looked at |${BEGINS.join('|')})[^\\n]*\\n(?: {4}[^\\n]*\\n)*$`)

/** What eess-mermaid's command wrote, without it: a report for each rule that failed, one after another, or the lines at its end. */
export function withoutLookedOfEach(text) {
  return text
    .split(/(?<=^\}\n)/m)
    .map(withoutLooked)
    .join('')
    .replace(LINES, '')
}
