try:
    raise RuntimeError
except RuntimeError as error:
    error.__traceback__.tb_frame.f_globals['util'] = 1
