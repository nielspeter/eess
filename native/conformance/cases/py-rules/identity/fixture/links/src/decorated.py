from app.db import deco
from app.alias import deco as by_alias
from src.app.db import deco as by_root
from edit.db import deco as by_install
import app.again
from nowhere import deco as lost
from nowhere import other


@deco
def plain() -> None: ...


@by_alias
def aliased() -> None: ...


@by_root
def rooted() -> None: ...


@by_install
def installed() -> None: ...


@app.again.deco
def dotted() -> None: ...


@lost
def unknown() -> None: ...


@other
def another() -> None: ...
