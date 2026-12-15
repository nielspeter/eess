from pkgutil import extend_path

__path__ = extend_path(__path__, __name__)

from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from json import decoder as plugin
