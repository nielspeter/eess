# A sys.path entry inside a root (root_a/vendored): found through the entry, not the root.
import vend_mod
from vend_mod import THING
# A package that raises when imported: the executing oracle answers its error.
from needs_missing import child
import needs_missing.child
