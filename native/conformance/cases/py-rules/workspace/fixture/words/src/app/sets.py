import os
from os import environ

os.environ["A"] = "1"
environ["B"] = "2"
del os.environ["A"]
print(os.environ["B"], os.environ.get("C"))
