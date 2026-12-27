def __getattr__(name):
    return (ValueError, Exception)
