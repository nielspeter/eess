import compat
import compat as other
from compat import by_star, env, fetch, getenv, own, system


def main() -> None:
    getenv("A"), fetch("A"), by_star("A")
    compat.getenv("A"), other.fetch("A"), compat.system.getenv("A")
    system.getenv("A")
    env["A"], compat.env.get("A"), compat.environ["A"]
    own("A"), compat.own("A")
