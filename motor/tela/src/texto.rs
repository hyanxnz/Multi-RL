//! Letras do próprio Windows, passadas para uma imagem com transparência.
use crate::desenho::Imagem;
use std::{collections::HashMap, ptr};
use windows_sys::Win32::Graphics::Gdi::*;

/// Uma palavra já pronta: largura, altura e o quanto cada ponto está pintado.
type Palavra = (usize, usize, Vec<u8>);
pub struct Letras {
    dc: HDC,
    fontes: HashMap<i32, HFONT>,
    prontas: HashMap<(i32, String), Palavra>,
}
#[allow(unsafe_code)]
impl Letras {
    pub fn novas() -> Self {
        // SAFETY: um contexto de memória, solto no fim.
        Self { dc: unsafe { CreateCompatibleDC(ptr::null_mut()) }, fontes: HashMap::new(), prontas: HashMap::new() }
    }
    fn montar(&mut self, texto: &str, altura: i32) -> Palavra {
        let dc = self.dc;
        let fonte = *self.fontes.entry(altura).or_insert_with(|| {
            let nome: Vec<u16> = "Bahnschrift SemiBold SemiConden\0".encode_utf16().collect();
            // SAFETY: o nome termina em zero.
            unsafe { CreateFontW(-altura, 0, 0, 0, 600, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, ANTIALIASED_QUALITY as u32, 0, nome.as_ptr()) }
        });
        let letras: Vec<u16> = texto.encode_utf16().collect();
        // SAFETY: a imagem criada tem exatamente largura x altura pontos de 4 bytes, só é lida depois
        // de GdiFlush e é solta uma vez, já fora do contexto.
        unsafe {
            let fonte_antes = SelectObject(dc, fonte);
            let mut t = std::mem::zeroed();
            GetTextExtentPoint32W(dc, letras.as_ptr(), letras.len() as i32, &mut t);
            let (l, h) = (t.cx.max(1), t.cy.max(1));
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: l, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() };
            let mut pontos = ptr::null_mut();
            let mapa = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut pontos, ptr::null_mut(), 0);
            let total = (l * h) as usize;
            let mut tinta = vec![0; total];
            if !mapa.is_null() && !pontos.is_null() {
                let antes = SelectObject(dc, mapa);
                SetBkMode(dc, TRANSPARENT as i32);
                SetTextColor(dc, 0x00FF_FFFF);
                TextOutW(dc, 0, 0, letras.as_ptr(), letras.len() as i32);
                GdiFlush();
                for (i, t) in tinta.iter_mut().enumerate() {
                    *t = *pontos.cast::<u8>().add(i * 4 + 1);
                }
                SelectObject(dc, antes);
                DeleteObject(mapa);
            }
            SelectObject(dc, fonte_antes);
            (l as usize, h as usize, tinta)
        }
    }
    /// Centrado em `x`, com o alto da linha em `y`.
    pub fn centro(&mut self, m: &mut Imagem, texto: &str, x: f32, y: f32, altura: f32, cor: [u8; 3]) {
        let altura = altura.round().max(8.) as i32;
        let chave = (altura, texto.to_owned());
        if !self.prontas.contains_key(&chave) {
            if self.prontas.len() > 2000 {
                self.prontas.clear();
            }
            let nova = self.montar(texto, altura);
            self.prontas.insert(chave.clone(), nova);
        }
        let (l, h, tinta) = &self.prontas[&chave];
        let (x, y) = ((x - *l as f32 / 2.).round().max(0.) as usize, y.round().max(0.) as usize);
        for j in 0..*h {
            for i in 0..*l {
                m.por(x + i, y + j, cor, f32::from(tinta[j * l + i]) / 255.);
            }
        }
    }
}
#[allow(unsafe_code)]
impl Drop for Letras {
    fn drop(&mut self) {
        // SAFETY: cada fonte e o contexto foram criados aqui e são soltos uma vez.
        unsafe {
            for f in self.fontes.values() {
                DeleteObject(*f);
            }
            DeleteDC(self.dc);
        }
    }
}
