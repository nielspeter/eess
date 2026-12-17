"""Takes names from elsewhere, for others to take from it."""
import os
from os import environ as env
from os import getenv

from stars import *

fetch = os.getenv
system = os


def own(name: str) -> str:
    return name


try:
    from os import putenv as put
except ImportError:
    put = None
