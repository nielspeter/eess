from . import getenv, low
from .low import getenv as low_getenv


def main() -> None:
    getenv("A"), low.getenv("A"), low_getenv("A")
    low.read("A")
