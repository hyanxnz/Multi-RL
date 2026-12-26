import os
import sys
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import epic, esticar, loja, motor, painel, sistema, sobrepor

ACHAR_JOGO = painel.achar_jogo  # os testes trocam a busca; aqui fica a de verdade


class Jogar(unittest.TestCase):
    """Fluxo inteiro com Epic e jogo de mentira."""

    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        pasta = Path(t.name)
        trocas = [mock.patch.object(painel.loja, "Loja", lambda: self.loja),
                  mock.patch.object(sistema, "jogo_aberto", side_effect=lambda: self.aberto),
                  mock.patch.object(painel, "achar_jogo", return_value="C:/RocketLeague.exe"),
                  mock.patch.object(epic, "renovar", return_value={
                      "refresh_token": "novo", "account_id": "e", "access_token": "a"}),
                  mock.patch.object(epic, "codigo_do_jogo", return_value="CODIGO")]
        self.loja = loja.Loja(pasta / "d", pasta / "nada.json")
        self.id = self.loja.adicionar({"nome": "Um"})
        self.loja.conta(self.id)["token"] = epic.proteger("velho")
        self.aberto = False
        for p in trocas:
            p.start()
            self.addCleanup(p.stop)
        self.ligar = mock.patch.object(motor, "ligar").start()
        mock.patch.object(motor, "falta", side_effect=lambda: self.falta).start()
        mock.patch.object(motor, "PERFIL", pasta / "perfil.json").start()
        mock.patch.object(sobrepor, "CONFIG", pasta / "sobrepor.json").start()
        self.tela = mock.patch.object(sobrepor.subprocess, "Popen").start()
        mock.patch.object(esticar, "CONFIG", pasta / "esticar.json").start()
        self.video = mock.patch.object(esticar, "preparar_jogo", return_value={}).start()
        self.falta = ""
        self.iniciar = mock.patch.object(epic, "iniciar_jogo").start()
        self.addCleanup(mock.patch.stopall)
        self.api = painel.Api()
        self.api._janela = mock.Mock()

    def abriu(self, *_):
        self.aberto = True

    def test_normal(self):
        self.api.ajustar({"modo": "normal"})
        self.iniciar.side_effect = self.abriu
        self.assertTrue(self.api.jogar(self.id)["ok"])
        self.ligar.assert_not_called()

    def test_motor_liga_antes_do_jogo(self):
        self.api.ajustar({"modo": "motor"})
        self.ligar.side_effect = lambda perfil: self.iniciar.assert_not_called()
        self.iniciar.side_effect = self.abriu
        self.assertTrue(self.api.jogar(self.id)["ok"])
        self.assertEqual(self.ligar.call_args.args[0]["esquerdo"]["forma"], "cross")
        self.assertEqual(self.iniciar.call_args.args[1], "CODIGO")
        self.assertEqual(epic.abrir_protegido(self.loja.conta(self.id)["token"]), "novo")
        self.api._janela.minimize.assert_called_once()

    def test_motor_com_problema_nao_abre_o_jogo(self):
        self.api.ajustar({"modo": "motor"})
        self.ligar.side_effect = motor.ErroMotor("Sem controle.")
        self.assertEqual(self.api.jogar(self.id), {"ok": False, "erro": "Sem controle."})
        self.falta = "Falta o driver."
        self.assertEqual(self.api.jogar(self.id)["erro"], "Falta o driver.")
        self.iniciar.assert_not_called()

    def test_jogo_que_nao_abre_devolve_o_controle(self):
        self.api.ajustar({"modo": "motor"})
        self.ligar.side_effect = lambda perfil: motor.PERFIL.write_text("{}")
        self.iniciar.side_effect = epic.ErroEpic("Não abriu.")
        self.assertFalse(self.api.jogar(self.id)["ok"])
        self.assertFalse(motor.PERFIL.exists())

    def test_aberto_pela_steam_avisa(self):
        self.api._na_steam = True
        for modo in ("motor", "normal"):
            self.api.ajustar({"modo": modo})
            self.assertIn("aberto pela Steam", self.api.jogar(self.id)["erro"])
        self.iniciar.assert_not_called()

    def test_preparar_mostra_o_andamento_e_libera_no_fim(self):
        vistos = []

        def fingir(passo):
            for estado in ({"fase": "baixando", "porcento": 40}, {"fase": "instalando"}):
                passo(estado)
                vistos.append(self.api._trabalho)
            return True
        with mock.patch.object(motor, "preparar", side_effect=fingir):
            self.assertEqual(self.api.preparar_motor(), {"ok": True, "valor": True})
        self.assertIn("40%", vistos[0])
        self.assertIn("Aceite", vistos[1])
        with mock.patch.object(motor, "preparar", side_effect=motor.ErroMotor("Negado.")):
            self.assertEqual(self.api.preparar_motor(), {"ok": False, "erro": "Negado."})
        self.assertEqual(self.api._trabalho, "")
        self.assertFalse(self.api._ocupado.locked())

    def test_sobreposicao_abre_com_o_jogo_e_na_previa(self):
        self.api.ajustar({"modo": "normal", "sobrepor": {"ligado": True}})
        self.tela.assert_not_called()
        self.api.sobrepor_previa(True)
        self.assertTrue(sobrepor.CONFIG.exists())
        self.api.sobrepor_previa(False)
        self.assertFalse(sobrepor.CONFIG.exists())
        self.iniciar.side_effect = self.abriu
        self.assertTrue(self.api.jogar(self.id)["ok"])
        self.assertIn('"modo": "normal"', sobrepor.CONFIG.read_text("utf-8"))

    def test_tela_estica_antes_do_jogo_e_volta_se_ele_falhar(self):
        self.api.ajustar({"modo": "normal", "esticar": {"ligado": True, "largura": 1440, "altura": 1080,
                                                        "antes": {"Fullscreen": "x"}}})
        self.assertEqual(self.loja.d["ajustes"]["esticar"]["antes"], {})  # a tela não escreve isto
        self.video.return_value = {"Fullscreen": "True", "Borderless": "False"}
        with mock.patch.object(esticar, "ligar") as esticou, mock.patch.object(esticar, "desligar") as voltou:
            esticou.side_effect = lambda e: self.iniciar.assert_not_called()
            self.iniciar.side_effect = epic.ErroEpic("Não abriu.")
            self.assertFalse(self.api.jogar(self.id)["ok"])
            voltou.assert_called_once()
            self.iniciar.reset_mock()
            self.iniciar.side_effect = self.abriu
            self.assertTrue(self.api.jogar(self.id)["ok"])
            voltou.assert_called_once()
            self.assertEqual(self.loja.d["ajustes"]["esticar"]["antes"]["Fullscreen"], "True")
            self.api.ajustar({"esticar": {"ligado": False}})
            self.assertEqual(voltou.call_count, 2)

    def test_acha_o_jogo_na_pasta_padrao_e_depois_do_login(self):
        with tempfile.TemporaryDirectory() as t:
            disco = Path(t)
            with mock.patch.object(painel, "discos", return_value=[t]), \
                    mock.patch.object(painel.Path, "home", return_value=disco / "ninguem"), \
                    mock.patch.object(painel, "achar_jogo", ACHAR_JOGO), \
                    mock.patch.dict(painel.os.environ, {"PROGRAMDATA": t}):
                self.assertEqual(painel.achar_jogo(""), "")
                self.api._loja.ajustar({"jogo": ""})
                pasta = disco / "Program Files/Epic Games/rocketleague/Binaries/Win64"
                pasta.mkdir(parents=True)
                (pasta / "RocketLeague_EAC.exe").write_bytes(b"")
                resposta = {"account_id": "nova"}
                with mock.patch.object(epic, "entrar", return_value=resposta), \
                        mock.patch.object(self.api._loja, "guardar_login"):
                    self.assertTrue(self.api._entrar(self.id, "x"))
                self.assertEqual(Path(self.api._loja.d["ajustes"]["jogo"]), pasta / "RocketLeague.exe")

    def test_escolher_jogo_abre_e_aceita_so_o_certo(self):
        from webview.util import parse_file_type
        with tempfile.TemporaryDirectory() as t:
            janela = self.api._janela = mock.Mock()
            janela.create_file_dialog.return_value = [str(Path(t) / "RocketLeague.exe")]
            self.assertFalse(self.api.escolher_jogo()["ok"])
            (Path(t) / "RocketLeague_EAC.exe").write_bytes(b"")
            self.assertTrue(self.api.escolher_jogo()["valor"])
            for tipo in janela.create_file_dialog.call_args.kwargs["file_types"]:
                parse_file_type(tipo)  # um filtro inválido derruba o botão

    def test_perfil_em_uso_muda_na_hora(self):
        p = self.loja.perfil_da_conta(self.id)
        motor._gravar(p)
        self.api.perfil_salvar(p["id"], {**p, "nome": "Outro"})
        self.assertIn("Outro", motor.PERFIL.read_text("utf-8"))

    def test_falhas_viram_mensagem_e_soltam_a_trava(self):
        with mock.patch.object(epic, "renovar", side_effect=epic.LoginVencido("Venceu.")):
            self.assertEqual(self.api.jogar(self.id), {"ok": False, "erro": "Venceu.", "login": True})
        with mock.patch.object(epic, "renovar", side_effect=KeyError("segredo")):
            self.assertNotIn("segredo", self.api.jogar(self.id)["erro"])
        self.aberto = True
        self.assertIn("já está aberto", self.api.jogar(self.id)["erro"])
        self.assertTrue(self.api.remover(self.id)["ok"])

    def test_conta_o_tempo_de_jogo(self):
        self.api._jogando = (self.id, time.monotonic() - 180)
        for _ in range(60):
            if self.loja.conta(self.id)["minutos"]:
                break
            time.sleep(.1)
        self.assertEqual(self.loja.conta(self.id)["minutos"], 3)


if __name__ == "__main__":
    unittest.main()
