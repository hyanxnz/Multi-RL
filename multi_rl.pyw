"""Multi-RL: painel de contas do Rocket League."""
import ctypes
import webbrowser

import painel
import sistema


def principal():
    if not sistema.tem_webview2():
        # 0x44: Sim e Não, com o símbolo de informação. 6: a pessoa clicou em Sim.
        if ctypes.windll.user32.MessageBoxW(
                None, "Falta o WebView2, um componente gratuito da Microsoft que mostra a tela do painel.\n\n"
                "Abrir a página oficial para baixar? Depois de instalar, abra o Multi-RL de novo.",
                sistema.NOME, 0x44) == 6:
            webbrowser.open("https://developer.microsoft.com/microsoft-edge/webview2/")
        return
    painel.abrir_painel()


if __name__ == "__main__":
    try:
        principal()
    except PermissionError:
        ctypes.windll.user32.MessageBoxW(
            None, "O Windows não deixa o Multi-RL gravar nesta pasta. Mova a pasta Multi-RL inteira para "
            f"Documentos e abra de novo.\n\n{sistema.PASTA}", sistema.NOME, 0x10)
        raise SystemExit(1)
    except Exception as erro:
        ctypes.windll.user32.MessageBoxW(
            None, f"O Multi-RL não conseguiu abrir ({type(erro).__name__}).\n\n"
            f"Seus dados estão em:\n{sistema.DADOS}", sistema.NOME, 0x10)
        raise SystemExit(1)
