# A module importlib loads by a name no import statement can write (as Django loads its
# migrations): eess-py names it no module, so its relative import resolves to nothing.
from ..core import VALUE
