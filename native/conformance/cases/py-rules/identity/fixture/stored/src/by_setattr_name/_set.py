import by_setattr_name


def register(cls):
    setattr(by_setattr_name, cls.__name__, cls)
    return cls


@register
class Thing: ...
