"""What is not followed: an object's attribute, a parameter and its default, what is held in a list."""
import os


class Reader:
    fetch = staticmethod(os.getenv)
    names = os.environ

    def read(self) -> None:
        self.fetch("A")
        Reader.fetch("A")
        self.names["A"]


def defaulted(getenv=os.getenv) -> None:
    getenv("A")


def given(reader, names) -> None:
    reader("A")
    names["A"]


def handed(function) -> None:
    function


def main() -> None:
    Reader().read()
    defaulted()
    given(os.getenv, os.environ)
    for reader in [os.getenv]:
        reader("A")
