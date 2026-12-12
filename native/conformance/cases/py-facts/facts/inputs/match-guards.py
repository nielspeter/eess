match command():
    case Point(x=0) if check(x):
        act()
    case [first, *rest] if len(rest) > limit():
        pass
    case {"k": value}:
        use(value)
