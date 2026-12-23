match x:
    case [(a), (b)]:
        pass
    case (1 + 2j) | (-1) | (a.b):
        pass
    case A((a), k=(1 | 2), _=(b)):
        pass
    case A(_=_) | (A()):
        pass
    case __.a | _a.b():
        pass
