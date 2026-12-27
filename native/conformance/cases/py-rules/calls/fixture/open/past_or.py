from ... import getenv as get

if get:
    read = get
else:
    read = print
read("A")
