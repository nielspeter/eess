/**
 * A link only one reading of a line-1 `---` block holds (spike 0613): GitHub and VitePress drop the
 * block as front matter, a reader of the whole document reads it as Markdown, and the two disagree
 * whether the link is there. `links()` reports each one its predicates reach, unsuppressable
 * (ADR-021), and never hands it to a condition, which could pass on it. In `model/`, below the builders.
 */
export const ONE_READING_LINK = 'md/link-one-reading-holds'
