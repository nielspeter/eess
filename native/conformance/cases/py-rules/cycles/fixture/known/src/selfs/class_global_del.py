X = 1
class C:
    global X
    del X
    from .class_global_del import X
