def number(text: str) -> int | None:
    # What is no number is none.
    #
    try:
        return int(text)
    except ValueError:
        return None
