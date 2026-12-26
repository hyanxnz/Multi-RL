"""Tudo que a pessoa lê precisa existir em português e em inglês."""
import ast
import json
import re
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

RAIZ = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(RAIZ))
import idioma
import loja
import motor
import sobrepor

INGLES = json.loads((RAIZ / "web/en.json").read_text("utf-8"))


def da_tela(texto):
    """As chaves que T`...` e N`...` procuram, com {0}, {1} no lugar de cada ${...}."""
    for inicio in re.finditer(r"(?<![\w$])[TN]`", texto):
        i, chave, n = inicio.end(), "", 0
        while texto[i] != "`":
            if texto[i] == "\\":
                chave, i = chave + texto[i + 1], i + 2
            elif texto.startswith("${", i):
                aberto, i = 1, i + 2
                while aberto:
                    if texto[i] == "`":
                        i = texto.index("`", i + 1)
                    aberto += (texto[i] == "{") - (texto[i] == "}")
                    i += 1
                chave, n = chave + f"{{{n}}}", n + 1
            else:
                chave, i = chave + texto[i], i + 1
        yield chave


def do_programa(arquivo):
    for no in ast.walk(ast.parse(arquivo.read_text("utf-8"))):
        if isinstance(no, ast.Call) and getattr(no.func, "id", "") == "T" and isinstance(no.args[0], ast.Constant):
            yield no.args[0].value


class Idioma(unittest.TestCase):
    def tearDown(self):
        idioma.definir("pt")

    def test_nada_sem_traducao(self):
        usadas = {t["nome"] for t in sobrepor.TEMAS} | {*loja.ESTAMPAS, *loja.ICONES, *motor.FALHAS.values(), "sem resposta"}
        for nome in ("app", "natela", "controle"):
            usadas |= set(da_tela((RAIZ / f"web/{nome}.js").read_text("utf-8")))
        for arquivo in [*RAIZ.glob("*.py"), RAIZ / "multi_rl.pyw"]:
            usadas |= set(do_programa(arquivo))
        self.assertGreater(len(usadas), 250)
        self.assertEqual(usadas - INGLES.keys(), set(), "faltam em web/en.json")
        self.assertEqual(INGLES.keys() - usadas, set(), "sobram em web/en.json")

    def test_mesmos_espacos(self):
        for pt, en in INGLES.items():
            self.assertEqual(sorted(re.findall(r"\{\d\}", pt)), sorted(re.findall(r"\{\d\}", en)), pt)
            self.assertNotRegex(en, "[ãõçáéíóúâêô]", pt)

    def test_mensagens_do_programa_passam_por_T(self):
        """Nenhum erro ou andamento escrito direto, sem tradução."""
        for arquivo in RAIZ.glob("*.py"):
            texto = arquivo.read_text("utf-8")
            self.assertNotRegex(texto, r"raise [\w.]*(Erro|LoginVencido)\w*\(f?\"", arquivo.name)
            self.assertNotRegex(texto, r"_trabalho = \(?f?\"[^\"]", arquivo.name)

    def test_nada_solto_na_tela(self):
        """Texto com acento fora de T`...` ficaria em português para todo mundo."""
        for nome in ("app", "natela", "controle", "desenhos"):
            texto = re.sub(r"(?m)(^|\s)//.*$", "", (RAIZ / f"web/{nome}.js").read_text("utf-8"))
            soltos = [s for s in re.findall(r"(?<!N)(?<!T)[`'][^`'\n]*[`']", texto) if re.search("[à-úÀ-Ú]", s)]
            soltos = [s for s in soltos if s[0] == "'" and s != "'Português'"]
            self.assertEqual(soltos, [], nome)

    def test_segue_o_windows(self):
        with mock.patch.object(idioma.ctypes.windll.kernel32, "GetUserDefaultUILanguage", create=True) as windows:
            for codigo, certo in ((0x0416, "pt"), (0x0816, "pt"), (0x0409, "en"), (0x0C0A, "en"), (0x0407, "en")):
                windows.return_value = codigo
                idioma.definir("auto")
                self.assertEqual(idioma.atual, certo, hex(codigo))
            idioma.definir("pt")
            self.assertEqual((idioma.atual, idioma.textos()), ("pt", {}))

    def test_troca_no_texto(self):
        idioma.definir("en")
        self.assertEqual(idioma.T("Entrando com {0}...", "{1} {0}"), "Signing in as {1} {0}...")
        self.assertEqual(idioma.T("não existe"), "não existe")
        self.assertIn("Close PadForge", motor.explicar("padforge_aberto"))

    def test_escolha_fica_salva(self):
        with tempfile.TemporaryDirectory() as pasta:
            l = loja.Loja(pasta, antigas="")
            self.assertEqual(l.d["ajustes"]["idioma"], "auto")
            l.ajustar({"idioma": "en"})
            l.ajustar({"idioma": "klingon"})
            idioma.definir("pt")
            self.assertEqual(loja.Loja(pasta, antigas="").d["ajustes"]["idioma"], "en")
            self.assertEqual(idioma.atual, "en")


if __name__ == "__main__":
    unittest.main()
