import helpers, other
me = helpers.caller()
me.__dict__.update({k: v for k, v in vars(other).items() if k not in ("__name__", "__path__", "__spec__", "__loader__", "__file__", "__builtins__")})
from .util import WHO
