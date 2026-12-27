from pkgutil import extend_path

__path__ = extend_path(__path__, __name__)

import its_own_name.plugin as plugin

if not plugin:
    plugin = 1
