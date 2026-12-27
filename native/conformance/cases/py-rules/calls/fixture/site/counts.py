import enum


class Kind(enum.IntEnum):
    ONE = 1


enum.IntEnum._convert_("Kinds", __name__, lambda name: name == "SOME", {"SOME": 1})
