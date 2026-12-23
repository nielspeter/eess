"""What a `*` import may bind, `setattr` or `vars`, is read as Python's own (bug 0850)."""
from pkg.inner import *

import pkg

setattr(pkg, "by_setattr", 1)
vars(pkg)["by_vars"] = 1
pkg.setattr(pkg, "by_a_method", 1)
