"""Português ou inglês. O texto em português é a chave; o inglês fica em web/en.json, que a tela também usa."""
import ctypes
import json
import re

import sistema

ESCOLHAS = ("auto", "pt", "en")
_INGLES = json.loads((sistema.WEB / "en.json").read_text("utf-8"))
atual = "pt"


def do_windows():
    """Português para quem usa o Windows em português, inglês para o resto."""
    return "pt" if ctypes.windll.kernel32.GetUserDefaultUILanguage() & 0x3FF == 0x16 else "en"


def definir(escolha="auto"):
    global atual
    atual = escolha if escolha in ("pt", "en") else do_windows()


def textos():
    return _INGLES if atual == "en" else {}


def T(texto, *valores):
    return re.sub(r"\{(\d)\}", lambda m: str(valores[int(m[1])]), textos().get(texto, texto))


definir()
