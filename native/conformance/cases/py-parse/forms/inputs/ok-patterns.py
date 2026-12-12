match x:
    case [*rest, y]:
        pass
    case (*rest, y):
        pass
    case [(*rest,), y]:
        pass
    case (a, *rest):
        pass
    case {"k": [*r], **kw}:
        pass
    case C(1, [*r], a=(*s,)):
        pass
    case [*r] as y:
        pass
    case [*r] | (1, *r):
        pass
    case None:
        pass
    case 1:
        pass
