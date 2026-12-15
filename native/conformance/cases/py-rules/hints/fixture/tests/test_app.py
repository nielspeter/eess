def test_settings(tmp_path):
    assert tmp_path


class TestSettings:
    def test_validate(self): ...

    def test_hinted_receiver(self: "TestSettings"): ...


def helper(a, b: int = 1): ...


def returns() -> None: ...
