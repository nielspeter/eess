import other.sub


def load():
    import other.late


def kept():
    return other.late.X


kept()
