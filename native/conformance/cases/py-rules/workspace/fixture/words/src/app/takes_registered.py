# In a function, for the recorder runs what a file imports without the other finder, where eess-py passes this one: bug 0974.
def take():
    import registers.sub as sub

    return sub
