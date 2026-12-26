import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import controle, epic, loja


class Contas(unittest.TestCase):
    def setUp(self):
        self.t = tempfile.TemporaryDirectory()
        self.addCleanup(self.t.cleanup)
        self.pasta = Path(self.t.name)
        self.antigas = self.pasta / "contas.json"
        self.antigas.write_text(json.dumps({"jogo": "x", "contas": [
            {"id": "a", "nome": "Um", "token": "tk", "epic_id": "e1", "ultima": ""},
            {"id": "b", "nome": "Dois", "token": "", "epic_id": "", "ultima": ""}]}), "utf-8")
        self.loja = loja.Loja(self.pasta / "d", self.antigas)

    def reabrir(self):
        return loja.Loja(self.pasta / "d", self.antigas)

    def test_traz_as_antigas_e_esconde_token(self):
        tela = self.loja.contas_da_tela()
        self.assertEqual([c["nome"] for c in tela], ["Um", "Dois"])
        self.assertEqual([c["pronta"] for c in tela], [True, False])
        self.assertNotIn("tk", json.dumps(tela))

    def test_ciclo_completo(self):
        novo = self.loja.adicionar({"nome": "  Três ", "cor": "#ABCDEF", "estampa": "nada"})
        self.loja.editar(novo, {"nome": "Smurf", "favorita": True, "cor": "red;"})
        self.loja.ordenar([novo, "b", "a"])
        self.loja.remover("b")
        d = self.reabrir()
        self.assertEqual([c["nome"] for c in d.d["contas"]], ["Smurf", "Um"])
        self.assertEqual(d.conta(novo)["cor"], "#abcdef")
        with self.assertRaises(loja.Erro):
            d.editar(novo, {"nome": "   "})

    def test_modo_vem_do_ajuste_antigo(self):
        for antes, depois in ((True, "motor"), (False, "normal")):
            d = json.loads(self.loja.arquivo.read_text("utf-8"))
            d["ajustes"].pop("modo", None)
            d["ajustes"]["usar_steam"] = antes
            self.loja.arquivo.write_text(json.dumps(d), "utf-8")
            self.assertEqual(self.reabrir().d["ajustes"]["modo"], depois)
        d["ajustes"]["modo"] = "steam"  # o modo que saiu
        self.loja.arquivo.write_text(json.dumps(d), "utf-8")
        self.assertEqual(self.reabrir().d["ajustes"]["modo"], "motor")
        self.loja.ajustar({"modo": "inventado"})
        self.assertIn(self.loja.d["ajustes"]["modo"], loja.MODOS)

    def test_login_protegido(self):
        self.loja.guardar_login("b", {"refresh_token": "segredo", "account_id": "e2",
                                      "refresh_expires_at": "2027-01-10T00:00:00.000Z"})
        self.assertNotIn("segredo", self.loja.arquivo.read_text("utf-8"))
        self.assertEqual(epic.abrir_protegido(self.reabrir().conta("b")["token"]), "segredo")

    def test_perfis(self):
        p = self.loja.novo_perfil(controle.MODELOS["square"])
        self.loja.editar("a", {"perfil": p})
        self.assertEqual(self.loja.perfil_da_conta("a")["esquerdo"]["forma"], "square")
        self.loja.remover_perfil(p)
        self.assertEqual(self.loja.perfil_da_conta("a")["esquerdo"]["forma"], "cross")
        with self.assertRaises(loja.Erro):
            self.loja.remover_perfil(self.loja.d["perfis"][0]["id"])

    def test_restaurar_mantem_login_atual(self):
        l = self.reabrir()  # cria a cópia do dia
        l.conta("a")["token"] = "novo"
        l.remover("b")
        l.restaurar(l.copias()[0]["arquivo"])
        self.assertEqual([c["nome"] for c in l.d["contas"]], ["Um", "Dois"])
        self.assertEqual(l.conta("a")["token"], "novo")


if __name__ == "__main__":
    unittest.main()
