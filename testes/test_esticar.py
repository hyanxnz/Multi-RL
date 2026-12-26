import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import esticar, loja, motor

INI = ("[SystemSettings]\r\nStaticDecals=True\r\nFullscreen=True\r\nResX=1440\r\nResY=1080\r\nBorderless=False\r\n"
       "\r\n[SystemSettingsMobile]\r\nFullscreen=True\r\nNome=caf\xe9\r\n").encode("latin-1")


class Esticar(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.p = Path(t.name)
        self.ini = self.p / "TASystemSettings.ini"
        self.ini.write_bytes(INI)
        for alvo in (mock.patch.object(esticar, "arquivo_do_jogo", lambda: self.ini),
                     mock.patch.object(esticar, "CONFIG", self.p / "e.json")):
            alvo.start()
            self.addCleanup(alvo.stop)

    def test_limpar(self):
        self.assertEqual(esticar.limpar(None), esticar.PADRAO)
        self.assertFalse(esticar.limpar({"ligado": True})["ligado"])  # sem resolução não liga
        r = esticar.limpar({"ligado": 1, "largura": 1440, "altura": 1080, "antes": {"Fullscreen": "True", "x": 1}})
        self.assertEqual(r, {"ligado": True, "largura": 1440, "altura": 1080, "antes": {"Fullscreen": "True"}})
        self.assertEqual(esticar.limpar({"largura": True, "altura": "9"})["largura"], 0)

    def test_vai_para_sem_borda_e_volta_igual(self):
        self.assertTrue(esticar.tela_cheia())
        e = {"ligado": True, "antes": {}}
        e["antes"] = esticar.preparar_jogo(e)
        self.assertEqual(e["antes"], {"Fullscreen": "True", "Borderless": "False", "ResX": "1440", "ResY": "1080"})
        self.assertFalse(esticar.tela_cheia())
        self.assertEqual(self.ini.read_bytes().count(b"Fullscreen=True"), 1)  # a outra seção não muda
        self.assertEqual(esticar.preparar_jogo(e), e["antes"])  # de novo, não esquece o original
        self.ini.write_bytes(self.ini.read_bytes().replace(b"ResX=1440", b"ResX=1920"))  # o jogo faz isso
        e["ligado"] = False
        self.assertEqual(esticar.preparar_jogo(e), {})
        self.assertEqual(self.ini.read_bytes(), INI)

    def test_respeita_mudanca_feita_no_jogo(self):
        janela = INI.replace(b"Fullscreen=True\r\nResX", b"Fullscreen=False\r\nResX")
        self.ini.write_bytes(janela)
        esticar.preparar_jogo({"ligado": False, "antes": {"Fullscreen": "True", "Borderless": "False"}})
        self.assertEqual(self.ini.read_bytes(), janela)

    def test_jogo_nunca_aberto_avisa(self):
        self.ini.unlink()
        self.assertFalse(esticar.tela_cheia())
        with self.assertRaises(motor.ErroMotor):
            esticar.preparar_jogo({"ligado": True, "antes": {}})
        self.assertEqual(esticar.preparar_jogo({"ligado": False, "antes": {}}), {})

    def test_mostra_todas_as_do_monitor(self):
        def monitor(normal, *lista):
            modos = {-2: normal, **dict(enumerate(lista))}
            return lambda n: modos.get(n) and esticar._Modo(
                largura=modos[n][0], altura=modos[n][1], hz=modos[n][2], bits=32)
        quatro_k = monitor((3840, 2160, 144), (1440, 1080, 60), (2880, 2160, 60), (2880, 2160, 144),
                           (2560, 1440, 144), (3840, 2160, 144), (640, 480, 60))
        with mock.patch.object(esticar, "_modo", quatro_k):
            r = esticar.resolucoes()
        self.assertEqual([(x["largura"], x["altura"], x["hz"], x["estica"]) for x in r],
                         [(2880, 2160, 144, True), (2560, 1440, 144, False), (1440, 1080, 60, True), (640, 480, 60, True)])
        with mock.patch.object(esticar, "_modo", monitor((3440, 1440, 165), (3440, 1440, 165), (2560, 1440, 165))):
            self.assertEqual([x["estica"] for x in esticar.resolucoes()], [True])
        with mock.patch.object(esticar, "_modo", lambda n: None):
            self.assertEqual(esticar.resolucoes(), [])

    def test_sugere_a_do_jogo(self):
        lista = [{"largura": 1440, "altura": 1080, "hz": 180}]
        with mock.patch.object(esticar, "resolucoes", return_value=lista):
            self.assertEqual(esticar.sugestao(), lista[0])
        with mock.patch.object(esticar, "resolucoes", return_value=[]):
            self.assertIsNone(esticar.sugestao())

    def test_monitor_que_recusa_avisa_e_desiste(self):
        with mock.patch.object(esticar.subprocess, "Popen"), mock.patch.object(esticar, "atual", return_value=(1, 1)), \
                mock.patch.object(esticar.time, "monotonic", side_effect=[0, 99]):
            with self.assertRaises(motor.ErroMotor):
                esticar.ligar({"largura": 1440, "altura": 1080})
        self.assertFalse(esticar.CONFIG.exists())

    def test_escolha_fica_guardada(self):
        loja.Loja(self.p / "d", "nada").ajustar({"esticar": {"ligado": True, "largura": 1280, "altura": 960}})
        e = loja.Loja(self.p / "d", "nada").d["ajustes"]["esticar"]
        self.assertEqual((e["ligado"], e["largura"], e["altura"]), (True, 1280, 960))
        self.assertEqual(esticar.PADRAO["antes"], {})


if __name__ == "__main__":
    unittest.main()
