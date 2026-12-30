NAMES = ["fixtures"]
pytest_plugins = [f"a.{name}" for name in NAMES]
pytest_plugins = ".fixtures,"


class TestIt:
    pytest_plugins = ["a.fixtures"]
