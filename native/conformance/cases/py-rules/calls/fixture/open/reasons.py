import os

if os.name:
    inner = os.getenv
else:
    inner = print
if os.name:
    outer = inner
else:
    outer = os.getenv
outer("A")
