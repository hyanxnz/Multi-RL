//! What a pad may do on the keyboard and mouse. Only names and bits, without any effect.
use crate::Stick;
use serde::{Serialize, Serializer};

/// One key or mouse button. Letters and digits are places on the keyboard, as games read
/// them, so another layout may print something else there. The Windows key is left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key(u8);
impl Key {
    pub const COUNT: usize = 81;
    /// Used in files and by the interface.
    pub const NAMES: [&'static str; Self::COUNT] = [
        "a",
        "b",
        "c",
        "d",
        "e",
        "f",
        "g",
        "h",
        "i",
        "j",
        "k",
        "l",
        "m",
        "n",
        "o",
        "p",
        "q",
        "r",
        "s",
        "t",
        "u",
        "v",
        "w",
        "x",
        "y",
        "z",
        "0",
        "1",
        "2",
        "3",
        "4",
        "5",
        "6",
        "7",
        "8",
        "9",
        "f1",
        "f2",
        "f3",
        "f4",
        "f5",
        "f6",
        "f7",
        "f8",
        "f9",
        "f10",
        "f11",
        "f12",
        "f13",
        "f14",
        "f15",
        "f16",
        "f17",
        "f18",
        "f19",
        "f20",
        "f21",
        "f22",
        "f23",
        "f24",
        "space",
        "enter",
        "escape",
        "tab",
        "backspace",
        "insert",
        "delete",
        "home",
        "end",
        "pageUp",
        "pageDown",
        "arrowUp",
        "arrowDown",
        "arrowLeft",
        "arrowRight",
        "shift",
        "ctrl",
        "alt",
        "mouseLeft",
        "mouseRight",
        "mouseMiddle",
    ];
    pub fn all() -> impl Iterator<Item = Self> {
        (0..Self::COUNT as u8).map(Self)
    }
    pub fn named(name: &str) -> Option<Self> {
        Self::all().find(|k| k.name() == name)
    }
    pub fn name(self) -> &'static str {
        Self::NAMES[self.index()]
    }
    pub fn index(self) -> usize {
        self.0.into()
    }
}

/// Keys held, by bit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Keys(u128);
impl Keys {
    pub fn set(&mut self, key: Key, on: bool) {
        let bit = 1 << key.0;
        self.0 = if on { self.0 | bit } else { self.0 & !bit };
    }
    pub fn has(self, key: Key) -> bool {
        self.0 & 1 << key.0 != 0
    }
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
    pub fn iter(self) -> impl Iterator<Item = Key> {
        Key::all().filter(move |k| self.has(*k))
    }
}
impl Serialize for Keys {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(self.iter().map(Key::name))
    }
}

/// Everything wanted now. The default releases all of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Desk {
    pub keys: Keys,
    /// Pixels per second, right and down.
    pub pointer: Stick<f32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique_and_bits_never_mix() {
        for (i, name) in Key::NAMES.iter().enumerate() {
            let key = Key::named(name).unwrap();
            assert_eq!((key.index(), key.name()), (i, *name));
            let mut keys = Keys::default();
            keys.set(key, true);
            assert_eq!(keys.iter().collect::<Vec<_>>(), [key]);
            keys.set(key, false);
            assert!(keys.is_empty());
        }
        assert_eq!(Key::named("win"), None);
    }
}
