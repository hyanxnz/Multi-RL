//! Where the final pad goes. The contract, the rules that keep it safe, and a destination
//! without any effect. Nothing here reaches a game or the system.
mod keys;
mod port;
pub use keys::{Hands, KeyFeed, KeyPort, KeysStatus};
pub use port::{Device, Feed, Phase, Port, Shake, Status};

use padforge_types::{Desk, DeviceId, Gamepad};
use serde::Serialize;

pub type Pad = Gamepad<f32, f32>;
pub const SLOTS: usize = 4;

/// A destination refused the state. It may still hold the previous one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refused;

/// Called by the reader, so it must return quickly and never allocate.
pub trait Output {
    /// Replaces the whole state of one pad. `Pad::default()` releases everything.
    fn send(&mut self, slot: usize, pad: &Pad) -> Result<(), Refused>;
    /// The keyboard and mouse of the same pad, on every reading. `None` without a pad or
    /// while paused. Always the whole state, so there is nothing to release apart.
    fn desk(&mut self, _slot: usize, _desk: Option<Desk>) {}
    /// Called once per round, before any reading is used. Tells which slots hold a pad
    /// created by this destination, or that may be one, and must not be used as input.
    fn screen(&mut self, _seen: &[Seen; SLOTS]) -> [bool; SLOTS] {
        [false; SLOTS]
    }
}

/// What the reader found on one slot in this round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seen {
    /// Not looked at. Free slots are only read a few times per second.
    Skipped,
    Absent,
    /// The last one tells whether it is of the model this destination creates, when the
    /// source knows.
    Here(DeviceId, Pad, bool),
}

/// Keeps the last state and has no effect.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Null {
    pub last: [Pad; SLOTS],
}
impl Output for Null {
    fn send(&mut self, slot: usize, pad: &Pad) -> Result<(), Refused> {
        *self.last.get_mut(slot).ok_or(Refused)? = *pad;
        Ok(())
    }
}

/// Totals since the source started.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Counts {
    pub sent: u64,
    /// Times a pad was released because it left, was paused or replaced.
    pub released: u64,
    pub refused: u64,
}

/// Owns a destination and makes sure that it never keeps an old state: a pad that leaves,
/// is replaced or is paused is released first, and so is everything when this is dropped.
pub struct Gate<O: Output> {
    output: O,
    /// Whose state the destination may be holding.
    owner: [Option<DeviceId>; SLOTS],
    counts: Counts,
}
impl<O: Output> Gate<O> {
    pub fn new(output: O) -> Self {
        Self {
            output,
            owner: [None; SLOTS],
            counts: Counts::default(),
        }
    }
    pub fn screen(&mut self, seen: &[Seen; SLOTS]) -> [bool; SLOTS] {
        self.output.screen(seen)
    }
    pub fn desk(&mut self, slot: usize, desk: Option<Desk>) {
        self.output.desk(slot, desk);
    }
    pub fn counts(&self) -> Counts {
        self.counts
    }
    /// `None` when there is nothing to send: no pad, or paused.
    pub fn update(&mut self, slot: usize, state: Option<(DeviceId, &Pad)>) {
        let Some(owner) = self.owner.get(slot).copied() else {
            return;
        };
        if owner.is_some() && owner != state.map(|(id, _)| id) && !self.release(slot) {
            // Still holding the old state. The next reading tries again.
            return;
        }
        let Some((id, pad)) = state else {
            return;
        };
        // Even a refused state may have arrived in part, so it has to be released later.
        self.owner[slot] = Some(id);
        match self.output.send(slot, pad) {
            Ok(()) => self.counts.sent += 1,
            Err(Refused) => self.counts.refused += 1,
        }
    }
    fn release(&mut self, slot: usize) -> bool {
        match self.output.send(slot, &Pad::default()) {
            Ok(()) => {
                self.owner[slot] = None;
                self.counts.released += 1;
                true
            }
            Err(Refused) => {
                self.counts.refused += 1;
                false
            }
        }
    }
}
impl<O: Output> Drop for Gate<O> {
    fn drop(&mut self) {
        for slot in 0..SLOTS {
            if self.owner[slot].is_some() {
                self.release(slot);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc};

    #[derive(Default)]
    struct Log {
        sent: Vec<(usize, f32)>,
        refuse: bool,
    }
    struct Recorder(Rc<RefCell<Log>>);
    impl Output for Recorder {
        fn send(&mut self, slot: usize, pad: &Pad) -> Result<(), Refused> {
            let mut log = self.0.borrow_mut();
            if log.refuse {
                return Err(Refused);
            }
            log.sent.push((slot, pad.lt));
            Ok(())
        }
    }
    fn pulled(lt: f32) -> Pad {
        Pad {
            lt,
            ..Default::default()
        }
    }
    fn gate() -> (Gate<Recorder>, Rc<RefCell<Log>>) {
        let log = Rc::<RefCell<Log>>::default();
        (Gate::new(Recorder(log.clone())), log)
    }
    const ONE: DeviceId = DeviceId(1);
    const TWO: DeviceId = DeviceId(2);

    #[test]
    fn a_pad_that_leaves_is_released_once() {
        let (mut gate, log) = gate();
        gate.update(1, None);
        assert!(log.borrow().sent.is_empty());
        gate.update(1, Some((ONE, &pulled(0.5))));
        gate.update(1, None);
        gate.update(1, None);
        assert_eq!(log.borrow().sent, [(1, 0.5), (1, 0.0)]);
        let counts = Counts {
            sent: 1,
            released: 1,
            refused: 0,
        };
        assert_eq!(gate.counts(), counts);
        drop(gate);
        assert_eq!(log.borrow().sent.len(), 2);
    }

    #[test]
    fn a_new_connection_never_inherits_the_old_state() {
        let (mut gate, log) = gate();
        gate.update(0, Some((ONE, &pulled(0.5))));
        gate.update(3, Some((ONE, &pulled(0.7))));
        gate.update(0, Some((TWO, &pulled(0.2))));
        gate.update(0, Some((TWO, &pulled(0.3))));
        let sent = [(0, 0.5), (3, 0.7), (0, 0.0), (0, 0.2), (0, 0.3)];
        assert_eq!(log.borrow().sent, sent);
    }

    #[test]
    fn dropping_releases_only_what_is_in_use() {
        let (mut gate, log) = gate();
        gate.update(0, Some((ONE, &pulled(0.5))));
        gate.update(2, Some((TWO, &pulled(0.6))));
        gate.update(0, None);
        log.borrow_mut().sent.clear();
        drop(gate);
        assert_eq!(log.borrow().sent, [(2, 0.0)]);
    }

    #[test]
    fn a_refused_release_is_tried_again_before_anything_else() {
        let (mut gate, log) = gate();
        gate.update(0, Some((ONE, &pulled(0.5))));
        log.borrow_mut().refuse = true;
        gate.update(0, Some((TWO, &pulled(0.6))));
        gate.update(0, None);
        assert_eq!(gate.counts().refused, 2);
        log.borrow_mut().refuse = false;
        gate.update(0, Some((TWO, &pulled(0.7))));
        assert_eq!(log.borrow().sent, [(0, 0.5), (0, 0.0), (0, 0.7)]);
        // A state refused at first is still released later.
        gate.update(1, None);
        log.borrow_mut().refuse = true;
        gate.update(1, Some((ONE, &pulled(0.9))));
        log.borrow_mut().refuse = false;
        gate.update(1, None);
        assert_eq!(log.borrow().sent.last(), Some(&(1, 0.0)));
    }

    #[test]
    fn the_null_destination_keeps_the_last_state_of_each_pad() {
        let mut null = Null::default();
        assert_eq!(null.send(2, &pulled(0.4)), Ok(()));
        assert_eq!(null.send(4, &pulled(0.4)), Err(Refused));
        assert_eq!(null.last.map(|p| p.lt), [0.0, 0.0, 0.4, 0.0]);
        let mut gate = Gate::new(null);
        gate.update(9, Some((ONE, &pulled(1.0))));
        assert_eq!(gate.counts(), Counts::default());
    }
}
