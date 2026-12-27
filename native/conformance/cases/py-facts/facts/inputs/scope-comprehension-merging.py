# A list, set or dict comprehension's names join the scope around it only where that scope has no
# entry for the name, after the scopes beside it are resolved (spike 0693).
import os


def reads_after(xs):
    return [z for z in xs], z


ys = [q for q in range(3)]
print(q)


class Fields:
    zs = [w for w in range(2)]
    t = w


def nested_sees_global(y):
    ys = [x for x in y]

    def g():
        return x

    return ys, g


def lambda_beside(xs):
    return [x for x in xs], (lambda: x)


def declared(xs):
    global gq
    return [gq for _ in xs]


def shadows_import(paths):
    names = [os for os in paths]
    return os.getenv("X"), names


def target_read_outside():
    return [os.sep for os in [os]]


def first_iterable():
    xs = [1]
    return [x for x in xs]


def generator_inside(rows):
    return [list(y for y in x) for x in rows]


def nested(rows):
    return {k: [v for v in row] for k, row in rows}


def nested_reads_local(rows):
    v = 1
    return [[y + v for y in x] for x in rows]


firsts = [(last := v) for v in range(3)]


class K2:
    names = [__class__ for _ in range(1)]


def closes_over(xs):
    v = 1
    return [lambda: v for _ in xs], v


def walrus_beside_import(xs):
    import os

    return [((os := x), os.sep) for x in xs]


def cell_over_free():
    x = 1

    def f():
        return x, [(x, lambda: x) for x in range(2)]

    return f


def walrus_in_nested(rows):
    out = [[(y := v) for v in r] for r in rows]
    return out, y


def comprehension_cell(xs):
    x = 0
    return [lambda: x for x in xs], x
