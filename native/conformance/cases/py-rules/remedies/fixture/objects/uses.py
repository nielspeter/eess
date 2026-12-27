from store import Store, store

store.commit()
Store.connect()


def run(other: Store) -> int:
    other.commit()
    return 0
