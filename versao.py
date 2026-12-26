"""Avisa quando sai versão nova. Só pergunta ao GitHub qual é a última: nada da pessoa é enviado,
e nada é baixado nem instalado sozinho."""
import json
import re
import urllib.request

import sistema

PAGINA = "https://github.com/hyanxnz/Multi-RL/releases/latest"
API = "https://api.github.com/repos/hyanxnz/Multi-RL/releases/latest"


def _numeros(texto):
    achado = re.fullmatch(r"v?(\d{1,4})\.(\d{1,4})\.(\d{1,4})", str(texto))
    return tuple(map(int, achado.groups())) if achado else None


def nova():
    """O número da versão nova, ou vazio. Sem internet, fica quieto."""
    pedido = urllib.request.Request(API, headers={"User-Agent": sistema.NOME})
    try:
        with urllib.request.urlopen(pedido, timeout=8) as resposta:
            ultima = _numeros(json.loads(resposta.read(1_000_000))["tag_name"])
    except (OSError, ValueError, KeyError, TypeError):
        return ""
    return ".".join(map(str, ultima)) if ultima and ultima > _numeros(sistema.VERSAO) else ""
