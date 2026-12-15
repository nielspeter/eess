from . import itself
from app import absolute
import app.renamed as renamed
from .func import func
from app.assigned import X as assigned
from . import twice

constant = 1


def defined() -> None: ...


def twice() -> None: ...


for looped in (1,):
    pass


def set_it() -> None:
    global declared
    declared = 1


set_it()
