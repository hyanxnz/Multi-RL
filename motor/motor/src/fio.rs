//! O motor conta para a sobreposição o que leu e o que entregou, por um aviso dentro do próprio PC.
//! Ninguém espera por ninguém: se a sobreposição não estiver aberta, o aviso se perde.
use padforge_types::{Buttons, RawGamepad, Stick};
use std::{net::{Ipv4Addr, UdpSocket}, time::Duration};

const PORTA: u16 = 47_811;
const MARCA: [u8; 4] = *b"MRL2";
const TAMANHO: usize = 29;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Leitura {
    pub ligado: bool,
    pub controle: RawGamepad,
    pub jogo: RawGamepad,
}
impl Leitura {
    fn escrever(&self) -> [u8; TAMANHO] {
        let mut b = [0; TAMANHO];
        b[..4].copy_from_slice(&MARCA);
        b[4] = self.ligado.into();
        for (p, b) in [&self.controle, &self.jogo].into_iter().zip(b[5..].chunks_exact_mut(12)) {
            for (v, b) in [p.left.x, p.left.y, p.right.x, p.right.y].iter().zip(b.chunks_exact_mut(2)) {
                b.copy_from_slice(&v.to_le_bytes());
            }
            (b[8], b[9]) = (p.lt, p.rt);
            b[10..].copy_from_slice(&p.buttons.mask().to_le_bytes());
        }
        b
    }
    fn ler(b: &[u8]) -> Option<Self> {
        if b.len() != TAMANHO || b[..4] != MARCA {
            return None;
        }
        let pad = |b: &[u8]| {
            let v = |i: usize| i16::from_le_bytes([b[i], b[i + 1]]);
            RawGamepad {
                left: Stick { x: v(0), y: v(2) },
                right: Stick { x: v(4), y: v(6) },
                lt: b[8],
                rt: b[9],
                buttons: Buttons::from_mask(u16::from_le_bytes([b[10], b[11]])),
            }
        };
        Some(Self { ligado: b[4] != 0, controle: pad(&b[5..17]), jogo: pad(&b[17..]) })
    }
}

pub struct Envio(UdpSocket);
impl Envio {
    pub fn novo() -> Option<Self> {
        let s = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).ok()?;
        s.set_nonblocking(true).ok()?;
        Some(Self(s))
    }
    pub fn enviar(&self, leitura: &Leitura) {
        let _ = self.0.send_to(&leitura.escrever(), (Ipv4Addr::LOCALHOST, PORTA));
    }
}
pub struct Escuta(UdpSocket);
impl Escuta {
    pub fn nova(espera: Duration) -> Option<Self> {
        let s = UdpSocket::bind((Ipv4Addr::LOCALHOST, PORTA)).ok()?;
        s.set_read_timeout(Some(espera)).ok()?;
        Some(Self(s))
    }
    pub fn receber(&self) -> Option<Leitura> {
        let mut b = [0; 64];
        let n = self.0.recv(&mut b).ok()?;
        Leitura::ler(&b[..n])
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn chega_igual_e_recusa_o_resto() {
        let pad = |n: i16| RawGamepad {
            left: Stick { x: n, y: -n },
            right: Stick { x: i16::MIN, y: i16::MAX },
            lt: 7,
            rt: 255,
            buttons: Buttons::from_mask(n as u16 & 0x3FFF),
        };
        let l = Leitura { ligado: true, controle: pad(1234), jogo: pad(-1) };
        assert_eq!(Leitura::ler(&l.escrever()), Some(l));
        assert_eq!(Leitura::ler(&l.escrever()[1..]), None);
        assert_eq!(Leitura::ler(&[0; TAMANHO]), None);
    }
}
