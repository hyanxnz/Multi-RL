import io
import json
import sys
import tempfile
import unittest
import zlib
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import controle, loja, sistema, sobrepor, versao


class Codigo(unittest.TestCase):
    def test_vai_e_volta_igual(self):
        cheio = controle.limpar({"nome": "Coração do João ⚽", "esquerdo": {"forma": "cross", "interna": 3300, "externa": 32000, "anti": 5},
                                 "direito": {"forma": "square", "interna": 0}, "gatilhos": {"direito": {"inicio": 900, "fim": 30000}},
                                 "botoes": {e: "LT" for e in controle.ENTRADAS}})
        for p in [*controle.MODELOS.values(), cheio]:
            c = controle.codigo(p)
            self.assertTrue(c.isalnum() and c.isascii())
            self.assertEqual(controle.do_codigo(c), p)
            self.assertEqual(controle.do_codigo(f"usa essa aqui: `{c}` \n valeu"), p)
        self.assertLess(len(controle.codigo(controle.MODELOS["cross"])), 130)

    def test_estragado_ou_malicioso_nao_entra(self):
        c = controle.codigo(controle.MODELOS["cross"])
        for i in range(4, len(c)):
            troca = c[:i] + ("a" if c[i] != "a" else "b") + c[i + 1:]
            self.assertIn(controle.do_codigo(troca), (None, controle.MODELOS["cross"]))
        for ruim in (None, "", "MRL1", c[:-1], c[:40], "MRL1" + "z" * 1500, 5):
            self.assertIsNone(controle.do_codigo(ruim))

        def forjar(conteudo):
            n, t = int.from_bytes(b"\1" + zlib.compress(conteudo), "big"), ""
            while n:
                n, r = divmod(n, 62)
                t = controle.LETRAS[r] + t
            return controle.do_codigo("MRL1" + t)
        for ruim in (b"0" * 900_000, b"{}", b"[1]", b'["a",[1],[2],{}]', b'["a",["cross","x",1,1,1,1],["cross",1,1,1,1,1],{}]',
                     b'["a",["cross",1e999,1,1,1,1],["cross",1,1,1,1,1],{}]', b'["a",["cross",1,1,1,1,1],["cross",1,1,1,1,1],3]'):
            self.assertIsNone(forjar(ruim), ruim[:40])
        p = forjar(b'["<b>x</b>",["virus",-5,99999,1,1,1],["cross",1,1,1,1,1],{"A":"FORMATAR","B":"A"}]')
        self.assertEqual((p["esquerdo"]["forma"], p["esquerdo"]["externa"], p["botoes"]), ("steam", 32767, {"B": "A"}))


class Versao(unittest.TestCase):
    def ver(self, tag, aqui="1.2.0"):
        with mock.patch.object(versao.urllib.request, "urlopen", return_value=io.BytesIO(json.dumps({"tag_name": tag}).encode())), \
                mock.patch.object(sistema, "VERSAO", aqui):
            return versao.nova()

    def test_so_avisa_a_mais_nova(self):
        self.assertEqual(self.ver("v1.10.0"), "1.10.0")
        for tag in ("v1.2.0", "v1.1.9", "1.2", "<b>9.9.9</b>", None, "v9.9.9 x"):
            self.assertEqual(self.ver(tag), "")
        with mock.patch.object(versao.urllib.request, "urlopen", side_effect=OSError):
            self.assertEqual(versao.nova(), "")

    def test_versao_deste_programa(self):
        self.assertIsNotNone(versao._numeros(sistema.VERSAO))


class Tempo(unittest.TestCase):
    def test_guarda_por_dia(self):
        with tempfile.TemporaryDirectory() as t:
            l = loja.Loja(Path(t) / "d", "nada")
            a = l.adicionar({"nome": "A"})
            l.somar_minutos(a, 5)
            l.somar_minutos(a, 7)
            l.somar_minutos("sumiu", 9)
            l.d["dias"].update({f"2020-01-{n:02}": {a: 1} for n in range(1, 32)} | {f"2020-0{m}-{n:02}": {a: 1} for m in (3, 5, 7) for n in range(1, 31)})
            l.somar_minutos(a, 1)
            l = loja.Loja(Path(t) / "d", "nada")
            dias = l.dias()
            self.assertEqual((len(dias), dias[-1]["contas"], dias[0]["contas"]), (28, {a: 13}, {}))
            self.assertEqual((len(l.d["dias"]), l.conta(a)["minutos"]), (90, 13))


class Temas(unittest.TestCase):
    def test_escolhas_desconhecidas_voltam_ao_padrao(self):
        r = sobrepor.limpar({"tema": "neon", "controle": {"botoes": "playstation", "direito": 1}})
        self.assertEqual((r["tema"], r["controle"]["botoes"], r["controle"]["direito"]), ("neon", "playstation", True))
        r = sobrepor.limpar({"tema": ["x"], "controle": {"botoes": 7}})
        self.assertEqual((r["tema"], r["controle"]["botoes"]), ("classico", "xbox"))

    def test_todos_tem_os_mesmos_campos(self):
        for t in sobrepor.TEMAS:
            self.assertEqual(t.keys(), sobrepor.TEMAS[0].keys())


if __name__ == "__main__":
    unittest.main()
