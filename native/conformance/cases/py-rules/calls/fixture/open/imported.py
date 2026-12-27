import os

try:
    from os import getenv as get
except ImportError:
    get = os.environ.get
get("A")
