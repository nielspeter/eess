# Relative imports, resolved from this file's module name, `app.sub.leaf`.
from . import sibling
from .. import core
from ..core import VALUE
from ...outside import x
from .missing import y
from . import *

sibling.run()
core.VALUE.real
VALUE.bit_length()
x.anything
y.anything

import json
from . import json
json.dumps({})
print("unbound")
