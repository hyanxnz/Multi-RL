"""Liga e desliga a sobreposição (motor/tela, em Rust), que aparece por cima do jogo.

O painel escreve um arquivo com as escolhas; apagar o arquivo fecha a janela. Ela termina sozinha
quando o jogo fecha.
"""
import ctypes
import json
import subprocess

import motor
import idioma
import sistema

EXE = motor.EXE.with_name("multi-rl-tela.exe")
CONFIG = sistema.DADOS / "motor" / "sobrepor.json"
TEMAS = json.loads((sistema.WEB / "temas.json").read_text("utf-8"))  # os mesmos de motor/tela
OPCOES = {"tema": [t["id"] for t in TEMAS], "botoes": ["xbox", "playstation"]}
PADRAO = {"ligado": False, "esquerdo": True, "direito": False, "gatilhos": True,
          "x": 1.0, "y": 0.0, "tamanho": 1.0, "opacidade": 0.8, "tema": "classico",
          # O desenho do controle, com lugar e tamanho próprios.
          "controle": {"ligado": False, "x": 0.0, "y": 0.5, "tamanho": 1.0, "opacidade": 0.5,
                       "botoes": "xbox", "direcional": False, "direito": False, "menu": False}}
LIMITES = {"x": (0, 1), "y": (0, 1), "tamanho": (0.6, 2), "opacidade": (0, 1)}


def limpar(dados, modelo=PADRAO):
    """Só valores que a janela entende, venha o que vier."""
    dados = dados if isinstance(dados, dict) else {}
    certo = {}
    for campo, padrao in modelo.items():
        valor = dados.get(campo, padrao)
        if isinstance(padrao, dict):
            certo[campo] = limpar(valor, padrao)
        elif campo in OPCOES:
            certo[campo] = valor if valor in OPCOES[campo] else padrao
        elif campo in LIMITES:
            numero = isinstance(valor, (int, float)) and not isinstance(valor, bool) and valor == valor
            menor, maior = LIMITES[campo]
            certo[campo] = min(maior, max(menor, float(valor))) if numero else padrao
        else:
            certo[campo] = bool(valor)
    return certo


def aberta():
    """Pela trava dela: o mesmo programa também cuida da Tela esticada, então o nome não basta."""
    kernel = ctypes.WinDLL("kernel32")
    kernel.OpenMutexW.restype = ctypes.c_void_p
    trava = kernel.OpenMutexW(0x100000, False, "MultiRL-Tela")  # SYNCHRONIZE
    if trava:
        kernel.CloseHandle(ctypes.c_void_p(trava))
    return bool(trava)


def ligada(escolhas):
    return escolhas["ligado"] or escolhas["controle"]["ligado"]


def aplicar(escolhas, modo, perfil, previa=0, jogo=False):
    """Deixa a janela como a pessoa escolheu. `previa` é o processo do painel, ou zero."""
    if not ligada(escolhas) or not (previa or jogo):
        CONFIG.unlink(missing_ok=True)
        return
    sistema.gravar_json(CONFIG, {**escolhas, "modo": modo, "perfil": perfil, "previa": previa,
                                  "ingles": idioma.atual == "en"})
    if EXE.is_file() and not aberta():
        subprocess.Popen([str(EXE), str(CONFIG)], cwd=EXE.parent)
