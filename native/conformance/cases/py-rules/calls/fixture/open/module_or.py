import os
import made_here
import star_a

if os.name:
    held = star_a
else:
    held = made_here
held.pick("A")
