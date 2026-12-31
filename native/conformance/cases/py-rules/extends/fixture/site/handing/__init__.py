"""A package that hands on classes of Python's, by names of its own."""

import enum
import struct
import sys
from abc import ABC

Kind = enum.Enum
Broken = struct.error
Fault = LookupError

if sys.version_info >= (3, 14):
    Closed = ABC
else:

    class Closed:
        pass
