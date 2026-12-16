def more(path: list[str]) -> list[str]:
    path.insert(0, path[0] + "/v2")
    return path
