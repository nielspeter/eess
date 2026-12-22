"""Writes the inputs of the encoding cases (cases/py-parse/encodings/inputs/): each way a source says,
or fails to say, what its bytes are in (plan 0686, task 8, decision 3). Written here because most are
not text: a NUL byte, a byte-order mark, bytes that are not UTF-8, a lone carriage return.

    python3 encoding_inputs.py <folder>

Then `parse.py` records CPython's answer for each.
"""

import pathlib
import sys

MARK = b"\xef\xbb\xbf"
TEXT = "x = 'æ'\n".encode()
LATIN = "x = 'æ'\n".encode("latin-1")


def cookie(name: str, body: bytes = b"x = 1\n") -> bytes:
    return f"# coding: {name}\n".encode() + body


def file_name(codec: str) -> str:
    """Two spellings that differ in their letters' case are two files on every disk."""
    return f"cookie-{'capitals-' if codec != codec.lower() else ''}{codec.lower()}"


# Each spelling of UTF-8 a cookie may use, over a body that is not ASCII: the tokenizer's own
# (`utf-8`, whatever follows a dash after it), and what Python's registry of codecs makes of the
# rest. `csutf8` and `utf8-sig` are 3.15's.
UTF_8 = ["utf-8", "UTF-8", "utf_8", "utf8", "UTF8", "U8", "utf", "utf--8", "-utf-8", "cp65001", "utf8-ucs2",
         "utf-8-unix", "utf-8-sig", "utf_8_sig", "utf--8--sig", "utf8-sig", "csutf8"]
# Names of none of them, by one character.
NOT_UTF_8 = ["utf.8", "utf-8.", "utf-88", "utf_8.sig"]
ASCII = ["ascii", "us-ascii", "US.ASCII", "ansi-x3.4-1968", "iso_646.irv-1991", "646"]
OTHERS = ["latin-1", "Latin_1-unix", "iso-8859-15", "cp1252", "utf-7", "utf-16", "rot13", "nope"]

INPUTS = {
    "utf-8": TEXT,
    "mark": MARK + TEXT,
    "mark-alone": MARK,
    # A place counts from after the mark.
    "mark-then-syntax-error": MARK + b"x = '\\x4'\n",
    "mark-twice": MARK + MARK + b"x = 1\n",
    "mark-and-cookie-utf-8": MARK + cookie("UTF_8", TEXT),
    "mark-and-cookie-utf-8-sig": MARK + cookie("utf-8-sig", TEXT),
    # The tokenizer compares the names, not the codecs: `utf8` is not `utf-8` to it.
    "mark-and-cookie-utf8": MARK + cookie("utf8"),
    "mark-and-cookie-latin-1": MARK + cookie("latin_1-unix"),
    "mark-and-cookie-ascii": MARK + cookie("ascii"),
    "mark-and-cookie-nope": MARK + cookie("nope"),
    **{file_name(name): cookie(name, TEXT) for name in UTF_8},
    **{file_name(name): cookie(name) for name in NOT_UTF_8 + ASCII + OTHERS},
    "cookie-ascii-over-utf-8": cookie("ascii", TEXT),
    # The position in the message counts a line break as one byte.
    "cookie-ascii-over-utf-8-crlf": cookie("ascii", b"y = 1\n" + TEXT).replace(b"\n", b"\r\n"),
    "cookie-latin-1-over-latin-1": cookie("latin-1", LATIN),
    # Where a cookie is one (PEP 263), each with a name that is no codec's, so it is refused where
    # it is read and reads where it is not.
    "place-equals": b"# coding=nope\nx = 1\n",
    "place-blanks": b"# coding: \t nope\nx = 1\n",
    "place-blank-before-the-colon": b"# coding : nope\nx = 1\n",
    "place-vim": b"# vim: set fileencoding=nope :\nx = 1\n",
    "place-indented": b" \t\x0c# coding: nope\nx = 1\n",
    "place-second-coding": b"# coding coding: nope\nx = 1\n",
    "place-no-name-then-one": b"# coding: ; coding: nope\nx = 1\n",
    "place-no-name": b"# coding: \nx = 1\n",
    "place-name-cut-at-a-byte": b"# coding: nope\xe6\nx = 1\n",
    "place-line-2": b"#!/usr/bin/env python\n# coding: nope\nx = 1\n",
    "place-line-2-after-a-blank-line": b" \x0c\n# coding: nope\nx = 1\n",
    "place-line-2-after-code": b"x = 1\n# coding: nope\n",
    "place-line-2-after-a-backslash": b"\\\n# coding: nope\nx = 1\n",
    "place-line-2-of-a-docstring": b"'''\n# coding: nope\n'''\n",
    "place-line-3": b"\n\n# coding: nope\nx = 1\n",
    "place-after-code": b"x = 1  # coding: nope\n",
    "place-first-of-two": b"# coding: utf-8\n# coding: nope\nx = 1\n",
    "place-carriage-returns": b"# a\r# coding: nope\rx = 1\r",
    "place-line-3-carriage-returns": b"# a\r# b\r# coding: nope\rx = 1\r",
    "place-line-2-crlf": b"# a\r\n# coding: nope\r\nx = 1\r\n",
    "place-no-line-break": b"# coding: nope",
    # A NUL byte is refused wherever it is, before anything else is read.
    "nul-in-code": b"x = 1\n\0y = 2\n",
    "nul-at-the-end": b"x = 1\n\0",
    "nul-in-a-string": b"x = 'a\0b'\n",
    "nul-in-a-comment": b"x = 1  # a\0b\n",
    "nul-after-a-syntax-error": b"x = = 1\n\0",
    "nul-under-an-unknown-cookie": cookie("nope", b"\0"),
    "nul-over-latin-1": LATIN + b"\0",
    # Bytes that are not UTF-8, with nothing saying what they are.
    "latin-1-in-a-string": b"x = 1\n\n\n" + LATIN,
    "latin-1-in-a-comment": b"x = 1\n\n\n# \xe6\n",
    "latin-1-under-a-utf-8-cookie": cookie("utf-8", LATIN),
    "surrogate": b"x = '\xed\xa0\x80'\n",
}


def main() -> None:
    out = pathlib.Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    for name, source in INPUTS.items():
        (out / f"{name}.py").write_bytes(source)


if __name__ == "__main__":
    main()
