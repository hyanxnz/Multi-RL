import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import loja, sobrepor


class Sobrepor(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.p = Path(t.name)
        (self.p / "tela.exe").write_bytes(b"")
        self.aberta = False
        for alvo in (mock.patch.object(sobrepor, "CONFIG", self.p / "s.json"),
                     mock.patch.object(sobrepor, "EXE", self.p / "tela.exe"),
                     mock.patch.object(sobrepor, "aberta", side_effect=lambda: self.aberta)):
            alvo.start()
            self.addCleanup(alvo.stop)
        m = mock.patch.object(sobrepor.subprocess, "Popen")
        self.abrir = m.start()
        self.addCleanup(m.stop)

    def test_limpar(self):
        self.assertEqual(sobrepor.limpar(None), sobrepor.PADRAO)
        r = sobrepor.limpar({"x": 9, "y": "a", "tamanho": float("nan"), "opacidade": True, "z": 1, "ligado": 1})
        self.assertEqual((r["x"], r["y"], r["tamanho"], r["opacidade"], r["ligado"]), (1, 0, 1, 0.8, True))
        self.assertNotIn("z", r)
        r = sobrepor.limpar({"controle": {"ligado": True, "opacidade": -3, "x": 0.3}})["controle"]
        self.assertEqual((r["ligado"], r["opacidade"], r["x"], r["tamanho"]), (True, 0, 0.3, 1))
        self.assertFalse(sobrepor.limpar({"controle": 5})["controle"]["ligado"])

    def test_so_aparece_quando_deve(self):
        ligado = {**sobrepor.PADRAO, "ligado": True}
        sobrepor.aplicar(sobrepor.PADRAO, "motor", {}, 5, True)
        sobrepor.aplicar(ligado, "motor", {}, 0, False)
        self.abrir.assert_not_called()
        sobrepor.aplicar(ligado, "motor", {"a": 1}, 0, True)
        self.abrir.assert_called_once()
        self.assertEqual(json.loads(sobrepor.CONFIG.read_text())["perfil"], {"a": 1})
        self.aberta = True
        sobrepor.aplicar({**ligado, "x": 0.5}, "motor", {}, 0, True)
        self.abrir.assert_called_once()  # a mesma janela muda na hora
        sobrepor.aplicar(sobrepor.PADRAO, "motor", {}, 0, True)
        self.assertFalse(sobrepor.CONFIG.exists())

    def test_so_o_controle_tambem_abre(self):
        e = sobrepor.limpar({"controle": {"ligado": True}})
        sobrepor.aplicar(e, "normal", {}, 0, True)
        self.abrir.assert_called_once()
        guardado = json.loads(sobrepor.CONFIG.read_text())
        self.assertEqual((guardado["ligado"], guardado["controle"]["ligado"]), (False, True))

    def test_escolha_fica_guardada(self):
        l = loja.Loja(self.p / "d", "nada")
        l.ajustar({"sobrepor": {"x": 0.25}})
        l.ajustar({"sobrepor": {"ligado": True}})
        s = loja.Loja(self.p / "d", "nada").d["ajustes"]["sobrepor"]
        self.assertEqual((s["x"], s["ligado"]), (0.25, True))
        self.assertFalse(sobrepor.PADRAO["ligado"])


if __name__ == "__main__":
    unittest.main()
