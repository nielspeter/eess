import os

first = (second := os.getenv)
first("A")
second("A")
