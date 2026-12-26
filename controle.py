"""Perfis de controle: o que a tela mostra e o motor aplica.

Os números são os mesmos do Steam Input: os raios vão de 0 a 32767, e a Steam mostra 32000 como 100%.
As formas "steam" (nada escolhido), "nenhuma" e "calibrada" não têm ajustes próprios.
"""
MAXIMO = 32767
FORMAS = ("steam", "nenhuma", "calibrada", "cross", "circle", "square")
ENTRADAS = ("A", "B", "X", "Y", "CIMA", "BAIXO", "DIREITA", "ESQUERDA", "START", "SELECT", "LB", "RB", "L3", "R3")
SAIDAS = ("A", "B", "X", "Y", "LB", "RB", "LT", "RT", "L3", "R3",
          "CIMA", "BAIXO", "ESQUERDA", "DIREITA", "START", "SELECT")


def _analogico(forma="steam", interna=None, externa=None, anti=None):
    return {"forma": forma, "interna": interna, "externa": externa, "anti": anti}


def novo(nome="Meu perfil", **esquerdo):
    """Perfil neutro. None quer dizer: usar o valor padrão."""
    return {"nome": nome, "esquerdo": _analogico(**esquerdo), "direito": _analogico(),
            "gatilhos": {"esquerdo": {"inicio": None, "fim": None},
                         "direito": {"inicio": None, "fim": None}},
            "botoes": {}}


# Sem interna e com a externa em 32000 ou mais, a deadzone inteira se desliga, igual na Steam.
MODELOS = {
    "cross": novo("Cross", forma="cross", interna=3300, externa=32000),
    "cross_leve": novo("Cross leve", forma="cross", interna=2600, externa=32000),
    "circle": novo("Circle", forma="circle", interna=3300, externa=32000),
    "square": novo("Square", forma="square", interna=3300, externa=32000),
    "limpo": novo("Sem deadzone", forma="nenhuma"),
}


def _raio(valor):
    if valor is None:
        return None
    return max(0, min(MAXIMO, int(valor)))


def limpar(bruto):
    """Só deixa passar valores conhecidos, venham da tela ou de um arquivo."""
    p = novo(" ".join(str(bruto.get("nome") or "").split())[:32] or "Meu perfil")
    for lado in ("esquerdo", "direito"):
        a = bruto.get(lado) or {}
        forma = a.get("forma")
        p[lado]["forma"] = forma if forma in FORMAS else "steam"
        for campo in ("interna", "externa", "anti"):
            p[lado][campo] = _raio(a.get(campo))
        if None not in (p[lado]["interna"], p[lado]["externa"]):
            p[lado]["interna"] = min(p[lado]["interna"], max(0, p[lado]["externa"] - 1000))
        g = (bruto.get("gatilhos") or {}).get(lado) or {}
        p["gatilhos"][lado] = {"inicio": _raio(g.get("inicio")), "fim": _raio(g.get("fim"))}
        if None not in p["gatilhos"][lado].values():
            alvo = p["gatilhos"][lado]
            alvo["inicio"] = min(alvo["inicio"], max(0, alvo["fim"] - 1000))
    for de, para in (bruto.get("botoes") or {}).items():
        if de in ENTRADAS and para in SAIDAS and de != para:
            p["botoes"][de] = para
    return p
