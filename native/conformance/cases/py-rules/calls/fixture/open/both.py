import os

get = os.getenv if os else None
get = os.environ.get
get("A")
read = os.getenv
read = os.environ.get
read("A")
