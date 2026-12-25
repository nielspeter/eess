import typing

if typing.TYPE_CHECKING:
    import only.c
else:
    only = typing
kept = only.Any
