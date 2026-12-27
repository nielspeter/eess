"""What a dialect that binds eess-md is built on, and no rule file asks for: eess-md's part of what `eess.internal` is for the
kernel. It is a published, versioned contract as that is (ADR-011 clause 4): what breaks it is a major version of `eess-md`, and
names the dialects it breaks. eess-crossvalidate reads a document of a corpus through it, and nothing of eess-md whose name
begins with an underscore (bug 1033)."""

from eess_md._runtime import _element as element
from eess_md._steps import SPELLING as SPELLING

__all__ = ["SPELLING", "element"]
