import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import motor, sistema


class Motor(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.p = Path(t.name)
        for nome in ("EXE", "AJUDANTE", "INSTALADO", "PERFIL", "ESTADO", "PREPARO"):
            m = mock.patch.object(motor, nome, self.p / nome)
            m.start()
            self.addCleanup(m.stop)
        for alvo in (mock.patch.dict("os.environ", {"SystemRoot": str(self.p)}),
                     mock.patch.object(sistema, "processos", return_value=set())):
            alvo.start()
            self.addCleanup(alvo.stop)

    def test_o_que_falta(self):
        self.assertIn("Baixe", motor.falta())
        motor.EXE.write_bytes(b"m")
        motor.AJUDANTE.write_bytes(b"novo")
        self.assertIn("dois drivers", motor.falta())
        drivers = self.p / "System32/drivers"
        drivers.mkdir(parents=True)
        for nome in ("ViGEmBus.sys", "HidHide.sys"):
            (drivers / nome).write_bytes(b"")
        self.assertIn("ajudante", motor.falta())
        motor.INSTALADO.write_bytes(b"velho")
        self.assertIn("ajudante", motor.falta())
        motor.INSTALADO.write_bytes(b"novo")
        self.assertEqual(motor.falta(), "")

    def preparar(self, **fim):
        def abrir(comando, **_):
            self.assertEqual(comando[1], "preparar")
            if fim:
                motor.PREPARO.write_text(json.dumps({"fase": "fim", **fim}), "utf-8")
            return mock.Mock(poll=lambda: 0)
        with mock.patch.object(motor.subprocess, "Popen", side_effect=abrir):
            return motor.preparar(lambda estado: None)

    def test_preparar(self):
        self.assertFalse(self.preparar(falha=None, reiniciar=False))
        self.assertTrue(self.preparar(falha=None, reiniciar=True))
        for falha, trecho in (("helper_denied", "negada"), ("setup_download", "internet"),
                              ("setup_changed", "Nada foi instalado")):
            with self.assertRaisesRegex(motor.ErroMotor, trecho):
                self.preparar(falha=falha)
        with self.assertRaises(motor.ErroMotor):
            self.preparar()  # morreu sem dizer nada

    def test_nao_prepara_com_o_jogo_aberto(self):
        with mock.patch.object(sistema, "processos", return_value={"rocketleague.exe"}):
            with self.assertRaisesRegex(motor.ErroMotor, "Feche o Rocket League"):
                motor.preparar(None)


if __name__ == "__main__":
    unittest.main()
