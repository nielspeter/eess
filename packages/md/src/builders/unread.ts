/**
 * What reading an unknowable field of an "as seen" view throws (plan 0580, R5): an unread mention or
 * link the engine hands a caller's predicate (`native-collect.ts`'s `elementOf`) knows where it sits
 * and nothing else.
 */
class UnknowableField extends Error {
  constructor() {
    super('an unread item has no known value for this field')
    this.name = 'UnknowableField'
  }
}
export const UNKNOWN = new UnknowableField()
