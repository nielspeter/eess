"""Whether what stands on what fits (plan 0686, task 82; the review of its part a, finding 8). An environment holds one `eess` and
one `eess-binding`, and an installer may leave a dialect beside a kernel it was not made for: pip then writes a line and exits 0.
So each asks, as it is imported, what its own metadata says it stands on, and what does not fit is refused by name.
A copy with no metadata (a folder on the path, a frozen program) was resolved by nobody and is not asked. Standard library only."""

from __future__ import annotations

import importlib.metadata
import re

from eess._refusals import ArchConfigError

__all__ = ["fits"]

_ONE = re.compile(r"\s*(==|>=|<)\s*(\d+(?:\.\d+)*)((?:[^,;\s]*))\s*")


def fits(distribution: str, on: str = "eess") -> None:
    """Refuses `distribution` where the version of `on` that is installed is none its metadata takes."""
    try:
        asked = importlib.metadata.distribution(distribution)
        there = importlib.metadata.version(on)
    except importlib.metadata.PackageNotFoundError:
        return
    for requirement in asked.requires or ():
        named = re.match(rf"{re.escape(on)}(?![\w.-])([^;]*)", requirement)
        if named and not _takes(named[1], there):
            wanted = ", ".join(part.strip() for part in named[1].split(","))
            raise ArchConfigError(
                f"{distribution} {asked.version} stands on {on} {wanted}, and {on} {there} is installed: "
                f"install the two together, `pip install -U {distribution} {on}`",
                reason="versions-do-not-fit", subject=distribution)


def _takes(asked: str, there: str) -> bool:
    """Whether every one of the comparisons `asked` (`>=1.0.4,<2`) holds of the version `there`. One this cannot read holds of none."""
    return all(_holds(one, there) for one in asked.split(",") if one.strip())


def _holds(one: str, there: str) -> bool:
    read = _ONE.fullmatch(one)
    if read is None:
        return False
    how, number, rest = read.groups()
    if how == "==":
        return there == number + rest
    installed = re.match(r"\d+(?:\.\d+)*", there)
    if installed is None or rest:
        return False
    a, b = _numbers(installed[0], number)
    return a >= b if how == ">=" else a < b


def _numbers(*versions: str) -> list[tuple[int, ...]]:
    """Versions as numbers, of one length: `2` is `2.0.0` beside `2.0.0`."""
    parts = [[int(n) for n in v.split(".")] for v in versions]
    longest = max(map(len, parts))
    return [(*p, *([0] * (longest - len(p)))) for p in parts]
