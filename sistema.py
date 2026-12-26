"""Pastas do programa e as poucas chamadas diretas ao Windows."""
import ctypes
import json
import os
import sys
import winreg
from ctypes import wintypes
from pathlib import Path

NOME = "Multi-RL"
VERSAO = "1.2.0"
EMPACOTADO = getattr(sys, "frozen", False)
FONTE = Path(__file__).resolve().parent
# Pronto: a pasta do .exe. Em desenvolvimento: a mesma pasta, dentro do projeto.
PASTA = Path(sys.executable).parent if EMPACOTADO else FONTE / NOME
DADOS = Path(os.environ.get("MULTIRL_DADOS") or PASTA / "dados")
RECURSOS = Path(getattr(sys, "_MEIPASS", FONTE))
WEB = RECURSOS / "web"


def gravar_bytes(arquivo, conteudo):
    """Grava em um temporário e troca, para nunca deixar o arquivo pela metade."""
    arquivo = Path(arquivo)
    arquivo.parent.mkdir(parents=True, exist_ok=True)
    temporario = arquivo.with_name(arquivo.name + ".multirl.tmp")
    temporario.write_bytes(conteudo)
    os.replace(temporario, arquivo)


def gravar_json(arquivo, dados):
    gravar_bytes(arquivo, json.dumps(dados, indent=2, ensure_ascii=False).encode("utf-8"))


class _Processo(ctypes.Structure):
    _fields_ = [("tamanho", wintypes.DWORD), ("uso", wintypes.DWORD), ("pid", wintypes.DWORD),
                ("heap", ctypes.c_void_p), ("modulo", wintypes.DWORD), ("threads", wintypes.DWORD),
                ("pai", wintypes.DWORD), ("prioridade", ctypes.c_long), ("flags", wintypes.DWORD),
                ("nome", wintypes.WCHAR * 260)]


_kernel = ctypes.WinDLL("kernel32", use_last_error=True)
_kernel.CreateToolhelp32Snapshot.restype = wintypes.HANDLE
_kernel.CreateToolhelp32Snapshot.argtypes = [wintypes.DWORD, wintypes.DWORD]
_kernel.Process32FirstW.argtypes = [wintypes.HANDLE, ctypes.POINTER(_Processo)]
_kernel.Process32NextW.argtypes = [wintypes.HANDLE, ctypes.POINTER(_Processo)]
_kernel.CloseHandle.argtypes = [wintypes.HANDLE]


def processos():
    """Nomes (minúsculos) de tudo o que está rodando. Bem mais leve que o tasklist."""
    foto = _kernel.CreateToolhelp32Snapshot(2, 0)  # TH32CS_SNAPPROCESS
    nomes, p = set(), _Processo(tamanho=ctypes.sizeof(_Processo))
    try:
        tem = _kernel.Process32FirstW(foto, ctypes.byref(p))
        while tem:
            nomes.add(p.nome.lower())
            tem = _kernel.Process32NextW(foto, ctypes.byref(p))
    finally:
        _kernel.CloseHandle(foto)
    return nomes


def jogo_aberto():
    return "rocketleague.exe" in processos()


def tem_webview2():
    """A tela do painel usa o WebView2. O Windows 11 já traz; o 10 pode não ter."""
    chave = r"Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
    for raiz, caminho in ((winreg.HKEY_LOCAL_MACHINE, rf"SOFTWARE\WOW6432Node\{chave}"),
                          (winreg.HKEY_LOCAL_MACHINE, rf"SOFTWARE\{chave}"),
                          (winreg.HKEY_CURRENT_USER, rf"Software\{chave}")):
        try:
            with winreg.OpenKey(raiz, caminho) as c:
                if winreg.QueryValueEx(c, "pv")[0] not in ("", "0.0.0.0"):
                    return True
        except OSError:
            continue
    return False


def ja_aberto():
    """Dois painéis ao mesmo tempo poderiam gravar um token velho por cima do novo."""
    aberto = False
    for nome in ("MultiRL-Painel", "PainelContasRL"):  # o segundo é o painel antigo
        _kernel.CreateMutexW(None, False, nome)
        aberto |= ctypes.get_last_error() == 183  # ERROR_ALREADY_EXISTS
    return aberto


def mostrar_painel_aberto():
    usuario = ctypes.WinDLL("user32")
    usuario.FindWindowW.restype = wintypes.HWND
    janela = usuario.FindWindowW(None, NOME)
    if janela:
        usuario.ShowWindow(wintypes.HWND(janela), 9)  # SW_RESTORE
        usuario.SetForegroundWindow(wintypes.HWND(janela))


def escurecer_barra(titulo=NOME):
    """Barra de título do Windows na cor do painel."""
    usuario, dwm = ctypes.WinDLL("user32"), ctypes.WinDLL("dwmapi")
    usuario.FindWindowW.restype = wintypes.HWND
    janela = usuario.FindWindowW(None, titulo)
    if janela:
        for atributo, valor in ((20, 1), (35, 0x2A110A), (36, 0xFFEFE6)):  # escuro, fundo, texto
            v = ctypes.c_int(valor)
            dwm.DwmSetWindowAttribute(wintypes.HWND(janela), atributo, ctypes.byref(v), 4)
