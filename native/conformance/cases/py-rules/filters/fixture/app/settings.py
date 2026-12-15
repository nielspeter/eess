LIMIT = 1
_private: int = 2
first, second = 1, 2


class Settings:
    name: str
    model_config = {}
    _hidden = 1

    class Inner:
        deep = 1

    def method(self):
        local = 1
