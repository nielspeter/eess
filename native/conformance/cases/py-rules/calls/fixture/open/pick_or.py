import os
import pick_two

if os.name:
    taken = pick_two.chosen
else:
    taken = print
taken("A")
