import os


def mine(name: str) -> None: ...


if os.name:
    held = os.getenv
elif os.sep:
    held = os.putenv
else:
    held = mine
held("A")
