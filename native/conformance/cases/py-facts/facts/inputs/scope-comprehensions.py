data = [1, 2]
squares = [n * n for n in data if n]
pairs = {k: v for k, v in zip(keys, data)}
unique = {m for m in data}
total = sum(g for g in data if g > limit)


def collect(items, factor):
    scaled = [i * factor for i in items]
    nested = [[j for j in row] for row in items]
    lazy = (k * factor for k in items)
    found = [w for w in items if (hit := w)]
    return scaled, nested, lazy, found, hit


class Table:
    columns = ["a", "b"]
    upper = [c.upper() for c in columns]
    lengths = (len(c) for c in columns)


cross = [x * y for x in data for y in range(x) if y]


def chains(rows, offset):
    return (cell + offset for row in rows for cell in row if cell)


def second_clause(param):
    return [y for x in range(3) for y in param]
