import typing

import typing_extensions

if hasattr(typing, "TypeVar"):
    Declares = typing.TypeVar
else:
    Declares = typing_extensions.TypeVar
