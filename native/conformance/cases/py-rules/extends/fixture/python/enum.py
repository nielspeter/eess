"""Python's own module of the name, as much of it as says what its classes extend."""


class EnumType(type):
    pass


EnumMeta = EnumType


class Enum(metaclass=EnumType):
    pass


class ReprEnum(Enum):
    pass


class IntEnum(int, ReprEnum):
    pass


class StrEnum(str, ReprEnum):
    pass


def unique(enumeration):
    return enumeration
