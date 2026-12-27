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

/**
 * What a value of a record holds in Python, and how it is read off what the engine sent as `sent`: a record by its
 * reader, a list as a tuple, a map as a dict of its own, anything else as it is. `depth` names a list's items apart.
 */
function held(type, how, depth = 0) {
  const { typeOf, named = same } = how
  if (type.element) {
    if (type.element.dialect || type.element.package)
      throw new Error(
        `emit-python: no record of ${type.element.name}, which another package declares`,
      )
    const name = named(type.element.name)
    return { type: name, read: (sent) => `${name}._of(${sent})` }
  }
  if (type.list) {
    const one = `one${depth || ''}`
    const item = held(type.list, how, depth + 1)
    const each = item.read(one)
    return {
      type: `tuple[${item.type}, ...]`,
      read: (sent) => (each === one ? `tuple(${sent})` : `tuple(${each} for ${one} in ${sent})`),
    }
  }
  if (type.map) {
    const value = held(type.map.values, how, depth + 1)
    if (value.read('v') !== 'v')
      throw new Error('emit-python: no reader of a map whose values are records')
    return { type: `Mapping[str, ${value.type}]`, read: (sent) => `dict(${sent})` }
  }
  return { type: typeOf(type), read: (sent) => sent }
}

/**
 * What a record's field holds in Python, and how it is read off what the engine sent. An `optional` one is `None`
 * where the element has none, whatever it holds, a list too; `how.absent`: the engine may leave it out, as a host
 * whose description is read from TypeScript's interfaces does (`link?: …`), where eess-py's engine sends `null`.
 */
function fieldOf({ name, type, optional, host }, how) {
  if (host) throw new Error(`emit-python: no shape for ${name}, which ${host}'s runtime makes`)
  const key = JSON.stringify(name)
  const sent = optional && how.absent ? `sent.get(${key})` : `sent[${key}]`
  const value = held(type, how)
  if (!optional) return { type: value.type, read: value.read(sent) }
  const read = value.read('there')
  return {
    type: `${value.type} | None`,
    read: read === 'there' ? sent : `None if (there := ${sent}) is None else ${read}`,
  }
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
${how.unread?.(name) ? seen(all, how) : ''}`
}

/**
 * The reader of an element the engine could not read whole (`how.unread(name)`: eess-md's `$unread`): what it sent is set, and
 * a field it did not send raises `Unread` where a function reads it, as TypeScript's view of one throws; a member it sent
 * that the record does not have is refused, so what is known of each kind is what the engine sends of it and no list here. The text asks
 * for `seen_in_part` of `eess.internal`.
 */
function seen(all, { snake }) {
  const set = (f) =>
    `        if ${JSON.stringify(f.name)} in sent:\n            object.__setattr__(seen, ${JSON.stringify(snake(f.name))}, ${f.read})`
  return `
    @classmethod
    def _seen(cls, sent: dict[str, Any]) -> Self:
        if not sent.keys() <= {${all.map((f) => JSON.stringify(f.name)).join(', ')}}:
            raise KeyError("a member that is none of its record's")
        seen = object.__new__(seen_in_part(cls))
${all.map(set).join('\n')}
        return seen
`
}

/**
 * The class of each element of a description, `{ name, text }`, those it describes first. `how` is the emitter's:
 * `typeOf(type)`, Python's word for a type that holds no element; `docstring(doc, indent)`; `snake(name)`; `docOf(name)`,
 * what is said of an element whose fields are not; and `named(name)`, for one whose class has another name in Python; and `absent`, where the engine may leave an optional
 * field out. The text asks for `dataclass`, `Any` and `Self`, for `Literal` where a field is one of some texts, and for
 * `Mapping` where one is a map.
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
