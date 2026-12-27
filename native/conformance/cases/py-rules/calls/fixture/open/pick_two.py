import os

if os.name:
    chosen = os.getenv
else:
    chosen = os.environ
