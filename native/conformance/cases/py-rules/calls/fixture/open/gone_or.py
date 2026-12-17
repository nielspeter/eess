try:
    from lib_gone.format import other as held
except ImportError:
    from gated.gate import run as held

held("A")
