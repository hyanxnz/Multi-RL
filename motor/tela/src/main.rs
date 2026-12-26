//! Mostra por cima do jogo o que sai do controle e o que o jogo recebe.
//! `multi-rl-tela <sobrepor.json>`, ou `multi-rl-tela esticar <esticar.json>` (ver esticar.rs)
//!
//! É uma janela comum do Windows, transparente e que não recebe cliques. Não abre, não lê e não
//! altera o processo do jogo. O painel muda o arquivo e a mudança vale na hora; apagar o arquivo
//! fecha. Termina sozinha quando o jogo e a prévia do painel terminam. Ctrl+F8 esconde e mostra.
#![windows_subsystem = "windows"]
mod desenho;
mod esticar;
mod janela;
mod pad;
mod tema;
mod texto;
use base::{conta::{Conta, Perfil}, fio::{Escuta, Leitura}};
use desenho::{Desenho, Partes};
use padforge_types::Buttons;
use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
    thread::sleep,
    time::{Duration, Instant, SystemTime},
};

/// O jogo pode demorar a aparecer, ou reabrir por causa do anticheat.
const ESPERA: Duration = Duration::from_secs(20);
/// Umas 60 imagens por segundo bastam para os olhos, e sobra processador para o jogo.
const QUADRO: Duration = Duration::from_millis(15);

/// O desenho do controle, com lugar e tamanho próprios.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct Pad {
    ligado: bool,
    x: f32,
    y: f32,
    tamanho: f32,
    opacidade: f32,
    /// "xbox" ou "playstation"
    botoes: String,
    direcional: bool,
    direito: bool,
    menu: bool,
}
impl Pad {
    fn partes(&self) -> pad::Partes {
        pad::Partes { playstation: self.botoes == "playstation", direcional: self.direcional, direito: self.direito, menu: self.menu }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
struct Config {
    /// Mostrar a deadzone.
    ligado: bool,
    controle: Pad,
    tema: String,
    /// Lugar na tela, de 0 (esquerda, alto) a 1 (direita, baixo).
    x: f32,
    y: f32,
    tamanho: f32,
    opacidade: f32,
    esquerdo: bool,
    direito: bool,
    gatilhos: bool,
    modo: String,
    ingles: bool,
    perfil: Perfil,
    /// Processo do painel, enquanto a pessoa está escolhendo o lugar. Zero: sem prévia.
    previa: u32,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            ligado: true, controle: Pad::default(), tema: String::new(), x: 1., y: 0., tamanho: 1., opacidade: 0.8, esquerdo: true, direito: false, gatilhos: true,
            modo: String::new(), ingles: false, perfil: Perfil::default(), previa: 0,
        }
    }
}
impl Config {
    fn ler(caminho: &Path) -> Option<Self> {
        serde_json::from_slice(&fs::read(caminho).ok()?).ok()
    }
    fn partes(&self) -> Partes {
        Partes { esquerdo: self.esquerdo, direito: self.direito, gatilhos: self.gatilhos, ingles: self.ingles }
    }
    fn zonas(&self) -> Option<&Perfil> {
        (self.modo != "normal").then_some(&self.perfil)
    }
}

/// Sem o motor ligado, lê o controle direto e faz a mesma conta.
struct Direto(Option<Box<dyn FnMut(&Conta, bool) -> Leitura>>);
impl Direto {
    fn novo() -> Self {
        let Ok(mut leitores) = input_xinput::readers() else {
            return Self(None);
        };
        let mut procura = Instant::now();
        let mut qual = None;
        Self(Some(Box::new(move |conta, normal| {
            // Procurar em posição vazia é lento, então só de vez em quando.
            if qual.is_none() && Instant::now() >= procura {
                procura = Instant::now() + Duration::from_secs(1);
                qual = (0..4).find(|i| leitores[*i].poll().is_ok());
            }
            let Some(controle) = qual.and_then(|i: usize| leitores[i].poll().ok()).map(|r| r.payload) else {
                qual = None;
                return Leitura::default();
            };
            Leitura { ligado: true, controle, jogo: if normal { controle } else { conta.aplicar(&controle) } }
        })))
    }
    fn ler(&mut self, conta: &Conta, normal: bool) -> Leitura {
        self.0.as_mut().map_or_else(Leitura::default, |f| f(conta, normal))
    }
}

/// Uma imagem de exemplo em arquivo, para conferir o desenho sem abrir janela.
fn foto(config: &Config, saida: &Path, v: [i16; 6], botoes: Option<i16>) {
    let Some(tema) = tema::Tema::de(&config.tema) else {
        return;
    };
    let mut l = Leitura { ligado: true, ..Default::default() };
    (l.controle.left.x, l.controle.left.y, l.controle.right.x, l.controle.right.y) = (v[0], v[1], v[2], v[3]);
    (l.controle.lt, l.controle.rt) = (v[4] as u8, v[5] as u8);
    l.jogo = if config.zonas().is_some() { Conta::from(&config.perfil).aplicar(&l.controle) } else { l.controle };
    let m = if let Some(b) = botoes {
        l.controle.buttons = Buttons::from_mask(b as u16);
        pad::desenhar(&l, config.controle.partes(), config.controle.tamanho, config.controle.opacidade, &tema, &mut texto::Letras::novas())
    } else {
        let letras = &mut texto::Letras::novas();
        Desenho::novo(config.zonas(), config.partes(), config.tamanho, config.opacidade, &tema, letras).com(&l, letras)
    };
    let mut b = format!("{} {}\n", m.largura, m.altura).into_bytes();
    b.extend(m.pontos);
    let _ = fs::write(saida, b);
}

fn main() {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let Some(caminho) = args.first() else {
        return;
    };
    if let [modo, arquivo] = &args[..]
        && modo.as_os_str() == "esticar"
    {
        return esticar::rodar(arquivo);
    }
    let Some(mut config) = Config::ler(caminho) else {
        return;
    };
    if let [_, saida, valores] = &args[..] {
        let v: Vec<i16> = valores.to_string_lossy().split(',').filter_map(|n| n.parse().ok()).collect();
        if let Some((v, resto)) = v.split_first_chunk() {
            foto(&config, saida, *v, resto.first().copied());
        }
        return;
    }
    if !janela::preparar() {
        return; // já está aberto
    }
    let (Some(mut janela), Some(mut janela_pad)) = (janela::Janela::nova(), janela::Janela::nova()) else {
        return;
    };
    let Some(mut tema) = tema::Tema::de(&config.tema) else {
        return;
    };
    let mut escuta = Escuta::nova(Duration::from_millis(8));
    let mut direto = Direto::novo();
    let mut letras = texto::Letras::novas();
    let mut conta = Conta::from(&config.perfil);
    let data = |c: &Path| fs::metadata(c).and_then(|m| m.modified()).ok();
    let mut lido: Option<SystemTime> = data(caminho);
    let mut do_motor: Option<(Instant, Leitura)> = None;
    let mut antes: Option<(Leitura, janela::Lugar)> = None;
    let mut antes_pad: Option<(Leitura, janela::Lugar)> = None;
    let mut desenho: Option<(i32, Desenho)> = None;
    let mut quadro = Instant::now();
    let (mut ver, mut vivo) = (Instant::now(), Instant::now());
    let (mut jogos, mut lugar) = (vec![], None);
    let mut escondida = false;
    let mut olhar = Instant::now();
    loop {
        if janela::atalho() {
            escondida = !escondida;
        }
        let agora = Instant::now();
        if agora >= ver {
            ver = agora + Duration::from_secs(1);
            jogos = janela::jogos();
            let previa = config.previa != 0 && janela::vive(config.previa);
            if !previa {
                config.previa = 0;
            }
            if previa || !jogos.is_empty() {
                vivo = agora;
            } else if vivo.elapsed() > ESPERA {
                return;
            }
            janela.na_frente();
            janela_pad.na_frente();
            if escuta.is_none() {
                escuta = Escuta::nova(Duration::from_millis(8));
            }
        }
        if agora >= olhar {
            olhar = agora + Duration::from_millis(200);
            match data(caminho) {
                None => return,
                novo if novo != lido => {
                    if let Some(nova) = Config::ler(caminho) {
                        config = nova;
                        tema = tema::Tema::de(&config.tema).unwrap_or(tema);
                        conta = Conta::from(&config.perfil);
                        (antes, antes_pad, desenho) = (None, None, None);
                    }
                    lido = novo;
                }
                _ => {}
            }
            lugar = (!escondida).then(|| janela::monitor(&jogos, config.previa != 0)).flatten();
        }
        match escuta.as_ref().map(Escuta::receber) {
            Some(Some(l)) => do_motor = Some((agora, l)),
            Some(None) => {}
            None => sleep(Duration::from_millis(8)),
        }
        let Some(monitor) = lugar else {
            janela.esconder();
            janela_pad.esconder();
            (antes, antes_pad) = (None, None);
            continue;
        };
        let leitura = match do_motor {
            Some((quando, l)) if quando.elapsed() < Duration::from_millis(500) => l,
            _ => direto.ler(&conta, config.modo == "normal"),
        };
        if agora < quadro {
            continue;
        }
        // Só o que aparece em cada uma importa para saber se mudou.
        let do_pad = Leitura { jogo: Default::default(), ..leitura };
        let mut leitura = leitura;
        (leitura.controle.buttons, leitura.jogo.buttons) = Default::default();
        let p = &config.controle;
        if !p.ligado {
            janela_pad.esconder();
        } else if antes_pad != Some((do_pad, monitor)) {
            antes_pad = Some((do_pad, monitor));
            quadro = agora + QUADRO;
            let escala = (p.tamanho.clamp(0.6, 2.) * monitor.altura as f32 / 1080.).max(0.5);
            let imagem = pad::desenhar(&do_pad, p.partes(), escala, p.opacidade.clamp(0., 1.), &tema, &mut letras);
            janela_pad.mostrar(&imagem, monitor, (p.x.clamp(0., 1.), p.y.clamp(0., 1.)));
        }
        if !config.ligado {
            janela.esconder();
            continue;
        }
        if antes == Some((leitura, monitor)) {
            continue;
        }
        antes = Some((leitura, monitor));
        quadro = agora + QUADRO;
        let escala = (config.tamanho.clamp(0.6, 2.) * monitor.altura as f32 / 1080.).max(0.5);
        if desenho.as_ref().is_none_or(|d| d.0 != monitor.altura) {
            let novo = Desenho::novo(config.zonas(), config.partes(), escala, config.opacidade.clamp(0., 1.), &tema, &mut letras);
            desenho = Some((monitor.altura, novo));
        }
        let Some((_, pronto)) = &desenho else {
            continue;
        };
        janela.mostrar(&pronto.com(&leitura, &mut letras), monitor, (config.x.clamp(0., 1.), config.y.clamp(0., 1.)));
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use padforge_types::Stick;

    #[test]
    fn desenha_em_qualquer_tamanho_sem_sair_da_imagem() {
        let mut letras = texto::Letras::novas();
        let tema = tema::Tema::de("").unwrap();
        for forma in ["cross", "circle", "square", "steam", "nenhuma", "calibrada"] {
            let p: Perfil = serde_json::from_str(&format!(r#"{{"esquerdo":{{"forma":"{forma}","interna":16000,"externa":32767}}}}"#)).unwrap();
            for escala in [0.5, 1., 2.7] {
                for n in [i16::MIN, 0, i16::MAX] {
                    let mut l = Leitura { ligado: n != 0, ..Default::default() };
                    l.controle.left = Stick { x: n, y: n };
                    (l.jogo.left, l.jogo.lt) = (l.controle.left, 255);
                    for (esquerdo, direito, gatilhos, ingles) in [(true, true, true, false), (true, true, true, true), (false, false, true, false), (false, false, false, true)] {
                        let partes = Partes { esquerdo, direito, gatilhos, ingles };
                        let m = Desenho::novo(Some(&p), partes, escala, 0.8, &tema, &mut letras).com(&l, &mut letras);
                        assert_eq!((m.largura, m.altura), desenho::tamanho(partes, escala));
                        // Cor nunca maior que a transparência, senão o Windows borra.
                        assert!(m.pontos.chunks_exact(4).all(|p| p[..3].iter().all(|c| *c <= p[3])));
                    }
                }
            }
        }
    }
    #[test]
    fn controle_acende_o_que_foi_apertado_em_todos_os_temas() {
        let mut letras = texto::Letras::novas();
        let temas = tema::Tema::todos();
        assert_eq!(temas.len(), 7);
        for tema in &temas {
            for playstation in [false, true] {
                let partes = pad::Partes { playstation, direcional: true, direito: true, menu: true };
                let mut foto = |mascara: u16, fundo: f32| {
                    let mut l = Leitura::default();
                    l.controle.buttons = Buttons::from_mask(mascara);
                    pad::desenhar(&l, partes, 1., fundo, tema, &mut letras).pontos
                };
                let solto = foto(0, 0.);
                assert_eq!(solto[..4], [0; 4]); // sem fundo, o canto é vazio
                for i in 0..14 {
                    assert_ne!(foto(1 << i, 0.), solto, "{} botão {i}", tema.id);
                }
                assert_eq!(foto(0, 1.)[(64 * 216 + 108) * 4 + 3], 255); // fundo cheio
                assert!(foto(0xFFFF, 0.5).chunks_exact(4).all(|p| p[..3].iter().all(|c| *c <= p[3])));
            }
        }
        for (escala, n) in [(0.5, i16::MIN), (2.7, i16::MAX)] {
            let mut l = Leitura::default();
            (l.controle.left, l.controle.lt) = (Stick { x: n, y: n }, 255);
            let m = pad::desenhar(&l, pad::Partes::default(), escala, 0.3, &temas[0], &mut letras);
            assert_eq!((m.largura, m.altura), pad::tamanho(pad::Partes::default(), escala));
        }
        assert_eq!(tema::Tema::de("não existe").unwrap().id, "classico");
    }
    #[test]
    fn configuracao_incompleta_usa_o_padrao() {
        let c: Config = serde_json::from_str(r#"{"x":0.5,"modo":"normal"}"#).unwrap();
        assert!(c.ligado && !c.controle.ligado && c.esquerdo && c.zonas().is_none() && c.previa == 0);
    }
}
