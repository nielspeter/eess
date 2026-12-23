/**
 * What the engine hands a function a rule's author wrote, as Python's classes (ADR-027 clause 2; plan 0686, task 108): a
 * frozen record of each element a description says the fields of (`elements`), with its reader, and an empty class for each
 * it only names, so that a type checker refuses a function that reads one. `check:api` lists those (`UNDESCRIBED`).
 *
 * Every emitter of a builder calls this, each with its own spelling of a type and of a doc, so an element is one form in
 * every dialect. What the reader of a record does is written out in it, and needs nothing of `eess.internal`.
 */

/** The elements a description names as its own: not another dialect's, nor another package's (mdast's `Root`). */
export function elementsNamed(api) {
  const found = new Set()
  JSON.stringify(api, (key, value) => {
    if (key === 'element' && value?.name && !value.package && !value.dialect) found.add(value.name)
    return value
  })
  return [...found].sort()
}

const same = (name) => name

/** What a record's field holds in Python, and how it is read off what the engine sent. */
function fieldOf({ name, type, optional, host }, { typeOf, named = same }) {
  if (host) throw new Error(`emit-python: no shape for ${name}, which ${host}'s runtime makes`)
  const sent = `sent[${JSON.stringify(name)}]`
  const held = type.list?.element && named(type.list.element.name)
  if (held)
    return { type: `tuple[${held}, ...]`, read: `tuple(${held}._of(one) for one in ${sent})` }
  return { type: optional ? `${typeOf(type)} | None` : typeOf(type), read: sent }
}

/** A frozen record. A field the engine did not send is a `KeyError`, never a value that is taken for "none". */
function record({ name, doc, fields }, how) {
  const { snake, docstring, named = same } = how
  const all = fields
    .filter((f) => !f.host || f.host === 'python')
    .map((f) => ({ ...f, ...fieldOf(f, how) }))
  return `@dataclass(frozen=True, slots=True, kw_only=True)
class ${named(name)}:
${docstring(doc, '    ')}
${all.map((f) => `    ${snake(f.name)}: ${f.type}\n${docstring(f.doc, '    ')}`).join('')}
    @classmethod
    def _of(cls, sent: dict[str, Any]) -> Self:
        return cls(
${all.map((f) => `            ${snake(f.name)}=${f.read},`).join('\n')}
        )
`
}

/**
 * The class of each element of a description, `{ name, text }`, those it describes first. `how` is the emitter's:
 * `typeOf(type)`, Python's word for a type that holds no element; `docstring(doc, indent)`; `snake(name)`; `docOf(name)`,
 * what is said of an element whose fields are not; and `named(name)`, for one whose class has another name in Python. The text asks for `dataclass`, `Any` and `Self`, and for `Literal` where a
 * field is one of some texts.
 */
export function elementClasses(api, how) {
  const {
    docOf = () => 'What a function of your own is given. It has no fields yet.',
    named = same,
  } = how
  const described = api.elements ?? []
  const said = new Set(described.map((e) => e.name))
  return [
    ...described.map((e) => ({ name: named(e.name), text: record(e, how) })),
    ...elementsNamed(api)
      .filter((name) => !said.has(name))
      .map((name) => ({
        name: named(name),
        text: `class ${named(name)}:\n${how.docstring(docOf(name), '    ')}`,
      })),
  ]
}
