try:
    from os import getenv
except ImportError:
    from other import getenv

getenv("A")

fetch = getenv
fetch("A")
