import os

if os.name:
    Held = Exception
else:
    Held = ValueError

try:
    os.getcwd()
except (Held, Exception):
    pass
