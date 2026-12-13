# Each import of the resolution fixture (plan 0686, task 24), resolved as importlib's finders would.
import app
import app.core
import app.sub.leaf
from app import core
from app import VALUE
from app import sub
import ns
import ns.part_a
import ns.part_b
import ns.part_c
import mod
import mod.inner
import stubbed
import stubpkg
import stubpkg.real
import shadow
import thirdparty
from thirdparty import inner
import ext
import both
import compiled_pkg
import sys
import os
import os.path
import collections.abc
import json.decoder
import msvcrt
import nowhere
import app.nowhere
from app import extra
from os import path
from collections import abc
from app import data
from __phello__ import spam
import __phello__.spam
import broken
import broken.child
from broken import child
