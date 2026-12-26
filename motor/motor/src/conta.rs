//! A mesma conta que o Steam Input faz, em cima dos valores crus do XInput. As regras saíram de
//! medições da própria Steam (veja `testes/medidas`), não de documentação.
use padforge_types::{Buttons, RawGamepad, Stick};
use serde::Deserialize;
use std::collections::HashMap;

const CHEIO: f64 = 32767.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Forma {
    /// Sem nada escolhido, a Steam não mexe no valor.
    #[default]
    Steam,
    Nenhuma,
    /// Os valores que a Steam usa em um controle Xbox que nunca foi calibrado nela.
    Calibrada,
    Cross,
    Circle,
    Square,
}
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Analogico {
    pub forma: Forma,
    pub interna: Option<u16>,
    pub externa: Option<u16>,
    pub anti: Option<u16>,
}
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Gatilho {
    pub inicio: Option<u16>,
    pub fim: Option<u16>,
}
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Gatilhos {
    pub esquerdo: Gatilho,
    pub direito: Gatilho,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Perfil {
    pub esquerdo: Analogico,
    pub direito: Analogico,
    pub gatilhos: Gatilhos,
    /// Botão apertado -> botão que o jogo recebe. O que falta aqui continua igual.
    pub botoes: HashMap<String, String>,
}

/// Uma distância do centro, de 0 a 32767, já sem a parte morta.
fn curso(a: f64, interna: f64, externa: f64, anti: f64) -> f64 {
    if a <= 0. {
        return 0.;
    }
    let y = ((a - interna) * CHEIO + anti * (CHEIO - a)) / (externa - interna);
    y.clamp(0., CHEIO)
}
impl Analogico {
    pub fn aplicar(&self, v: Stick<i16>) -> Stick<i16> {
        // Do lado negativo existe um passo a mais, que a Steam corta.
        let (x, y) = (f64::from(v.x).max(-CHEIO), f64::from(v.y).max(-CHEIO));
        let cru = Stick { x: x as i16, y: y as i16 };
        let (forma, interna, externa, anti) = match self.forma {
            Forma::Steam | Forma::Nenhuma => return cru,
            Forma::Calibrada => (Forma::Circle, 10000., 29456., 0.),
            forma => (
                forma,
                f64::from(self.interna.unwrap_or(0)),
                f64::from(self.externa.unwrap_or(28000)),
                f64::from(self.anti.unwrap_or(0)),
            ),
        };
        // Sem interna e com a externa perto do fim, a Steam considera que não há deadzone.
        let desligada = interna <= 0. && externa >= 32000.;
        let externa = if desligada { CHEIO } else { externa.max(interna + 1.) };
        if desligada && anti <= 0. {
            return cru;
        }
        if forma == Forma::Circle {
            let r = x.hypot(y);
            if r <= 0. {
                return cru;
            }
            let k = curso(r, interna, externa, anti) / r;
            return Stick { x: (x * k) as i16, y: (y * k) as i16 };
        }
        let eixo = |v: f64| curso(v.abs(), interna, externa, anti).trunc().copysign(v);
        let (x, y) = (eixo(x), eixo(y));
        // Desligada, só o anti age, e o Square deixa de esticar.
        if forma == Forma::Cross || desligada {
            return Stick { x: x as i16, y: y as i16 };
        }
        // Square: estica o círculo até os cantos, mantendo a distância no eixo maior.
        let (a, b) = (x.abs().max(y.abs()), x.abs().min(y.abs()));
        let r = x.hypot(y);
        let menor = if a > 0. { r * (b / a).atan() / std::f64::consts::FRAC_PI_4 } else { 0. };
        let (px, py) = if x.abs() >= y.abs() { (r, menor) } else { (menor, r) };
        Stick {
            x: px.min(CHEIO).copysign(x) as i16,
            y: py.min(CHEIO).copysign(y) as i16,
        }
    }
}
/// Daqui em diante a Steam considera o gatilho apertado até o fim.
const FUNDO: u8 = 243;
impl Gatilho {
    pub fn aplicar(&self, v: u8) -> u8 {
        if v >= FUNDO {
            return 255;
        }
        let inicio = f64::from(self.inicio.unwrap_or(1000));
        let fim = f64::from(self.fim.unwrap_or(32000)).max(inicio + 1.);
        let a = f64::from(v) * CHEIO / 255.;
        ((a - inicio) / (fim - inicio) * 255.).clamp(0., 255.) as u8
    }
}

/// Na ordem de `Buttons::mask`.
const NOMES: [&str; 14] = [
    "A", "B", "X", "Y", "CIMA", "BAIXO", "ESQUERDA", "DIREITA", "START", "SELECT", "LB", "RB", "L3", "R3",
];
/// O perfil pronto para usar a cada leitura, sem procurar nomes.
#[derive(Clone, Copy, Debug)]
pub struct Conta {
    esquerdo: Analogico,
    direito: Analogico,
    gatilhos: Gatilhos,
    /// Para cada botão, os bits que ele liga: 14 botões, LT e RT.
    botoes: [u16; 14],
}
impl From<&Perfil> for Conta {
    fn from(p: &Perfil) -> Self {
        let bit = |nome: &str| match nome {
            "LT" => Some(1 << 14),
            "RT" => Some(1 << 15),
            _ => NOMES.iter().position(|n| *n == nome).map(|i| 1 << i),
        };
        let botoes = std::array::from_fn(|i| {
            p.botoes.get(NOMES[i]).and_then(|para| bit(para)).unwrap_or(1 << i)
        });
        Self { esquerdo: p.esquerdo, direito: p.direito, gatilhos: p.gatilhos, botoes }
    }
}
impl Conta {
    pub fn aplicar(&self, p: &RawGamepad) -> RawGamepad {
        let mask = p.buttons.mask();
        let ligados = (0..14).filter(|i| mask & (1 << i) != 0).fold(0, |b, i| b | self.botoes[i]);
        let gatilho = |bit: u16, g: &Gatilho, v| if ligados & bit != 0 { 255 } else { g.aplicar(v) };
        RawGamepad {
            left: self.esquerdo.aplicar(p.left),
            right: self.direito.aplicar(p.right),
            lt: gatilho(1 << 14, &self.gatilhos.esquerdo, p.lt),
            rt: gatilho(1 << 15, &self.gatilhos.direito, p.rt),
            buttons: Buttons::from_mask(ligados),
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn perfil(texto: &str) -> Perfil {
        serde_json::from_str(texto).unwrap()
    }
    /// Cada arquivo tem o perfil na primeira linha e, nas outras, o que entrou na Steam e o que
    /// ela entregou ao jogo.
    #[test]
    fn igual_a_steam_em_todas_as_medidas() {
        let pasta = concat!(env!("CARGO_MANIFEST_DIR"), "/testes/medidas");
        let (mut total, mut exatas, mut erros) = (0, 0, vec![]);
        for arquivo in std::fs::read_dir(pasta).unwrap() {
            let caminho = arquivo.unwrap().path();
            let texto = std::fs::read_to_string(&caminho).unwrap();
            let mut linhas = texto.lines();
            let conta = Conta::from(&perfil(linhas.next().unwrap()));
            for linha in linhas {
                let v: Vec<i32> = linha.split_whitespace().map(|n| n.parse().unwrap()).collect();
                let entra = RawGamepad {
                    left: Stick { x: v[0] as i16, y: v[1] as i16 },
                    right: Stick { x: v[2] as i16, y: v[3] as i16 },
                    lt: v[4] as u8,
                    rt: v[5] as u8,
                    ..Default::default()
                };
                let s = conta.aplicar(&entra);
                let saiu = [s.left.x.into(), s.left.y.into(), s.right.x.into(), s.right.y.into(), i32::from(s.lt), i32::from(s.rt)];
                for (nosso, dela) in saiu.iter().zip(&v[6..]) {
                    total += 1;
                    exatas += i32::from(nosso == dela);
                    // Até três passos em 32767 (0,01%) é só arredondamento.
                    if (nosso - dela).abs() > 3 {
                        erros.push(format!("{:?} {linha} -> {saiu:?}", caminho.file_name().unwrap()));
                        break;
                    }
                }
            }
        }
        println!("{exatas} de {total} valores idênticos, o resto a no máximo 3 passos em 32767");
        assert!(erros.is_empty(), "{} diferentes:\n{}", erros.len(), erros.join("\n"));
        assert!(total > 5000);
    }
    #[test]
    fn nenhum_valor_escapa_dos_limites() {
        for forma in ["cross", "circle", "square", "calibrada", "nenhuma", "steam"] {
            for (i, e, a) in [(0, 0, 0), (32767, 0, 32767), (31767, 32767, 0), (0, 32767, 32767), (9000, 9000, 1)] {
                let p = perfil(&format!(r#"{{"esquerdo":{{"forma":"{forma}","interna":{i},"externa":{e},"anti":{a}}}}}"#));
                for x in (-32768..=32767).step_by(1111) {
                    for y in [-32768, -1, 0, 1, 20000, 32767] {
                        let s = p.esquerdo.aplicar(Stick { x: x as i16, y });
                        assert!(s.x > i16::MIN && s.y > i16::MIN);
                        assert!(i32::from(s.x) * x >= 0 && i32::from(s.y) * i32::from(y) >= 0);
                    }
                }
                assert_eq!(p.esquerdo.aplicar(Stick::default()), Stick::default());
            }
        }
    }
    #[test]
    fn botoes_trocados_e_somados() {
        let c = Conta::from(&perfil(r#"{"botoes":{"A":"B","LB":"RT","X":"NADA"}}"#));
        let mut p = RawGamepad::default();
        (p.buttons.a, p.buttons.b, p.buttons.lb, p.buttons.x) = (true, true, true, true);
        let s = c.aplicar(&p);
        assert!(!s.buttons.a && s.buttons.b && !s.buttons.lb && s.buttons.x);
        assert_eq!((s.lt, s.rt), (0, 255));
    }
}
