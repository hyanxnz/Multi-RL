//! As cores das sobreposições. O painel mostra as mesmas, do mesmo arquivo.
use crate::desenho::Cor;
use serde::{Deserialize, Deserializer, de::Error};

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(from = "[Tinta; 4]")]
pub struct Quatro(pub [Cor; 4]);
impl From<[Tinta; 4]> for Quatro {
    fn from(t: [Tinta; 4]) -> Self {
        Self(t.map(|t| t.0))
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Tinta(pub Cor);
impl<'de> Deserialize<'de> for Tinta {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let t = String::deserialize(d)?;
        let n = t.strip_prefix('#').filter(|t| t.len() == 6).and_then(|t| u32::from_str_radix(t, 16).ok());
        let [_, r, g, b] = n.ok_or_else(|| D::Error::custom("cor"))?.to_be_bytes();
        Ok(Self([r, g, b]))
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Tema {
    pub id: String,
    pub fundo: Tinta,
    // Deadzone
    pub disco: Tinta,
    pub linha: Tinta,
    pub claro: Tinta,
    pub fraco: Tinta,
    /// O que o jogo recebe, e a parte ignorada do analógico.
    pub jogo: Tinta,
    pub limite: Tinta,
    // Controle
    pub traco: Tinta,
    pub bola: Tinta,
    pub aceso: Tinta,
    /// De baixo, da direita, da esquerda e de cima. Vazio: as cores do próprio controle.
    pub botoes: Option<Quatro>,
    /// Botões pintados em vez de só o contorno.
    pub cheio: bool,
}
impl Tema {
    pub fn todos() -> Vec<Self> {
        serde_json::from_str(include_str!("../../../web/temas.json")).unwrap_or_default()
    }
    /// O tema pedido ou, se não existir, o primeiro.
    pub fn de(id: &str) -> Option<Self> {
        let mut todos = Self::todos();
        let i = todos.iter().position(|t| t.id == id).unwrap_or(0);
        (i < todos.len()).then(|| todos.swap_remove(i))
    }
}
