//! Lê o controle, aplica o perfil do Multi-RL e entrega ao jogo um controle virtual, com o
//! físico escondido. `multi-rl-motor <perfil.json> <estado.json> [segundos]`
//!
//! `multi-rl-motor preparar <estado.json>` baixa e instala o que falta no Windows, e
//! `multi-rl-motor remover <estado.json>` tira o ajudante. Os dois pedem permissão uma vez.
//!
//! O perfil é relido quando o arquivo muda. O motor termina sozinho quando o jogo fecha, quando o
//! perfil é apagado ou, com `segundos`, depois desse tempo sem precisar do jogo. Se ele for morto,
//! o ajudante percebe e devolve o controle.
#![windows_subsystem = "windows"]
mod preparo;
use base::{conta::{Conta, Perfil}, fio::{Envio, Leitura}};
use hide_hidhide::{HidHide, Windows, device_path, helper};
use output_vigem::VirtualPad;
use padforge_hide::{Cover, Hiding};
use padforge_output::{Device, Gate, Pad, Phase, Port, Refused, Seen, Shake};
use padforge_types::{RawGamepad, Stick};
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
    },
    thread::{self, sleep},
    time::{Duration, Instant, SystemTime},
};

const JOGO: &str = "rocketleague.exe";
/// Tempo para o jogo aparecer, com folga para o anticheat.
const ESPERA: Duration = Duration::from_secs(300);
/// Tempo máximo para o controle físico sumir depois de escondido.
const SUMIR: Duration = Duration::from_secs(5);
const LEITURA: Duration = Duration::from_millis(1);
const PROCURA: Duration = Duration::from_millis(250);
/// De quanto em quanto tempo a sobreposição fica sabendo.
const CONTAR: Duration = Duration::from_millis(8);

type Real = Cover<Windows, HidHide>;
type Tampa = Arc<Mutex<Option<Real>>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
struct Estado {
    fase: &'static str,
    falha: Option<&'static str>,
    controle: bool,
    pid: u32,
}
struct Aviso(PathBuf, Option<Estado>);
impl Aviso {
    /// Inteiro ou nada: quem lê nunca pega o arquivo pela metade.
    fn dizer(&mut self, fase: &'static str, falha: Option<&'static str>, controle: bool) {
        let estado = Estado { fase, falha, controle, pid: std::process::id() };
        if self.1 == Some(estado) {
            return;
        }
        let novo = self.0.with_extension("novo");
        let texto = serde_json::to_vec(&estado).unwrap_or_default();
        if fs::write(&novo, texto).and_then(|()| fs::rename(&novo, &self.0)).is_ok() {
            self.1 = Some(estado);
        }
    }
}

/// Nomes de tudo o que está aberto, em minúsculas.
#[allow(unsafe_code)]
fn processos() -> Vec<String> {
    use windows_sys::Win32::{Foundation::*, System::Diagnostics::ToolHelp::*};
    let mut nomes = vec![];
    // SAFETY: a estrutura diz o próprio tamanho, e a foto é fechada uma vez, no fim.
    unsafe {
        let foto = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if foto == INVALID_HANDLE_VALUE {
            return nomes;
        }
        let mut p = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut tem = Process32FirstW(foto, &mut p);
        while tem != 0 {
            let fim = p.szExeFile.iter().position(|c| *c == 0).unwrap_or(p.szExeFile.len());
            nomes.push(String::from_utf16_lossy(&p.szExeFile[..fim]).to_lowercase());
            tem = Process32NextW(foto, &mut p);
        }
        CloseHandle(foto);
    }
    nomes
}
/// O jogo ocupa o processador inteiro; o controle não pode esperar por ele.
#[allow(unsafe_code)]
fn prioridade() {
    use windows_sys::Win32::System::Threading::*;
    // SAFETY: só muda a prioridade deste processo.
    unsafe { SetPriorityClass(GetCurrentProcess(), HIGH_PRIORITY_CLASS) };
}

/// Um motor só por vez.
#[allow(unsafe_code)]
fn sozinho() -> bool {
    use windows_sys::Win32::{Foundation::{ERROR_ALREADY_EXISTS, GetLastError}, System::Threading::CreateMutexW};
    let nome: Vec<u16> = "MultiRL-Motor\0".encode_utf16().collect();
    // SAFETY: o nome termina em zero. O Windows fecha o mutex junto com o processo.
    unsafe { !CreateMutexW(std::ptr::null(), 0, nome.as_ptr()).is_null() && GetLastError() != ERROR_ALREADY_EXISTS }
}

fn ler(caminho: &Path) -> Option<Conta> {
    let perfil: Perfil = serde_json::from_slice(&fs::read(caminho).ok()?).ok()?;
    Some(Conta::from(&perfil))
}
fn normal(p: &RawGamepad) -> Pad {
    let eixo = |n: i16| f32::from(n) / if n < 0 { 32768. } else { 32767. };
    let lado = |s: Stick<i16>| Stick { x: eixo(s.x), y: eixo(s.y) };
    Pad {
        left: lado(p.left),
        right: lado(p.right),
        lt: f32::from(p.lt) / 255.,
        rt: f32::from(p.rt) / 255.,
        buttons: p.buttons,
    }
}

/// Criado depois de esconder o físico, e desfeito na ordem certa: primeiro some o virtual,
/// depois o físico volta.
struct Virtual(VirtualPad, #[allow(dead_code)] Devolver);
impl Device for Virtual {
    fn send(&mut self, pad: &Pad) -> Result<(), Refused> {
        self.0.send(pad)
    }
    fn motors(&self) -> (u8, u8) {
        self.0.motors()
    }
}
struct Devolver(Tampa);
impl Drop for Devolver {
    fn drop(&mut self) {
        let mut tampa = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(tampa) = tampa.as_mut() {
            let _ = tampa.uncover();
        }
    }
}
struct Vibrar(input_xinput::Motors, Arc<AtomicUsize>);
impl Shake for Vibrar {
    fn shake(&mut self, _: usize, (forte, fraco): (u8, u8)) -> Result<(), Refused> {
        match self.1.load(SeqCst) {
            slot @ 0..4 => self.0.set(slot, forte, fraco).map_err(|_| Refused),
            _ => Err(Refused),
        }
    }
}

/// Sem nenhum controle à vista em nenhuma das quatro posições.
fn sumiu(limite: Duration) -> bool {
    let Ok(mut leitores) = input_xinput::readers() else {
        return false;
    };
    let inicio = Instant::now();
    while inicio.elapsed() < limite {
        if leitores.iter_mut().all(|l| l.poll().is_err()) {
            return true;
        }
        sleep(LEITURA);
    }
    false
}
fn esconder(tampa: &Tampa, ligado: bool) -> Result<Devolver, &'static str> {
    let mut dentro = tampa.lock().unwrap_or_else(PoisonError::into_inner);
    let real = dentro.as_mut().ok_or("hide_failed")?;
    real.cover(ligado)?;
    if ligado && !sumiu(SUMIR) {
        let _ = real.uncover();
        return Err("hide_failed");
    }
    drop(dentro);
    sleep(Duration::from_millis(30));
    Ok(Devolver(tampa.clone()))
}

/// O laço que lê e entrega. Nunca espera por arquivo, driver ou outro programa.
fn leitura(port: &Port, conta: &Mutex<Conta>, slot: &AtomicUsize, parar: &AtomicBool) {
    let Ok(mut leitores) = input_xinput::readers() else {
        return;
    };
    let mut saida = Gate::new(port.feed());
    let mut usando = *conta.lock().unwrap_or_else(PoisonError::into_inner);
    let mut vivos = [false; 4];
    let mut procura = Instant::now();
    let (envio, mut contar) = (Envio::novo(), Instant::now());
    while !parar.load(SeqCst) {
        let agora = Instant::now();
        let procurar = agora >= procura;
        if procurar {
            procura = agora + PROCURA;
        }
        let lidos: [_; 4] = std::array::from_fn(|i| (vivos[i] || procurar).then(|| leitores[i].poll().ok()));
        let nossos = saida.screen(&std::array::from_fn(|i| match &lidos[i] {
            None => Seen::Skipped,
            Some(None) => Seen::Absent,
            Some(Some(r)) => Seen::Here(r.device_id, normal(&r.payload), false),
        }));
        if let Ok(nova) = conta.try_lock() {
            usando = *nova;
        }
        for i in 0..4 {
            if let Some(lido) = &lidos[i] {
                vivos[i] = lido.is_some();
            }
        }
        // O primeiro que não for o nosso. Só um controle joga.
        let fisico = (0..4).find_map(|i| lidos[i].flatten().filter(|_| !nossos[i]).map(|r| (i, r)));
        slot.store(fisico.map_or(usize::MAX, |(i, _)| i), SeqCst);
        let jogo = fisico.map(|(_, r)| usando.aplicar(&r.payload));
        let pronto = fisico.zip(jogo).map(|((_, r), jogo)| (r.device_id, normal(&jogo)));
        saida.update(0, pronto.as_ref().map(|(id, pad)| (*id, pad)));
        if let Some(envio) = envio.as_ref().filter(|_| agora >= contar) {
            contar = agora + CONTAR;
            envio.enviar(&Leitura {
                ligado: fisico.is_some(),
                controle: fisico.map(|(_, r)| r.payload).unwrap_or_default(),
                jogo: jogo.unwrap_or_default(),
            });
        }
        sleep(if vivos.contains(&true) { LEITURA } else { Duration::from_millis(20) });
    }
}

fn rodar(perfil: &Path, segundos: Option<u64>, aviso: &mut Aviso) -> Result<(), &'static str> {
    let conta = Arc::new(Mutex::new(ler(perfil).ok_or("perfil")?));
    if processos().iter().any(|p| p == "padforge.exe") {
        return Err("padforge_aberto"); // os dois brigariam pelo mesmo controle
    }
    let (_, nota) = helper::own_place().ok_or("helper_failed")?;
    let ajudante = preparo::ajudante();
    if !padforge_setup::helper_ready(&ajudante) {
        return Err("sem_ajudante");
    }
    let eu = std::env::current_exe().map_err(|_| "hide_failed")?;
    let sistema = Windows { helper: ajudante, note: nota.clone() };
    let tampa: Tampa = Arc::new(Mutex::new(
        device_path(&eu).map(|programa| Cover::new(sistema, Hiding::new(HidHide, nota), programa)),
    ));

    let (port, parar, slot) = (Port::default(), Arc::new(AtomicBool::new(false)), Arc::new(AtomicUsize::new(usize::MAX)));
    port.set_vibration(100);
    let leitor = {
        let (port, conta, slot, parar) = (port.clone(), conta.clone(), slot.clone(), parar.clone());
        thread::spawn(move || leitura(&port, &conta, &slot, &parar))
    };
    let ligado = input_xinput::readers().is_ok_and(|mut l| l.iter_mut().any(|l| l.poll().is_ok()));
    let (dentro, vibra) = (tampa.clone(), slot.clone());
    port.open_with(
        Some(0),
        move || {
            let devolver = esconder(&dentro, ligado)?;
            Ok(Virtual(VirtualPad::open()?, devolver))
        },
        move || input_xinput::Motors::load().ok().map(|m| Vibrar(m, vibra)),
    )?;

    let data = |c: &Path| fs::metadata(c).and_then(|m| m.modified()).ok();
    let mut lido: Option<SystemTime> = data(perfil);
    let (inicio, mut visto, mut sem_jogo) = (Instant::now(), false, 0);
    let mut volta = 0u32;
    let fim = loop {
        sleep(Duration::from_millis(250));
        volta += 1;
        let agora = port.status();
        match agora.phase {
            Phase::Off => break Err(agora.fault.unwrap_or("driver_error")),
            Phase::On => aviso.dizer("ligado", None, slot.load(SeqCst) < 4),
            _ => {}
        }
        match data(perfil) {
            None => break Ok(()),
            novo if novo != lido => {
                // Um perfil ilegível não muda nada: o anterior continua valendo.
                if let Some(nova) = ler(perfil) {
                    *conta.lock().unwrap_or_else(PoisonError::into_inner) = nova;
                }
                lido = novo;
            }
            _ => {}
        }
        if volta % 4 != 0 {
            continue;
        }
        if agora.phase == Phase::On && let Ok(mut t) = tampa.try_lock() && let Some(t) = t.as_mut() {
            // O físico voltou a aparecer: sem o virtual, o jogo não recebe tudo em dobro.
            if let Err(falha) = t.refresh() {
                break Err(falha);
            }
        }
        if let Some(s) = segundos {
            if inicio.elapsed() > Duration::from_secs(s) {
                break Ok(());
            }
        } else if processos().iter().any(|p| p == JOGO) {
            (visto, sem_jogo) = (true, 0);
        } else {
            sem_jogo += 1;
            // O anticheat pode fechar e reabrir o jogo no começo.
            if (visto && sem_jogo >= 5) || (!visto && inicio.elapsed() > ESPERA) {
                break Ok(());
            }
        }
    };
    aviso.dizer("fechando", None, false);
    let fechou = port.close();
    parar.store(true, SeqCst);
    let _ = leitor.join();
    // Se o driver travou, ainda assim o físico precisa voltar.
    drop(Devolver(tampa));
    fim.and(if fechou { Ok(()) } else { Err("driver_error") })
}

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let (Some(perfil), Some(estado)) = (args.first(), args.get(1)) else {
        return;
    };
    let tarefa = match perfil.to_str() {
        Some("preparar") => Some(preparo::preparar as fn(&mut preparo::Andamento) -> _),
        Some("remover") => Some(preparo::remover as fn(&mut preparo::Andamento) -> _),
        _ => None,
    };
    if let Some(tarefa) = tarefa {
        return preparo::rodar(estado.into(), tarefa);
    }
    let segundos = args.get(2).and_then(|s| s.to_str()?.parse().ok());
    let mut aviso = Aviso(estado.into(), None);
    if !sozinho() {
        return aviso.dizer("fim", Some("ja_aberto"), false);
    }
    prioridade();
    aviso.dizer("abrindo", None, false);
    let resultado = rodar(Path::new(perfil), segundos, &mut aviso);
    aviso.dizer("fim", resultado.err(), false);
}
