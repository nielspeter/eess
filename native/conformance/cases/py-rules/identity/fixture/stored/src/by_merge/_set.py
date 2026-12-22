import by_merge
try:
    by_merge.__dict__ |= {'util': 1}
except AttributeError:
    pass
