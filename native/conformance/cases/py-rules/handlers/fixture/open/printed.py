KINDS = (ValueError, Exception)


def told():
    try:
        work()
    except KINDS as error:
        print(error)
