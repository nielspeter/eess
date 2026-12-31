"""A base that a loop takes apart."""

from shop.models import Model


class Tree:
    """Each side of it is a tree again."""


Tree.left = Tree.right = Tree.next = Tree

at = last = Tree
for _ in range(2):
    at = at.left
    at = at.right
    last = last.next


class OfTree(at):
    pass


class OfLast(last):
    pass


class Certain(at, Model):
    """What one base may be does not matter where the other says yes."""
