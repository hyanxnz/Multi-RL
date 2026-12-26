//! Tela esticada: segura a resolução escolhida enquanto a pessoa está no jogo. No Alt+Tab, a tela
//! volta ao normal; ao voltar para o jogo, estica de novo.
//!
//! A troca é temporária. Se este programa for encerrado de qualquer jeito, o próprio Windows
//! devolve a tela. No jogo, só o tamanho da janela é acertado, por fora, como o Windows faria.
use crate::janela;
use serde::Deserialize;
use std::{
    fs,
    path::Path,
    ptr,
    thread::sleep,
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{Foundation::*, Graphics::Gdi::*, System::Threading::CreateMutexW},
    core::w,
};

/// Entre pedir o jogo e ele aparecer, com o anticheat no meio.
const ABRIR: Duration = Duration::from_secs(150);
/// Depois de fechado, uma folga para o caso de ele só estar reabrindo.
const FECHAR: Duration = Duration::from_secs(4);
/// Fora do jogo por menos que isto não conta: um aviso que pisca não deve mexer na tela.
const SAIR: Duration = Duration::from_millis(400);

/// Quanto tempo conferir o tamanho da janela depois de voltar ao jogo.
const ACERTAR: Duration = Duration::from_secs(1);

/// Decide quando a tela deve estar esticada.
struct Foco {
    /// O jogo já esteve na frente? Antes disso ela fica esticada, para ele abrir no tamanho certo.
    entrou: bool,
    visto: Instant,
}
impl Foco {
    fn esticar(&mut self, na_frente: bool, agora: Instant) -> bool {
        if na_frente {
            (self.entrou, self.visto) = (true, agora);
        }
        !self.entrou || agora.duration_since(self.visto) < SAIR
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
struct Medida {
    largura: u32,
    altura: u32,
}

/// Quanto maior, melhor: esticar em vez de pôr barras, e depois mais imagens por segundo.
fn nota(estica: bool, hz: u32) -> (bool, u32) {
    (estica, hz)
}

#[allow(unsafe_code)]
fn trocar(m: Medida) -> bool {
    // SAFETY: a estrutura diz o próprio tamanho; sem nome, vale a tela principal.
    unsafe {
        let novo = || DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..std::mem::zeroed() };
        let mut agora = novo();
        if EnumDisplaySettingsExW(ptr::null(), ENUM_CURRENT_SETTINGS, &mut agora, 0) == 0 {
            return false;
        }
        let mut melhor: Option<((bool, u32), DEVMODEW)> = None;
        for i in 0.. {
            let mut d = novo();
            if EnumDisplaySettingsExW(ptr::null(), i, &mut d, 0) == 0 {
                break;
            }
            if (d.dmPelsWidth, d.dmPelsHeight, d.dmBitsPerPel) != (m.largura, m.altura, agora.dmBitsPerPel) {
                continue;
            }
            let n = nota(d.Anonymous1.Anonymous2.dmDisplayFixedOutput == DMDFO_STRETCH, d.dmDisplayFrequency);
            if melhor.as_ref().is_none_or(|(x, _)| n > *x) {
                melhor = Some((n, d));
            }
        }
        let Some(((estica, _), mut d)) = melhor else {
            return false;
        };
        d.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY | if estica { DM_DISPLAYFIXEDOUTPUT } else { 0 };
        ChangeDisplaySettingsExW(ptr::null(), &d, ptr::null_mut(), CDS_FULLSCREEN, ptr::null()) == DISP_CHANGE_SUCCESSFUL
    }
}
#[allow(unsafe_code)]
fn devolver() {
    // SAFETY: sem medida, o Windows volta ao que está guardado nas configurações dele.
    unsafe { ChangeDisplaySettingsExW(ptr::null(), ptr::null(), ptr::null_mut(), 0, ptr::null()) };
}
#[allow(unsafe_code)]
fn sozinho() -> bool {
    // SAFETY: o nome termina em zero; a trava vale até o fim do programa.
    unsafe { !CreateMutexW(ptr::null(), 0, w!("MultiRL-Esticar")).is_null() && GetLastError() != ERROR_ALREADY_EXISTS }
}

/// `multi-rl-tela esticar <esticar.json>`. Apagar o arquivo devolve a tela.
pub fn rodar(arquivo: &Path) {
    let Some(medida) = fs::read(arquivo).ok().and_then(|b| serde_json::from_slice(&b).ok()) else {
        return;
    };
    if !sozinho() || !trocar(medida) {
        return;
    }
    let (mut visto, mut limite) = (Instant::now(), ABRIR);
    let mut foco = Foco { entrou: false, visto };
    let (mut jogos, mut olhar, mut esticada) = (vec![], visto, true);
    let mut acertar: Option<Instant> = None;
    while arquivo.exists() && visto.elapsed() < limite {
        let agora = Instant::now();
        if agora >= olhar {
            olhar = agora + Duration::from_millis(500);
            jogos = janela::jogos();
            if !jogos.is_empty() {
                (visto, limite) = (agora, FECHAR);
            }
        }
        let quer = foco.esticar(janela::na_frente(&jogos), agora);
        if quer != esticada {
            esticada = quer;
            if quer {
                trocar(medida);
                acertar = Some(Instant::now());
            } else {
                devolver();
                acertar = None;
            }
        }
        // O jogo pode crescer logo depois da troca, então vale conferir por um instante a mais.
        if let Some(desde) = acertar {
            let certo = janela::ajustar(&jogos, medida.largura as i32, medida.altura as i32);
            if (certo && desde.elapsed() > ACERTAR) || desde.elapsed() > 10 * ACERTAR {
                acertar = None;
            }
        }
        sleep(Duration::from_millis(60));
    }
    devolver();
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn esticar_vale_mais_que_hz() {
        assert!(nota(true, 60) > nota(false, 240));
        assert!(nota(true, 180) > nota(true, 60));
    }
    #[test]
    fn acompanha_o_alt_tab() {
        let t = Instant::now();
        let ms = |n| t + Duration::from_millis(n);
        let mut f = Foco { entrou: false, visto: t };
        assert!(f.esticar(false, ms(60_000))); // o jogo ainda está abrindo
        assert!(f.esticar(true, ms(61_000)));
        assert!(f.esticar(false, ms(61_200))); // só um aviso piscando
        assert!(!f.esticar(false, ms(61_500)));
        assert!(f.esticar(true, ms(70_000)));
    }
    #[test]
    fn resolucao_que_nao_existe_nao_muda_nada() {
        assert!(!trocar(Medida { largura: 123, altura: 45 }));
    }
}
