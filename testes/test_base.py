"""python -m unittest discover testes   (não altera as contas)"""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import controle


class Controle(unittest.TestCase):
    def test_limpa_entrada_ruim(self):
        p = controle.limpar({"nome": '  x" ', "esquerdo": {"forma": "?", "interna": 99999, "externa": 5},
                             "botoes": {"A": "NADA", "Z": "A", "B": "X"}})
        self.assertEqual(p["esquerdo"]["forma"], "steam")
        self.assertEqual(p["botoes"], {"B": "X"})
        for modelo in controle.MODELOS.values():
            self.assertEqual(controle.limpar(modelo), modelo)


if __name__ == "__main__":
    unittest.main()
