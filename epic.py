"""Login na Epic, proteção do token e abertura do Rocket League.

Mesmo fluxo do Slipstream (github.com/jun-eau/Slipstream), só com a biblioteca
padrão do Python. A única conexão feita aqui é com o servidor de contas da Epic.
"""
import base64
import ctypes
import json
import re
import subprocess
import urllib.error
import urllib.parse
import urllib.request
import uuid
from ctypes import wintypes
from pathlib import Path

from idioma import T

API = "https://account-public-service-prod.ak.epicgames.com/account/api"
# Identificação pública do launcher da Epic, igual para todo mundo. Não é segredo seu.
CLIENTE = "34a02cf8f4414e29b15921876da36f9a"
AUTORIZACAO = "basic " + base64.b64encode(
    f"{CLIENTE}:daafbccc737745039dffe53d94fc76cf".encode()).decode()
PAGINA_LOGIN = ("https://www.epicgames.com/id/login?redirectUrl="
                "https%3A//www.epicgames.com/id/api/redirect"
                f"%3FclientId%3D{CLIENTE}%26responseType%3Dcode")


class ErroEpic(Exception):
    """Falha com mensagem pronta para mostrar na tela."""


class LoginVencido(ErroEpic):
    """O token salvo não vale mais; precisa entrar de novo."""


# --- criptografia do Windows (DPAPI): só abre neste usuário deste PC ---

class _Blob(ctypes.Structure):
    _fields_ = [("tamanho", wintypes.DWORD), ("dados", ctypes.c_void_p)]


def _dpapi(funcao, dados):
    memoria = ctypes.create_string_buffer(dados, len(dados))
    entrada = _Blob(len(dados), ctypes.cast(memoria, ctypes.c_void_p))
    saida = _Blob()
    sem_janela = 1  # CRYPTPROTECT_UI_FORBIDDEN
    if not getattr(ctypes.windll.crypt32, funcao)(
            ctypes.byref(entrada), None, None, None, None, sem_janela, ctypes.byref(saida)):
        raise ErroEpic(T("O Windows não conseguiu proteger ou abrir o login salvo."))
    try:
        return ctypes.string_at(saida.dados, saida.tamanho)
    finally:
        ctypes.windll.kernel32.LocalFree(ctypes.c_void_p(saida.dados))


def proteger(token):
    return base64.b64encode(_dpapi("CryptProtectData", token.encode())).decode()


def abrir_protegido(texto):
    try:
        return _dpapi("CryptUnprotectData", base64.b64decode(texto)).decode()
    except (ErroEpic, ValueError):
        raise LoginVencido(T("Não consegui abrir o login salvo neste PC.")) from None


# --- servidor de contas da Epic ---

def _pedir(caminho, autorizacao, dados=None):
    pedido = urllib.request.Request(
        API + caminho,
        data=urllib.parse.urlencode(dados).encode() if dados else None,
        headers={"Authorization": autorizacao,
                 "Content-Type": "application/x-www-form-urlencoded",
                 "User-Agent": "UELauncher/16.12.1-36115220+++Portal+Release-Live",
                 "X-Epic-Correlation-ID": "UE4-" + str(uuid.uuid4()).upper()})
    try:
        with urllib.request.urlopen(pedido, timeout=20) as resposta:
            return json.load(resposta)
    except urllib.error.HTTPError as erro:
        try:
            corpo = json.load(erro)
        except ValueError:
            corpo = {}
        codigo = corpo.get("errorCode", "")
        if "refresh_token" in codigo:
            raise LoginVencido(T("O login desta conta venceu.")) from None
        if "authorization_code" in codigo:
            raise ErroEpic(T("Código inválido ou vencido. Pegue um novo no navegador.")) from None
        raise ErroEpic(T("A Epic recusou o pedido ({0}).\n\n{1}", erro.code,
                         corpo.get("errorMessage", "")).strip()) from None
    except (OSError, ValueError):
        raise ErroEpic(T("Não consegui falar com a Epic. Confira sua internet.")) from None


def achar_codigo(texto):
    """Aceita o código puro ou a página inteira copiada."""
    achado = (re.search(r'"authorizationCode"\s*:\s*"([0-9a-fA-F]{32})"', texto)
              or re.fullmatch(r'\s*"?([0-9a-fA-F]{32})"?\s*', texto))
    return achado.group(1) if achado else ""


def entrar(codigo):
    """Troca o código do navegador por um login. Devolve a resposta da Epic."""
    return _pedir("/oauth/token", AUTORIZACAO,
                  {"grant_type": "authorization_code", "code": codigo})


def renovar(token):
    return _pedir("/oauth/token", AUTORIZACAO,
                  {"grant_type": "refresh_token", "refresh_token": token, "token_type": "eg1"})


def codigo_do_jogo(acesso):
    return _pedir("/oauth/exchange", "bearer " + acesso)["code"]


# --- jogo ---

def iniciar_jogo(jogo, codigo, conta_epic):
    """Abre o Rocket League com o anticheat (EAC), já na conta certa."""
    executavel = Path(jogo).with_name("RocketLeague_EAC.exe")
    try:
        subprocess.Popen(
            [str(executavel), "-AUTH_LOGIN=unused", f"-AUTH_PASSWORD={codigo}",
             "-AUTH_TYPE=exchangecode", "-epicapp=Sugar", "-epicenv=Prod", "-EpicPortal",
             '-epicusername=""', f"-epicuserid={conta_epic}"],
            cwd=executavel.parent)
    except OSError as erro:
        # Sem str(erro) completo: nada do código de acesso pode aparecer na tela.
        raise ErroEpic(T("Não consegui abrir o jogo ({0}).\n\n{1}", erro.strerror, executavel)) from None
