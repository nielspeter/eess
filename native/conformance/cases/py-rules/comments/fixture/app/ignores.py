"""What a comment in a string says is no comment: # type: ignore"""
import a  # type: ignore
import b  # type: ignore[import-untyped]
import c  # type: ignore [import-untyped]
import d  # type: ignore[import-untyped]  # no stubs are published
import e  # type: ignore  # noqa: E402
import f  # type: ignore[import-untyped]  # noqa: F401, E402 the tests load it
import g  # no stubs are published  # type: ignore[import-untyped]
import h  # noqa: F401  # type: ignore[import-untyped]
import i  # pyright: ignore[reportMissingImports]
import j  # ty: ignore[unresolved-import] see issue 12
import k  # type: ignore # pyright: ignore[reportMissingImports]
import l  # type: ignore[import-untyped] - the plugin sets it
import m  # type: ignore  # pragma: no cover
import n  # type: ignore  # pylint: disable=import-error
import o  # type: ignored
# no stubs are published
import p  # type: ignore[import-untyped]
import q  # noqa: F401
import r  # type: ignore[misc]  # mypy: false-positive
import s  # type: ignore  # pylint: disable=import-error, no-name-in-module
import t  # type: ignore  # mypy: ignore-errors
import u  # type: ignore  # eess-exclude no-u: the waiver's own reason

text = "# type: ignore"
more = f"{text}  # type: ignore"
long = """
# type: ignore
"""
last = [
    1,  # type: ignore[list-item]
    2,  # type: ignore[list-item]  #
]
import v  # type: ignore  # pragma: nocover
