"""Liga e acompanha o motor próprio de controle (motor/, em Rust).

A conversa é por dois arquivos: o painel escreve o perfil, o motor escreve o estado. Assim o motor
continua sozinho se o painel fechar, e termina quando o jogo fecha ou o perfil é apagado.
"""
import json
import os
import subprocess
import time
from pathlib import Path

import controle
import sistema
from idioma import T

EXE = sistema.RECURSOS / "motor" / "pronto" / "multi-rl-motor.exe"
AJUDANTE = EXE.with_name("multi-rl-ajudante.exe")
INSTALADO = Path(os.environ.get("ProgramFiles", r"C:\Program Files")) / "Multi-RL Ajudante" / AJUDANTE.name
PERFIL = sistema.DADOS / "motor" / "perfil.json"
ESTADO = sistema.DADOS / "motor" / "estado.json"
PREPARO = sistema.DADOS / "motor" / "preparo.json"

FALHAS = {
    "hide_many": "Tem mais de um controle ligado. Deixe só um e tente de novo.",
    "hide_unsupported": "O motor não consegue esconder este controle. Ligue pelo cabo USB ou jogue com a Deadzone desligada.",
    "hide_failed": "O controle não aceitou ser escondido. Tire e coloque de volta, e tente de novo.",
    "hide_replug": "Tire o controle da USB e coloque de volta.",
    "hide_missing": "O HidHide não respondeu. Se você acabou de preparar o motor, reinicie o Windows.",
    "hide_busy": "Outro programa está usando o HidHide. Feche a janela dele e tente de novo.",
    "hide_inverse": "O HidHide está em modo inverso. Desligue esse modo nele.",
    "hide_others": "O HidHide está desligado, mas tem outros aparelhos na lista. Não mudei nada.",
    "padforge_aberto": "Feche o PadForge primeiro. Os dois não podem cuidar do mesmo controle.",
    "sem_ajudante": "Falta instalar o ajudante do motor, ou ele é de outra versão. Clique em Preparar para instalar.",
    "helper_denied": "O Windows pediu permissão e ela foi negada.",
    "driver_missing": "O ViGEmBus não respondeu. Reinicie o Windows e tente de novo.",
    "driver_version": "A versão do ViGEmBus não serve. Desinstale ela no Windows e clique em Preparar.",
    "setup_download": "Não consegui baixar os drivers. Veja a internet e tente de novo.",
    "setup_changed": "O arquivo baixado não é o esperado. Nada foi instalado.",
    "setup_driver": "Um driver não instalou. Reinicie o Windows e tente de novo.",
    "setup_helper": "Não consegui instalar ou remover o ajudante. Feche o jogo e tente de novo.",
    "setup_disk": "Não consegui gravar os arquivos. Veja o espaço em disco.",
}


class ErroMotor(Exception):
    """Falha com mensagem pronta para mostrar na tela."""


def explicar(falha):
    if falha in FALHAS:
        return T(FALHAS[falha])
    return T("O motor do controle não ligou ({0}). Tente de novo ou jogue com a Deadzone desligada.", T(falha))


def falta():
    """O que impede o motor de funcionar neste PC. Vazio: está tudo pronto."""
    drivers = Path(os.environ.get("SystemRoot", r"C:\Windows")) / "System32" / "drivers"
    if not (EXE.is_file() and AJUDANTE.is_file()):
        return T("Faltam arquivos do motor. Baixe o Multi-RL de novo.")
    if not all((drivers / nome).is_file() for nome in ("ViGEmBus.sys", "HidHide.sys")):
        return T("O motor precisa de dois drivers gratuitos. Clique em Preparar para instalar.")
    return "" if _ajudante_igual() else explicar("sem_ajudante")


def _ajudante_igual():
    """Ele roda como administrador, então só vale o que veio com esta versão."""
    try:
        return INSTALADO.read_bytes() == AJUDANTE.read_bytes()
    except OSError:
        return False


def instalado():
    return INSTALADO.is_file()


def _tarefa(nome, passo):
    """Preparar ou remover: o Windows pede permissão uma vez. Devolve se precisa reiniciar."""
    if sistema.jogo_aberto():
        raise ErroMotor(T("Feche o Rocket League primeiro."))
    desligar()
    PREPARO.parent.mkdir(parents=True, exist_ok=True)
    PREPARO.unlink(missing_ok=True)
    try:
        processo = subprocess.Popen([str(EXE), nome, str(PREPARO)], cwd=EXE.parent)
    except OSError as erro:
        raise ErroMotor(T("Não consegui abrir o motor do controle ({0}).", erro.strerror)) from None
    while processo.poll() is None:
        passo(_estado(PREPARO))
        time.sleep(0.2)
    fim = _estado(PREPARO)
    PREPARO.unlink(missing_ok=True)
    if fim.get("fase") != "fim" or fim.get("falha"):
        raise ErroMotor(explicar(fim.get("falha") or "sem resposta"))
    return bool(fim.get("reiniciar"))


def preparar(passo):
    return _tarefa("preparar", passo)


def remover():
    return _tarefa("remover", lambda estado: None)


def rodando():
    return EXE.name in sistema.processos()


def _estado(arquivo=None):
    try:
        return json.loads((arquivo or ESTADO).read_text("utf-8"))
    except (OSError, ValueError):
        return {}


def situacao(processos):
    """Para a tela: ligado agora? E, se parou no meio do jogo, por quê?"""
    estado = _estado()
    if EXE.name in processos:
        return {"ligado": estado.get("fase") == "ligado", "falha": ""}
    falha = estado.get("falha")
    return {"ligado": False, "falha": explicar(falha) if falha else ""}


def _gravar(perfil):
    sistema.gravar_json(PERFIL, {**controle.limpar(perfil), "id": perfil["id"]})


def ligar(perfil, espera=30):
    """Só volta quando o jogo já pode abrir com um controle só à vista."""
    motivo = falta()
    if motivo:
        raise ErroMotor(motivo)
    desligar()
    ESTADO.unlink(missing_ok=True)
    _gravar(perfil)
    try:
        processo = subprocess.Popen([str(EXE), str(PERFIL), str(ESTADO)], cwd=EXE.parent)
    except OSError as erro:
        raise ErroMotor(T("Não consegui abrir o motor do controle ({0}).", erro.strerror)) from None
    limite = time.monotonic() + espera
    while time.monotonic() < limite:
        estado = _estado()
        if estado.get("fase") == "ligado":
            return
        if estado.get("falha") or processo.poll() is not None:
            break
        time.sleep(0.1)
    falha = _estado().get("falha") or "sem resposta"
    PERFIL.unlink(missing_ok=True)
    ESTADO.unlink(missing_ok=True)  # já virou mensagem
    raise ErroMotor(explicar(falha))


def desligar(espera=12):
    """Apagar o perfil é o pedido para parar. O próprio motor devolve o controle."""
    PERFIL.unlink(missing_ok=True)
    limite = time.monotonic() + espera
    while rodando():
        if time.monotonic() > limite:
            raise ErroMotor(T("O motor do controle ainda está fechando. Tente de novo em instantes."))
        time.sleep(0.2)


def atualizar(perfil):
    """Se este perfil está em uso no motor, a mudança vale na hora, com o jogo aberto."""
    try:
        em_uso = json.loads(PERFIL.read_text("utf-8")).get("id") == perfil["id"]
    except (OSError, ValueError):
        return
    if em_uso:
        _gravar(perfil)
