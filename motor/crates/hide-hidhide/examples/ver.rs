//! Só leitura: controles reais que podem ser escondidos e as listas do HidHide agora.
use hide_hidhide::{HidHide, pads};
use padforge_hide::Filter;
fn main() {
    println!("{:#?}", pads().map(|p| p.into_iter().map(|p| p.parts).collect::<Vec<_>>()));
    println!("{:#?}", HidHide.read());
}
