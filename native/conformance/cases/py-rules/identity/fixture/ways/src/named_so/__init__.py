def iter_modules(path: list[str]) -> None:
    path.insert(0, path[0] + "/v2")


iter_modules(__path__)
