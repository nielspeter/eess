from planted import root


def find(key):
    node = root
    while node:
        if key < node.key:
            node = node.left
        elif node.more:
            node = node.right
        elif key:
            node = node.parent
        else:
            node = node.next
    node.visit()
