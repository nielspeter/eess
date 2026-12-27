import a  # pyright: ignore[reportMissingImports]
import b  # ty: ignore[unresolved-import]
import c  # pyrefly: ignore
import d  # noqa: F401  # type: ignore
import e  # the stubs are wrong  # type: ignore[import]
import f  # ty:ignore
import g  # noqa: F401
import h  # pyright: ignored
import i  # empty: ignore
import j  # pyright: basic
import k  # ty: ignoreé
import l  # type : ignore
import m  # see the type: ignore below
# mypy: ignore-errors
# mypy: disallow-any-explicit
text = "# pyright: ignore"
