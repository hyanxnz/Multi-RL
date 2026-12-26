"""Tela esticada: põe o jogo em Sem borda e o Windows na resolução escolhida, só enquanto ele roda.

Quem segura a resolução é um programa à parte (motor/tela/src/esticar.rs): se o painel fechar ou
travar, a tela volta do mesmo jeito.
"""
import ctypes
import re
import subprocess
import time
from ctypes import wintypes
from pathlib import Path

import motor
import sistema
from idioma import T

EXE = motor.EXE.with_name("multi-rl-tela.exe")
CONFIG = sistema.DADOS / "motor" / "esticar.json"
PADRAO = {"ligado": False, "largura": 0, "altura": 0, "antes": {}}
SEM_BORDA = {"Fullscreen": "False", "Borderless": "True"}
VIDEO = ("Fullscreen", "Borderless", "ResX", "ResY")  # o jogo troca a resolução dele junto com a tela
_user = ctypes.WinDLL("user32")


class _Modo(ctypes.Structure):  # DEVMODEW
    _fields_ = [("nome", wintypes.WCHAR * 32), ("versao", wintypes.WORD), ("driver", wintypes.WORD),
                ("tamanho", wintypes.WORD), ("extra", wintypes.WORD), ("campos", wintypes.DWORD),
                ("posicao", wintypes.LONG * 2), ("giro", wintypes.DWORD), ("fixo", wintypes.DWORD),
                ("cores", ctypes.c_short * 5), ("forma", wintypes.WCHAR * 32), ("dpi", wintypes.WORD),
                ("bits", wintypes.DWORD), ("largura", wintypes.DWORD), ("altura", wintypes.DWORD),
                ("opcoes", wintypes.DWORD), ("hz", wintypes.DWORD), ("resto", wintypes.DWORD * 8)]


def _modo(numero):
    m = _Modo(tamanho=ctypes.sizeof(_Modo))
    return m if _user.EnumDisplaySettingsExW(None, numero, ctypes.byref(m), 0) else None


def atual():
    m = _modo(-1)
    return (m.largura, m.altura) if m else (0, 0)


def resolucoes():
    """Todas as que o monitor e a placa aceitam, menos a normal, da maior para a menor, com os Hz."""
    normal = _modo(-2)  # a que está guardada no Windows, mesmo com a esticada em uso
    achadas, numero = {}, 0
    while normal and (m := _modo(numero)):
        numero += 1
        if m.bits == normal.bits and (m.largura, m.altura) != (normal.largura, normal.altura):
            achadas[m.largura, m.altura] = max(m.hz, achadas.get((m.largura, m.altura), 0))
    return [{"largura": l, "altura": a, "hz": hz,
             "estica": l / a < normal.largura / normal.altura - 0.02} for (l, a), hz in
            sorted(achadas.items(), key=lambda i: (i[0][1], i[0][0]), reverse=True)]


def limpar(dados):
    dados = dados if isinstance(dados, dict) else {}
    certo = {"ligado": bool(dados.get("ligado"))}
    for lado in ("largura", "altura"):
        valor = dados.get(lado)
        certo[lado] = valor if type(valor) is int and 0 < valor < 20000 else 0
    antes = dados.get("antes")
    certo["antes"] = {k: str(v) for k, v in (antes if isinstance(antes, dict) else {}).items()
                      if k in VIDEO and re.fullmatch(r"\w{1,8}", str(v))}
    certo["ligado"] &= bool(certo["largura"] and certo["altura"])
    return certo


# --- configuração de vídeo do jogo ---

def arquivo_do_jogo():
    pasta = ctypes.create_unicode_buffer(260)
    if ctypes.WinDLL("shell32").SHGetFolderPathW(None, 5, None, 0, pasta):  # Documentos
        return None
    return Path(pasta.value) / "My Games/Rocket League/TAGame/Config/TASystemSettings.ini"


def _secao(texto):
    """Onde começa e termina [SystemSettings], a única parte que vale no PC."""
    comeco = re.search(r"^\[SystemSettings\]\s*$", texto, re.M)
    if not comeco:
        return None
    fim = re.search(r"^\[", texto[comeco.end():], re.M)
    return comeco.end(), comeco.end() + fim.start() if fim else len(texto)


def video():
    """As escolhas de vídeo do jogo, ou vazio se ele nunca foi aberto neste PC."""
    try:
        texto = arquivo_do_jogo().read_bytes().decode("latin-1")
    except (OSError, AttributeError):
        return {}
    onde = _secao(texto)
    if not onde:
        return {}
    return {k: v.strip() for k, v in re.findall(
        rf"^({'|'.join(VIDEO)})=([^\r\n]*)", texto[slice(*onde)], re.M)}


def gravar_video(valores):
    """Troca só as linhas pedidas; o resto do arquivo fica byte a byte igual. Diz se deu certo."""
    try:
        arquivo = arquivo_do_jogo()
        texto = arquivo.read_bytes().decode("latin-1")
        comeco, fim = _secao(texto)
        parte = texto[comeco:fim]
        for nome, valor in valores.items():
            parte, vezes = re.subn(rf"^{nome}=[^\r\n]*", f"{nome}={valor}", parte, flags=re.M)
            if not vezes:
                return False
        novo = texto[:comeco] + parte + texto[fim:]
        if novo != texto:
            sistema.gravar_bytes(arquivo, novo.encode("latin-1"))
        return True
    except (OSError, TypeError, AttributeError):
        return False


def tela_cheia():
    """O jogo está em tela cheia exclusiva? Nela, o Windows não deixa nada aparecer por cima."""
    v = video()
    return v.get("Fullscreen", "").lower() == "true" and v.get("Borderless", "").lower() != "true"


def sugestao():
    """A resolução que a pessoa já usa no jogo, se não for a normal do monitor."""
    v = video()
    return next((r for r in resolucoes() if [str(r["largura"]), str(r["altura"])]
                 == [v.get("ResX"), v.get("ResY")]), None)


# --- ligar e desligar ---

def preparar_jogo(escolhas):
    """Com o jogo fechado, põe em Sem borda ou devolve como a pessoa deixou. Devolve o `antes`."""
    v, antes = video(), escolhas["antes"]
    agora = {k: v[k] for k in SEM_BORDA if k in v}
    if escolhas["ligado"]:
        if agora == SEM_BORDA:
            return antes or v
        if len(agora) < 2:
            raise motor.ErroMotor(T("Abra o Rocket League uma vez antes de usar a Tela esticada."))
        if not gravar_video(SEM_BORDA):
            raise motor.ErroMotor(T("Não consegui pôr o jogo em Sem borda. No jogo, escolha Sem borda em "
                                    "Configurações > Vídeo e tente de novo."))
        return v
    # Se a pessoa já mudou no jogo, vale a escolha dela.
    if antes and agora == SEM_BORDA and not gravar_video(antes):
        return antes
    return {}


def ligar(escolhas):
    medida = {k: escolhas[k] for k in ("largura", "altura")}
    sistema.gravar_json(CONFIG, medida)
    subprocess.Popen([str(EXE), "esticar", str(CONFIG)], cwd=EXE.parent)
    limite = time.monotonic() + 8
    while atual() != tuple(medida.values()):
        if time.monotonic() > limite:
            desligar()
            raise motor.ErroMotor(T("O monitor não aceitou essa resolução. Escolha outra em Na tela."))
        time.sleep(0.1)


def desligar():
    CONFIG.unlink(missing_ok=True)
