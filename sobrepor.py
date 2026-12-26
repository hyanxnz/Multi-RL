"""Liga e desliga a sobreposição (motor/tela, em Rust), que aparece por cima do jogo.

O painel escreve um arquivo com as escolhas; apagar o arquivo fecha a janela. Ela termina sozinha
quando o jogo fecha.
"""
import ctypes
import subprocess
from pathlib import Path

import motor
import sistema

EXE = motor.EXE.with_name("multi-rl-tela.exe")
CONFIG = sistema.DADOS / "motor" / "sobrepor.json"
PADRAO = {"ligado": False, "esquerdo": True, "direito": False, "gatilhos": True,
          "x": 1.0, "y": 0.0, "tamanho": 1.0, "opacidade": 0.8}
LIMITES = {"x": (0, 1), "y": (0, 1), "tamanho": (0.6, 2), "opacidade": (0.2, 1)}


def limpar(dados):
    """Só valores que a janela entende, venha o que vier."""
    dados = dados if isinstance(dados, dict) else {}
    certo = {}
    for campo, padrao in PADRAO.items():
        valor = dados.get(campo, padrao)
        if campo in LIMITES:
            numero = isinstance(valor, (int, float)) and not isinstance(valor, bool) and valor == valor
            menor, maior = LIMITES[campo]
            certo[campo] = min(maior, max(menor, float(valor))) if numero else padrao
        else:
            certo[campo] = bool(valor)
    return certo


def aplicar(escolhas, modo, perfil, previa=0, jogo=False):
    """Deixa a janela como a pessoa escolheu. `previa` é o processo do painel, ou zero."""
    if not escolhas["ligado"] or not (previa or jogo):
        CONFIG.unlink(missing_ok=True)
        return
    sistema.gravar_json(CONFIG, {**escolhas, "modo": modo, "perfil": perfil, "previa": previa})
    if EXE.is_file() and EXE.name not in sistema.processos():
        subprocess.Popen([str(EXE), str(CONFIG)], cwd=EXE.parent)


def tela_cheia():
    """O jogo está em tela cheia exclusiva? Nela, o Windows não deixa nada aparecer por cima."""
    pasta = ctypes.create_unicode_buffer(260)
    if ctypes.WinDLL("shell32").SHGetFolderPathW(None, 5, None, 0, pasta):  # Documentos
        return False
    arquivo = Path(pasta.value) / "My Games/Rocket League/TAGame/Config/TASystemSettings.ini"
    try:
        linhas = arquivo.read_text("utf-8", "replace").splitlines()
    except OSError:
        return False
    secao, achado = "", {}
    for linha in map(str.strip, linhas):
        if linha.startswith("["):
            secao = linha
        elif secao == "[SystemSettings]" and "=" in linha:
            nome, valor = linha.split("=", 1)
            achado[nome.lower()] = valor.strip().lower() == "true"
    return achado.get("fullscreen", False) and not achado.get("borderless", False)
