import os


def home() -> str | None:
    return os.getenv("HOME")


PATH = os.environ
