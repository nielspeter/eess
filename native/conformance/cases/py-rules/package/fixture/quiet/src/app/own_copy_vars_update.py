import helpers, other
me = helpers.caller()
vars(me).update({k: v for k, v in other.__dict__.items() if k not in ("__name__", "__path__", "__spec__", "__loader__", "__file__", "__builtins__")})
from .util import WHO
