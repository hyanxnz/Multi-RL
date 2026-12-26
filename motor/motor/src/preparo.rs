//! Deixa o Windows pronto para o motor: baixa os drivers que faltam das páginas oficiais, confere
//! cada arquivo e pede permissão uma vez para instalar. Só roda depois de um clique no painel.
use hide_hidhide::helper;
use padforge_setup::{DRIVERS, Outcome};
use serde::Serialize;
use std::{fs, path::PathBuf};

#[derive(Default, Serialize)]
struct Passo {
    fase: &'static str,
    porcento: u8,
    falha: Option<&'static str>,
    /// Instalado, mas só funciona depois de reiniciar o Windows.
    reiniciar: bool,
}
pub struct Andamento(PathBuf);
impl Andamento {
    fn dizer(&self, passo: &Passo) {
        let novo = self.0.with_extension("novo");
        let texto = serde_json::to_vec(passo).unwrap_or_default();
        let _ = fs::write(&novo, texto).and_then(|()| fs::rename(&novo, &self.0));
    }
}

/// O que veio junto com o painel. Precisa ser igual ao instalado.
pub fn ajudante() -> PathBuf {
    std::env::current_exe().unwrap_or_default().with_file_name("multi-rl-ajudante.exe")
}
fn como_administrador(argumentos: &str) -> Result<bool, &'static str> {
    match Outcome::from_code(helper::run(&ajudante(), argumentos)?) {
        Some(Outcome::Done) => Ok(false),
        Some(Outcome::Restart) => Ok(true),
        Some(Outcome::Changed) => Err("setup_changed"),
        Some(Outcome::Driver) => Err("setup_driver"),
        _ => Err("setup_helper"),
    }
}
pub fn preparar(andamento: &mut Andamento) -> Result<bool, &'static str> {
    let faltam: Vec<_> = DRIVERS.iter().filter(|d| !d.installed()).collect();
    let pasta = std::env::temp_dir().join("Multi-RL-preparo");
    padforge_setup::download(&pasta, &faltam, |porcento| {
        andamento.dizer(&Passo { fase: "baixando", porcento, ..Default::default() });
    })?;
    andamento.dizer(&Passo { fase: "instalando", porcento: 100, ..Default::default() });
    let reiniciar = como_administrador(&format!("setup \"{}\"", pasta.display()))?;
    // Depois de uma falha os arquivos ficam, para a próxima tentativa.
    let _ = fs::remove_dir_all(pasta);
    Ok(reiniciar)
}
pub fn remover(_: &mut Andamento) -> Result<bool, &'static str> {
    como_administrador("remove")
}
pub fn rodar(estado: PathBuf, tarefa: fn(&mut Andamento) -> Result<bool, &'static str>) {
    let mut andamento = Andamento(estado);
    let resultado = tarefa(&mut andamento);
    andamento.dizer(&Passo {
        fase: "fim",
        porcento: 100,
        falha: resultado.err(),
        reiniciar: resultado == Ok(true),
    });
}
