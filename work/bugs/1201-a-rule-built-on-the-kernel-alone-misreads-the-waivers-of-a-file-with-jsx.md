# Bug 1201: a rule built on the kernel alone misreads the waivers of a file with JSX

## Status

- **State:** Draft. Measured on 2026-12-29 with the kernel's `parseExclusionComments` and no mask of a dialect's; no red test yet, and no fix designed. Moved here from [bug 1176](./fixed/1176-eess-ts-looks-for-comments-its-parser-has-already-found.md), which is about eess-ts.
- **Severity:** Medium. A mark of a region can be among the comments it loses, and then two regions are read as one: a false green. No adopter is known to build a rule on the kernel alone over such a file, and in TypeScript and JavaScript eess-ts blanks the literals of its parse first. A `.vue` or `.svelte` file it gives to the kernel as it is, since [bug 1176](./fixed/1176-eess-ts-looks-for-comments-its-parser-has-already-found.md), so there this is what eess-ts reads: of 10,881 waivers in the scripts of 181 `.vue` files 3 are lost, as they were in eess-ts 1.3.0, and on the page a glob or a lone backtick can hide the waivers below it, as it could.
- **Origin:** self-found · the review of [bug 1171](./fixed/1171-a-waiver-in-the-braces-of-jsx-is-not-read.md), [bug 1174](./fixed/1174-a-waiver-behind-a-jsx-tag-on-its-line-is-lost.md) and [bug 1175](./fixed/1175-a-glob-in-a-line-comment-hides-the-waivers-below-it.md)
- **Reported:** 2026-12-29

## Symptom

The kernel has no parser. Where no dialect hands it a text with the literals blanked, it steps over what looks like a string or a regular expression ([ADR-012](../../adr/012-the-kernel-borrows-a-lexer-it-cannot-own.md)), and text between two tags looks like both. In a `.tsx` file:

- **A waiver is lost** behind an apostrophe on the page (`don't`), behind a link written on the page (`http://…`), behind `/* … */ />`, and behind `< /i>` written with a space.
- **Two are read that are none:** one that stands in an attribute's text over two lines, and `// eess-exclude …` as text on the page, behind a tag or behind other text.

Over 1,984 real files of TypeScript and JavaScript, with a waiver put at the end of each line, it loses 756 of the 223,549 that stand in a comment, and reads 17,075 that stand in none.

## Fix

- [ ] Decide what the kernel owes a text with no dialect behind it. [ADR-012](../../adr/012-the-kernel-borrows-a-lexer-it-cannot-own.md) says that its own mask is the conservative one, which drops what it cannot prove to be a comment. It does not hold in the second case above.
