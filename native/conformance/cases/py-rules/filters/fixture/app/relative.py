from . import deco
from .deco import login
from .sub import *


@login
def one(a): ...


@deco.login
def two(a): ...
