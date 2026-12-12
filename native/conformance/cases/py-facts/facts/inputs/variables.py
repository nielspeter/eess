import os

LIMIT = 10
TIMEOUT: float = 2.5
NAME: str
a = b = "both"
first, (second, *rest) = values()
[left, right] = pair
os.environ["X"] = "1"
config.value = 2
counter += 1
for loop_name in items:
    pass
if (walrus := compute()):
    pass

if os.name == "nt":
    PLATFORM = "windows"
else:
    PLATFORM: str = "posix"

try:
    import fast
    SPEED = "fast"
except ImportError:
    SPEED = "slow"


class Settings(BaseSettings):
    model_config = SettingsConfigDict(env_file=".env")
    database_url: str
    pool_size: int = 5
    (parenthesized): int = 1
    x, y = 0, 0

    if feature:
        extra: bool = True

    global REGISTRY
    REGISTRY = {}

    class Inner:
        depth: int = 2

    def method(self):
        local = 1
        self.attr: int = local


def function():
    inside = 1

    class Local:
        hidden: int = 3
(no_value): int
