from pkgutil import extend_path

__path__ = extend_path(__path__, __name__)

plugin = 1


def use() -> None:
    plugin = 2
    del plugin
    try:
        raise ValueError
    except ValueError as plugin:
        pass


class Use:
    plugin = 3
    del plugin


use()
