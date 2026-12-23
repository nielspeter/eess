"""Writes the inputs of the grammar cases (cases/py-parse/grammar/inputs/): the forms one version of Python has
and another does not, tabs and spaces that CPython finds inconsistent, brackets never closed, and the
tokenizer's other errors that take the place of the parser's (plan 0686, task 7; bugs 0860, 0870 and 0871). Written here because what most turn on is not seen in a file: a tab, a
form feed, a line break in a format spec.

    python3 grammar_inputs.py <folder>

Then `parse.py` records CPython's answer for each.
"""

import pathlib
import sys

# Type parameters with a default, which 3.13 added: by the statement, the kind of parameter, and what 3.12
# reads the brackets as.
DEFAULTS = {
    "function": "def f[T = int](): pass\n",
    "function-async": "async def  f [T = int](): pass\n",
    "function-below": "def f[T,\n      U = int](): pass\n",
    "function-tuple": "def f[*Ts = *tuple[int]](): pass\n",
    "function-paramspec": "def f[**P = [int]](): pass\n",
    "class": "class A[T = int]: pass\n",
    "class-bound": "class A[T: f(a=1) = int](B): pass\n",
    "class-second": "class A[S, T = int, U = str]: pass\n",
    "class-tuple": "class A[*Ts = *tuple[int]]: pass\n",
    "class-paramspec": "class A[**P = [int]]: pass\n",
    "class-in-function": "def f():\n    class A[T = int]: pass\n",
    "alias": "type A[T = int] = T\n",
    "alias-second": "type A[S, T = int] = T\n",
    "alias-after-bound": "type A[S: f(a=1), T = int] = T\n",
    "alias-after-tuple": "type A[*Ts, T = int] = T\n",
    "alias-after-paramspec": "type A[**P, T = int] = T\n",
    "alias-bound": "type A[T: int = int] = T\n",
    "alias-bound-in-parentheses": "type A[T: (int) = int] = T\n",
    "alias-tuple": "type A[*Ts = int] = 1\n",
    "alias-tuple-after-tuple": "type A[T, *Vs, *Ts = (int)] = T\n",
    "alias-tuple-unpacked": "type A[*Ts = *tuple[int]] = 1\n",
    "alias-tuple-after-bound-default": "type A[T: int = int, *Ts = int] = T\n",
    "alias-paramspec": "type A[**P = [int]] = 1\n",
    "alias-lambda": "type A[T = lambda: 1] = T\n",
    "alias-not": "type A[T = not a] = T\n",
    "alias-or": "type A[T = a or b] = T\n",
    "alias-below": "type A[T =\n       int] = T\n",
    "ok-no-default": "def f[T: int, *Ts, **P](a=1): pass\nclass A[T](b=1): pass\ntype B[T] = T\n",
}

LAZY = {
    "import": "lazy import a\n",
    "from": "x = 1; lazy from a import b\n",
    "below": "lazy \\\n  import a\n",
    "in-if": "if x: lazy import a\n",
    "ok-a-name": "lazy = 1\nlazy(lazy)\nmatch lazy:\n    case lazy: pass\n",
}

T_STRINGS = {
    "alone": 't"a"\n',
    "raw": 'x = rt"a"\n',
    "raw-in-triple-quotes": 'x = Tr"""{a\n}"""\n',
    "in-a-call": 'f(1, t"{x}")\n',
    "in-a-field": 'f"{t"a"}"\n',
    "in-a-field-with-more": "f'{t\"a\"!r:>4}'\n",
    "in-parentheses-in-a-field": "f'{(t\"a\")}'\n",
    "after-another": 't"a" t"b"\n',
    "second-in-the-source": "x = 1\ny = [1, t'{x}', t'']\n",
    "ok-a-name": "t = 1\nrt = t\nf'{t}'\n",
}

UNPACKING = {
    "list": "[*x for x in y]\n",
    "list-async": "async def f():\n    return [*x async for x in y]\n",
    "set": "{*x for x in y}\n",
    "generator": "(*x for x in y)\n",
    "argument": "f(*x for x in y)\n",
    "dict": "{**x for x in y}\n",
    "dict-of-calls": "z = {**f(x) for x in y if x}\n",
    "any-expression-in-a-generator": "(*x or z for x in y)\n",
    "any-expression-in-a-dict": "{**x if x else z for x in y}\n",
    "an-operation-in-a-list": "[*x or z for x in y]\n",
    "an-operation-in-a-dict": "{x: 1, **x or z}\n",
    "ok-displays": "[*x]\n{*x, *y}\n{**x}\nf(*x, **y)\n",
}

EXCEPT = {
    "two": "try: pass\nexcept A, B: pass\n",
    "three": "try: pass\nexcept A, B, C: pass\n",
    "group": "try: pass\nexcept* A, B: pass\n",
    "with-a-name": "try: pass\nexcept A, B as e: pass\n",
    "one-and-a-comma": "try: pass\nexcept A, : pass\n",
    "one-in-brackets-and-a-comma": "try: pass\nexcept f(A, B), : pass\n",
    "second-of-a-try": "try: pass\nexcept A: pass\nexcept B, C: pass\n",
    "ok-parentheses": "try: pass\nexcept (A, B): pass\nexcept (C, D) as e: pass\n",
}

PLUS = {
    "number": "match x:\n    case +1: pass\n",
    "key": "match x:\n    case {+1: a}: pass\n",
    "in-parentheses": "match x:\n    case (+1.5): pass\n",
    "complex": "match x:\n    case +1 + 2j: pass\n",
    "ok-minus": "match x:\n    case -1 | -1 - 2j: pass\n",
}

# A name in parentheses as a keyword's, which no version here reads.
KEYWORDS = {
    "one": "f((a)=1)\n",
    "two-parentheses": "f(b, ( (a) ) = 1)\n",
    "below": "f(\n  (a)=1)\n",
    "in-a-class": "class A((a)=1): pass\n",
    "ok-value-in-parentheses": "f(a=(1), b=((c)))\n",
}

# In 3.12 a line break ends the format spec of an f-string in single quotes.
SPECS = {
    "break": "f'{a:d\n}'\n",
    "break-first": "f'{a:\n}'\n",
    "break-and-blanks": "f'{a:>4\n  \n   }b'\n",
    "break-in-a-nested-field": "f'{a:{b:\n}}'\n",
    "break-after-a-nested-field": "f'{a:{b}\n}'\n",
    "break-then-more": "f'{a:d\nx}'\n",
    "break-then-a-comment": "f'{a:d\n# }\n}'\n",
    "break-return": "f'{a:d\r\n}'\n",
    "break-in-a-t-string": "t'{a:d\n}'\n",
    "break-in-the-text": "f'{a}\n'\n",
    "ok-in-triple-quotes": "f'''{a:d\n}'''\n",
    "ok-in-the-field": "f'{a\n:d}'\n",
}

# Tabs and spaces: a tab goes to the next multiple of 8, and counts as one; both must agree.
TABS = {
    "tab-then-spaces": "def f():\n\tif x:\n        return 1\n",
    "tab-then-as-many": "if x:\n\ta\n        b\n",
    "spaces-then-tab": "if x:\n        a\n\tb\n",
    "one-blank-then-tab": "if x:\n \ta\n\tb\n",
    "deeper-by-a-tab": "if x:\n        if y:\n\t\ta\n",
    "deeper-by-tabs-for-spaces": "if x:\n         if y:\n\t\ta\n",
    "back-to-spaces": "if x:\n        if y:\n            a\n\tb\n",
    "back-to-no-level": "if x:\n\tif y:\n\t\ta\n    b\n",
    "back-between": "if x:\n    if y:\n        a\n  b\n",
    "back-between-by-a-backslash": "if x:\n    a\n  \\\n b\n",
    "back-to-spaces-by-a-backslash": "if x:\n        a\n\t\\\nb # c\n",
    "back-between-by-a-tab": "if x:\n  if y:\n            a\n\tb\n",
    "in-brackets-then-out": "if x:\n\tf(\n        a)\n        b\n",
    "form-feed": "if x:\n\t\f        a\n        b\n\tc\n",
    "backslash": "if x:\n\t\\\n  a\n\tb\n",
    "backslash-spaces": "if x:\n    \\\n  a\n    b\n",
    "backslash-spaces-tab": "if x:\n        \\\n  a\n\tb\n",
    "backslash-form-feed": "if x:\n    \\\n\f  a\n    b\n",
    "backslash-form-feed-backslash": "if x:\n    \\\n\f  \\\n a\n    b\n",
    "backslash-twice": "if x:\n    \\\n  \\\n a\n    b\n",
    "backslash-first": "if x:\n\\\n    a\n    b\n",
    "indent-first": "\tx = 1\n",
    "ok-tabs": "if x:\n\tif y:\n\t\ta\n\tb\nc\n",
    "ok-tab-after-spaces": "if x:\n    if y:\n    \ta\n    \tb\n    c\n",
    "ok-tabs-in-one-block-spaces-in-another": "if x:\n\ta\nif y:\n        b\n",
    "ok-a-comment-anywhere": "if x:\n\ta\n        # b\n\tc\n",
    "ok-a-blank-line": "if x:\n\ta\n        \n\tc\n",
}

NEVER_CLOSED = {
    "at-the-end": "x = (\n",
    "at-the-end-without-a-line-break": "f(a",
    "then-a-comment": "f(a, # b\n",
    "error-below": "x = (1,\ny = 2\n",
    "error-on-its-line": "x = (1 2\n",
    "error-on-its-line-then-more": "x = (1 2\ny = 3\n",
    "the-inner": "x = [1, (2,\ny = 3\n",
    "the-outer-closed-as-the-inner": "x = [1, {2,\ny = 3]\n",
    "closed-by-another": "x = (1,\ny = 2]\n",
    "after-an-error": "a $\ny = (2\n",
    "after-closed-ones": "f(a[1], {2})\ng(b\nh(c)\n",
    "a-definition": "def f(a,\n    pass\n",
    "a-call-then-a-definition": "f(a,\n\ndef g():\n    return 1\n",
    "a-definition-then-no-level": "if x:\n    f(a,\n    def g():\n  h\n",
    "a-dict": "x = {\n  'a': 1,\n\nclass A:\n    pass\n",
    "then-an-open-string": "x = (1,\ny = 'a\n",
    "before-a-bad-escape": "x = (1,\ny = '\\x'\n",
    "closed-by-another-on-its-line": "x = [1, 2)\n",
    "closed-by-another-after-an-error": "a $\ny = (2]\n",
    "that-closes-none": "x = 1)\n",
    "that-closes-none-after-an-error": "a $\ny = )\nz = 'a\n",
    "after-an-open-string": "a $\ny = 'a\nz = )\n",
    "in-a-field": "f'{(a}'\n",
    "a-field": "x = f'{a\n",
    "of-a-version": "f(\nlazy import a\n",
}

# A character that no token holds: said as CPython says it, and never written if it is not printed.
CHARACTERS = {
    "control": "x = \x01\n",
    "delete": "x = 1 \x7f\n",
    "vertical-tab": "x = 1\x0b+ 2\n",
    "no-break-space": "x = 1\xa0+ 2\n",
    "zero-width-space": "x\u200b = 1\n",
    "line-separator": "x = 'æ'; y\u2028 = 1\n",
    "private": "x = \ue000\n",
    "mark-in-the-middle": "x = \ufeff1\n",
    "combining-first": "x = \u0301\n",
    "euro": "x = \u20ac\n",
    "euro-in-a-name": "x\u20ac = 1\n",
    "quotes-of-a-text": "print(\u201ca\u201d)\n",
    "emoji": "x = \U0001f600\n",
    "dollar": "x = $a\n",
    "question": "x = a?\n",
    "backquote": "x = `a`\n",
    "dollar-in-a-field": "f'{a$}'\n",
    "control-in-a-field": "f'{\x01}'\n",
}

# An error of the tokenizer below the parser's, which CPython reports in its place, or does not.
LATER = {
    "string-after-a-lazy-import": "lazy import a\nb = 'c\n",
    "bracket-after-a-starred-value": "print((*a))\nb = )\n",
    "string": "a $\ny = 'a\n",
    "string-in-triple-quotes": 'a $\ny = """a\n\n',
    "number": "a $\ny = 0b2\n",
    "character": "a $\ny = \u20ac\n",
    "dollar": "a $\ny = $\n",
    "escape": "a $\ny = '\\x'\n",
    "f-string": "a $\ny = f'a\n",
    "tabs": "a $\nif x:\n\ta\n        b\n",
    "unindent": "a $\nif x:\n    a\n  b\n",
    "backslash": "a $\ny = \\ 1\n",
    "string-then-another": "a $\ny = 'a\nz = \"b\n",
    "indent": "a $\n  y = 1\n",
    # Of an indent that no block opens CPython says so and reads no further.
    "string-below-an-indent": "x = 1\n    y = 2\nz = 'a\n",
    "bracket-below-an-indent": "x = 1\n    a,\n    b=2,\n)\n",
    "name-below-an-indent": "x = 1\n    y = 2\nz\u30fb = 1\n",
    "string-below-an-indent-by-a-backslash": "x = 1\n  \\\n   y = 2\nz = 'a\n",
}

# Where a number ends: a letter right after it is an error of the number, but at a keyword that may follow it.
NUMBERS = {
    "then-as": "with 1as x: pass\n",
    "then-from": "raise 1.5from x\n",
    "then-a-name": "x = 10a\n",
    "hexadecimal-then-a-name": "x = 0xfg\n",
    "imaginary-then-a-name": "x = 1jx\n",
    "then-an-underscore": "x = 1_\n",
    "then-an-underscore-and-a-name": "x = 1_a\n",
    "point-then-an-underscore": "x = 1._1\n",
    "exponent-with-no-digits": "x = 1e+\n",
    "hexadecimal-with-no-digits": "x = 0x\n",
    "binary-with-no-digits": "x = 0b_\n",
    "binary-with-a-digit-of-another": "x = 0b12\n",
    "binary-with-a-digit-of-another-first": "x = 0b_2\n",
    "octal-with-a-digit-of-another": "x = 0o7_8\n",
    "leading-zeros": "x = 0_12\n",
    "leading-zeros-then-an-underscore": "x = 012_\n",
    "then-a-letter-outside-ascii": "x = 1\u00e9\n",
    "ok-keywords": "x = 1if 1.and 2else 3jor 4\nx = [0x1for x in y]\nx = 1in y, 1is y, 1not in y\n",
    "ok-numbers": "x = 0_0, 00, 1_0.0_1e-1_0j, 0xF_f, 0B_1, 0O7, .5J, 09.5, 1..real, 1.e5\n",
}

# A character that a version's Unicode has not, or has as none of a name's.
NAMES = {
    "middle-dot-since-3.13": "\u30c6\u30b9\u30c8\u30fb\u540d = 1\n",
    "non-joiner-since-3.13": "\u0646\u0627\u0645\u0647\u200c\u0647\u0627 = 1\n",
    "ideograph-since-3.13": "f(a, \U0002ebf0)\n",
    "letter-since-3.14": "def f\ua7da(): pass\n",
    "letter-since-3.15": "x = \U00010940\n",
    "letter-of-no-version": "x = a\U00018e3d\n",
    "in-a-field": "f'{a\u30fbb}'\n",
    "below-an-error": "a $\nb\u30fb = 1\n",
    "above-an-error": "b\u30fb = 1\na $\n",
    "above-another-character": "b\u30fb = 1\na = \u20ac\n",
    "in-a-bracket-never-closed": "x = (a\u30fb\n",
    "after-a-bracket-that-closes-none": "a $\nb = )\nc\u30fb = 1\n",
    "emoji-since-3.14": "x = \U0001fae9\n",
    "ok-in-a-text": "x = '\u30fb \U00010940'  # \u30fb\n",
    "ok-of-every-version": "\u00e9t\u00e9 = \u4e00\u0301 = \u2118\n",
}

GROUPS = {
    "default": DEFAULTS,
    "lazy": LAZY,
    "t-string": T_STRINGS,
    "unpacking": UNPACKING,
    "except": EXCEPT,
    "plus": PLUS,
    "keyword": KEYWORDS,
    "spec": SPECS,
    "tabs": TABS,
    "bracket": NEVER_CLOSED,
    "character": CHARACTERS,
    "later": LATER,
    "number": NUMBERS,
    "name": NAMES,
}


def main() -> None:
    folder = pathlib.Path(sys.argv[1])
    folder.mkdir(parents=True, exist_ok=True)
    for old in folder.glob("*.py"):
        old.unlink()
    count = 0
    for group, sources in GROUPS.items():
        for name, source in sources.items():
            (folder / f"{group}-{name}.py").write_bytes(source.encode())
            count += 1
    print(f"{count} inputs")


if __name__ == "__main__":
    main()
