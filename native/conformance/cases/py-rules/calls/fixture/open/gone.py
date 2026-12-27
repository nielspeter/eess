from missing import getenv
from app import putenv, getenv as served

getenv("A")
putenv("A", "b"), served("A")
