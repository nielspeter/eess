from ....far import other
from ....far import deco


@other
def another() -> None: ...


@deco
def unknown() -> None: ...
