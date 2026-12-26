//! A janela transparente e as poucas perguntas feitas ao Windows.
use crate::desenho::Imagem;
use std::ptr;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{Diagnostics::ToolHelp::*, LibraryLoader::GetModuleHandleW, Threading::*},
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use windows_sys::core::w;

const JOGO: &str = "rocketleague.exe";
/// Distância da borda da tela, em uma tela de 1080 linhas.
const MARGEM: i32 = 14;

/// A tela onde desenhar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lugar {
    x: i32,
    y: i32,
    largura: i32,
    pub altura: i32,
}

pub struct Janela {
    janela: HWND,
    visivel: bool,
}
#[allow(unsafe_code)]
unsafe extern "system" fn responder(j: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: só repassa ao Windows o que ele mesmo mandou.
    unsafe { DefWindowProcW(j, m, w, l) }
}
#[allow(unsafe_code)]
impl Janela {
    /// Uma só por vez.
    pub fn nova() -> Option<Self> {
        // SAFETY: os nomes terminam em zero e a classe vive até o fim do programa.
        unsafe {
            if CreateMutexW(ptr::null(), 0, w!("MultiRL-Tela")).is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
                return None;
            }
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let dono = GetModuleHandleW(ptr::null());
            let classe = WNDCLASSW { lpfnWndProc: Some(responder), hInstance: dono, lpszClassName: w!("MultiRLTela"), ..Default::default() };
            RegisterClassW(&classe);
            // Transparente aos cliques, sem foco, e fora da barra de tarefas e do Alt+Tab.
            let estilo = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            let janela = CreateWindowExW(estilo, w!("MultiRLTela"), w!("Multi-RL na tela"), WS_POPUP, 0, 0, 1, 1,
                ptr::null_mut(), ptr::null_mut(), dono, ptr::null());
            if janela.is_null() {
                return None;
            }
            RegisterHotKey(ptr::null_mut(), 1, MOD_CONTROL | MOD_NOREPEAT, u32::from(VK_F8));
            Some(Self { janela, visivel: false })
        }
    }
    /// Atende o Windows e diz se o atalho foi apertado.
    pub fn atalho(&self) -> bool {
        let mut apertou = false;
        // SAFETY: a mensagem é preenchida pelo Windows antes de ser usada.
        unsafe {
            let mut m = std::mem::zeroed::<MSG>();
            while PeekMessageW(&mut m, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                apertou |= m.message == WM_HOTKEY;
                DispatchMessageW(&m);
            }
        }
        apertou
    }
    pub fn na_frente(&self) {
        if self.visivel {
            // SAFETY: a janela é desta estrutura.
            unsafe { SetWindowPos(self.janela, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
        }
    }
    pub fn esconder(&mut self) {
        if self.visivel {
            self.visivel = false;
            // SAFETY: a janela é desta estrutura.
            unsafe { ShowWindow(self.janela, SW_HIDE) };
        }
    }
    pub fn mostrar(&mut self, m: &Imagem, tela: Lugar, (x, y): (f32, f32)) {
        let margem = MARGEM * tela.altura / 1080;
        let (l, h) = (m.largura as i32, m.altura as i32);
        let livre = |tela: i32, meu: i32, onde: f32| margem + ((tela - meu - 2 * margem).max(0) as f32 * onde).round() as i32;
        let lugar = POINT { x: tela.x + livre(tela.largura, l, x), y: tela.y + livre(tela.altura, h, y) };
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: l, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let mistura = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        // SAFETY: a imagem criada tem l x h pontos de 4 bytes, o mesmo tamanho de `m.pontos`. Tudo o
        // que é criado aqui é solto aqui, depois de sair do contexto.
        unsafe {
            let dc = CreateCompatibleDC(ptr::null_mut());
            let mut pontos = ptr::null_mut();
            let mapa = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut pontos, ptr::null_mut(), 0);
            if !mapa.is_null() && !pontos.is_null() {
                ptr::copy_nonoverlapping(m.pontos.as_ptr(), pontos.cast(), m.pontos.len());
                let antes = SelectObject(dc, mapa);
                UpdateLayeredWindow(self.janela, ptr::null_mut(), &lugar, &SIZE { cx: l, cy: h }, dc, &POINT { x: 0, y: 0 }, 0, &mistura, ULW_ALPHA);
                SelectObject(dc, antes);
                DeleteObject(mapa);
            }
            DeleteDC(dc);
            if !self.visivel {
                self.visivel = true;
                ShowWindow(self.janela, SW_SHOWNOACTIVATE);
            }
        }
    }
}

/// Números dos processos do jogo, pela lista pública do Windows. O jogo em si não é aberto.
#[allow(unsafe_code)]
pub fn jogos() -> Vec<u32> {
    let mut achados = vec![];
    // SAFETY: a estrutura diz o próprio tamanho, e a foto é fechada uma vez, no fim.
    unsafe {
        let foto = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if foto == INVALID_HANDLE_VALUE {
            return achados;
        }
        let mut p = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut tem = Process32FirstW(foto, &mut p);
        while tem != 0 {
            let fim = p.szExeFile.iter().position(|c| *c == 0).unwrap_or(p.szExeFile.len());
            if String::from_utf16_lossy(&p.szExeFile[..fim]).eq_ignore_ascii_case(JOGO) {
                achados.push(p.th32ProcessID);
            }
            tem = Process32NextW(foto, &mut p);
        }
        CloseHandle(foto);
    }
    achados
}
/// O painel ainda está aberto?
#[allow(unsafe_code)]
pub fn vive(pid: u32) -> bool {
    // SAFETY: o acesso pedido só permite esperar o fim, e é fechado aqui.
    unsafe {
        let p = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if p.is_null() {
            return false;
        }
        let vive = WaitForSingleObject(p, 0) == WAIT_TIMEOUT;
        CloseHandle(p);
        vive
    }
}
/// A tela do jogo, quando ele está na frente. Na prévia, a tela principal.
#[allow(unsafe_code)]
pub fn monitor(jogos: &[u32], previa: bool) -> Option<Lugar> {
    // SAFETY: só perguntas ao Windows, com estruturas do tamanho certo.
    unsafe {
        let frente = GetForegroundWindow();
        let mut pid = 0;
        GetWindowThreadProcessId(frente, &mut pid);
        let m = if jogos.contains(&pid) {
            MonitorFromWindow(frente, MONITOR_DEFAULTTOPRIMARY)
        } else if previa {
            MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY)
        } else {
            return None;
        };
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        (GetMonitorInfoW(m, &mut i) != 0).then(|| {
            let r = i.rcMonitor;
            Lugar { x: r.left, y: r.top, largura: r.right - r.left, altura: r.bottom - r.top }
        })
    }
}
