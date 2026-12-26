//! `fonte <poses> <saida>` cria um controle virtual e percorre as poses (lx ly rx ry lt rt, em
//! valores crus do XInput), anotando a hora de cada uma. Com o nome RocketLeague.exe, aberto pelo
//! atalho da Steam, anota o que um jogo recebe, até o arquivo `parar` aparecer na pasta dele.
use output_vigem::VirtualPad;
use padforge_output::{Device, Pad};
use padforge_types::Stick;
use std::{env, fs, io::Write, path::Path, ptr, thread::sleep, time::{Duration, Instant}};
use windows_sys::Win32::{
    System::Performance::QueryPerformanceCounter,
    UI::{Input::KeyboardAndMouse::{INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput}, WindowsAndMessaging::*},
};

fn agora() -> i64 {
    let mut t = 0;
    unsafe { QueryPerformanceCounter(&mut t) };
    t
}
fn wide(t: &str) -> Vec<u16> {
    t.encode_utf16().chain([0]).collect()
}
fn eixo(n: i32) -> f32 {
    n as f32 / if n < 0 { 32768. } else { 32767. }
}
fn fonte(poses: &str, saida: &str) {
    let mut pad = VirtualPad::open().unwrap();
    sleep(Duration::from_secs(4));
    let mut log = fs::File::create(saida).unwrap();
    for linha in fs::read_to_string(poses).unwrap().lines() {
        let v: Vec<i32> = linha.split_whitespace().map(|n| n.parse().unwrap()).collect();
        pad.send(&Pad {
            left: Stick { x: eixo(v[0]), y: eixo(v[1]) },
            right: Stick { x: eixo(v[2]), y: eixo(v[3]) },
            lt: v[4] as f32 / 255., rt: v[5] as f32 / 255.,
            ..Default::default()
        }).unwrap();
        sleep(Duration::from_millis(v.get(6).copied().unwrap_or(24) as u64));
        writeln!(log, "{} {linha}", agora()).unwrap();
    }
}
/// Uma janela de verdade na frente, porque a Steam só entrega o controle ao jogo em foco.
fn jogo(pasta: &Path) {
    let (classe, nome) = (wide("STATIC"), wide("Medidor do Multi-RL"));
    let janela = unsafe {
        CreateWindowExW(WS_EX_TOPMOST, classe.as_ptr(), nome.as_ptr(), WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            200, 200, 640, 360, ptr::null_mut(), ptr::null_mut(), ptr::null_mut(), ptr::null())
    };
    let mut log = fs::File::create(pasta.join("jogo.txt")).unwrap();
    let mut leitores = input_xinput::readers().unwrap();
    let mut antes = [None; 4];
    let inicio = Instant::now();
    let mut foco = Instant::now() - Duration::from_secs(9);
    while !pasta.join("parar").exists() && inicio.elapsed() < Duration::from_secs(400) {
        let mut m = unsafe { std::mem::zeroed() };
        while unsafe { PeekMessageW(&mut m, ptr::null_mut(), 0, 0, PM_REMOVE) } != 0 {
            unsafe { DispatchMessageW(&m) };
        }
        if foco.elapsed() > Duration::from_secs(1) {
            foco = Instant::now();
            if unsafe { GetForegroundWindow() } != janela {
                // Um toque no Alt faz o Windows aceitar a troca de janela.
                let tecla = |f| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: 0x12, wScan: 0, dwFlags: f, time: 0, dwExtraInfo: 0 } } };
                let teclas = [tecla(0), tecla(KEYEVENTF_KEYUP)];
                unsafe { SendInput(2, teclas.as_ptr(), size_of::<INPUT>() as i32); SetForegroundWindow(janela) };
            }
            let ok = unsafe { GetForegroundWindow() } == janela;
            writeln!(log, "# {} foco {ok}", agora()).unwrap();
        }
        for i in 0..4 {
            let v = leitores[i].poll().ok().map(|r| r.payload);
            if v != antes[i] {
                antes[i] = v;
                match v {
                    Some(p) => writeln!(log, "{} {i} {} {} {} {} {} {}", agora(), p.left.x, p.left.y, p.right.x, p.right.y, p.lt, p.rt),
                    None => writeln!(log, "{} {i} -", agora()),
                }.unwrap();
            }
        }
        sleep(Duration::from_millis(1));
    }
}
fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let eu = env::current_exe().unwrap();
    let pasta = eu.parent().unwrap();
    match eu.file_stem().unwrap().to_str().unwrap() {
        "RocketLeague_EAC" => { std::process::Command::new(pasta.join("RocketLeague.exe")).spawn().unwrap(); }
        "RocketLeague" => jogo(pasta),
        _ => fonte(&args[0], &args[1]),
    }
}
