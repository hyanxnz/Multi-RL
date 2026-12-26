"""Ponte entre a tela (web/) e o resto: tudo o que os botões fazem passa por aqui."""
import ctypes
import functools
import json
import os
import sys
import threading
import time
import webbrowser
import winreg
from datetime import datetime, timezone
from pathlib import Path

import webview

import controle
import epic
import esticar
import idioma
import loja
import motor
import sistema
import sobrepor
import versao
from idioma import T
from loja import Erro

INICIAR = r"Software\Microsoft\Windows\CurrentVersion\Run"


def exposto(funcao):
    """Toda falha volta para a tela como mensagem, nunca como silêncio."""
    @functools.wraps(funcao)
    def dentro(self, *dados):
        try:
            return {"ok": True, "valor": funcao(self, *dados)}
        except epic.LoginVencido as erro:
            return {"ok": False, "erro": str(erro), "login": True}
        except (Erro, epic.ErroEpic, motor.ErroMotor) as erro:
            return {"ok": False, "erro": str(erro)}
        except Exception as erro:
            # Só o tipo: o texto do erro poderia conter dado de login.
            return {"ok": False, "erro": T("Algo inesperado aconteceu ({0}).", type(erro).__name__)}
    return dentro


def discos():
    """Só os discos do próprio PC: um de rede desligado faria a busca demorar."""
    return [d for d in os.listdrives() if ctypes.windll.kernel32.GetDriveTypeW(d) == 3]


def jogo_em(pasta):
    """O RocketLeague.exe desta pasta, seja ela a do jogo ou a do executável."""
    for dentro in ("Binaries/Win64", "."):
        exe = Path(pasta) / dentro / "RocketLeague.exe"
        if exe.with_name("RocketLeague_EAC.exe").is_file():
            return str(exe)
    return ""


def achar_jogo(atual):
    """O que já valia, o que a Epic anotou ao instalar e, por fim, as pastas padrão dela."""
    pastas = [Path(atual).parent] if atual else []
    dados_epic = Path(os.environ.get("PROGRAMDATA", r"C:\ProgramData")) / "Epic"
    for item in (dados_epic / "EpicGamesLauncher/Data/Manifests").glob("*.item"):
        try:
            dados = json.loads(item.read_text("utf-8"))
            if dados.get("AppName") == "Sugar":
                pastas.append(dados["InstallLocation"])
        except (OSError, ValueError, KeyError, AttributeError):
            continue
    try:
        lista = json.loads((dados_epic / "UnrealEngineLauncher/LauncherInstalled.dat").read_text("utf-8"))
        pastas += [i["InstallLocation"] for i in lista["InstallationList"] if i.get("AppName") == "Sugar"]
    except (OSError, ValueError, KeyError, TypeError, AttributeError):
        pass
    pastas.append(Path.home() / "Epic Games/rocketleague")
    for disco in discos():
        pastas += [Path(disco) / p / "rocketleague"
                   for p in ("Program Files/Epic Games", "Epic Games", "Program Files (x86)/Epic Games", "Games")]
    return next(filter(None, map(jogo_em, pastas)), "")


def comando():
    """Como o Windows deve chamar este programa."""
    return sistema.PASTA / f"{sistema.NOME}.exe"


class Api:
    # Tudo que começa com _ fica fora do alcance da tela.
    def __init__(self):
        self._loja = loja.Loja()
        self._janela = None
        self._login = None  # janela da Epic, quando aberta
        self._ocupado = threading.Lock()
        self._trabalho = ""
        self._jogando = None  # (id da conta, até quando o tempo já foi somado)
        self._previa = False  # a pessoa está escolhendo o lugar da sobreposição
        self._na_steam = bool(os.environ.get("SteamGameId"))
        self._procurar_jogo()
        threading.Thread(target=self._vigiar, daemon=True).start()

    def _procurar_jogo(self):
        atual = self._loja.d["ajustes"]["jogo"]
        jogo = achar_jogo(atual)
        if jogo and jogo != atual:
            self._loja.ajustar({"jogo": jogo})
        return jogo

    # --- leitura ---
    @exposto
    def inicial(self):
        d = self._loja.d
        return {"contas": self._loja.contas_da_tela(), "perfis": d["perfis"],
                "ajustes": {**d["ajustes"], "iniciar": self._inicia_com_windows()},
                "modelos": controle.MODELOS, "temas": sobrepor.TEMAS, "dias": self._loja.dias(),
                "versao": sistema.VERSAO, "idioma": idioma.atual, "textos": idioma.textos(),
                "motor_falta": motor.falta(), "motor_instalado": motor.instalado(),
                "tela_cheia": esticar.tela_cheia(), "resolucoes": esticar.resolucoes(),
                "sugestao": esticar.sugestao(),
                "copias": self._loja.copias(), "estampas": loja.ESTAMPAS, "icones": loja.ICONES,
                "cores": loja.CORES, "entradas": list(controle.ENTRADAS),
                "saidas": list(controle.SAIDAS), "jogo_ok": bool(achar_jogo(d["ajustes"]["jogo"])),
                "empacotado": sistema.EMPACOTADO}

    @exposto
    def estado(self):
        nomes = sistema.processos()
        jogando = self._jogando
        return {"jogo": "rocketleague.exe" in nomes,
                "trabalho": self._trabalho, "conta": jogando[0] if jogando else None,
                "motor": motor.situacao(nomes)}

    # --- contas ---
    @exposto
    def adicionar(self, campos):
        return self._loja.adicionar(campos)

    @exposto
    def editar(self, id_conta, campos):
        self._loja.editar(id_conta, campos)

    @exposto
    def remover(self, id_conta):
        self._livre()
        try:
            self._loja.remover(id_conta)
        finally:
            self._soltar()

    @exposto
    def ordenar(self, ids):
        self._loja.ordenar(ids)

    # --- login ---
    @exposto
    def login_navegador(self):
        webbrowser.open(epic.PAGINA_LOGIN)

    @exposto
    def login_codigo(self, id_conta, texto):
        codigo = epic.achar_codigo(texto)
        if not codigo:
            raise Erro(T("Não achei o código. Ele tem 32 letras e números."))
        return self._entrar(id_conta, codigo)

    @exposto
    def login_janela(self, id_conta):
        """Login na página da Epic, em janela própria. A senha não passa pelo painel."""
        self._loja.conta(id_conta)
        if self._login:
            raise Erro(T("A janela da Epic já está aberta."))
        janela = self._login = webview.create_window(T("Entrar na Epic Games"), html="<body style='background:#121212'>",
                                       width=520, height=760, background_color="#121212")
        fechou = threading.Event()

        def ao_fechar():
            self._login = None
            fechou.set()

        janela.events.closed += ao_fechar
        janela.events.loaded.wait(15)
        if fechou.is_set():
            return None
        janela.clear_cookies()  # senão ela entraria direto na conta anterior
        janela.load_url(epic.PAGINA_LOGIN)
        codigo = ""
        while not codigo and not fechou.wait(0.7):
            try:
                if "epicgames.com/id/api/redirect" in (janela.get_current_url() or ""):
                    codigo = epic.achar_codigo(janela.evaluate_js("document.body.innerText") or "")
            except Exception:  # janela fechando ou página trocando
                continue
        if not codigo:
            return None
        janela.destroy()
        return self._entrar(id_conta, codigo)

    def _entrar(self, id_conta, codigo):
        self._livre()
        try:
            self._trabalho = T("Entrando na Epic...")
            resposta = epic.entrar(codigo)
            outra = next((c["nome"] for c in self._loja.d["contas"] if c["id"] != id_conta
                          and c["epic_id"] == resposta["account_id"]), None)
            if outra:
                raise Erro(T("Você entrou na mesma conta da Epic de \"{0}\". "
                             "Saia dela na página da Epic e entre na outra.", outra))
            self._loja.guardar_login(id_conta, resposta)
            self._trabalho = T("Procurando o Rocket League...")
            self._procurar_jogo()
            return True
        finally:
            self._soltar()

    def _ao_sair(self):
        """Sem isto, uma janela de login esquecida deixaria o programa rodando escondido."""
        if self._login:
            self._login.destroy()

    # --- jogar ---
    def _livre(self):
        if not self._ocupado.acquire(blocking=False):
            raise Erro(T("Espere terminar o que já está em andamento."))

    def _soltar(self):
        self._trabalho = ""
        self._ocupado.release()

    @exposto
    def jogar(self, id_conta):
        self._livre()
        try:
            return self._jogar(id_conta)
        finally:
            self._soltar()

    def _jogar(self, id_conta):
        conta, ajustes = self._loja.conta(id_conta), self._loja.d["ajustes"]
        if sistema.jogo_aberto():
            raise Erro(T("O Rocket League já está aberto. Feche o jogo para trocar de conta."))
        jogo = self._procurar_jogo()
        if not jogo:
            raise Erro(T("Não achei o Rocket League. Escolha a pasta em Ajustes."))
        if not conta["token"]:
            raise epic.LoginVencido(T("Entre nessa conta primeiro."))
        modo = ajustes["modo"]
        if self._na_steam:
            # O jogo herdaria o Steam Input, por cima do que a pessoa escolheu aqui.
            raise Erro(T("Este painel foi aberto pela Steam. Feche e abra direto pelo Multi-RL.exe."))
        if modo == "motor" and motor.falta():
            raise Erro(motor.falta())
        self._preparar_tela()
        self._trabalho = T("Entrando com {0}...", conta['nome'])
        resposta = epic.renovar(epic.abrir_protegido(conta["token"]))
        self._loja.guardar_login(id_conta, resposta)
        codigo = epic.codigo_do_jogo(resposta["access_token"])

        if modo == "motor":
            self._trabalho = T("Ligando o motor do controle...")
            motor.ligar(self._perfil_da_conta(id_conta))
        try:
            if ajustes["esticar"]["ligado"]:
                self._trabalho = T("Esticando a tela...")
                esticar.ligar(ajustes["esticar"])
            epic.iniciar_jogo(jogo, codigo, resposta["account_id"])
        except Exception:
            motor.PERFIL.unlink(missing_ok=True)
            esticar.desligar()
            raise
        self._trabalho = T("Abrindo o Rocket League...")
        try:
            self._esperar(sistema.jogo_aberto, 120, T("O Rocket League não abriu. Tente de novo."))
        except Erro:
            motor.PERFIL.unlink(missing_ok=True)  # devolve o controle
            esticar.desligar()  # e a tela
            raise
        self._jogando = (id_conta, time.monotonic())
        self._loja.abriu(id_conta)
        self._sobrepor()
        if ajustes["ao_jogar"] == "minimizar":
            self._janela.minimize()
        elif ajustes["ao_jogar"] == "fechar":
            threading.Timer(1, self._janela.destroy).start()
        return True

    def _preparar_tela(self):
        """Sem borda para a Tela esticada, ou o vídeo como a pessoa tinha deixado."""
        escolhas = self._loja.d["ajustes"]["esticar"]
        antes = esticar.preparar_jogo(escolhas)
        if antes != escolhas["antes"]:
            self._loja.ajustar({"esticar": {"antes": antes}})

    @staticmethod
    def _esperar(condicao, segundos, mensagem):
        limite = time.monotonic() + segundos
        while not condicao():
            if time.monotonic() > limite:
                raise Erro(mensagem)
            time.sleep(0.5)

    def _vigiar(self):
        """Soma o tempo de jogo e mantém vivos os logins perto de vencer."""
        self._renovar_vencendo()
        while True:
            time.sleep(4)
            try:
                if sobrepor.ligada(self._loja.d["ajustes"]["sobrepor"]) and sistema.jogo_aberto() \
                        and not sobrepor.aberta():
                    self._sobrepor()
            except OSError:
                pass  # tenta de novo na próxima volta
            if self._jogando:
                # De minuto em minuto: se o painel fechar no meio, o que já foi jogado fica.
                id_conta, somado = self._jogando
                aberto = sistema.jogo_aberto()
                minutos = (time.monotonic() - somado) / 60
                minutos = int(minutos) if aberto else round(minutos)
                self._jogando = (id_conta, somado + minutos * 60) if aberto else None
                if minutos:
                    self._loja.somar_minutos(id_conta, minutos)

    def _renovar_vencendo(self):
        for c in list(self._loja.d["contas"]):
            try:
                falta = (datetime.fromisoformat(c["vence"]) - datetime.now(timezone.utc)).days
            except (ValueError, TypeError):
                continue
            if c["token"] and 0 <= falta < 7 and self._ocupado.acquire(timeout=60):
                try:
                    resposta = epic.renovar(epic.abrir_protegido(c["token"]))
                    self._loja.guardar_login(c["id"], resposta)
                except (epic.ErroEpic, Erro):
                    pass  # ao jogar, o aviso aparece na tela
                finally:
                    self._ocupado.release()

    # --- controle ---
    def _perfil_da_conta(self, id_conta):
        return self._loja.perfil_da_conta(id_conta)

    @exposto
    def perfil_salvar(self, id_perfil, dados):
        self._loja.salvar_perfil(id_perfil, dados)
        motor.atualizar(self._loja.perfil(id_perfil))
        self._sobrepor()

    @exposto
    def perfil_novo(self, dados):
        return self._loja.novo_perfil(dados)

    @exposto
    def perfil_remover(self, id_perfil):
        self._loja.remover_perfil(id_perfil)

    @exposto
    def perfil_codigo(self, id_perfil):
        return controle.codigo(self._loja.perfil(id_perfil))

    @exposto
    def perfil_colar(self, texto):
        perfil = controle.do_codigo(texto)
        if not perfil:
            raise Erro(T("Esse código não está inteiro. Peça para a pessoa copiar de novo."))
        return self._loja.novo_perfil(perfil)

    # --- ajustes ---
    @exposto
    def novidade(self):
        """A versão nova, se houver e a pessoa quiser saber."""
        return versao.nova() if self._loja.d["ajustes"]["avisar_versao"] else ""

    @exposto
    def abrir_download(self):
        webbrowser.open(versao.PAGINA)

    @exposto
    def ajustar(self, campos):
        if "iniciar" in campos:
            self._iniciar_com_windows(bool(campos["iniciar"]))
        campos = {k: v for k, v in campos.items() if k != "jogo"}
        if isinstance(campos.get("esticar"), dict):  # o `antes` é só daqui de dentro
            campos["esticar"] = {k: v for k, v in campos["esticar"].items() if k != "antes"}
        self._loja.ajustar(campos)
        if {"sobrepor", "modo", "idioma"} & campos.keys():
            self._sobrepor()
        if "esticar" in campos and not self._loja.d["ajustes"]["esticar"]["ligado"]:
            esticar.desligar()
            if not sistema.jogo_aberto():
                self._preparar_tela()  # com o jogo aberto, fica para a próxima vez

    @exposto
    def sobrepor_previa(self, ligar):
        """Mostra a sobreposição fora do jogo, enquanto a pessoa escolhe o lugar."""
        self._previa = bool(ligar)
        self._sobrepor()

    def _sobrepor(self):
        ajustes = self._loja.d["ajustes"]
        if self._jogando:
            perfil = self._perfil_da_conta(self._jogando[0])
        else:
            perfil = self._loja.perfil(ajustes["perfil"])
        sobrepor.aplicar(ajustes["sobrepor"], ajustes["modo"], controle.limpar(perfil),
                         os.getpid() if self._previa else 0, sistema.jogo_aberto())

    @exposto
    def escolher_jogo(self):
        achado = self._janela.create_file_dialog(
            webview.FileDialog.OPEN, file_types=("Rocket League (*.exe)",))
        if not achado:
            return False
        jogo = jogo_em(Path(achado[0]).parent)
        if not jogo:
            raise Erro(T("Esse não é o Rocket League da Epic. Procure em rocketleague\\Binaries\\Win64."))
        self._loja.ajustar({"jogo": jogo})
        return True

    @exposto
    def preparar_motor(self):
        """Baixa e instala o que o motor próprio precisa. Devolve se falta reiniciar o Windows."""
        def passo(estado):
            self._trabalho = (T("Baixando os drivers... {0}%", estado.get("porcento", 0))
                              if estado.get("fase") == "baixando" else T("Instalando. Aceite o aviso do Windows..."))
        self._livre()
        try:
            self._trabalho = T("Preparando o motor...")
            return motor.preparar(passo)
        finally:
            self._soltar()

    @exposto
    def remover_motor(self):
        self._livre()
        try:
            self._trabalho = T("Removendo o ajudante...")
            motor.remover()
        finally:
            self._soltar()

    @exposto
    def restaurar(self, arquivo):
        self._livre()
        try:
            self._loja.restaurar(arquivo)
        finally:
            self._soltar()

    @exposto
    def abrir_dados(self):
        os.startfile(sistema.DADOS)

    @staticmethod
    def _inicia_com_windows():
        try:
            with winreg.OpenKey(winreg.HKEY_CURRENT_USER, INICIAR) as chave:
                return winreg.QueryValueEx(chave, sistema.NOME)[0] == f'"{comando()}"'
        except OSError:
            return False

    @staticmethod
    def _iniciar_com_windows(ligar):
        with winreg.CreateKey(winreg.HKEY_CURRENT_USER, INICIAR) as chave:
            if ligar:
                winreg.SetValueEx(chave, sistema.NOME, 0, winreg.REG_SZ, f'"{comando()}"')
            else:
                try:
                    winreg.DeleteValue(chave, sistema.NOME)
                except FileNotFoundError:
                    pass


def abrir_painel():
    if sistema.ja_aberto():
        sistema.mostrar_painel_aberto()
        return
    api = Api()
    api._janela = webview.create_window(
        sistema.NOME, str(sistema.WEB / "index.html"), js_api=api, width=1240, height=800,
        min_size=(980, 660), background_color="#0a112a")
    api._janela.events.shown += sistema.escurecer_barra
    api._janela.events.closed += api._ao_sair
    webview.start(debug="--debug" in sys.argv)
