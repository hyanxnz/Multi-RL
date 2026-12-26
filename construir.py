"""Gera Multi-RL/Multi-RL.exe. A pasta Multi-RL/dados nunca é tocada.

    python -m pip install pywebview pyinstaller pillow
    python construir.py          só a pasta
    python construir.py --zip    e os dois arquivos para publicar, em publicar/: portátil e instalador

O motor do controle é compilado antes, com motor/construir.sh. O instalador precisa do NSIS 3
(makensis no PATH, ou o caminho dele em MAKENSIS).
"""
import hashlib
import os
import shutil
import subprocess
import sys
import tempfile
import zipfile
from importlib import metadata
from pathlib import Path

from PIL import Image, ImageDraw

RAIZ = Path(__file__).resolve().parent
DESTINO = RAIZ / "Multi-RL"
MOTOR = RAIZ / "motor/pronto"

sys.path.insert(0, str(RAIZ))
import sistema

if {"multi-rl.exe", "multi-rl-motor.exe", "multi-rl-tela.exe"} & sistema.processos():
    raise SystemExit("Feche o Multi-RL e o jogo antes.")
if not all((MOTOR / f"multi-rl-{n}.exe").is_file() for n in ("motor", "ajudante", "tela")):
    raise SystemExit("Compile o motor antes: sh motor/construir.sh")


def logo():
    """Mesmo desenho do logo em web/index.html."""
    e = 16
    img = Image.new("RGBA", (64 * e, 64 * e))
    d = ImageDraw.Draw(img)
    for cor, pontos in (("#1f8bff", [(32, 2), (6, 17), (6, 47), (32, 62)]),
                        ("#ff7a1a", [(32, 2), (58, 17), (58, 47), (32, 62)]),
                        ("#ffffff", [(16, 45), (16, 20), (32, 34), (48, 20), (48, 45), (40, 45),
                                     (40, 36), (32, 43), (24, 36), (24, 45)])):
        d.polygon([(x * e, y * e) for x, y in pontos], fill=cor)
    return img


def icone(arquivo):
    logo().resize((256, 256), Image.LANCZOS).save(
        arquivo, sizes=[(n, n) for n in (16, 24, 32, 48, 64, 128, 256)])


def lateral(arquivo):
    """A faixa ao lado do texto do instalador, nas cores do painel."""
    img = Image.new("RGB", (656, 1256), "#0a112a")
    d = ImageDraw.Draw(img)
    d.polygon([(0, 1256), (0, 900), (656, 660), (656, 1256)], fill="#1f8bff")
    d.polygon([(0, 1256), (0, 1080), (656, 840), (656, 1256)], fill="#ff7a1a")
    marca = logo().resize((420, 420), Image.LANCZOS)
    img.paste(marca, (118, 170), marca)
    img.resize((164, 314), Image.LANCZOS).save(arquivo)


with tempfile.TemporaryDirectory() as t:
    t = Path(t)
    icone(t / "icone.ico")
    subprocess.run([sys.executable, "-m", "PyInstaller", "--noconfirm", "--clean", "--windowed",
                    "--name", "Multi-RL", "--icon", str(t / "icone.ico"),
                    "--add-data", f"{RAIZ / 'web'}{os.pathsep}web",
                    "--add-data", f"{MOTOR}{os.pathsep}motor/pronto",
                    "--distpath", str(t / "pronto"), "--workpath", str(t / "obra"),
                    "--specpath", str(t), "--log-level", "ERROR", str(RAIZ / "multi_rl.pyw")],
                   check=True)
    DESTINO.mkdir(exist_ok=True)
    velho = DESTINO / "_internal"
    if velho.exists():
        shutil.rmtree(velho)  # falha aqui, sem estragar nada, se o painel estiver aberto
    shutil.copytree(t / "pronto" / "Multi-RL", DESTINO, dirs_exist_ok=True)


def licencas():
    """Os textos de tudo o que vai junto no programa."""
    partes = [(RAIZ / "motor/LICENCAS-DE-TERCEIROS.txt").read_text("utf-8")]
    partes.append("Python\n\n" + (Path(sys.base_prefix) / "LICENSE.txt").read_text("utf-8"))
    for nome in ("pywebview", "pythonnet", "clr_loader", "cffi", "pycparser", "bottle", "proxy_tools",
                 "typing_extensions", "pyinstaller"):
        d = metadata.distribution(nome)
        textos = [d.locate_file(a).read_text("utf-8", "replace") for a in d.files or []
                  if a.name.upper().startswith(("LICENSE", "LICENCE", "COPYING"))]
        tipo = d.metadata.get("License-Expression") or d.metadata.get("License") or ""
        partes.append(f"{nome} {d.version}\n{tipo[:200]}\n\n" + "\n".join(textos))
    return ("\n\n" + "=" * 78 + "\n\n").join(partes)


# O Windows marca tudo o que sai de um zip baixado, e o .NET se recusa a abrir DLL marcada.
# Sem este arquivo ao lado do .exe, o painel não abre para quem baixou pelo navegador.
CONFIG = """<?xml version="1.0" encoding="utf-8"?>
<configuration>
  <runtime>
    <loadFromRemoteSources enabled="true"/>
  </runtime>
</configuration>
"""
(DESTINO / "Multi-RL.exe.config").write_text(CONFIG, "utf-8")
(DESTINO / "LICENCAS-DE-TERCEIROS.txt").write_text(licencas(), "utf-8")
shutil.copy(RAIZ / "LICENSE", DESTINO / "LICENSE.txt")
print("Pronto:", DESTINO / "Multi-RL.exe")


def somar(arquivo):
    soma = hashlib.sha256(arquivo.read_bytes()).hexdigest()
    arquivo.with_name(arquivo.name + ".sha256").write_text(f"{soma}  {arquivo.name}\n", "utf-8")
    print("Para publicar:", arquivo)


if "--zip" in sys.argv:
    # Só o programa. A pasta dados tem os logins e nunca entra.
    publicar = RAIZ / "publicar"
    publicar.mkdir(exist_ok=True)
    portatil = publicar / f"Multi-RL-{sistema.VERSAO}-portatil.zip"
    arquivos = [DESTINO / n for n in ("Multi-RL.exe", "Multi-RL.exe.config", "LICENSE.txt",
                                      "LICENCAS-DE-TERCEIROS.txt")]
    arquivos += [a for a in (DESTINO / "_internal").rglob("*") if a.is_file()]
    with zipfile.ZipFile(portatil, "w", zipfile.ZIP_DEFLATED) as z:
        for a in arquivos:
            z.write(a, Path("Multi-RL") / a.relative_to(DESTINO))
    somar(portatil)

    makensis = os.environ.get("MAKENSIS") or shutil.which("makensis")
    if not makensis:
        raise SystemExit("Sem o NSIS, o instalador não foi criado.")
    instalador = publicar / f"Multi-RL-{sistema.VERSAO}-instalador.exe"
    with tempfile.TemporaryDirectory() as t:
        icone(Path(t) / "icone.ico")
        lateral(Path(t) / "lateral.bmp")
        subprocess.run([makensis, "/V2", "/WX", f"/DVERSAO={sistema.VERSAO}", f"/DORIGEM={DESTINO}",
                        f"/DICONE={Path(t) / 'icone.ico'}", f"/DLATERAL={Path(t) / 'lateral.bmp'}",
                        f"/DSAIDA={instalador}",
                        str(RAIZ / "instalador.nsi")], check=True)
    somar(instalador)
