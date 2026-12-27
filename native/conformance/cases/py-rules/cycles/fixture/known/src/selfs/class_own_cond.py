if not __name__:
    X = 1
class C:
    X = 2
    from .class_own_cond import X
