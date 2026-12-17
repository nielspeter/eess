"""Where Python 3.15 may import a module that `__lazy_modules__` lists lazily, and each change of that list."""
import contextlib

__lazy_modules__ = ["json", "os.path"]
import json, os.path
from json import decoder
from json import *

__lazy_modules__ = {"csv"}
__lazy_modules__: tuple = ("csv", "ast")
__lazy_modules__ += ["bz2"]
__lazy_modules__.extend(("dis",))
__lazy_modules__.append("glob")
__lazy_modules__.append(name)
__lazy_modules__ = list("ab")
__lazy_modules__ |= {"csv"}
__lazy_modules__[0] = "csv"
__lazy_modules__ = {"csv", name}
__all__ = {"csv"}

if json:
    import csv
elif csv:
    import ast
else:
    import bz2
with contextlib.nullcontext():
    import dis
for each in ():
    import glob
while None:
    import gzip
match json:
    case 1:
        import heapq
try:
    import html
    if json:
        import hashlib
except OSError:
    import imaplib
else:
    import inspect
finally:
    import io
try:
    import keyword
except ImportError:
    import locale
import logging


class Held:
    __lazy_modules__ = ["mmap"]
    import mmap


def later():
    __lazy_modules__ = ["netrc"]
    import netrc
    try:
        import numbers
    finally:
        pass


try:
    import operator
except ValueError:
    from . import pickle
else:
    import profile
try:
    import queue
finally:
    import random
try:
    import sched
except ImportError:
    import secrets
else:
    import select


def relative():
    from . import shelve
