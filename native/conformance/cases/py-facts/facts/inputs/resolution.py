import os
import os.path
import os.path as osp
from os import environ as env
from . import sibling

try:
    import ujson as json
except ImportError:
    import json

home = env["HOME"]
joined = os.path.join("a", osp.join("b", "c"))
print(sibling.name, json.dumps({}))


def rebinds():
    os = fake_module()
    return os.getenv("X")


def parameter(os):
    return os.getenv("X")


def imports_locally():
    import subprocess as sp
    return sp.run(["true"])


def closure():
    from pathlib import Path

    def inner():
        return Path.cwd(), os.getenv("HOME")

    return inner


def declares():
    global os
    return os.environ


class Client:
    import logging

    def method(self, value):
        self.session.get(value)
        return logging.getLogger(), type(self).__name__
