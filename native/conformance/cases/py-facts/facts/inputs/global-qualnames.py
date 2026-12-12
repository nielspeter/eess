def outer():
    global helper

    def helper():
        def inner():
            pass

    def local():
        pass


class A:
    global free

    def free(self):
        pass

    def method(self):
        pass
