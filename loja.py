"""Contas, perfis de controle e ajustes, guardados em dados/dados.json."""
import copy
import json
import re
import threading
import uuid
from datetime import datetime, timedelta
from pathlib import Path

import controle
import epic
import esticar
import idioma
import sistema
import sobrepor
from idioma import T

ESTAMPAS = ("hexagonos", "faixas", "setas", "ondas", "raios", "grade", "pontos", "cometa")
ICONES = ("bola", "foguete", "coroa", "raio", "chama", "estrela", "escudo", "trofeu", "fantasma",
          "caveira", "alvo", "letra")
CORES = ("#1f8bff", "#ff7a1a", "#19c37d", "#a259ff", "#ff3d71", "#12c2d6", "#ffc21a", "#e6ecff")
MODOS = ("motor", "normal")  # deadzone ligada (o motor cuida do controle) ou desligada
AJUSTES = {"jogo": "", "modo": "motor", "ao_jogar": "minimizar", "perfil": "", "idioma": "auto", "animacoes": True, "avisar_versao": True,
           "sobrepor": sobrepor.PADRAO, "esticar": esticar.PADRAO}


class Erro(Exception):
    """Falha com mensagem pronta para mostrar na tela."""


def _novo_id():
    return uuid.uuid4().hex


def _data(texto):
    try:
        datetime.fromisoformat(texto)
        return texto
    except (TypeError, ValueError):
        return ""


def _limpar_nome(nome):
    nome = " ".join(str(nome or "").split())[:24]
    if not nome:
        raise Erro(T("Digite um nome para a conta."))
    return nome


class Loja:
    def __init__(self, pasta=None, antigas=None):
        self.pasta = Path(pasta or sistema.DADOS)
        self.arquivo = self.pasta / "dados.json"
        self.trava = threading.RLock()
        if self.arquivo.exists():
            # Arquivo ilegível precisa aparecer, e não virar um painel vazio por cima dele.
            self.d = json.loads(self.arquivo.read_text("utf-8"))
            self._copia_do_dia()
            self._completar()
        else:
            self.d = {"versao": 1, "contas": [], "perfis": [], "ajustes": dict(AJUSTES)}
            self._trazer(antigas)
            self._completar()
            self.salvar()

    def _trazer(self, antigas):
        """Contas do painel antigo. O arquivo de lá não é alterado."""
        if antigas is None:
            antigas = next((p / "contas.json" for p in (sistema.PASTA, sistema.PASTA.parent,
                            sistema.PASTA.parent.parent) if (p / "contas.json").is_file()), None)
        if not antigas or not Path(antigas).is_file():
            return
        velho = json.loads(Path(antigas).read_text("utf-8"))
        self.d["ajustes"]["jogo"] = velho.get("jogo", "")
        self.d["contas"] = [dict(c) for c in velho.get("contas", [])]

    def _completar(self):
        ajustes = self.d.get("ajustes", {})
        if not ajustes.pop("usar_steam", True):  # como era antes dos modos
            ajustes.setdefault("modo", "normal")
        if ajustes.get("modo", "motor") not in MODOS:
            ajustes["modo"] = "motor"  # quem usava o modo Steam continua com a mesma deadzone
        for velho in ("importou_steam", "aplicado"):
            self.d.pop(velho, None)
        self.d["ajustes"] = {**AJUSTES, **ajustes}
        if self.d["ajustes"]["idioma"] not in idioma.ESCOLHAS:
            self.d["ajustes"]["idioma"] = "auto"
        idioma.definir(self.d["ajustes"]["idioma"])
        self.d["ajustes"]["sobrepor"] = sobrepor.limpar(self.d["ajustes"]["sobrepor"])
        self.d["ajustes"]["esticar"] = esticar.limpar(self.d["ajustes"]["esticar"])
        self.d.setdefault("dias", {})  # minutos de cada conta, por dia
        for i, c in enumerate(self.d["contas"]):
            for campo, valor in {"id": _novo_id(), "nome": T("Conta {0}", i + 1), "token": "",
                                 "epic_id": "", "epic_nome": "", "ultima": "", "vence": "",
                                 "cor": CORES[i % len(CORES)], "estampa": ESTAMPAS[i % len(ESTAMPAS)],
                                 "icone": ICONES[i % len(ICONES)], "favorita": False, "perfil": "",
                                 "aberturas": 0, "minutos": 0}.items():
                c.setdefault(campo, valor)
        if not self.d.get("perfis"):
            self.d["perfis"] = [{"id": _novo_id(), **controle.limpar(controle.MODELOS["cross"])}]
        if self.d["ajustes"]["perfil"] not in [p["id"] for p in self.d["perfis"]]:
            self.d["ajustes"]["perfil"] = self.d["perfis"][0]["id"]

    def salvar(self):
        with self.trava:
            sistema.gravar_json(self.arquivo, self.d)

    # --- cópias de segurança ---
    def _copias(self):
        return sorted((self.pasta / "copias").glob("dados-*.json"))

    def _copia_do_dia(self):
        destino = self.pasta / "copias" / f"dados-{datetime.now():%Y-%m-%d}.json"
        if not destino.exists():
            sistema.gravar_bytes(destino, self.arquivo.read_bytes())
            for velha in self._copias()[:-10]:
                velha.unlink(missing_ok=True)

    def copias(self):
        return [{"arquivo": c.name, "data": c.stem[6:]} for c in reversed(self._copias())]

    def restaurar(self, nome):
        arquivo = next((c for c in self._copias() if c.name == nome), None)
        if not arquivo:
            raise Erro(T("Essa cópia não existe mais."))
        try:
            volta = json.loads(arquivo.read_text("utf-8"))
            volta["contas"], volta["perfis"]
        except (OSError, ValueError, KeyError, TypeError):
            raise Erro(T("Essa cópia está danificada. Nada foi alterado.")) from None
        with self.trava:
            sistema.gravar_bytes(self.pasta / "copias" / "antes-de-restaurar.json",
                                 self.arquivo.read_bytes())
            # O login muda a cada uso: o de agora vale mais que o da cópia.
            atuais = {c["id"]: c for c in self.d["contas"]}
            for c in volta["contas"]:
                if c.get("id") in atuais:
                    c.update({k: atuais[c["id"]][k] for k in ("token", "epic_id", "vence")})
            volta["dias"] = self.d["dias"]
            self.d = volta
            self._completar()
            self.salvar()

    # --- contas ---
    def conta(self, id_conta):
        achada = next((c for c in self.d["contas"] if c["id"] == id_conta), None)
        if not achada:
            raise Erro(T("Essa conta não está mais no painel."))
        return achada

    def contas_da_tela(self):
        """Nada de token aqui: a tela só precisa saber se existe um."""
        with self.trava:
            return [{k: v for k, v in c.items() if k not in ("token", "epic_id")}
                    | {"pronta": bool(c["token"])} for c in self.d["contas"]]

    def _aparencia(self, conta, campos):
        if re.fullmatch(r"#[0-9a-fA-F]{6}", str(campos.get("cor", ""))):
            conta["cor"] = campos["cor"].lower()
        if campos.get("estampa") in ESTAMPAS:
            conta["estampa"] = campos["estampa"]
        if campos.get("icone") in ICONES:
            conta["icone"] = campos["icone"]
        if "favorita" in campos:
            conta["favorita"] = bool(campos["favorita"])
        if "perfil" in campos:
            existe = campos["perfil"] in [p["id"] for p in self.d["perfis"]]
            conta["perfil"] = campos["perfil"] if existe else ""

    def adicionar(self, campos):
        with self.trava:
            conta = {"id": _novo_id(), "nome": _limpar_nome(campos.get("nome"))}
            self.d["contas"].append(conta)
            self._completar()
            self._aparencia(conta, campos)
            self.salvar()
            return conta["id"]

    def editar(self, id_conta, campos):
        with self.trava:
            conta = self.conta(id_conta)
            if "nome" in campos:
                conta["nome"] = _limpar_nome(campos["nome"])
            self._aparencia(conta, campos)
            self.salvar()

    def remover(self, id_conta):
        with self.trava:
            self.d["contas"].remove(self.conta(id_conta))
            self.salvar()

    def ordenar(self, ids):
        with self.trava:
            ordem = {i: n for n, i in enumerate(ids)}
            self.d["contas"].sort(key=lambda c: ordem.get(c["id"], len(ordem)))
            self.salvar()

    def guardar_login(self, id_conta, resposta):
        """A Epic troca o token a cada uso: salvar o novo antes de qualquer outra coisa."""
        with self.trava:
            conta = self.conta(id_conta)
            conta["token"] = epic.proteger(resposta["refresh_token"])
            conta["epic_id"] = resposta["account_id"]
            conta["epic_nome"] = resposta.get("displayName") or conta["epic_nome"]
            conta["vence"] = _data(resposta.get("refresh_expires_at"))
            self.salvar()

    def abriu(self, id_conta):
        with self.trava:
            conta = self.conta(id_conta)
            conta["ultima"] = datetime.now().isoformat(timespec="seconds")
            conta["aberturas"] += 1
            self.salvar()

    def somar_minutos(self, id_conta, minutos):
        with self.trava:
            try:
                self.conta(id_conta)["minutos"] += minutos
            except Erro:
                return
            dia = self.d["dias"].setdefault(f"{datetime.now():%Y-%m-%d}", {})
            dia[id_conta] = dia.get(id_conta, 0) + minutos
            for velho in sorted(self.d["dias"])[:-90]:
                del self.d["dias"][velho]
            self.salvar()

    def dias(self, quantos=28):
        """Os últimos dias, do mais antigo até hoje, com os vazios."""
        with self.trava:
            hoje = datetime.now().date()
            datas = [f"{hoje - timedelta(days=n):%Y-%m-%d}" for n in reversed(range(quantos))]
            return [{"data": d, "contas": dict(self.d["dias"].get(d, {}))} for d in datas]

    # --- perfis de controle ---
    def perfil(self, id_perfil):
        achado = next((p for p in self.d["perfis"] if p["id"] == id_perfil), None)
        if not achado:
            raise Erro(T("Esse perfil não existe mais."))
        return achado

    def perfil_da_conta(self, id_conta):
        with self.trava:
            return copy.deepcopy(self.perfil(
                self.conta(id_conta)["perfil"] or self.d["ajustes"]["perfil"]))

    def salvar_perfil(self, id_perfil, dados):
        with self.trava:
            self.perfil(id_perfil).update(controle.limpar(dados))
            self.salvar()

    def novo_perfil(self, dados):
        with self.trava:
            perfil = {"id": _novo_id(), **controle.limpar(dados)}
            self.d["perfis"].append(perfil)
            self.salvar()
            return perfil["id"]

    def remover_perfil(self, id_perfil):
        with self.trava:
            if len(self.d["perfis"]) == 1:
                raise Erro(T("Precisa sobrar pelo menos um perfil."))
            self.d["perfis"].remove(self.perfil(id_perfil))
            for c in self.d["contas"]:
                if c["perfil"] == id_perfil:
                    c["perfil"] = ""
            self._completar()
            self.salvar()

    def ajustar(self, campos):
        with self.trava:
            a = self.d["ajustes"]
            if "animacoes" in campos:
                a["animacoes"] = bool(campos["animacoes"])
            if "avisar_versao" in campos:
                a["avisar_versao"] = bool(campos["avisar_versao"])
            if isinstance(campos.get("sobrepor"), dict):
                a["sobrepor"] = sobrepor.limpar({**a["sobrepor"], **campos["sobrepor"]})
            if isinstance(campos.get("esticar"), dict):
                a["esticar"] = esticar.limpar({**a["esticar"], **campos["esticar"]})
            if campos.get("modo") in MODOS:
                a["modo"] = campos["modo"]
            if campos.get("ao_jogar") in ("nada", "minimizar", "fechar"):
                a["ao_jogar"] = campos["ao_jogar"]
            if campos.get("idioma") in idioma.ESCOLHAS:
                a["idioma"] = campos["idioma"]
                idioma.definir(a["idioma"])
            if campos.get("perfil"):
                a["perfil"] = self.perfil(campos["perfil"])["id"]
            if campos.get("jogo"):
                a["jogo"] = str(campos["jogo"])
            self.salvar()
