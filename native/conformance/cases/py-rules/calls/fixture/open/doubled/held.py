import os

if os.name:
    held = os.getenv
else:

    class Held:
        pass

    held = Held
