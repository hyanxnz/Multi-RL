//! O controle na tela: os botões acendem quando são apertados.
use crate::{desenho::{Cor, Imagem}, tema::Tema, texto::Letras};
use base::fio::Leitura;
use padforge_types::Stick;

const LARGURA: f32 = 216.;
const ALTURA: f32 = 128.;
/// A segunda linha, com o direcional e o analógico direito.
const EMBAIXO: f32 = 62.;
const SOMBRA: Cor = [0, 0, 0];
const TRACO: f32 = 2.4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Partes {
    /// Símbolos e nomes do PlayStation, em vez dos do Xbox.
    pub playstation: bool,
    pub direcional: bool,
    pub direito: bool,
    /// Start e Select.
    pub menu: bool,
}

pub fn tamanho(p: Partes, escala: f32) -> (usize, usize) {
    let altura = ALTURA + if p.direcional || p.direito { EMBAIXO } else { 0. };
    ((LARGURA * escala).round() as usize, (altura * escala).round() as usize)
}

struct Lapis<'a> {
    m: Imagem,
    e: f32,
    t: &'a Tema,
}
impl Lapis<'_> {
    /// Um retângulo que enche da esquerda para a direita, de 0 a 1.
    fn barra(&mut self, [x, y, l, h]: [f32; 4], v: f32) {
        let e = self.e;
        let ([x, y, l, h], t) = ([x, y, l, h].map(|v| v * e), TRACO * e);
        self.m.caixa([x - 1.2 * e, y - 1.2 * e, l + 2.4 * e, h + 2.4 * e], 4. * e, SOMBRA, 0.55);
        if self.t.cheio {
            self.m.caixa([x, y, l, h], 3. * e, self.t.traco.0, 0.28);
        }
        if v > 0. {
            self.m.caixa([x + t / 2., y + t / 2., ((l - t) * v).max(t), h - t], e, self.t.aceso.0, 1.);
        }
        if !self.t.cheio {
            self.m.moldura([x, y, l, h], 3. * e, t, self.t.traco.0);
        }
    }
    fn analogico(&mut self, x: f32, y: f32, s: Stick<i16>, clicado: bool) {
        let e = self.e;
        let (x, y, r) = (x * e, y * e, 25. * e);
        self.m.disco(x, y, r + 2.4 * e, SOMBRA, 0.55);
        if self.t.cheio {
            self.m.disco(x, y, r, self.t.traco.0, 0.28);
        } else {
            self.m.anel(x, y, r, TRACO * e, self.t.traco.0);
        }
        let (vx, vy) = (f32::from(s.x) / 32767., f32::from(s.y) / 32767.);
        // Nos cantos o analógico passa do círculo; o desenho para na borda.
        let sobra = vx.hypot(vy).max(1.);
        let (px, py) = (x + vx / sobra * 11. * e, y - vy / sobra * 11. * e);
        self.m.disco(px, py, 16.5 * e, SOMBRA, 0.6);
        self.m.disco(px, py, 15. * e, if clicado { self.t.aceso.0 } else { self.t.bola.0 }, 1.);
    }
    fn simbolo(&mut self, qual: usize, x: f32, y: f32, cor: Cor) {
        let e = self.e;
        let mut risco = |a: (f32, f32), b: (f32, f32)| {
            self.m.risco((x + a.0 * e, y + a.1 * e), (x + b.0 * e, y + b.1 * e), 2. * e, cor, 1.);
        };
        match qual {
            0 => {
                risco((-4., -4.), (4., 4.));
                risco((-4., 4.), (4., -4.));
            }
            1 => self.m.anel(x, y, 4.8 * e, 2. * e, cor),
            2 => {
                let c = [(-4.2, -4.2), (4.2, -4.2), (4.2, 4.2), (-4.2, 4.2)];
                (0..4).for_each(|i| risco(c[i], c[(i + 1) % 4]));
            }
            _ => {
                let c = [(0., -5.4), (5., 3.4), (-5., 3.4)];
                (0..3).for_each(|i| risco(c[i], c[(i + 1) % 3]));
            }
        }
    }
}

/// `fundo` vai de 0, só os botões, a 1. A sombra em volta deixa os traços visíveis sem fundo.
pub fn desenhar(l: &Leitura, partes: Partes, e: f32, fundo: f32, tema: &Tema, letras: &mut Letras) -> Imagem {
    let (largura, altura) = tamanho(partes, e);
    let mut m = Imagem::nova(largura, altura);
    m.caixa([0., 0., largura as f32, altura as f32], 9. * e, tema.fundo.0, fundo);
    let mut d = Lapis { m, e, t: tema };
    let (p, b) = (&l.controle, &l.controle.buttons);
    let aceso = |sim: bool| if sim { 1. } else { 0. };

    let nomes = if partes.playstation { ["L2", "L1", "R2", "R1"] } else { ["LT", "LB", "RT", "RB"] };
    let ombros = [
        (16., 9., f32::from(p.lt) / 255.), (16., 32., aceso(b.lb)),
        (148., 9., f32::from(p.rt) / 255.), (148., 32., aceso(b.rb)),
    ];
    for (nome, (x, y, v)) in nomes.into_iter().zip(ombros) {
        d.barra([x, y, 52., 18.], v);
        letras.centro(&mut d.m, nome, (x + 26.) * e, (y + 0.6) * e, 14. * e, tema.claro.0);
    }
    d.analogico(42., 88., p.left, b.ls);

    let padrao: [Cor; 4] = if partes.playstation {
        [[110, 160, 255], [255, 88, 88], [255, 130, 205], [64, 226, 160]]
    } else {
        [[48, 224, 84], [255, 58, 58], [70, 120, 255], [255, 226, 40]]
    };
    let cores = tema.botoes.map_or(padrao, |q| q.0);
    let lugares = [("A", 0., 21., b.a), ("B", 21., 0., b.b), ("X", -21., 0., b.x), ("Y", 0., -21., b.y)];
    for (i, ((nome, dx, dy, sim), cor)) in lugares.into_iter().zip(cores).enumerate() {
        let (x, y, r) = ((174. + dx) * e, (88. + dy) * e, 11. * e);
        d.m.disco(x, y, r + 2.2 * e, SOMBRA, 0.55);
        if sim {
            d.m.disco(x, y, r + TRACO / 2. * e, cor, 1.);
        } else if tema.cheio {
            d.m.disco(x, y, r + TRACO / 2. * e, cor, 0.3);
        }
        if !tema.cheio {
            d.m.anel(x, y, r, TRACO * e, cor);
        }
        let tinta = if sim { SOMBRA } else { cor };
        if partes.playstation {
            d.simbolo(i, x, y, tinta);
        } else {
            letras.centro(&mut d.m, nome, x, y - 8.4 * e, 14. * e, tinta);
        }
    }
    if partes.menu {
        d.barra([82., 83., 18., 10.], aceso(b.back));
        d.barra([112., 83., 18., 10.], aceso(b.start));
    }
    if partes.direcional {
        let (x, y) = (42., 152.);
        for (dx, dy, sim) in [(0., -17., b.up), (0., 17., b.down), (-17., 0., b.left), (17., 0., b.right)] {
            d.barra([x + dx - 7.5, y + dy - 7.5, 15., 15.], aceso(sim));
        }
    }
    if partes.direito {
        d.analogico(174., 152., p.right, b.rs);
    }
    d.m
}
