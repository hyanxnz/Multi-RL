//! O desenho da sobreposição, em uma imagem com transparência. Não sabe nada de janelas.
use crate::{tema::Tema, texto::Letras};
use base::{conta::{Analogico, Forma, Gatilho, Perfil}, fio::Leitura};
use padforge_types::{RawGamepad, Stick};

pub type Cor = [u8; 3];
const CHEIO: f32 = 32767.;

/// O que a pessoa quer ver.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Partes {
    pub esquerdo: bool,
    pub direito: bool,
    pub gatilhos: bool,
    /// Nomes em inglês, em vez de português.
    pub ingles: bool,
}

/// BGRA, com a cor já multiplicada pela transparência, como o Windows pede.
#[derive(Clone)]
pub struct Imagem {
    pub largura: usize,
    pub altura: usize,
    pub pontos: Vec<u8>,
}
impl Imagem {
    pub fn nova(largura: usize, altura: usize) -> Self {
        Self { largura, altura, pontos: vec![0; largura * altura * 4] }
    }
    pub fn por(&mut self, x: usize, y: usize, cor: Cor, a: f32) {
        if a <= 0. || x >= self.largura || y >= self.altura {
            return;
        }
        let i = (y * self.largura + x) * 4;
        let p = &mut self.pontos[i..i + 4];
        let a = a.min(1.);
        for (p, c) in p.iter_mut().zip([cor[2], cor[1], cor[0], 255]) {
            *p = (f32::from(c) * a + f32::from(*p) * (1. - a)).round() as u8;
        }
    }
    /// `dentro` diz quantos pontos falta para sair da forma: negativo é fora. A borda sai suave.
    fn forma(&mut self, [x0, y0, x1, y1]: [f32; 4], cor: Cor, a: f32, dentro: impl Fn(f32, f32) -> f32) {
        let fim = |v: f32, max: usize| (v.ceil().max(0.) as usize + 1).min(max);
        for y in (y0.max(0.) as usize)..fim(y1, self.altura) {
            for x in (x0.max(0.) as usize)..fim(x1, self.largura) {
                self.por(x, y, cor, (dentro(x as f32 + 0.5, y as f32 + 0.5) + 0.5).clamp(0., 1.) * a);
            }
        }
    }
    pub fn caixa(&mut self, [x, y, l, h]: [f32; 4], raio: f32, cor: Cor, a: f32) {
        let (cx, cy) = (x + l / 2., y + h / 2.);
        self.forma([x - 1., y - 1., x + l + 1., y + h + 1.], cor, a, |px, py| {
            let (dx, dy) = ((px - cx).abs() - l / 2. + raio, (py - cy).abs() - h / 2. + raio);
            raio - dx.max(0.).hypot(dy.max(0.)) - dx.max(dy).min(0.)
        });
    }
    pub fn disco(&mut self, x: f32, y: f32, r: f32, cor: Cor, a: f32) {
        self.forma([x - r - 1., y - r - 1., x + r + 1., y + r + 1.], cor, a, |px, py| r - (px - x).hypot(py - y));
    }
    pub fn anel(&mut self, x: f32, y: f32, r: f32, traco: f32, cor: Cor) {
        let f = r + traco + 1.;
        self.forma([x - f, y - f, x + f, y + f], cor, 1., |px, py| traco / 2. - ((px - x).hypot(py - y) - r).abs());
    }
    pub fn moldura(&mut self, [x, y, l, h]: [f32; 4], raio: f32, traco: f32, cor: Cor) {
        let (cx, cy) = (x + l / 2., y + h / 2.);
        self.forma([x - 1., y - 1., x + l + 1., y + h + 1.], cor, 1., |px, py| {
            let (dx, dy) = ((px - cx).abs() - l / 2. + raio, (py - cy).abs() - h / 2. + raio);
            let d = raio - dx.max(0.).hypot(dy.max(0.)) - dx.max(dy).min(0.);
            d.min(traco - d)
        });
    }
    pub fn risco(&mut self, (x0, y0): (f32, f32), (x1, y1): (f32, f32), traco: f32, cor: Cor, a: f32) {
        let (dx, dy) = (x1 - x0, y1 - y0);
        let c2 = (dx * dx + dy * dy).max(1e-6);
        let area = [x0.min(x1) - traco, y0.min(y1) - traco, x0.max(x1) + traco, y0.max(y1) + traco];
        self.forma(area, cor, a, |px, py| {
            let t = (((px - x0) * dx + (py - y0) * dy) / c2).clamp(0., 1.);
            traco / 2. - (px - x0 - t * dx).hypot(py - y0 - t * dy)
        });
    }
}

const LARGURA: f32 = 252.;
const TOPO: f32 = 30.;
const ANALOGICO: f32 = 122.;
const GATILHOS: f32 = 50.;

pub fn tamanho(p: Partes, escala: f32) -> (usize, usize) {
    let conta = |sim: bool, v: f32| if sim { v } else { 0. };
    let altura = TOPO + conta(p.esquerdo, ANALOGICO) + conta(p.direito, ANALOGICO) + conta(p.gatilhos, GATILHOS) + 6.;
    ((LARGURA * escala).round() as usize, (altura * escala).round() as usize)
}

fn porcento(v: f32) -> String {
    format!("{}", (v * 100.).round() as i32)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Passo {
    /// Fundo, zonas e nomes: fica pronto e é reaproveitado.
    Parado,
    /// O que muda a cada leitura.
    Mexendo,
}
/// Um desenho com a parte parada já pronta. Refeito quando a pessoa muda alguma escolha.
pub struct Desenho {
    perfil: Option<Perfil>,
    partes: Partes,
    escala: f32,
    tema: Tema,
    /// Sem controle e com controle.
    parados: [Imagem; 2],
}
impl Desenho {
    /// `perfil` vazio: ninguém mexe no controle, então não há zona para mostrar.
    pub fn novo(perfil: Option<&Perfil>, partes: Partes, escala: f32, fundo: f32, t: &Tema, letras: &mut Letras) -> Self {
        let parados = [false, true].map(|ligado| {
            let (largura, altura) = tamanho(partes, escala);
            let mut m = Imagem::nova(largura, altura);
            m.caixa([0., 0., largura as f32, altura as f32], 9. * escala, t.fundo.0, fundo);
            let l = Leitura { ligado, ..Default::default() };
            passar(&mut m, Passo::Parado, &l, perfil, partes, escala, t, letras);
            m
        });
        Self { perfil: perfil.cloned(), partes, escala, tema: t.clone(), parados }
    }
    pub fn com(&self, l: &Leitura, letras: &mut Letras) -> Imagem {
        let mut m = self.parados[usize::from(l.ligado)].clone();
        passar(&mut m, Passo::Mexendo, l, self.perfil.as_ref(), self.partes, self.escala, &self.tema, letras);
        m
    }
}

#[allow(clippy::too_many_arguments)]
fn passar(m: &mut Imagem, passo: Passo, l: &Leitura, perfil: Option<&Perfil>, partes: Partes, escala: f32, t: &Tema, letras: &mut Letras) {
    let parado = passo == Passo::Parado;
    let e = escala;
    let colunas = [LARGURA * 0.27, LARGURA * 0.73];
    let [controle, jogo, desligado] = if partes.ingles { ["CONTROLLER", "GAME", "Connect your controller"] } else { ["CONTROLE", "JOGO", "Ligue o controle"] };
    if !parado {
        // Os nomes já estão na parte pronta.
    } else if l.ligado {
        letras.centro(m, controle, colunas[0] * e, 9. * e, 13. * e, t.fraco.0);
        letras.centro(m, jogo, colunas[1] * e, 9. * e, 13. * e, t.jogo.0);
    } else {
        letras.centro(m, desligado, LARGURA / 2. * e, 9. * e, 14. * e, t.fraco.0);
    }
    let mut y = TOPO;
    let lados: [(bool, &str, fn(&RawGamepad) -> Stick<i16>, Option<Analogico>); 2] = [
        (partes.esquerdo, "L", |p| p.left, perfil.map(|p| p.esquerdo)),
        (partes.direito, "R", |p| p.right, perfil.map(|p| p.direito)),
    ];
    for (_, nome, lado, zona) in lados.into_iter().filter(|l| l.0) {
        if parado {
            letras.centro(m, nome, LARGURA / 2. * e, (y + 38.) * e, 16. * e, t.fraco.0);
        }
        for (i, (pad, x)) in [&l.controle, &l.jogo].into_iter().zip(colunas).enumerate() {
            let s = lado(pad);
            let (vx, vy) = (f32::from(s.x) / CHEIO, f32::from(s.y) / CHEIO);
            let (cx, cy, r) = (x * e, (y + 47.) * e, 43. * e);
            if parado {
                disco_parado(m, cx, cy, r, zona.filter(|_| i == 0), e, t);
                continue;
            }
            ponteiro(m, cx, cy, r, (vx, vy), i == 1, e, t);
            let texto = format!("{} / {}", porcento(vx), porcento(vy));
            letras.centro(m, &texto, x * e, (y + 96.) * e, 15. * e, if i == 0 { t.fraco.0 } else { t.claro.0 });
        }
        y += ANALOGICO;
    }
    if partes.gatilhos {
        for (k, nome) in ["LT", "RT"].into_iter().enumerate() {
            let y = y + 4. + 22. * k as f32;
            if parado {
                letras.centro(m, nome, LARGURA / 2. * e, y * e, 15. * e, t.fraco.0);
                continue;
            }
            for (i, (pad, x)) in [&l.controle, &l.jogo].into_iter().zip(colunas).enumerate() {
                let v = f32::from(if k == 0 { pad.lt } else { pad.rt }) / 255.;
                let zona = perfil.map(|p| if k == 0 { p.gatilhos.esquerdo } else { p.gatilhos.direito });
                gatilho(m, [(x - 45.) * e, (y + 1.) * e, 62. * e, 14. * e], v, zona.filter(|_| i == 0), i == 1, e, t);
                letras.centro(m, &porcento(v), (x + 34.) * e, y * e, 15. * e, if i == 0 { t.fraco.0 } else { t.claro.0 });
            }
        }
    }
}

fn disco_parado(m: &mut Imagem, x: f32, y: f32, r: f32, zona: Option<Analogico>, e: f32, t: &Tema) {
    m.disco(x, y, r, t.disco.0, 0.95);
    // O jogo pode receber o canto inteiro, que fica fora do círculo.
    let alcance = r * 0.9;
    if let Some(z) = zona {
        let interna = f32::from(z.interna.unwrap_or(0)) / CHEIO * alcance;
        let externa = f32::from(z.externa.unwrap_or(28000)).min(CHEIO) / CHEIO * alcance;
        let dentro = |px: f32, py: f32| r - (px - x).hypot(py - y);
        let area = [x - r, y - r, x + r, y + r];
        match z.forma {
            Forma::Cross | Forma::Square => {
                if interna > 0. {
                    m.forma(area, t.jogo.0, 0.42, |px, py| (interna - (px - x).abs()).max(interna - (py - y).abs()).min(dentro(px, py)));
                }
                m.forma(area, t.limite.0, 0.9, |px, py| (0.6 * e - ((px - x).abs().max((py - y).abs()) - externa).abs()).min(dentro(px, py)));
            }
            Forma::Circle | Forma::Calibrada => {
                let (interna, externa) = if z.forma == Forma::Calibrada { (10000. / CHEIO * alcance, 29456. / CHEIO * alcance) } else { (interna, externa) };
                if interna > 0. {
                    m.disco(x, y, interna, t.jogo.0, 0.42);
                }
                m.anel(x, y, externa, 1.2 * e, t.limite.0);
            }
            Forma::Steam | Forma::Nenhuma => {}
        }
    }
    m.risco((x - r, y), (x + r, y), e, t.linha.0, 0.45);
    m.risco((x, y - r), (x, y + r), e, t.linha.0, 0.45);
    m.anel(x, y, r, 1.4 * e, t.linha.0);
}

fn ponteiro(m: &mut Imagem, x: f32, y: f32, r: f32, (vx, vy): (f32, f32), jogo: bool, e: f32, t: &Tema) {
    let alcance = r * 0.9;
    let (px, py) = (x + vx * alcance, y - vy * alcance);
    let cor = if jogo { t.jogo.0 } else { t.claro.0 };
    m.risco((x, y), (px, py), 2.4 * e, cor, 0.7);
    m.disco(px, py, 7.5 * e, t.fundo.0, 0.8);
    m.disco(px, py, 6. * e, cor, 1.);
}

fn gatilho(m: &mut Imagem, [x, y, l, h]: [f32; 4], v: f32, zona: Option<Gatilho>, jogo: bool, e: f32, t: &Tema) {
    m.caixa([x, y, l, h], 3. * e, t.disco.0, 0.95);
    if v > 0. {
        m.caixa([x, y, (l * v).max(3. * e), h], 3. * e, if jogo { t.jogo.0 } else { t.claro.0 }, 1.);
    }
    if let Some(z) = zona {
        for (corte, cor) in [(z.inicio.unwrap_or(1000), t.jogo.0), (z.fim.unwrap_or(32000), t.limite.0)] {
            let px = x + (f32::from(corte) / CHEIO).min(1.) * l;
            m.risco((px, y), (px, y + h), 1.6 * e, cor, 1.);
        }
    }
}
